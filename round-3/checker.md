# Decision check, case wr16-r3b, head a8590746b0c8de3b6627adcbb5ed6230a8a9e50b

Recorded verbatim by the front office from the checker's final message (the host refuses subagent report-file writes).

I recommend changing the decision from READY to CHANGES_REQUIRED. Ruling RU-2 on R3-F-2 does not satisfy the records' acceptance rule. Everything else in the draft case holds.

**Reviewer basis.** FRESH_AGENT, no exposure to earlier rounds and no part in writing the change or the case. Read the packet, `case.json`, `CASE_FILE.md`, all four testimony files and the probe evidence for E8 and M-A-2. In the sealed worktree read `README.md`, `CHANGELOG.md`, `CONTRIBUTING.md`, `main.rs` lines 26-112 and `compare.rs` lines 90-175 and 322-355. From GitHub read the PR body (headRefOid `a8590746...`), the PR checks, the bodies of wesley#1083 and #882, the states of wesley-rust #17-#21 and the correction comment on #20. Built nothing, ran no probes, no sampling.

## Per-ID results

- **R2-F-1: HOLDS.** README line 125 says the check covers the `.graphql` files and not the inline schemas; names `limit: Int! = 10` in `crates/wesley-bin/tests/le_binary_defaulted_args.rs`, the refusal message, and issue 17. The PR body says "In no `.graphql` file" and does not contain "Not in any Wesley fixture".
- **R2-F-2: HOLDS.** Line 107: `explain` returns the first error hit: "comment lines differ" (compare.rs:99), "does not parse" (157), "sources differ at line N" (`sources_differ`), "renamed inconsistently" or "merges two built-in names" (119, 342, 348, covered by "not one-to-one"). Refusal is main.rs:167. The README's list matches. Lines 97 and 129: the failure prints `changed_lines`, which compares by position, and names `CARGO_TARGET_TMPDIR/builtin-parity-report.txt` (main.rs:41-48); a failure happens only when the report differs. Caveat: "under `target/tmp`" holds only for the default target directory; no effect on the decision.
- **R3-F-1: HOLDS** after the PR-body repair (56/16 with blank-line-only changes ignored, 12/60 without, the 16 are the `accepted:` outputs; Holmes E8 and Moriarty M-A-2; "separate contexts" accurate).
- **R3-F-2 (MODERATE, ACCEPTED): FAILS.** See below.
- **R3-F-3, -4, -5, -8: HOLD.** LOW or INFORMATIONAL, none can produce false parity, filed as #20 (open). Erratum E-1 holds against compare.rs:146-154.
- **R3-F-6: HOLDS** (INFORMATIONAL). **R3-F-7: HOLDS** (dev-only dependency). **R3-F-9: HOLDS** (disclosed as design cost 2; offline run taken as reported).
- **RU-1, RU-3, RU-4: HOLD.**

## R3-F-2 and ruling RU-2

1. The finding meets the adverse-consequence rule, part (a): CONFIRMED, and its mechanism is a conflict with `CONTRIBUTING.md:7`, which acceptance criterion 4 makes binding. The records allow ACCEPTED with an explicit basis only for a finding that fails the rule, and say a user acceptance required by repository rules must come from the user. The ruling's basis is a coordinator's scope decision, and the case says the owner's confirmation is not recorded.
2. The issue text supports the broad reading: wesley#1083 asks for parity over "every existing Wesley fixture", matched or with "an accepted changelog entry". Neither the issue nor the PR defines a fixture as a `.graphql` file. The inline schema diverges (#17), has no changelog entry (R3-F-3), and PR Table 3 says inline schemas are "Not compared". If the front office believed no rule was broken, the finding should have been withdrawn or recorded as contested, not CONFIRMED and then ACCEPTED.
3. "No audience can act wrongly" answers only part (b); it is true for #882, whose `.blocked_by` lists wesley-rust#17 (verified). Part (a) suffices on its own.
4. RU-2 says the owner question is named in the decision; the draft says only "Decision: READY." with empty "Why READY is withheld" and "Path to READY". An outstanding owner acceptance the rules require is an unresolved acceptance obligation.

W-R-1 is the correct remedy: `Refs flyingrobots/wesley#1083` plus "Remaining: flyingrobots/wesley-rust#17", or record the owner's explicit acceptance of `Closes`. Either is a PR-body change and leaves the head at a8590746.

## Material reassurances

Central question 1 rests on reported runs not repeated by the checker; the guard behind criterion 3 confirmed from source (`unaccepted_results`, main.rs:35-39). CI run 48492189190 both jobs passing. The "Not covered" row is honest and not decision-critical.

## Probe dispositions

All hold.

**New observation (INFORMATIONAL, optional):** the PR body still says "Two independent review rounds"; same wording issue as W-R-4.

## Recommendation

Return for adjudication and issue CHANGES_REQUIRED, path to READY: R3-F-2 via W-R-1, or the owner's recorded acceptance of `Closes`. Nothing else blocks. After either step, re-check only the PR body or the recorded acceptance, and the decision statement.
