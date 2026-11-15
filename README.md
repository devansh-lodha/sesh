# Sesh

Sesh is a live board for IIT Gandhinagar. Post what you're doing, or ask for a sesh on something you want to learn; others walk over to join, and the app steps back once you meet.

Live at https://seshx.app. Sign in with an `@iitgn.ac.in` Google account.

## Run

Sesh needs only the latest stable Rust from https://rustup.rs.

```bash
SESH_DEV=1 SESH_DEMO_SESHES=1 cargo run -- --port 4000
```

Open http://localhost:4000 and sign in with any `@iitgn.ac.in` address. To act as a second person at the same time, open http://127.0.0.1:4000 in another tab; it keeps separate cookies. On Windows PowerShell, set the variables first: `$env:SESH_DEV=1; $env:SESH_DEMO_SESHES=1; cargo run -- --port 4000`.

## Test

```bash
cargo test
```

Every statement in [SPEC.md](SPEC.md) names the tests that prove it.

## Where it runs and how it deploys

Sesh runs at https://seshx.app on one Linux server, with Caddy serving HTTPS in front of the `sesh` service. Every pull request runs the checks. Every merge to `main` runs them again, builds a release, and deploys it through [.github/workflows/ci.yml](.github/workflows/ci.yml); a release that fails its health check is rolled back automatically. Configuration, rollback, and secrets are in [docs/engineering/operations.md](docs/engineering/operations.md).

## Learn more

- [SPEC.md](SPEC.md): who Sesh is for, and every checkable statement with its tests.
- [USERS.md](USERS.md): people outside the team who used the live app, and what changed because of them.
- [docs/README.md](docs/README.md): the notes, from the problem and the survey to the design, the decisions, and the code.
