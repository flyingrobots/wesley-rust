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
    assert_eq!(record["_schema"]["id"], "wesley-rust.cli.result");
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

#[test]
fn machine_help_includes_every_output_schema() {
    let help = Command::new(env!("CARGO_BIN_EXE_wesley-rust"))
        .arg("--help")
        .output()
        .expect("machine help should run");
    let schema = Command::new(env!("CARGO_BIN_EXE_wesley-rust"))
        .arg("--schema")
        .output()
        .expect("schema command should run");

    assert!(help.status.success() && schema.status.success());
    assert!(help.stderr.is_empty() && schema.stderr.is_empty());
    let help = json_lines(&help.stdout);
    let schemas = json_lines(&schema.stdout);
    assert_eq!(&help[1..], schemas);
    assert_eq!(help[0]["kind"], "help");
    assert_eq!(schemas.len(), 4);
    validate_record(&help[0], &schemas);
    for schema in &schemas {
        assert_eq!(schema["kind"], "schema");
        validate_record(schema, &schemas);
    }
    let mut ids = schemas
        .iter()
        .map(|schema| schema["value"]["properties"]["_schema"]["const"]["id"].as_str())
        .collect::<Vec<_>>();
    ids.sort_unstable();
    assert_eq!(
        ids,
        [
            Some("wesley-rust.cli.error"),
            Some("wesley-rust.cli.help"),
            Some("wesley-rust.cli.result"),
            Some("wesley-rust.cli.schema"),
        ]
    );
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/plain-query.json");
    let result = Command::new(env!("CARGO_BIN_EXE_wesley-rust"))
        .arg(fixture)
        .output()
        .expect("result should run");
    assert!(result.status.success());
    assert!(result.stderr.is_empty());
    let records = json_lines(&result.stdout);
    assert_eq!(records.len(), 1);
    validate_record(&records[0], &schemas);
}

#[test]
fn unsupported_ir_version_is_a_schema_valid_stderr_record() {
    let mut ir: serde_json::Value =
        serde_json::from_slice(include_bytes!("fixtures/plain-query.json")).expect("valid fixture");
    ir["version"] = serde_json::json!("99.0.0");
    let dir = tempfile::tempdir().expect("fixture directory should create");
    let path = dir.path().join("unsupported.json");
    std::fs::write(&path, serde_json::to_vec(&ir).expect("IR should serialize"))
        .expect("fixture should write");
    let result = Command::new(env!("CARGO_BIN_EXE_wesley-rust"))
        .arg(&path)
        .output()
        .expect("emitter should run");
    assert!(!result.status.success());
    assert!(result.stdout.is_empty());
    let schemas = Command::new(env!("CARGO_BIN_EXE_wesley-rust"))
        .arg("--schema")
        .output()
        .expect("schema command should run");
    assert!(schemas.status.success());
    let records = json_lines(&result.stderr);
    assert_eq!(records.len(), 1);
    assert_eq!(records[0]["kind"], "error");
    assert!(records[0]["value"]
        .as_str()
        .expect("error message should be a string")
        .contains("99.0.0"));
    validate_record(&records[0], &json_lines(&schemas.stdout));
}

fn json_lines(bytes: &[u8]) -> Vec<serde_json::Value> {
    let output = std::str::from_utf8(bytes).expect("JSON Lines should be UTF-8");
    assert!(output.ends_with('\n'));
    output
        .lines()
        .map(|line| serde_json::from_str(line).expect("valid JSON line"))
        .collect()
}

fn validate_record(record: &serde_json::Value, schemas: &[serde_json::Value]) {
    let schema = schemas
        .iter()
        .map(|line| &line["value"])
        .find(|schema| schema["properties"]["_schema"]["const"] == record["_schema"])
        .expect("command should publish the record's schema");
    let validator = jsonschema::validator_for(schema).expect("schema should compile");
    let errors: Vec<_> = validator
        .iter_errors(record)
        .map(|error| error.to_string())
        .collect();
    assert!(errors.is_empty(), "invalid output {record}: {errors:?}");
}

#[test]
fn operations_requires_its_own_path_before_human_mode() {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/plain-query.json");
    let output = Command::new(env!("CARGO_BIN_EXE_wesley-rust"))
        .args(["--operations", "--human"])
        .arg(fixture)
        .stdin(Stdio::null())
        .output()
        .expect("standalone emitter should exit");
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    let error = String::from_utf8(output.stderr).expect("human error should be UTF-8");
    assert_eq!(error.trim(), "--operations requires a file path");
}

#[test]
fn codecs_accept_non_null_defaulted_operation_arguments() {
    let dir = tempfile::tempdir().expect("fixture directory should create");
    let ir_path = dir.path().join("schema.ir.json");
    let operations_path = dir.path().join("schema.operations.json");
    let sdl = "type Query { items(limit: Int! = 10): Int! }";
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

    let run = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_wesley-rust"))
            .args(args)
            .arg("--operations")
            .arg(&operations_path)
            .arg(&ir_path)
            .output()
            .expect("standalone emitter should exit")
    };
    let models = run(&["--human"]);
    assert!(models.status.success(), "{:?}", models.stderr);
    let codecs = run(&["--le-binary"]);
    assert!(
        codecs.status.success(),
        "{}",
        String::from_utf8_lossy(&codecs.stderr)
    );
    assert!(codecs.stderr.is_empty());
    let records = json_lines(&codecs.stdout);
    assert_eq!(records.len(), 1);
    assert_eq!(records[0]["kind"], "result");
    let source = records[0]["value"]
        .as_str()
        .expect("the record should carry generated Rust");
    let file = syn::parse_file(source).expect("generated codecs should parse");
    assert!(
        file.items.iter().any(
            |item| matches!(item, syn::Item::Fn(item) if item.sig.ident == "encode_query_items_request")
        ),
        "{source}"
    );
}
