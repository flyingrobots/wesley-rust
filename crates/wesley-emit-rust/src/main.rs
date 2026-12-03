//! Standalone model generation from published Wesley IR.
#![forbid(unsafe_code)]

use std::env;
use std::fs::File;
use std::io::{self, Write};
use std::path::PathBuf;
use std::process::ExitCode;

use serde_json::{json, Value};
use wesley_emit_rust::emit_rust;
use wesley_ir::WesleyIR;

const HELP: &str = "Usage: wesley-rust [--human | --humanize] [IR_FILE | -]\n\
Read Wesley IR from a file or standard input and emit Rust model declarations.\n\
Use --schema for the JSON Lines output schema.\n";
const SCHEMA: &str = include_str!("../schemas/cli.json");

enum Input {
    Stdin,
    File(PathBuf),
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
    let mut remaining = args
        .into_iter()
        .filter(|arg| arg != "--human" && arg != "--humanize");

    let result = if let Some(arg) = remaining.next() {
        if remaining.next().is_some() {
            Err(String::from("Expected at most one IR input path"))
        } else {
            match arg.to_str() {
                Some("--help" | "-h") => run(Input::Help),
                Some("--schema") => run(Input::Schema),
                Some("-") => run(Input::Stdin),
                Some(arg) if arg.starts_with('-') => Err(format!("Unknown option {arg}")),
                _ => run(Input::File(arg.into())),
            }
        }
    } else {
        run(Input::Stdin)
    };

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

fn run(input: Input) -> Result<Output, String> {
    let ir: WesleyIR = match input {
        Input::Stdin => serde_json::from_reader(io::stdin().lock())
            .map_err(|error| format!("Read IR from standard input: {error}"))?,
        Input::File(path) => {
            let file = File::open(&path)
                .map_err(|error| format!("Open IR file {}: {error}", path.display()))?;
            serde_json::from_reader(io::BufReader::new(file))
                .map_err(|error| format!("Read IR file {}: {error}", path.display()))?
        }
        Input::Help => return Ok(Output::text("help", HELP.to_owned())),
        Input::Schema => {
            let value = serde_json::from_str(SCHEMA).map_err(|error| error.to_string())?;
            return Ok(Output {
                kind: "schema",
                value,
                human: SCHEMA.to_owned(),
            });
        }
    };
    ir.ensure_supported_version()
        .map_err(|error| error.to_string())?;
    Ok(Output::text("result", emit_rust(&ir)))
}
