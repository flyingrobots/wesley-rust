# Holmes probe outputs, case wr16-r3b

Outputs below were copied by hand from the tool results of this session (the
execution rules forbid file-writing redirection). Trimmed only where marked.
All runs: macOS Darwin 25.6.0, rustc/cargo 1.100.1 (Homebrew), user account,
network available, no sandbox. CARGO_TARGET_DIR for every build:
$TMPDIR/…
(cleaned at the end with `cargo clean`, 964.7 MiB removed).

Sealed worktree: $TMPDIR/…
(HEAD a8590746b0c8de3b6627adcbb5ed6230a8a9e50b, `git status --short` empty before and after).
Calibration worktree: $TMPDIR/…
(detached at the same head; every edit reverted; `git status --short` empty at the end; left in place).

## E1. Disk check

`df -g $TMPDIR/…` -> 115 GiB available.

## E2. Corpus test at the sealed head (first build, fresh target dir)

cwd sealed worktree; `cargo test --locked --test builtin_parity`; exit 0.

    running 34 tests
    ... (26 compare::tests, 7 tests::, 1 corpus test; all "ok")
    test every_wesley_fixture_matches_the_built_in_emitters_or_an_accepted_difference ... ok
    test result: ok. 34 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 3.99s

## E3. Corpus test offline

cwd sealed worktree; `CARGO_NET_OFFLINE=true cargo test --locked --test builtin_parity every_wesley`; exit 0.

    test every_wesley_fixture_matches_the_built_in_emitters_or_an_accepted_difference ... ok
    test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 33 filtered out; finished in 3.75s

## E4. Package-name ambiguity

cwd sealed worktree; `cargo build --locked -p wesley-emit-rust --bin wesley-rust`; exit 101.

    error: specification `wesley-emit-rust` is ambiguous
    help: re-run this command with one of the following specifications
      wesley-emit-rust@0.3.0-alpha.4
      wesley-emit-rust@0.4.0-alpha.2

## E5. Lint and format at the sealed head

`cargo clippy --workspace --all-targets --locked -- -D warnings` -> exit 0, no warnings.
`cargo fmt --all -- --check` -> exit 0, no output.

## E6. Whole workspace tests at the sealed head

First attempt INVALID (probe-validity event, not a product result): run after the
calibration worktree had built the same test target into the shared target dir.
Cargo gave both worktrees the same test hash (builtin_parity-452e1cf4b671caf4) and
reused the calibration binary, so the run executed Holmes's temporary P3 probe
tests (38 tests, 2 probe failures). Corrected by
`cargo clean -p wesley-emit-rust@0.3.0-alpha.4` (cleans both versions) and a rerun.

Valid rerun: cwd sealed worktree; `cargo test --workspace --all-targets --locked`; exit 0.

    wesley_emit_codec unit: 1 passed
    wesley_emit_rust unit: 30 passed
    builtin_parity: 34 passed (same 34 names as E2)
    cargo_goldens: 1 passed
    published_ir_cli: 7 passed
    wesley_rust_syntax docs_and_printing 5, golden 2, naming 14, no_code_strings 2: all passed
    wesley_rust_web: 0 tests

## E7. Probe P1: dump of both emitters' outputs (calibration worktree)

Temporary edit in calib main.rs fixture_report: write builtin-models.rs,
builtin-codecs.rs, external-models.rs, external-codecs.rs for each lowered fixture
under <target>$TMPDIR/… Corpus test still passed. Edit reverted.
The dump was removed by the final `cargo clean`; the findings drawn from it are
reproduced in E8-E10.

