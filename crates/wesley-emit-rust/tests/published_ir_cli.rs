use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

#[test]
fn standalone_rust_target_reads_published_ir_from_stdin() {
    let executable = env!("CARGO_BIN_EXE_wesley-rust");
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

#[test]
fn standalone_rust_target_emits_one_deterministic_json_record_by_default() {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/plain-query.json");
    let run = || {
        let output = Command::new(env!("CARGO_BIN_EXE_wesley-rust"))
            .arg(&fixture)
            .output()
            .expect("standalone emitter should run");
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(output.stderr.is_empty());
        output.stdout
    };

    let first = run();
    assert_eq!(first, run());
    let stdout = String::from_utf8(first).expect("output should be UTF-8");
    assert!(stdout.ends_with('\n'));
    assert_eq!(stdout.lines().count(), 1);
    let record: serde_json::Value = serde_json::from_str(&stdout).expect("output should be JSON");
    assert_eq!(record["_schema"]["id"], "wesley-rust.cli");
    assert_eq!(record["_schema"]["version"], "1.0.0");
    assert_eq!(record["kind"], "result");
    let source = record["value"]
        .as_str()
        .expect("the record should carry generated Rust");
    syn::parse_file(source).expect("generated Rust should parse");
}

#[test]
fn standalone_rust_target_uses_operation_listing_for_a_custom_root() {
    let sdl = "schema { query: Store } type Store { order(id: ID!): Order } type Order { id: ID! }";
    let dir = tempfile::tempdir().expect("fixture directory should create");
    let ir_path = dir.path().join("schema.ir.json");
    let operations_path = dir.path().join("schema.operations.json");
    let ir = wesley_core::lower_schema_sdl(sdl).expect("schema should lower");
    let operations = wesley_core::list_schema_operations_sdl(sdl).expect("operations should list");
    std::fs::write(
        &ir_path,
        serde_json::to_vec(&ir).expect("IR should serialize"),
    )
    .expect("IR fixture should write");
    std::fs::write(
        &operations_path,
        serde_json::to_vec(&operations).expect("operations should serialize"),
    )
    .expect("operation fixture should write");

    let output = Command::new(env!("CARGO_BIN_EXE_wesley-rust"))
        .arg("--human")
        .arg("--operations")
        .arg(&operations_path)
        .arg(&ir_path)
        .output()
        .expect("standalone emitter should run");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let source = String::from_utf8(output.stdout).expect("generated source should be UTF-8");
    let file = syn::parse_file(&source).expect("generated source should parse");
    assert!(
        file.items.iter().any(|item| match item {
            syn::Item::Struct(request) if request.ident == "QueryOrderRequest" => request
                .fields
                .iter()
                .any(|field| field.ident.as_ref().is_some_and(|name| name == "id")),
            _ => false,
        }),
        "{source}"
    );
    assert!(
        file.items.iter().any(
            |item| matches!(item, syn::Item::Type(alias) if alias.ident == "QueryOrderResponse")
        ),
        "{source}"
    );
    assert!(
        file.items
            .iter()
            .all(|item| !matches!(item, syn::Item::Struct(model) if model.ident == "Store")),
        "{source}"
    );
    let codecs = Command::new(env!("CARGO_BIN_EXE_wesley-rust"))
        .args(["--human", "--le-binary", "--operations"])
        .arg(&operations_path)
        .arg(&ir_path)
        .output()
        .expect("standalone emitter should generate codecs");
    assert!(
        codecs.status.success(),
        "{}",
        String::from_utf8_lossy(&codecs.stderr)
    );
    let source = String::from_utf8(codecs.stdout).expect("generated codecs should be UTF-8");
    let file = syn::parse_file(&source).expect("generated codecs should parse");
    assert!(file.items.iter().any(|item| matches!(item, syn::Item::Fn(item) if item.sig.ident == "encode_query_order_request")), "{source}");
}
