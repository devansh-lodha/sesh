---
name: new-feature
description: Turn a plain-English feature request into a new SPEC.md statement, a failing test, and the smallest clean change that makes it pass, on its own branch and pull request, checked in the browser and recorded in the notes. Use when someone asks for a new feature, rule, or behaviour in Sesh, including a timed request from outside the team.
---

# New feature

Spec first, then a failing test, then code. Work in this order and do not skip ahead. Note the time you start; the pull request reports how long it took.

## Where things are

- Spec: SPEC.md, the table under "Statements". The new statement takes the next free ID, one past the highest ever used. S45 and S54 to S58 were proposed for features we declined; they stay unused, and no ID is ever reused or renumbered.
- Boundaries: the Boundaries section of CLAUDE.md, with the reasons in `docs/reasoning/principles.md`.
- Behaviour: `docs/product/behaviour.md`. Code map: `docs/engineering/architecture.md`.
- Tests: HTTP flows in `tests/http_flows.rs`, rules and timers in `tests/domain_lifecycle.rs`, plus `#[cfg(test)] mod tests` blocks under `src/`. Names follow `<unit>_<condition>_<expected_outcome>`, bodies follow Arrange, Act, Assert, and every assert has a message. Tests never cite S-numbers; the spec row names its tests instead.
- Test command: `cargo test --no-fail-fast`. After an out-of-memory build error such as `os error 1455`, add `-j 1`; that is a machine limit, not a result.

## Steps

0. Branch. From an up-to-date `main` with a clean working tree, run `git switch -c feature/S<n>-<short-name>` before touching any file. If the tree is not clean, stop and say so.
1. Restate. Write the request as one checkable sentence in the style of the existing statements: plain words, present tense, one promise. If it has two reasonable readings that need different code or tests, ask one question and stop. If it holds two promises, ask which comes first.
2. Check the boundaries. If the request crosses one (a map, ratings, a record of who met whom, a nudge), neither refuse it nor build it as asked. Build the closest version that keeps every boundary, restate the statement for that version, and explain the difference and the reason in the pull request.
3. Spec. Append the statement as the last row of the table, with its ID and the test it will name. Never edit or reorder existing rows.
4. Failing test. Add one test that compiles against today's code, so the failure is an assert, not a build error; if it needs a new function or type, add a stub that keeps today's behaviour. Run the suite and show the new test failing while every other test passes. If the new test already passes, the test is wrong: fix the test, not the code.
5. Code. Make the smallest clean change in `src/` (and `assets/` if the screen changes) that makes the test pass, following `.claude/rules/`. `warnings = "deny"` is set, so leave nothing unused.
6. Check. Run `cargo fmt --check`, `cargo clippy --all-targets --all-features`, and the test command; all must pass. Run the spec-status skill and show the new row. Then run the test-in-browser skill on the new flow.
7. Record. Update the notes the feature changes (behaviour, design, privacy, architecture). If it involved a product choice, including the closest version from step 2, run the record-decision skill. Add a line to today's entry in `docs/log.md`.
8. Ship for review. Commit once with a conventional message such as `feat: <statement>`, push the branch, and open a pull request. The description opens with the request quoted word for word, then the statement and its ID, then the time from start to green. Do not merge: another member reviews it.

## Rules

- Never edit or delete an existing test to make the suite pass.
- Never change an existing statement or reorder the list.
- Do not add crates or tools, and do not change `Cargo.toml`, `Cargo.lock`, `.cargo/`, or config without explicit approval.
- One request, one statement, one pull request.
