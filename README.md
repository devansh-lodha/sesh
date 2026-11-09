# Sesh

A live board for IITGN: post what you're doing and where, others walk over to join, and the app steps back. User and testable statements: [SPEC.md](SPEC.md). Product: [sesh_spec.md](sesh_spec.md). Architecture: [plan.md](plan.md).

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
| `SESH_PUBLIC_URL` | Address people open, such as `https://sesh-iitgn.duckdns.org`; required (HTTPS) in production |
| `GOOGLE_CLIENT_ID`, `GOOGLE_CLIENT_SECRET` | Google OAuth client; set both to turn on Continue with Google |
| `SESH_DEMO_SESHES=1` | Post three demo seshes at startup |
| `SESH_DAILY_TOTALS_PATH` | Where daily totals are saved (default `logs/daily_totals.json`) |
| `SESH_SNAPSHOT_PATH` | Where the live board waits across a restart (default `logs/board_snapshot.json`) |
| `SESH_FEEDBACK_URL` | Where feedback notes go, such as a Google Sheet's Apps Script web app (`https://` in production); unset hides the feedback box |
| `PORT`, `HOST`, `--port` | Listen address (default `0.0.0.0:3000`) |

## Checks

```bash
cargo fmt --check && cargo clippy --all-targets --all-features && cargo test && cargo doc --no-deps
```

## Go live

Free path: an Azure for Students VM, Caddy for HTTPS, a DuckDNS name, and GitHub Actions deploying every push to `main`. A deploy restarts the server in about a second and keeps every live sesh and seat; a release that fails its health check is rolled back on its own.

1. Server. Activate Azure for Students with your iitgn.ac.in account (no card needed). Create an Ubuntu 24.04 VM in Central India (Standard_B2ats_v2 is enough) with a static public IP, SSH key login, TCP ports 22, 80, and 443 open, and UDP port 443 open so Caddy can serve HTTP/3.
2. Name. At duckdns.org, create a name such as `sesh-iitgn` and point it at the VM's IP. Pick it once: installed apps and the Google redirect are tied to it. DuckDNS answers with a 60-second DNS lifetime, so phones look the name up again after a minute idle; a domain of your own on Cloudflare DNS avoids that small delay (the GitHub Student Pack includes a free one for a year).
3. Setup. Copy `deploy/` to the VM and run `sudo bash deploy/setup.sh sesh-iitgn.duckdns.org`. This installs Caddy, creates the `sesh` user and `/srv/sesh`, generates the server secret, and installs the service.
4. Google. In Google Cloud console, create a project, set up the OAuth consent screen (Internal if the project belongs to the iitgn.ac.in organization; otherwise External and published, with only the `openid`, `email`, and `profile` scopes), and create an OAuth client of type Web application with redirect URI `https://sesh-iitgn.duckdns.org/auth/google/callback`. Put the client ID and secret in `/etc/sesh.env` on the VM.
5. Deploys. Make an SSH key pair for deploys and add the public key to `/home/sesh/.ssh/authorized_keys` on the VM. In the GitHub repository settings, add the secrets `DEPLOY_HOST` (the DuckDNS name), `DEPLOY_KEY` (the private key), and `KNOWN_HOSTS` (the output of `ssh-keyscan sesh-iitgn.duckdns.org`).
6. Push to `main`. The workflow runs the checks, builds, uploads, and switches over. Watch it under Actions; logs on the VM are in `journalctl -u sesh`.
7. Feedback (optional). Notes from the You tab go to a Google Sheet with no name attached. Create a sheet, open Extensions > Apps Script, and paste:

   ```js
   function doPost(e) {
     const note = JSON.parse(e.postData.contents).message;
     // The leading apostrophe keeps a note that starts with "=" as text, never a formula.
     SpreadsheetApp.getActiveSpreadsheet().getSheets()[0].appendRow([new Date(), "'" + note]);
     return ContentService.createTextOutput("ok");
   }
   ```

   Choose Deploy > New deployment > Web app, execute as yourself, with access for Anyone. Put the web app address (ending in `/exec`) in `SESH_FEEDBACK_URL` in `/etc/sesh.env`, then run `sudo systemctl restart sesh`. Until it is set, the feedback box stays hidden.

To roll back by hand, run `bash /srv/sesh/releases/<older-release>/activate.sh <older-release>` as the `sesh` user.
