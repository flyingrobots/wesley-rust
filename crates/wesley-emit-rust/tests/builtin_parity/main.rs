//! Differential check of `wesley-rust` against Wesley's built-in Rust emitters.
//!
//! The built-in emitters are a dev-dependency pinned to one Wesley commit.
//! The check reads every GraphQL file in that same checkout, generates models
//! and little-endian codecs with both emitters, and compares the result with
//! the reviewed report in `expected.txt`. The README explains the report and
//! each accepted difference under "Parity with Wesley's built-in emitters".

mod compare;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use wesley_builtin_core::{list_schema_operations_sdl, lower_schema_sdl};
use wesley_builtin_emit_rust::{
    emit_le_binary_rust, emit_rust_with_operations, LE_BINARY_RUST_DEFAULT_CODEC_IMPORT,
};

use compare::{compare, Parity};

const EXPECTED_REPORT: &str = include_str!("expected.txt");
const WESLEY_SOURCE: &str = "git+https://github.com/flyingrobots/wesley?";

#[test]
fn every_wesley_fixture_matches_the_built_in_emitters_or_an_accepted_difference() {
    let wesley = wesley_checkout();
    let scratch = tempfile::tempdir().expect("scratch directory should create");

    let report: String = graphql_files(&wesley)
        .iter()
        .map(|fixture| fixture_report(&wesley, fixture, scratch.path()))
        .collect();

    let unaccepted = unaccepted_results(EXPECTED_REPORT);
    assert!(
        unaccepted.is_empty(),
        "tests/builtin_parity/expected.txt holds results that no review may accept: {unaccepted:#?}"
    );

    let actual = Path::new(env!("CARGO_TARGET_TMPDIR")).join("builtin-parity-report.txt");
    fs::write(&actual, &report).expect("the actual report should write");
    assert!(
        report == EXPECTED_REPORT,
        "the parity report differs from tests/builtin_parity/expected.txt:\n{}\
         the actual report is at {}",
        changed_lines(EXPECTED_REPORT, &report),
        actual.display()
    );
}

/// No `.graphql` file in the pinned Wesley has an operation argument that is
/// non-null with a default. This is the schema that Wesley's own test of such
/// arguments writes inline, in `crates/wesley-bin/tests/le_binary_defaulted_args.rs`
/// at the pinned commit (flyingrobots/wesley-rust#17).
const DEFAULTED_ARGUMENTS_SCHEMA: &str = r#"
enum SortOrder {
  ASC
  DESC
}

type Query {
  items(
    requiredId: ID!
    limit: Int! = 10
    sort: SortOrder! = ASC
    filter: String = "active"
  ): [String!]!
}
"#;

#[test]
fn defaulted_non_null_arguments_match_the_built_in_emitters() {
    let scratch = tempfile::tempdir().expect("scratch directory should create");

    let report = schema_report(
        "defaulted-arguments",
        DEFAULTED_ARGUMENTS_SCHEMA,
        scratch.path(),
    );

    // `direct-encoder` is the accepted difference of Table 2 in the README: the
    // enum argument is written as `write_option(&value.sort, enc_sort_order)`
    // where the built-in codec wraps `enc_sort_order` in a forwarding closure.
    assert_eq!(
        report,
        "defaulted-arguments\n  models: same syntax, different layout\n  codecs: accepted: direct-encoder\n"
    );
}

/// Each report line that differs from the line at the same position in
/// `expected`, so that a failure in CI shows what changed without the report
/// file. After a file is added or removed, later lines are compared out of
/// step: some print as changed that are not, and a line that happens to equal
/// the one at its position does not print. The caller has found the reports
/// unequal, so when no line differs the result says what is left.
fn changed_lines(expected: &str, actual: &str) -> String {
    let mut expected = expected.lines();
    let mut actual = actual.lines();
    let mut changed = String::new();
    let mut number = 1_usize;
    loop {
        let (expected_line, actual_line) = (expected.next(), actual.next());
        if expected_line.is_none() && actual_line.is_none() {
            if changed.is_empty() {
                changed.push_str(
                    "no line differs: the reports differ only in line endings or a final newline\n",
                );
            }
            return changed;
        }
        if expected_line != actual_line {
            changed.push_str(&format!(
                "line {number}\n  expected: {}\n  actual:   {}\n",
                expected_line.unwrap_or("<end of report>"),
                actual_line.unwrap_or("<end of report>")
            ));
        }
        number += 1;
    }
}

