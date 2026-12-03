//! Check the byte-compared goldens with Cargo, Clippy and real Serde derives.

use std::fs;
use std::path::Path;
use std::process::Command;

use wesley_core::{list_schema_operations_sdl, lower_schema_sdl};
use wesley_emit_rust::emit_rust_with_operations;

const GOLDEN_SCHEMA: &str =
    include_str!("../../../test/fixtures/typescript-emitter/le-binary-codec.graphql");
const GOLDEN_CODEC: &str =
    include_str!("../../../test/fixtures/rust-emitter/le-binary-codec.generated.rs");
const CODEC_RUNTIME: &str =
    include_str!("../../../test/fixtures/rust-emitter/compile-harness/codec_runtime.rs");
const SYNTAX_GOLDEN: &str = include_str!("../../wesley-rust-syntax/tests/golden/model.rs");
const MANIFEST: &str = r#"
[package]
name = "wesley-rust-goldens"
version = "0.0.0"
edition = "2021"
publish = false

[dependencies]
serde = { version = "1", features = ["derive"] }
serde_json = "1"

[workspace]
"#;
const CRATE_ROOT: &str = r#"
pub mod codec;
pub mod models;
pub mod syntax_golden;

pub mod binary {
    use super::models::*;
    include!("codecs.rs");
}
"#;

#[test]
fn golden_crate_passes_cargo_check_and_clippy() {
    let ir = lower_schema_sdl(GOLDEN_SCHEMA).expect("golden schema should lower");
    let operations = list_schema_operations_sdl(GOLDEN_SCHEMA).expect("operations should resolve");
    let models = emit_rust_with_operations(&ir, &operations);

    let checkout = tempfile::tempdir().expect("golden crate directory should create");
    let root = checkout.path();
    fs::create_dir(root.join("src")).expect("source directory should create");
    for (path, source) in [
        ("Cargo.toml", MANIFEST),
        ("src/lib.rs", CRATE_ROOT),
        ("src/codec.rs", CODEC_RUNTIME),
        ("src/models.rs", models.as_str()),
        ("src/codecs.rs", GOLDEN_CODEC),
        ("src/syntax_golden.rs", SYNTAX_GOLDEN),
    ] {
        fs::write(root.join(path), source).expect("golden crate file should write");
    }

    cargo(root, &["check", "--offline"]);
    cargo(
        root,
        &["clippy", "--offline", "--locked", "--", "-D", "warnings"],
    );
}

fn cargo(root: &Path, args: &[&str]) {
    let output = Command::new(env!("CARGO"))
        .args(args)
        .current_dir(root)
        .env("CARGO_TARGET_DIR", root.join("target"))
        .output()
        .expect("Cargo should run for the generated crate");
    assert!(
        output.status.success(),
        "cargo {args:?} failed:\n{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}
