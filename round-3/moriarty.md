# Moriarty testimony, case wr16-r3b, head a8590746b0c8de3b6627adcbb5ed6230a8a9e50b

Recorded verbatim by the front office from the investigator's final message: the host refused the investigator's Write of REPORT.md ("Subagents should return findings as text"). The investigator's own evidence files in this directory: `M-A-1_guard_mutant.txt`, `M-A-2_rustfmt_oracle.txt`, `rustfmt_split.sh`, `rustfmt_parses.sh`.

I found no case where the harness reports parity on the pinned corpus while the two emitters' outputs differ in meaning. The guard against accepting a `DIFFERENT` line held under a realistic mutant. I raised one LOW finding, about the PR body.

**How I ran things.** No sandbox: probes ran as the user, with network, on rustc/cargo 1.100.1. Disk had 115 GiB free. Mutations only in `$TMPDIR/wt-wesley-rust-review-16-r3b-moriarty-calib`, each applied and undone with Edit; its `git status --porcelain` is empty, left in place. `cargo clean` on the build dir at the end. No writes to GitHub; PR comments not read.

## Attacks

- **M-A-0, baseline: holds.** `cargo test --locked --test builtin_parity` gave 34 passed: 26 comparer tests, 7 report tests and the corpus test. The CI log for run 48492189190 shows the corpus test ran and passed on the merge commit.
- **M-A-1, acceptance criterion 3: the guard held.** Mutant `float-written-as-f64-with-accepted-report`: changed `le_binary.rs:439` to `write_f64_le(#scalar)`, which produced `DIFFERENT` on two codecs lines; then made `expected.txt` byte-equal to that actual report (`cmp` silent). The test still failed, at the intended assertion `main.rs:36`, "holds results that no review may accept", naming both lines.
- **M-A-2, central question 1: no hidden difference found.** Kept all 144 outputs (36 files, models and codecs, both emitters) and compared them with rustfmt instead of prettyplease; rustfmt keeps every comment form. rustfmt parsed all 144. With blank-line-only changes ignored (`diff -B`), 56 pairs equal and 16 not; the 16 are exactly the 16 `accepted:` lines in `expected.txt`. Every changed line read: each is one of the named rules (`Querycli*` renames, direct encoders, f32 casts and `.map(f64::from)`, `enc_uuid`). No string, serde attribute, field or comment differs. The README sentence "no name on the wire changes" holds, by execution.
- **M-A-3, does the harness compare what the CLI emits: yes.** By source reading, `wesley-bin/src/emit.rs` lines 55-77 and 155-162 lower, list and emit with exactly the calls the harness makes.
- **M-A-4, missed schema files: none.** `git ls-files` in the pinned checkout gives exactly the 47 files in the report.
- **M-A-5, re-pin hazards fail safe.** Mismatched revs between the two pinned dependencies should not compile, and a vendored source should panic (source reading, not run). `-p wesley-emit-rust` is refused as ambiguous, as the README says (run). Cargo's own failure message suggests `-p wesley-emit-rust`, which fails; the README steers to `--test`, so context, not a finding.
- **M-A-6, documentation claims: all hold.** Counts 47/36/11, 12/23/1, 21/15; no non-null defaulted argument in any `.graphql` file; no acronym field and no field named `self`, `super` or `crate`; the four operation documents and the one scalar in `schemas/directives.graphql`; "the built-in Float codec does not compile" (type rules: f64 passed to `write_f32_le(value: f32)`, not compiled); wesley-rust's output is printed by prettyplease.

## Finding

**M-F-1, LOW, CONFIRMED (executed).** PR body, "How the check works", cost 3: "A separate probe with rustfmt over the two command lines gave the same split (56 outputs equal, 16 not)". Plain rustfmt gives 12 equal and 60 unequal; 56/16 appears only when blank-line-only changes are ignored. Impact: someone who re-runs the probe as written gets a different split and may doubt the corroboration. Parity result unaffected. Suggested disposition FOLLOW_UP or ACCEPTED; a one-line PR-body edit settles it. Evidence: `M-A-2_rustfmt_oracle.txt`, `rustfmt_split.sh`.

Probe correction: first diff filter also hid blank-line hunks; replaced with `diff -B` before drawing any conclusion.

## Not attacked

Deferred issues #17, #18, #19 (M-A-2 incidentally shows no trailing or block comment differs anywhere in this corpus). Compiling generated output. An actual re-pin, mismatched revs, vendoring, CRLF. New mutants of the comparer's rename logic. PR-body claims about earlier rounds. Two pre-existing items outside the diff: the 0.1.0-alpha.1 changelog line "Output is unchanged for every fixture", and `serde 1.0.229` in `Cargo.lock`.

Negative results cover only these methods, on this corpus, at Wesley commit 713a6cd.