/// The result lines of `report` that a reviewed report may not hold: every
/// indented line that is not one of the four accepted results in the README.
/// A `DIFFERENT` line is one, and so is an `accepted:` line that names no
/// rule and no rename, or a line of a kind this function does not know.
fn unaccepted_results(report: &str) -> Vec<&str> {
    report
        .lines()
        .filter(|line| line.starts_with(' '))
        .map(str::trim)
        .filter(|line| !is_accepted_result(line))
        .collect()
}

fn is_accepted_result(line: &str) -> bool {
    if line == "does not lower: no emitter runs" {
        return true;
    }
    let Some(result) = line
        .strip_prefix("models: ")
        .or_else(|| line.strip_prefix("codecs: "))
    else {
        return false;
    };
    result == "identical bytes"
        || result == "same syntax, different layout"
        || result
            .strip_prefix("accepted: ")
            .is_some_and(|named| !named.trim().is_empty())
}

/// The lines of the report for one GraphQL file.
fn fixture_report(wesley: &Path, fixture: &Path, scratch: &Path) -> String {
    let name = fixture
        .strip_prefix(wesley)
        .expect("fixtures should be inside the Wesley checkout")
        .components()
        .map(|component| component.as_os_str().to_string_lossy())
        .collect::<Vec<_>>()
        .join("/");
    let sdl = fs::read_to_string(fixture).expect("fixture should be UTF-8");
    schema_report(&name, &sdl, scratch)
}

/// The lines of the report for one schema, named `name` in the report.
fn schema_report(name: &str, sdl: &str, scratch: &Path) -> String {
    let Ok(ir) = lower_schema_sdl(sdl) else {
        return format!("{name}\n  does not lower: no emitter runs\n");
    };
    let operations =
        list_schema_operations_sdl(sdl).expect("a schema that lowers should list its operations");

    let directory = scratch.join(name.replace('/', "_"));
    fs::create_dir(&directory).expect("fixture scratch directory should create");
    fs::write(
        directory.join("schema.ir.json"),
        serde_json::to_vec(&ir).expect("IR should serialize"),
    )
    .expect("IR should write");
    fs::write(
        directory.join("schema.operations.json"),
        serde_json::to_vec(&operations).expect("operation listing should serialize"),
    )
    .expect("operation listing should write");

    let models = parity(
        &emit_rust_with_operations(&ir, &operations),
        wesley_rust(&directory, &[]),
        &[],
    );
    let model_renames = match &models {
        Parity::Accepted { renames, .. } => renames.as_slice(),
        _ => &[],
    };
    let codecs = parity(
        &emit_le_binary_rust(&ir, &operations, LE_BINARY_RUST_DEFAULT_CODEC_IMPORT),
        wesley_rust(&directory, &["--le-binary"]),
        model_renames,
    );
    format!("{name}\n  models: {models}\n  codecs: {codecs}\n")
}

fn parity(
    builtin: &str,
    external: Result<String, String>,
    inherited: &[(String, String)],
) -> Parity {
    match external {
        Ok(external) => compare(builtin, &external, inherited),
        Err(refusal) => Parity::Different(format!("wesley-rust refuses: {refusal}")),
    }
}

/// Run the standalone CLI on the IR and operation listing in `directory`.
fn wesley_rust(directory: &Path, mode: &[&str]) -> Result<String, String> {
    let output = Command::new(env!("CARGO_BIN_EXE_wesley-rust"))
        .args(mode)
        .args([
            "--human",
            "--operations",
            "schema.operations.json",
            "schema.ir.json",
        ])
        .current_dir(directory)
        .output()
        .expect("standalone emitter should run");
    if output.status.success() {
        Ok(String::from_utf8(output.stdout).expect("generated Rust should be UTF-8"))
    } else {
        Err(String::from_utf8_lossy(&output.stderr).trim().to_owned())
    }
}

