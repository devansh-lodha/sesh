# Testing

How Sesh is tested, how each test ties to a promise in [SPEC.md](../../SPEC.md), and how we check that the tests would catch a real break.

## From promise to test

Every row of SPEC.md is one checkable promise with a fixed ID (S1, S2, ...) and the names of the tests that prove it, written `file::test_name`. A promise counts as done only when its tests pass and it works when tried in the browser as a person would. Tests never cite IDs; the spec row names its tests instead, so either side can be renamed without breaking the link silently. The spec-status skill reports which promises are green, red, partial, or untested.

## Layers

On 14 Nov 2026 the suite held 92 tests, all passing.

| Layer | Where | What it proves |
| --- | --- | --- |
| Rules and timers | `tests/domain_lifecycle.rs` (35) | Every rule, limit, and timer, with synthetic timestamps and no sleeping |
| Concurrency | `tests/concurrency.rs` (1) | Two people can never both get the last seat |
| HTTP flows | `tests/http_flows.rs` (34) | End-to-end flows through the router in memory (`tower::ServiceExt::oneshot`): sign-in, privacy, redirects, headers, cross-site posts, and every fixed regression. Google sign-in runs against a local stand-in for Google's token endpoint |
| Invariants | `tests/invariants.rs` (1) | 64 seeded runs of 400 random actions by six people. After every step: nobody holds two seats, no sesh overfills, no host overlaps or sits in their own sesh, removed people stay out, nothing outlives its end, and no notice dangles. Each run also survives a save and restore unchanged |
| Restarts | `tests/restart.rs` (4) | The saved board comes back, is deleted once read, is ignored when stale, and survives a start that cannot listen |
| Totals | `tests/totals_persistence.rs` (2) | Atomic saves, and an unreadable file set aside rather than overwritten |
| Units | `src/http/auth.rs` (6), `src/http/google.rs` (7), `src/views/calendar.rs` (2) | Cookies, ID token claims, look-alike domains, base64url, iCalendar escaping and folding |

New features add their tests to the matching layer. Calendar sync will run against a local stand-in for Google's calendar endpoints, the way sign-in already does.

## How tests are written

- Names follow `<unit>_<condition>_<expected_outcome>`, and bodies follow Arrange, Act, Assert.
- Every assert carries a message saying why the condition must hold.
- Time is injected as a `Timestamp`, so timers are tested in microseconds.
- Files go in scratch folders under `target/`, cleaned up by `Drop` fixtures.
- A failing test is never edited or deleted to make the suite pass. If a test is wrong, a reviewed pull request explains why.

## Honest tests

A passing test proves little if it would also pass with the promise broken. The test-breaker agent checks this: given one statement, it makes the smallest change in `src/` that breaks the promise, runs the suite, records whether any test noticed, and restores the code. When nothing notices, it describes the test to add. In the 14 Nov code review, the reviewers broke five promises on purpose and the tests caught four.

## In the browser

Tests prove rules, not usability. Before any pull request that touches a screen, the test-in-browser skill runs Sesh locally and tries every changed flow as two people, at phone and desktop sizes, in Light and Dark. Its findings go in the pull request's Testing section.

## Commands

- `cargo test --no-fail-fast` runs everything and reports every failing binary, not just the first.
- CI runs `cargo fmt --check`, `cargo clippy --all-targets --all-features`, `cargo test`, and `cargo doc --no-deps` on every pull request, and a pull request cannot merge until they pass. See [development.md](development.md).