qw.graphql models, `diff builtin external` (raw):

    17d16, 28d26, 34d31, 42d38: blank lines only
    44,49c40,42
    < pub struct QuerycliRequest {
    < }
    <
    < pub type QuerycliResponse = Option<bool>;
    <
    < impl QuerycliRequest {
    ---
    > pub struct QueryCliRequest {}
    > pub type QueryCliResponse = Option<bool>;
    > impl QueryCliRequest {

qw.graphql external codecs: the only string literals are error messages
("trailing bytes after decode", "invalid VerifyMode discriminant"); the request
struct is `QueryCliRequest {}` (no fields), so the rename touches no wire name.

le-binary-codec.graphql: builtin-models.rs:17 `pub ratio: f64,`;
builtin-codecs.rs:23 `fn write_f32_le(&mut self, value: f32);`, :51
`fn read_f32_le(&mut self) -> Result<f32, super::CodecError>;`, :124
`writer.write_f32_le(value.ratio);`, :140 `ratio: reader.read_f32_le()?,`
(an f64 passed where f32 is required: the built-in codec does not type-check).

## E8. Probe P2: rustfmt split (scripts rustfmt_split.sh, rustfmt_split_noblank.sh)

Plain rustfmt, exact comparison (rustfmt_split.sh): 12 EQUAL (exactly the 12
"models: identical bytes" files), 60 UNEQUAL. rustfmt keeps the blank lines
between items that the built-in printer writes and prettyplease omits.

Blank lines dropped before comparing (rustfmt_split_noblank.sh): 56 EQUAL, 16
UNEQUAL. The 16 UNEQUAL are exactly the 16 "accepted:" lines of expected.txt
(qw models, qw codecs, and the 14 other accepted codecs).

## E9. Probe P2c: full blank-insensitive rustfmt diffs (rustfmt_full_diffs.sh)

Every changed line in the 16 outputs is one of:
- `|writer, x| enc_NAME(writer, x)` -> `enc_NAME` (direct-encoder),
- `write_f32_le(v)` -> `write_f32_le(v as f32)` and `read_f32_le()` ->
  `read_f32_le().map(f64::from)` (float-boundary; one line also re-wrapped),
- `enc_u_u_i_d`/`dec_u_u_i_d` -> `enc_uuid`/`dec_uuid` (scalar-codec-names),
- `Querycli*`/`*_querycli_*` -> `QueryCli*`/`*_query_cli_*` in qw (renamed,
  model-renames), including two doc comments.
No other difference was printed.

## E10. Mutant M1 `float-written-as-f64` (calibration worktree)

Patch: crates/wesley-emit-rust/src/le_binary.rs:439
`parse_quote!(writer.write_f32_le(#scalar as f32))` ->
`parse_quote!(writer.write_f64_le(#scalar))`.
Command: cwd calib; `cargo test --locked --test builtin_parity every_wesley`; exit 101.
Expected red: the report changes for the two Float fixtures.

    panicked at crates/wesley-emit-rust/tests/builtin_parity/main.rs:43:5:
    the parity report differs from tests/builtin_parity/expected.txt:
    line 73
      expected:   codecs: accepted: direct-encoder, float-boundary
      actual:     codecs: DIFFERENT: sources differ at line 84 after accepted rewrites: built-in `writer`, wesley-rust `writer.write_option(&value.productivity_impact, |writer, x| writer.write_f64_le(*x));`
    line 127
      expected:   codecs: accepted: direct-encoder, float-boundary
      actual:     codecs: DIFFERENT: sources differ at line 113 after accepted rewrites: built-in `writer.write_f32_le(value.ratio as f32);`, wesley-rust `writer.write_f64_le(value.ratio);`
    the actual report is at $TMPDIR/…

Outcome: KILLED (failure names the changed report lines). Note the reason text for
line 73 quotes a built-in line that is only `writer` (a printer line break), so the
first-differing-line reason can point at a layout fragment.

## E11. Mutant M2 `reviewed-report-accepts-different` (calibration worktree, M1 still applied)

Patch: expected.txt lines 73 and 127 replaced by the two DIFFERENT lines of E10,
so that expected.txt equals the actual report.
Command: as E10; exit 101.
Expected red: the unaccepted-result assertion (main.rs:36), not the equality one.

    panicked at crates/wesley-emit-rust/tests/builtin_parity/main.rs:36:5:
    tests/builtin_parity/expected.txt holds results that no review may accept: [
        "codecs: DIFFERENT: sources differ at line 84 ...",
        "codecs: DIFFERENT: sources differ at line 113 ...",
    ]

Outcome: KILLED at the intended assertion. M1 and M2 reverted with Edit;
`git status --short` in calib empty.

## E12. Probe P3: what prettyplease treats as layout (calibration worktree)

Four temporary unit tests added to calib compare.rs, run with
`cargo test --locked --test builtin_parity holmes_probe`; exit 101 (expected for two).

    holmes_probe_match_arm_braces_are_layout ... ok
        (`0 => { g(v) }` vs `0 => g(v),` -> Layout)
    holmes_probe_closure_block_with_statement_is_not_layout ... ok
        (`|x| { g(x); }` vs `|x| g(x)` -> not Layout)
    holmes_probe_closure_braces_are_layout ... FAILED
        left: Different("sources differ at line 2 after accepted rewrites: built-in `let c = |x| { g(x) };`, wesley-rust `let c = |x| g(x);`")
    holmes_probe_argument_closure_braces_are_layout ... FAILED
        left: Different("... built-in `writer.write_list(&value.items, |writer, x| { enc_item(writer, &x.a) });`, wesley-rust `writer.write_list(&value.items, |writer, x| enc_item(writer, &x.a));`")

Corpus evidence in the other direction: nested-list-schema codecs, where
wesley-rust's printed output has printer-inserted braces around long closure
bodies (`|writer, x| {` lines 90-106) and the built-in has none, is reported as
"same syntax, different layout". So closure-body braces are layout when the
printer breaks the closure, and a difference when an explicitly braced closure
fits on one line. Probe tests removed afterwards.

## E13. Fixture inventory (independent of the test)

`find <pinned checkout> -name "*.graphql"` excluding node_modules/target/.git: 47 paths,
the same 47 names as expected.txt. No `*.gql` files.
expected.txt result counts (`grep "^  " | cut -d: -f1,2 | sort | uniq -c`):
15 codecs accepted, 21 codecs layout, 11 does not lower, 1 models accepted,
12 models identical bytes, 23 models layout.