/// The checkout of Wesley that Cargo fetched for the pinned built-in emitter.
fn wesley_checkout() -> PathBuf {
    let version = cargo(&["version", "--verbose"]);
    let host = version
        .lines()
        .find_map(|line| line.strip_prefix("host: "))
        .expect("cargo should report its host platform");
    let metadata = cargo(&[
        "metadata",
        "--format-version",
        "1",
        "--locked",
        "--filter-platform",
        host,
    ]);
    let metadata: serde_json::Value =
        serde_json::from_str(&metadata).expect("cargo metadata should be JSON");
    let manifest = metadata["packages"]
        .as_array()
        .expect("cargo metadata should list packages")
        .iter()
        .find(|package| {
            package["name"] == "wesley-emit-rust"
                && package["source"]
                    .as_str()
                    .is_some_and(|source| source.starts_with(WESLEY_SOURCE))
        })
        .and_then(|package| package["manifest_path"].as_str())
        .expect("the built-in emitter should be a locked git dependency");
    Path::new(manifest)
        .ancestors()
        .nth(3)
        .expect("the built-in emitter should sit two directories below the Wesley root")
        .to_owned()
}

fn cargo(arguments: &[&str]) -> String {
    let output = Command::new(env!("CARGO"))
        .args(arguments)
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .expect("cargo should run");
    assert!(
        output.status.success(),
        "cargo {arguments:?} failed:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).expect("cargo output should be UTF-8")
}

/// Every `.graphql` file in the checkout, in path order.
fn graphql_files(root: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    let mut pending = vec![root.to_owned()];
    while let Some(directory) = pending.pop() {
        for entry in fs::read_dir(&directory).expect("directory should list") {
            let path = entry.expect("directory entry should read").path();
            if path.is_dir() {
                let skipped = [".git", "node_modules", "target"]
                    .iter()
                    .any(|name| path.ends_with(name));
                if !skipped {
                    pending.push(path);
                }
            } else if path
                .extension()
                .is_some_and(|extension| extension == "graphql")
            {
                files.push(path);
            }
        }
    }
    files.sort();
    files
}

#[cfg(test)]
mod tests {
    use super::{changed_lines, unaccepted_results};

    #[test]
    fn the_four_accepted_results_are_reviewable() {
        let report = "a.graphql\n  models: identical bytes\n  codecs: same syntax, different layout\n\
                      b.graphql\n  models: accepted: renamed Ab -> AB\n  codecs: accepted: direct-encoder\n\
                      c.graphql\n  does not lower: no emitter runs\n";

        assert_eq!(unaccepted_results(report), Vec::<&str>::new());
    }

    #[test]
    fn a_different_line_is_not_reviewable() {
        let report =
            "a.graphql\n  models: identical bytes\n  codecs: DIFFERENT: wesley-rust refuses: no\n";

        assert_eq!(
            unaccepted_results(report),
            ["codecs: DIFFERENT: wesley-rust refuses: no"]
        );
    }

    #[test]
    fn an_accepted_line_that_names_nothing_is_not_reviewable() {
        let report = "a.graphql\n  models: identical bytes\n  codecs: accepted: \n";

        assert_eq!(unaccepted_results(report), ["codecs: accepted:"]);
    }

    #[test]
    fn a_result_of_an_unknown_kind_is_not_reviewable() {
        let report = "a.graphql\n  models: identical bytes\n  sidecar: identical bytes\n  codecs: close enough\n";

        assert_eq!(
            unaccepted_results(report),
            ["sidecar: identical bytes", "codecs: close enough"]
        );
    }

    #[test]
    fn a_changed_line_is_shown_with_its_position() {
        assert_eq!(
            changed_lines("a.graphql\n  models: x\n", "a.graphql\n  models: y\n"),
            "line 2\n  expected:   models: x\n  actual:     models: y\n"
        );
    }

    #[test]
    fn reports_that_differ_only_in_a_final_newline_say_so() {
        assert_eq!(
            changed_lines("a.graphql\n  models: x\n", "a.graphql\n  models: x"),
            "no line differs: the reports differ only in line endings or a final newline\n"
        );
    }

    #[test]
    fn reports_that_differ_only_in_line_endings_say_so() {
        assert_eq!(
            changed_lines("a.graphql\r\n  models: x\r\n", "a.graphql\n  models: x\n"),
            "no line differs: the reports differ only in line endings or a final newline\n"
        );
    }
}
