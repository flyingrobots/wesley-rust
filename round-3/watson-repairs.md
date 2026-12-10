# Watson recall (Repair Menu and Probe Triage), case wr16-r3b, head a8590746b0c8de3b6627adcbb5ed6230a8a9e50b

Recorded verbatim by the front office from the investigator's final message (same context as the first deposition, continued; the investigator wrote no files).

## Ruling contested: R3-F-2

I partly contest it. The facts need no further investigation, but the basis for ACCEPTED is a coordinator's decision. The rules say an acceptance that repository rules require must come from the user. Here that rule is CONTRIBUTING.md:7 ("Closes" only when the pull request fully resolves the issue), and it is part of acceptance criterion 4. The front office says itself that the owner's confirmation is not recorded. The finding is CONFIRMED and conflicts with a recorded contract, so it should be REQUIRED_REPAIR (W-R-1), unless the owner's explicit acceptance is recorded. Severity MODERATE stands.

## New error found in R3-F-5 and issue #20

Both say that doc comments are not compared. They are compared. `syn` parses `///` and `//!` into `#[doc]` attributes, `prettyplease` prints them, and the rename code rewrites them (compare.rs:439-454). The test `a_doc_comment_that_changes_beyond_a_rename_is_a_difference` confirms it. The forms that really go uncompared are trailing `//` comments, block comments, and where a whole-line `//` comment sits. If #20 is worked as written, it puts a false sentence into the README.

## Repair Menu

| ID | Findings | Type | Edit | Audience | Disposition / scope | Acceptance check |
| --- | --- | --- | --- | --- | --- | --- |
| W-R-1 | R3-F-2 | PR_BODY | Change `Closes flyingrobots/wesley#1083` to `Refs flyingrobots/wesley#1083`, and add "Remaining: the inline-schema divergence, flyingrobots/wesley-rust#17". Alternatively, record the owner's explicit acceptance of `Closes`. | Owner; later readers of #1083 and #882 | REQUIRED_REPAIR, THIS_CHANGE (head stays the same) | The body's keyword complies with CONTRIBUTING.md:7, or an owner statement is on record |
| W-R-2 | R3-F-5 (errata) | DOC | In #20's table and acceptance criteria, change "trailing, block and doc comments are not" to "trailing `//` and block comments, and the position of whole-line `//` comments, are not; doc comments are compared as syntax". Record the same correction as an erratum to R3-F-5. | Whoever works #20; README readers | FOLLOW_UP | The corrected text matches compare.rs:146-154 and 439-454 |
| W-R-3 | R3-F-3, -4, -5, -8 | DOC, CHANGELOG | Work issue #20 as filed, corrected by W-R-2 | Consumers migrating from the built-in emitters; maintainers | FOLLOW_UP | The acceptance criteria in #20 |
| W-R-4 | R3-F-1 (repaired wording) | PR_BODY | Change "repeated this probe independently" to "repeated this probe separately". Two contexts with the same brief are not independent. | Owner | ACCEPTED or optional; INFORMATIONAL | None needed |
| - | outside the diff | - | #21, the yanked serde, as filed | - | FOLLOW_UP | The acceptance criteria in #21 |

Checked the edited body: R3-F-1 (72 pairs, 56/16 with blank lines ignored, 12/60 without, the 16 being exactly the `accepted:` outputs) agrees with Holmes E8 and Moriarty M-A-2. R3-F-6: "the other four are named rules" holds by compare.rs:77-85, since `model-renames` is the constant `MODEL_RENAMES`.

## Probe Triage

| Probe | Disposition | Rationale |
| --- | --- | --- |
| Holmes M1 `float-written-as-f64` (E10) | ARCHIVE | Calibrates the corpus test; the unit test `a_float_written_at_another_width_is_a_difference` already covers the comparer |
| Holmes M2 and Moriarty M-A-1 (expected.txt accepting a DIFFERENT line) | ARCHIVE | Calibrates criterion 3; `a_different_line_is_not_reviewable` already holds the maintained check |
| Holmes E12, closure braces | MINIMIZE_THEN_PROMOTE, FOLLOW_UP (with #20) | Two comparer unit tests: short closure with explicit braces is DIFFERENT, long one is Layout. PROPOSED, not validated against a mutation |
| rustfmt second oracle (E8, M-A-2) | RETAIN_IN_SPECIALIZED_SUITE, FOLLOW_UP | Keep as a script to run when Wesley is re-pinned. Needs rustfmt and `diff -B`; not for the default suite. PROPOSED |
| Holmes E3 offline run; Moriarty M-A-4; E6 reused-binary event | ARCHIVE | Investigative evidence; E6 kept as a record of an invalid run |

## Limits

Ran nothing in recall. Read the testimony, the findings draft, the current PR body, #20 and #21. Did not open Holmes's `probe-outputs.md` or Moriarty's evidence files.
