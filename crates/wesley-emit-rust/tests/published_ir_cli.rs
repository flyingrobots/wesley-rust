use std::io::Write;
use std::process::{Command, Stdio};

#[test]
fn standalone_rust_target_reads_published_ir_from_stdin() {
    let executable = option_env!("CARGO_BIN_EXE_wesley-rust")
        .expect("Cargo must build the standalone Wesley Rust target");
    let mut child = Command::new(executable)
        .arg("--human")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("standalone emitter should start");
    child
        .stdin
        .take()
        .expect("stdin should be piped")
        .write_all(include_bytes!("fixtures/plain-query.json"))
        .expect("standalone emitter should accept the IR on stdin");
    let output = child
        .wait_with_output()
        .expect("standalone emitter should exit");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );

    let source = String::from_utf8(output.stdout).expect("generated Rust should be UTF-8");
    let models = syn::parse_file(&source).expect("generated Rust should parse");
    let query = models.items.iter().find_map(|item| match item {
        syn::Item::Struct(item) if item.ident == "Query" => Some(item),
        _ => None,
    });
    let query = query.expect("generated Rust should include the Query model");
    assert!(query
        .fields
        .iter()
        .any(|field| { field.ident.as_ref().is_some_and(|name| name == "greeting") }));
}
