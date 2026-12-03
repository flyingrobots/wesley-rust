//! Standalone model generation from published Wesley IR.
#![forbid(unsafe_code)]

use std::env;
use std::fs::File;
use std::io::{self, Write};
use std::path::PathBuf;
use std::process::ExitCode;

use serde_json::{json, Value};
use wesley_core::SchemaOperation;
use wesley_emit_rust::{
    emit_le_binary_rust, emit_rust_with_operations, LE_BINARY_RUST_DEFAULT_CODEC_IMPORT,
};
use wesley_ir::WesleyIR;

const HELP: &str = "Usage: wesley-rust [OPTIONS] [IR_FILE | -]\n\
Read Wesley IR and emit Rust models.\n\
  --operations FILE  Read the separate Wesley operation listing for bindings\n\
  --le-binary        Emit little-endian binary codecs instead of models\n\
  --human            Print Rust source directly (alias: --humanize)\n\
  --schema           Print the JSON Lines output schemas\n";
const SCHEMAS: &[&str] = &[
    include_str!("../schemas/result.json"),
    include_str!("../schemas/error.json"),
    include_str!("../schemas/help.json"),
    include_str!("../schemas/schema.json"),
];

#[derive(Default)]
struct Generate {
    ir: Option<PathBuf>,
    operations: Option<PathBuf>,
    le_binary: bool,
}

enum Command {
    Generate(Generate),
    Help,
    Schema,
}

struct Output {
    kind: &'static str,
    value: Value,
    human: String,
}

impl Output {
    fn text(kind: &'static str, human: String) -> Self {
        Self {
            kind,
            value: json!(human),
            human,
        }
    }

    fn write(self, stream: &mut impl Write, human: bool) -> io::Result<()> {
        if human {
            stream.write_all(self.human.as_bytes())
        } else {
            serde_json::to_writer(
                &mut *stream,
                &json!({
                    "_schema": {"id": format!("wesley-rust.cli.{}", self.kind), "version": "1.0.0"},
                    "kind": self.kind,
                    "value": self.value,
                }),
            )?;
            stream.write_all(b"\n")
        }
    }
}

fn main() -> ExitCode {
    let args = env::args_os().skip(1).collect::<Vec<_>>();
    let human = args
        .iter()
        .any(|arg| arg == "--human" || arg == "--humanize");
    let result = parse(args.into_iter())
        .and_then(|command| write_command(command, &mut io::stdout().lock(), human));
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => fail(error, human),
    }
}

fn fail(error: String, human: bool) -> ExitCode {
    let _ = Output::text("error", format!("{error}\n")).write(&mut io::stderr().lock(), human);
    ExitCode::FAILURE
}

fn parse(mut args: impl Iterator<Item = std::ffi::OsString>) -> Result<Command, String> {
    let mut generate = Generate::default();
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--human" | "--humanize") => {}
            Some("--help" | "-h") => return Ok(Command::Help),
            Some("--schema") => return Ok(Command::Schema),
            Some("--operations") => {
                if generate.operations.is_some() {
                    return Err("--operations may be passed once".to_owned());
                }
                let path = args
                    .next()
                    .filter(|next| !next.to_string_lossy().starts_with('-'))
                    .ok_or("--operations requires a file path")?;
                generate.operations = Some(path.into());
            }
            Some("--le-binary") => generate.le_binary = true,
            Some(arg) if arg.starts_with('-') && arg != "-" => {
                return Err(format!("Unknown option {arg}"));
            }
            _ => {
                if generate.ir.replace(arg.into()).is_some() {
                    return Err("Expected at most one IR input path".to_owned());
                }
            }
        }
    }
    Ok(Command::Generate(generate))
}

fn write_command(command: Command, stream: &mut impl Write, human: bool) -> Result<(), String> {
    let write_error = |error| format!("Write output: {error}");
    match command {
        Command::Generate(generate) => Output::text("result", generate_source(generate)?)
            .write(stream, human)
            .map_err(write_error),
        Command::Help => {
            Output::text("help", HELP.to_owned())
                .write(stream, human)
                .map_err(write_error)?;
            if human {
                return Ok(());
            }
            write_schemas(stream, human)
        }
        Command::Schema => write_schemas(stream, human),
    }
}

fn write_schemas(stream: &mut impl Write, human: bool) -> Result<(), String> {
    let schemas = SCHEMAS
        .iter()
        .map(|schema| serde_json::from_str::<Value>(schema))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| format!("Read embedded output schema: {error}"))?;
    if human {
        serde_json::to_writer_pretty(&mut *stream, &schemas)
            .map_err(|error| format!("Write schemas: {error}"))?;
        return writeln!(stream).map_err(|error| format!("Write schemas: {error}"));
    }
    for value in schemas {
        Output {
            kind: "schema",
            value,
            human: String::new(),
        }
        .write(stream, false)
        .map_err(|error| format!("Write schemas: {error}"))?;
    }
    Ok(())
}

fn generate_source(generate: Generate) -> Result<String, String> {
    let ir: WesleyIR = match generate.ir.as_deref() {
        Some(path) if path != std::path::Path::new("-") => read_json_file(path, "IR")?,
        _ => serde_json::from_reader(io::stdin().lock())
            .map_err(|error| format!("Read IR from standard input: {error}"))?,
    };
    ir.ensure_supported_version()
        .map_err(|error| error.to_string())?;
    let operations: Vec<SchemaOperation> = generate
        .operations
        .as_deref()
        .map(|path| read_json_file(path, "operation listing"))
        .transpose()?
        .unwrap_or_default();
    Ok(if generate.le_binary {
        for operation in &operations {
            if let Some(argument) = operation
                .arguments
                .iter()
                .find(|argument| !argument.r#type.nullable && argument.default_value.is_some())
            {
                return Err(format!(
                    "LE-binary codecs do not support omitted defaults for {}.{}({}:)",
                    operation.root_type_name, operation.field_name, argument.name
                ));
            }
        }
        emit_le_binary_rust(&ir, &operations, LE_BINARY_RUST_DEFAULT_CODEC_IMPORT)
    } else {
        emit_rust_with_operations(&ir, &operations)
    })
}

fn read_json_file<T: serde::de::DeserializeOwned>(
    path: &std::path::Path,
    label: &str,
) -> Result<T, String> {
    let file = File::open(path)
        .map_err(|error| format!("Open {label} file {}: {error}", path.display()))?;
    serde_json::from_reader(io::BufReader::new(file))
        .map_err(|error| format!("Read {label} file {}: {error}", path.display()))
}
