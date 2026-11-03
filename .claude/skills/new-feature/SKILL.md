---
name: new-feature
description: Turn a plain-English feature request into a new Expected behaviour statement in sesh_spec.md, a failing test, and the smallest code change that makes it pass, committed on its own feature branch. Use when someone asks for a new feature, rule, or behaviour in Sesh.
---

# new-feature

Spec first, then a failing test, then code. Work in this order and do not skip ahead.

## Where things are

- Spec: `sesh_spec.md`, section "Expected behaviour". Each `- [x]` or `- [ ]` line is one statement. They have no IDs: E1, E2, ... means the Nth line in file order.
- Tests: HTTP flows in `tests/http_flows.rs`, domain rules in `tests/domain_lifecycle.rs`, plus `#[cfg(test)] mod tests` blocks under `src/`. Tests are named `<unit>_<condition>_<expected_outcome>`, use Arrange-Act-Assert comments, and every assert has a message. Tests do not cite E-numbers; the spec line names its test instead.
- Code: `src/`. Domain types and validation in `src/domain/types.rs`, rules in `src/domain/board.rs`, handlers in `src/http/routes.rs`, HTML in `src/views/`.
- Test command: `cargo test --no-fail-fast`. If the build fails with `os error 1455` or another out-of-memory error, add `-j 1`; that is a machine limit, not a result.
- Repo rules: `AGENTS.md`. Read it before writing code.

## Steps

0. Branch. Count the statements; the new one is E<n+1>. From an up-to-date `main` with a clean working tree, run `git switch -c feature/E<n+1>-<short-name>` before touching any file. If the tree is not clean, stop and say so.
1. Restate. Write the request back as one checkable sentence in the style of the existing lines: plain words, present tense, one promise. If it is ambiguous (two reasonable readings that need different code or tests), ask one question and stop. Do not guess.
2. Spec. Append it as the last `- [ ]` line of "Expected behaviour", never in the middle, since that would renumber every later statement. End it with `(Test: <file>::<test_name>.)`.
3. Failing test. Add one test to the matching test file. It must compile against today's code, so the failure is an assert, not a build error; if it needs a new function or type, add a stub that keeps today's behaviour. Run the test command and show that the new test fails and every other test passes. If the new test already passes, the test is wrong: fix the test, not the code.
4. Code. Make the smallest change in `src/` that makes the new test pass. Follow `AGENTS.md`: no `unwrap`, `expect` or `panic!` in application code, typed errors, lowercase error messages. `warnings = "deny"` is set, so leave nothing unused.
5. Check. Run `cargo fmt --check`, `cargo clippy --all-targets --all-features`, and the test command; all must pass. Tick the new line `- [x]`. Then run the `spec-status` skill and show its row for E<n+1>.
6. Commit. One commit on the feature branch with the message `feat(spec): E<n+1> <statement>`. Do not push and do not merge: a teammate reviews the pull request.

## Rules

- Never edit or delete an existing test to make the suite pass.
- Never change an existing statement or reorder the list.
- Do not install crates or tools, and do not change `Cargo.toml`, `Cargo.lock`, `.cargo/` or config.
- One request, one statement, one commit. If the request holds two promises, ask which one comes first.
