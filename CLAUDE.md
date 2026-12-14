# Sesh

Sesh is a live board for IIT Gandhinagar. Anyone posts what they are doing and where, or asks for a sesh on something they want to learn; others walk over to join, and the app steps back once they meet. It is one Rust binary (axum, server-rendered HTML, no database). It ran as a live pilot at seshx.app in November and December 2026; the repository is now an archive, and a demo runs from its container image.

Keep this file lean. Add or change its rules only with the user's explicit approval.

## Commands

- Run: `SESH_DEV=1 SESH_DEMO_SESHES=1 cargo run -- --port 4000`, then open http://localhost:4000 and sign in with any `@iitgn.ac.in` address.
- Test: `cargo test --no-fail-fast`
- Full check before every commit: `cargo fmt --check && cargo check --all-targets --all-features && cargo clippy --all-targets --all-features && cargo test && cargo doc --no-deps`

## Where things live

- `SPEC.md`: the user, and every checkable statement (S1, S2, ...) with the tests that prove it.
- `USERS.md`: people outside the team who used the live app, and what changed because of them.
- `docs/`: the notes, mapped in `docs/README.md`. Behaviour is in `docs/product/behaviour.md`, the code's design in `docs/engineering/architecture.md`, and the running journal in `docs/log.md`.
- `src/domain/`: every rule and timer, free of HTTP and HTML. `src/http/`: routes, sign-in, calendar sync, live updates. `src/views/`: one pure function per screen.
- `assets/`: CSS, JS, and icons, compiled into the binary, so restart the server after editing them.
- `tests/`: integration tests. Unit tests sit in `#[cfg(test)]` blocks next to the code.
- `.claude/rules/`: writing (always loaded), Rust standards, and interface rules (loaded when matching files are touched).
- `.claude/skills/`: spec-status, new-feature, record-decision, test-in-browser. `.claude/agents/test-breaker.md` checks that tests are honest.

## Boundaries

Sesh exists to start in-person meetings and then step back. Every change keeps these; the reasons are in `docs/reasoning/principles.md`. If a request needs to cross one, stop, name the conflict, and ask.

- The app only gets people to an in-person meeting. Once they meet, it shows the time left and nothing else.
- Sesh keeps only what a live sesh needs and deletes it when the sesh ends. The only lasting data is anonymous daily counts, and the calendar link of anyone who turns on calendar sync, kept until they turn it off.
- No location: never request, read, or infer it. Places are typed words. No maps.
- Every sesh and ask is visible to every signed-in IITGN account. Nothing filters by batch, branch, hostel, course, or year.
- Posting asks what, where, when, and how many. Never expertise, levels, categories, or tags.
- Public cards show no names or photos. First names and how to find the host are shared only between a host and the people holding seats. A person sees only their own photo.
- No chat, profiles, followers, ratings, likes, feeds, recommendations, streaks, badges, points, leaderboards, or history inside the app.
- Notices cover only a person's own seshes, seats, maybes, and asks. No push, no nudges, no promotion.
- No third-party analytics, tracking, ads, or AI features. The only outside services are Google sign-in, Google Calendar when a person turns it on, the anonymous feedback sheet during the pilot, and one-way exports the person starts.
- No special roles, dashboards, or attendance and participation records.
- Everything stays voluntary: no penalties and no record of who did not turn up.

## Workflow

1. Branch from an up-to-date `main`.
2. For any change in behaviour, add the statement to `SPEC.md` first (the next free S-number; IDs are never reused), then write a test that fails.
3. Make the smallest clean change that passes, following `.claude/rules/`.
4. Run the full check, then the test-in-browser skill on every changed flow at phone and desktop sizes.
5. Open a pull request with a conventional-commit title. Another member reviews it before it merges.

Use the new-feature skill for feature requests and the record-decision skill for product choices. Never edit or delete a test to make the suite pass; if a test is wrong, explain why in a reviewed pull request. Never commit secrets.

## Docs upkeep

- A change updates every note it affects in the same pull request: behaviour, design, privacy, safety, architecture, SPEC.md.
- `docs/reasoning/decisions.md` is append-only. A reversed decision gets a new entry that says so.
- Every work session ends with a dated entry in `docs/log.md`: what changed, what is open, what is next.
- Keep notes atomic: one question per note, listed in `docs/README.md`.
- Refactor and reorganize docs and code whenever that keeps them clean. Leave no backlog: fix what you find, or record it in `docs/log.md`.

## Repository and tooling

- Use conventional commits for every commit message.
- Commit `Cargo.lock` so dependency resolution is reproducible.
- Keep `.gitignore` minimal; add an entry only when it is required.
- Use the project's `temp/` folder as a scratchpad and delete it when the task is done. Never use the system `/tmp/`.
- Keep build outputs, test artifacts, and generated files inside the project (`target/`, `temp/`, or `logs/`). Never write to the user's home directory.
- Load secrets and configuration only from environment variables or untracked local files. Never read or change global user configuration.
- Use cargo for every build, run, test, lint, documentation, and dependency task.
- Keep dependencies minimal, with only the features in use. Never add crates or install cargo or system tools without explicit approval.
