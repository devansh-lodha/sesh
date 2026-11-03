---
name: spec-status
description: Report which Expected behaviour statements in sesh_spec.md have tests and whether those tests pass. Use when asked for spec status, test coverage of the spec, or what is green, red, or untested. Report only; never edits files.
---

# spec-status

Report the status of every testable statement in the spec. Change nothing.

## Where things are

- Spec: `sesh_spec.md`, section "Expected behaviour". Each `- [x]` or `- [ ]` line is one statement.
- Statement IDs: the list has no IDs. Number the lines E1, E2, ... in file order, counting both ticked and unticked lines. Use these IDs in the report.
- Tests: integration tests in `tests/*.rs`, unit tests in `#[cfg(test)] mod tests` blocks under `src/`. Tests are named `<unit>_<condition>_<expected_outcome>` and do not cite statement IDs.
- Test command, run once from the repo root: `cargo test`.

## Steps

1. Read the "Expected behaviour" section and list each statement with its ID and tick state.
2. For each statement, find the tests that check it. Match on the test name first, then confirm by reading the test body and its assert messages. A statement can have several tests, and one test can cover several statements.
   - `tests/invariants.rs` (randomized runs) counts for E25 only, not as coverage for every rule.
   - If nothing checks a statement, its tests are "none".
3. Run `cargo test` once. Do not rerun single tests. If it fails to compile, report that and stop.
4. Decide each result from the output:
   - red: any matched test is reported `FAILED`.
   - no test: no matched test.
   - green: every matched test reported `ok`.
5. Print one table, then at most three summary lines: counts of green, red and no test; any statement whose tick disagrees with its result (ticked but no test or red, unticked but green); and the first red or untested statement to work on.

| ID | Statement | Tests | Result |
|----|-----------|-------|--------|
| E3 | An upcoming sesh cannot be joined until its host checks in. | domain_lifecycle::scheduled_sesh_allows_reserving_a_seat_and_notifies_when_host_checks_in | green |

Shorten long statements to about ten words. Write tests as `file::test_name`.

## Rules

- Report only. Never edit, create, delete or format any file, never tick or untick the spec, and never commit.
- Do not install crates or tools. If `cargo` is missing, say so and stop.
- Under the table, quote the panic message of every failing test.
