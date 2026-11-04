---
name: spec-status
description: Report which statements in SPEC.md have tests and whether those tests pass. Use when asked for spec status, test coverage of the spec, or what is green, red, or untested. Report only; never edits files.
---

# spec-status

Report the status of every testable statement in the spec. Change nothing.

## Where things are

- Spec: `SPEC.md`, table under "Statements". Each row is one statement with a fixed ID (S1, S2, ...) and the tests it names. Use these IDs in the report. The "Measured by hand" section is not statements; skip it.
- Tests: integration tests in `tests/*.rs`, unit tests in `#[cfg(test)] mod tests` blocks under `src/`. A row names them as `file::test_name`. Tests are named `<unit>_<condition>_<expected_outcome>` and do not cite statement IDs.
- Test command, run once from the repo root: `cargo test`. If the build fails with `os error 1455` (paging file too small) or another out-of-memory error, rerun once as `cargo test -j 1`; that is a machine limit, not a red test.

## Steps

1. Read the Statements table and list each statement with its ID and the tests it names.
2. For each statement, confirm the named tests exist and check it by reading the test body and its assert messages. Also look for unnamed tests that check it. A statement can have several tests, and one test can cover several statements.
   - `tests/invariants.rs` (randomized runs) counts for S35 only, not as coverage for every rule.
   - If nothing checks a statement, its tests are "none". A named test that does not exist counts as missing.
3. Run `cargo test` once. Do not rerun single tests. If it fails to compile, report that and stop.
4. Decide each result from the output:
   - red: any matched test is reported `FAILED`.
   - no test: no matched test.
   - conflict: a matched test passes but its assert message states the opposite of the statement. Quote both.
   - partial: tests pass but check only part of a statement with several promises. Name the unchecked part.
   - green: every matched test reported `ok` and together they check the whole statement.
5. Print one table, then at most three summary lines: counts per result; any row whose named tests disagree with what checks it (a named test missing or not checking the statement, or a checking test left unnamed); and the first red or untested statement to work on.

| ID | Statement | Tests | Result |
|----|-----------|-------|--------|
| S5 | A host cannot check in more than 10 minutes early. | domain_lifecycle::check_in_before_the_window_opens_is_rejected, http_flows::early_check_in_is_refused_with_a_reason | green |

Shorten long statements to about ten words. Write tests as `file::test_name`.

## Rules

- Report only. Never edit, create, delete or format any file, never change the spec, and never commit.
- Do not install crates or tools. If `cargo` is missing, say so and stop.
- Under the table, quote the panic message of every failing test.
