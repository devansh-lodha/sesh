# Development

How to run Sesh locally, configure it, test it as two people, work with the agent setup, and get a change from a branch to the live site.

## Run it

Sesh needs only the latest stable Rust from https://rustup.rs.

```bash
SESH_DEV=1 SESH_DEMO_SESHES=1 cargo run -- --port 4000
```

Open http://localhost:4000 and sign in with any `@iitgn.ac.in` address on the development form. Port 4000 avoids clashes with other local tools that often hold 3000.

On Windows PowerShell, set the variables first: `$env:SESH_DEV=1; $env:SESH_DEMO_SESHES=1; cargo run -- --port 4000`. Two Windows quirks: the checkout uses CRLF line endings, so check formatting with `cargo fmt --check -- --config newline_style=Auto`; and stop a running server before `cargo test`, or the build cannot replace the locked executable.

CSS, JS, and icons are compiled into the binary, so restart the server after editing anything in `assets/`.

## Test as two people

`http://localhost:4000` and `http://127.0.0.1:4000` keep separate cookies, so one window can host while the other joins, and the live updates show both sides at once. The test-in-browser skill walks through a full pass; [testing.md](testing.md) covers the automated tests.

## Configuration

| Variable | Purpose |
| --- | --- |
| `SESH_DEV=1` | Development mode: email sign-in, cookies over plain HTTP, and a built-in secret |
| `SESH_HMAC_SECRET` | Server secret of 32 or more characters; required in production |
| `SESH_PUBLIC_URL` | The address people open, such as `https://seshx.app`; required, over HTTPS, in production |
| `GOOGLE_CLIENT_ID`, `GOOGLE_CLIENT_SECRET` | The Google OAuth client; set both to turn on Continue with Google and Google Calendar sync |
| `SESH_DEMO_SESHES=1` | Post three demo seshes at startup |
| `SESH_PREVIEW=1` | With `SESH_DEV=1`, sign each new visitor in as a guest with a made-up first name instead of showing the sign-in screen; production ignores it |
| `SESH_DAILY_TOTALS_PATH` | Where daily totals are saved (default `logs/daily_totals.json`) |
| `SESH_SNAPSHOT_PATH` | Where the live board waits across a restart (default `logs/board_snapshot.json`) |
| `SESH_CALENDAR_LINKS_PATH` | Where calendar links are kept while people have calendar sync on (default `calendar_links.json` beside the daily totals) |
| `SESH_FEEDBACK_URL` | The web app address of `deploy/feedback-sheet.gs` in the team's sheet (`https://` in production); unset hides the feedback box |
| `SESH_FEEDBACK_SECRET` | The secret the feedback sheet checks before adding a note; set it to the same value in the sheet's script properties |
| `PORT`, `HOST`, `--port` | Listen address (default `0.0.0.0:3000`) |
| `RUST_LOG` | Log level, such as `info` |

Production values live in the server's environment file, never in the repo; see [operations.md](operations.md).

To run the container image instead: `docker build -t sesh .`, then `docker run --rm -p 3000:3000 --read-only -e SESH_DEV=1 -e SESH_DEMO_SESHES=1 sesh`, and open http://localhost:3000. The published image works the same way as `ghcr.io/devansh-lodha/sesh`; on Apple Silicon, add `--platform linux/amd64`, since it is built for x86-64 only. The image keeps its state in `/data`, so mount a volume there to keep the board across restarts.

## Agent setup

Sesh is set up for Claude Code. Everything is plain text in the repo, so every contributor's agent gets the same rules.

- `CLAUDE.md`: what Sesh is, the commands, the repo map, the boundaries, the workflow, and how to keep the notes current. Loaded in every session.
- `.claude/rules/writing.md`: how all prose reads. Loaded in every session.
- `.claude/rules/rust.md`: the engineering standards. Loaded when a session touches Rust or Cargo files.
- `.claude/rules/interface.md`: the interface and wording rules. Loaded when a session touches `src/views/` or `assets/`.
- `.claude/skills/spec-status`: reports which SPEC.md statements are green, red, or untested.
- `.claude/skills/new-feature`: turns a plain-English request into a statement, a failing test, the code, a browser check, and a pull request that quotes the request and the time taken.
- `.claude/skills/record-decision`: records a product decision with its reasons and updates the notes it affects.
- `.claude/skills/test-in-browser`: runs Sesh locally and tries every changed flow as two people, on phone and desktop, in Light and Dark.
- `.claude/agents/test-breaker.md`: breaks one promise on purpose to see whether the tests notice, then restores the code.
- `.claude/launch.json`: starts Sesh on port 4000 for the browser pane in Claude's desktop app, as `sesh` with sample seshes, `sesh-preview` with sample seshes and guests instead of sign-in, or `sesh-empty` with an empty board.

## From branch to live

1. Branch from an up-to-date `main`, named for the work: `feature/S<n>-<name>`, `fix/<name>`, or `docs/<name>`.
2. For a change in behaviour, add the statement to SPEC.md first, then a test that fails.
3. Make the smallest clean change that passes.
4. Run the full check: `cargo fmt --check && cargo check --all-targets --all-features && cargo clippy --all-targets --all-features && cargo test && cargo doc --no-deps`.
5. Run the test-in-browser skill on every changed flow.
6. Update the notes the change affects, and add a line to today's entry in [log.md](../log.md).
7. Open a pull request with a conventional-commit title. Write "Fixes #N" for each issue it closes.
8. Another member approves it. `main` requires one approval given after the last push, so whoever pushed last cannot approve their own change.
9. Merge. Every merge to `main` deploys.

Commit messages follow conventional commits. Never edit or delete a test to make the suite pass, and never commit a secret.

## CI

`.github/workflows/ci.yml` has two jobs:

- check: `cargo fmt --check`, `cargo clippy --all-targets --all-features --locked`, `cargo test --locked`, and `cargo doc --no-deps`, on every pull request and every push.
- deploy: on pushes to `main` only, after check passes. It builds the release binary and ships it as described in [operations.md](operations.md).

Branch protection on `main` requires the check to pass, so a broken change cannot merge.
