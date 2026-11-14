---
name: spec-status
description: Report which SPEC.md statements have tests and whether those tests pass. Use when asked for spec status, test coverage of the spec, or what is green, red, or untested. Reports only; never edits files.
---

# Spec status

Report the state of every statement in SPEC.md. Change nothing.

## Where things are

- SPEC.md, the table under "Statements". Each row has a fixed ID (S1, S2, ...) and names its tests as `file::test_name`. Use these IDs in the report. The section "Measured by hand" holds no statements; skip it.
- Integration tests live in `tests/*.rs`. Unit tests sit in `#[cfg(test)] mod tests` blocks under `src/`. Test names follow `<unit>_<condition>_<expected_outcome>` and never cite statement IDs.
- Run the suite once from the repo root: `cargo test --no-fail-fast`. If the build fails with `os error 1455` or another out-of-memory error, rerun once with `-j 1`; that is a machine limit, not a red test.

## Steps

1. List every statement with its ID and the tests it names. Report a row marked retired as retired, without checking it.
2. For each statement, confirm the named tests exist, then read their bodies and assert messages to see what they really check. Look for unnamed tests that check it too. One statement can have several tests, and one test can cover several statements.
   - `tests/invariants.rs` runs random actions and counts for S35 only, not for every rule.
   - If nothing checks a statement, its tests are "none". A named test that does not exist counts as missing.
3. Run the suite once. Do not rerun single tests. If it fails to compile, report that and stop.
4. Decide each result from the output:
   - red: any matched test failed.
   - no test: nothing checks it.
   - conflict: a matched test passes but its assert message says the opposite of the statement. Quote both.
   - partial: tests pass but check only part of a statement with several promises. Name the unchecked part.
   - green: every matched test passed, and together they check the whole statement.
5. Print one table. Under it, quote the panic message of every failing test, then add at most three lines: the count per result; any row whose named tests disagree with what actually checks it (a named test missing or not checking the statement, or a checking test left unnamed); and the first red or untested statement to work on.

| ID | Statement | Tests | Result |
| --- | --- | --- | --- |
| S5 | A host cannot check in more than 10 minutes early. | domain_lifecycle::check_in_before_the_window_opens_is_rejected, http_flows::early_check_in_is_refused_with_a_reason | green |

Shorten long statements to about ten words. Write tests as `file::test_name`.

## Rules

- Report only. Never edit, create, delete, or format a file, never change the spec, and never commit.
- Do not install crates or tools. If cargo is missing, say so and stop.
