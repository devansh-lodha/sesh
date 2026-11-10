# Sesh

A live board for IITGN: post what you're doing and where, others walk over to join, and the app steps back. User and testable statements: [SPEC.md](SPEC.md). Product: [sesh_spec.md](sesh_spec.md). Architecture: [plan.md](plan.md). Who has used it: [USERS.md](USERS.md).

Live at **https://seshx.app**. Sign in with an `@iitgn.ac.in` Google account.

Needs the latest stable Rust from https://rustup.rs. Nothing else to install.

## Run locally

```bash
SESH_DEV=1 SESH_DEMO_SESHES=1 cargo run -- --port 4000
```

Open http://localhost:4000 and sign in with any `@iitgn.ac.in` address. To act as a second person at the same time, use http://127.0.0.1:4000 in another tab; it keeps separate cookies.

On Windows PowerShell, set the variables first: `$env:SESH_DEV=1; $env:SESH_DEMO_SESHES=1; cargo run -- --port 4000`.

## Test

```bash
cargo test
```

Every statement in [SPEC.md](SPEC.md) names the tests that check it.

## Configuration

| Variable | Purpose |
| --- | --- |
| `SESH_DEV=1` | Development mode: email sign-in, cookies over plain HTTP, built-in secret |
| `SESH_HMAC_SECRET` | Server secret, 32+ characters; required in production |
| `SESH_PUBLIC_URL` | Address people open, such as `https://<your-domain>`; required (HTTPS) in production |
| `GOOGLE_CLIENT_ID`, `GOOGLE_CLIENT_SECRET` | Google OAuth client; set both to turn on Continue with Google |
| `SESH_DEMO_SESHES=1` | Post three demo seshes at startup |
| `SESH_DAILY_TOTALS_PATH` | Where daily totals are saved (default `logs/daily_totals.json`) |
| `SESH_SNAPSHOT_PATH` | Where the live board waits across a restart (default `logs/board_snapshot.json`) |
| `SESH_FEEDBACK_URL` | Where feedback notes go: the web app address of `deploy/feedback-sheet.gs` in a Google Sheet (`https://` in production); unset hides the feedback box |
| `PORT`, `HOST`, `--port` | Listen address (default `0.0.0.0:3000`) |

## Checks

```bash
cargo fmt --check && cargo clippy --all-targets --all-features && cargo test && cargo doc --no-deps
```

## Deploy

Sesh runs at https://seshx.app on a single Linux VM: Caddy serves HTTPS and passes requests to the `sesh` systemd service on `127.0.0.1:3000`.

How a deploy happens: every merge to `main` starts [`.github/workflows/deploy.yml`](.github/workflows/deploy.yml). It runs `cargo fmt --check`, `cargo clippy`, and `cargo test`. If any of them fails, it stops and the live site is not changed. Otherwise it builds a release binary, copies it to a new folder under `/srv/sesh/releases/` on the VM over SSH, and runs [`deploy/activate.sh`](deploy/activate.sh). That script points `/srv/sesh/current` at the new release, restarts the service, and waits for `/health` to answer. If it doesn't answer within 15 seconds, the previous release is restored and the run fails. Live seshes and seats survive the restart (S33). Each run is under the repository's Actions tab.

Production needs `SESH_HMAC_SECRET` and an `https://` `SESH_PUBLIC_URL`. `deploy/` holds the service, environment template, release scripts, and the feedback sheet script. To roll back by hand, run `bash /srv/sesh/releases/<older-release>/activate.sh <older-release>` as the `sesh` user.
