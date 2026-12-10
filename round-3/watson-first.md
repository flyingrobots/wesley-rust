# Watson, first deposition (blind), case wr16-r3b, head a8590746b0c8de3b6627adcbb5ed6230a8a9e50b

Recorded verbatim by the front office from the investigator's final message: the investigator's own Write call to this directory was refused by the host ("Subagents should return findings as text"), so the investigator wrote no file.

**Basis:** Source reading only, no probes or builds: read-only grep, wc and `gh pr view`. Did not read the PR comments, any earlier case or sibling files, the `~/.agents` standards, or the linked issues. PR author is flyingrobots; headRefOid = a8590746.

**Owner (merge, and later #882):** The PR body is clear. It covers the 47 `.graphql` files only, inline schemas are not compared, #17 diverges and blocks #882, and Table 3 names what #882 needs. The owner has two things to decide:
- whether `Closes` is right (W-F-1);
- whether the `renamed` difference for `_cli` is intended. The body asks this directly.

**Maintainer (re-pins Wesley):** The re-pin steps match the code, and the guard that rejects bad lines in `expected.txt` is described accurately (main.rs `unaccepted_results`). The risk is over-trusting what "layout" and the comment check cover (W-F-4).

**Consumer:** The CHANGELOG states the two renames clearly, with old and new names. It does not mention that `wesley-rust` refuses a non-null defaulted argument, or that `--codec-import` and `--metadata-out` have no counterpart (W-F-2).

**Claims that hold (source):**
- 47 files: 36 lower, 11 do not.
- Models: 12 identical, 23 layout, 1 renamed. Codecs: 21 layout, 15 accepted.
- 34 tests: 26 + 7 + 1.
- The `limit: Int! = 10` locations, the refusal message (`src/main.rs:188`), the four type-free files and `directives.graphql` (one scalar).
- No acronym or `self`/`super`/`crate` fields (grep, regex limits).
- The parity test runs in CI (`checks.yml:29`), though no document says so.

The rustfmt 56/16 split, the red runs and the mutants are reported only. The numbers agree with the report arithmetically.

**Findings:**

- **W-F-1, MODERATE, INVESTIGATE.** PR body paragraph 2, `CONTRIBUTING.md:7`, acceptance criterion 1. The PR says "Closes flyingrobots/wesley#1083", but an existing Wesley test schema (`crates/wesley-bin/tests/le_binary_defaulted_args.rs:429`) still diverges. That is #17: a filed bug, not an accepted difference, and the CHANGELOG does not mention it. CONTRIBUTING says `Closes` is for an issue the PR fully resolves. The PR body says a coordinator decided this; whether that is the owner's acceptance is unknown. The README and the PR body disclose it; the CHANGELOG does not.
- **W-F-2, LOW, FOLLOW_UP.** `CHANGELOG.md:9-14`. The migration list says only the last two differences are source-breaking. It leaves out the #17 refusal and the two missing options, and only points to the README for limits. A consumer who reads only the CHANGELOG gets a loud error at migration, not silent damage.
- **W-F-3, LOW, FOLLOW_UP.** `CHANGELOG.md:13-14`. Bold "(source-breaking)" and "which were …" under Unreleased can read as a coming `wesley-rust` break, though the PR changes no emitter code. The framing sentence reduces this risk.
- **W-F-4, LOW, FOLLOW_UP.** README Table 1 "layout" row and the sentence "compares comment lines separately"; compare.rs:97-108 and 146-154. Only whole `//` lines (not `///` or `//!`) are compared, in order. Trailing comments, `/* */` comments and a comment's position are not compared. "Layout" means `prettyplease` output is equal, which hides more than the five printer choices the README lists. The PR body discloses this through #19; the README does not. Comments do not change meaning.
- **W-F-5, INFORMATIONAL.** PR body: "Each accepted difference is a named rule in the comparer, with a test, a row in the README and a line in the changelog." Partly wrong (compare.rs:77-85): Layout is a result, not a rule, and sits in README Table 1, not Table 2; `renamed` is a general mechanism, not a named rule; `model-renames` has no changelog line of its own.
- **W-F-6, INFORMATIONAL.** `README.md:87` says the target "never depends on Wesley's internals", next to the new test-only git dev-dependencies on Wesley crates. Holds because the dependency is test-only, but a reader may pause on it.

**Smaller observations, no finding:**
- If `expected.txt` holds a bad line, the test fails before writing the `target/tmp` report, so the README's "names a file under `target/tmp`" does not apply in that case.
- Two comparer paths have no test (compare.rs:116-122 and 334-336). This is the disclosed #19 deferral.

**Not checked:** Nothing was run at this head. Owner standards not read. Whether #17 is recorded as blocking #882. Self-holding types and colliding names not grep-checked. compare.rs test bodies after line 480 not read in detail.
