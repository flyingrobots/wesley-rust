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
  --schema           Print the JSON Lines output schema\n";
const SCHEMA: &str = include_str!("../schemas/cli.json");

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
                    "_schema": {"id": "wesley-rust.cli", "version": "1.0.0"},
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
    let remaining = args
        .into_iter()
        .filter(|arg| arg != "--human" && arg != "--humanize");
    let result = parse(remaining).and_then(run);

    match result {
        Ok(output) => match output.write(&mut io::stdout().lock(), human) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => fail(format!("Write output: {error}"), human),
        },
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

fn run(command: Command) -> Result<Output, String> {
    let generate = match command {
        Command::Generate(generate) => generate,
        Command::Help => return Ok(Output::text("help", HELP.to_owned())),
        Command::Schema => {
            let value = serde_json::from_str(SCHEMA).map_err(|error| error.to_string())?;
            return Ok(Output {
                kind: "schema",
                value,
                human: SCHEMA.to_owned(),
            });
        }
    };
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
    let source = if generate.le_binary {
        emit_le_binary_rust(&ir, &operations, LE_BINARY_RUST_DEFAULT_CODEC_IMPORT)
    } else {
        emit_rust_with_operations(&ir, &operations)
    };
    Ok(Output::text("result", source))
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
