# Holmes testimony, case wr16-r3b, head a8590746b0c8de3b6627adcbb5ed6230a8a9e50b

Recorded verbatim by the front office from the investigator's final message: the host refused the investigator's Write of REPORT.md ("Subagents should return findings as text"), so the 25-claim draft exists only as summarized here. Raw probe outputs and scripts in this directory: `probe-outputs.md` (entries E1-E13), `rustfmt_split.sh`, `rustfmt_split_noblank.sh`, `rustfmt_full_diffs.sh`.

**Basis.** Read the whole diff, the relevant pinned Wesley source and the PR body (not its comments). At the sealed head these passed: the corpus test (online and with `CARGO_NET_OFFLINE=true`), the whole workspace test suite, clippy with `-D warnings`, and the format check. Also ran two mutants, a dump of both emitters' outputs, an independent rustfmt comparison, and a check of what prettyplease treats as layout. Sealed worktree not modified. Calibration worktree had every edit reverted and was left in place. Build directory cleaned at the end.

**Central question (1).** Within what was examined, the harness cannot report parity when the two outputs differ in meaning, except through the rename and comment routes the README already discloses (#18, #19).
- A second oracle agrees on every result. With blank lines ignored, rustfmt finds all 56 "layout" outputs equal. Every changed line in the 16 "accepted" outputs is one of the named rules (E8, E9).
- Mutant M1, `float-written-as-f64`, was caught: the report shows DIFFERENT lines (E10).
- Mutant M2, `reviewed-report-accepts-different`, was caught at the intended assertion: when `expected.txt` holds a DIFFERENT line, the test fails at `main.rs:36` (E11).

**Claims supported by evidence** (E1-E13): 47 / 36 / 11 files and every per-result count in PR Table 1 and the CHANGELOG; the test calls the same functions the `wesley emit` commands call; the renames are type and codec function names only, no wire name changes; the built-in Float codec does not compile against its model; the `-p wesley-emit-rust` ambiguity and the `--bin` fix in CI; the non-null defaulted argument appears only in inline schemas (`le_binary_defaulted_args.rs:429`, `wesley-emit-codec/src/lib.rs:323`); `wesley-rust` has no `--codec-import` or `--metadata-out` option; four operation documents have no types and `directives.graphql` declares one scalar; no fixture has an acronym field; the 0.1.0-alpha.1 changelog entries the README cites exist; 34 tests (26 + 7 + 1); a failure names a report file under `target/tmp`.

**Unresolved (REPORTED only):** the round 2 hand run of the inline schemas, and the earlier rounds' results. Inline schemas not re-run.

**Findings (none MODERATE or higher):**

| ID | Severity | Location | Finding | Evidence | Disposition |
| --- | --- | --- | --- | --- | --- |
| H-F-1 | LOW, CONFIRMED | PR body, "How the check works", item 3 | The "56 equal, 16 not" rustfmt split holds only if blank lines are ignored. Plain rustfmt gives 12 equal, 60 not. | E8 | FOLLOW_UP: add "when blank lines are ignored" to that sentence |
| H-F-2 | INFORMATIONAL, CONFIRMED | README Table 1, CHANGELOG Layout bullet | Closure-body braces count as layout only when the printer breaks the closure. A short closure with explicit braces is reported DIFFERENT. Match-arm braces are layout. | E12 | ACCEPTED: the error can only produce a false DIFFERENT, never false parity |
| H-F-3 | INFORMATIONAL, CONFIRMED | `main.rs:191-239` | The corpus test runs `cargo metadata` and reads Cargo's git checkout, which touches TESTING_STANDARDS section 8 and done-item 7. It passes offline. | E3 | ACCEPTED: the PR body discloses it as a design cost |

Minor note: a DIFFERENT reason can quote a layout fragment (built-in `writer` in E10). Diagnostic only, matches what the README says.

**Probe-validity event.** One workspace test run reused a test binary built in the calibration worktree, because both worktrees share the build directory. That run was discarded, the package cleaned and rerun cleanly (E6).

**Not checked:** RUST.md, DOCUMENTATION_STANDARDS.md and WORKFLOW.md conformance. The 10-repetition flake rule (corpus test ran 3 times). Linux CI behaviour of `--filter-platform`. Exhaustive fixture scans for self-holding types and colliding names. Mutation calibration of the comparer's unit tests.
