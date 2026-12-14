# Operations

How to run Sesh today, how it ran during its pilot, and how the pilot was retired.

## Running Sesh today

The container image holds nothing but Sesh's static binary, 4.8 MB in all. It runs as a non-root user and keeps its state in `/data`. CI publishes it to `ghcr.io/devansh-lodha/sesh` on every push to main, tagged with the commit, `main`, and `latest`. It is built for x86-64 only, so Apple Silicon Macs run it with `--platform linux/amd64`.

- On your own machine: `docker run --rm -p 3000:3000 --platform linux/amd64 -e SESH_DEV=1 -e SESH_DEMO_SESHES=1 -e SESH_PREVIEW=1 ghcr.io/devansh-lodha/sesh`, then open http://localhost:3000. Each new visitor is signed in as a guest; leave out `SESH_PREVIEW` to sign in with any `@iitgn.ac.in` address instead.
- The public preview at https://sesh-production-3c295c96.up.railway.app runs the same image on Railway's free plan, which needs no card. Railway pulls the image itself and holds six variables: `SESH_DEV=1`, `SESH_DEMO_SESHES=1`, and `SESH_PREVIEW=1`; `SESH_HMAC_SECRET`, random, so its cookies are not signed with the development key in this repo; `SESH_PUBLIC_URL`, its own address, so shared links point at it; and `PORT=3000`. Railway gives each service a `PORT` of its own, and without that last variable the app listened there while the public domain pointed at 3000, so every request failed.
- The preview sleeps after a few idle minutes and wakes on the next visit. A board saved more than 15 minutes before a start is dropped, so after a quiet spell the sample seshes come back. Railway's free trial ends 30 days after sign-up, on 13 January 2027; before then, switch the account to the Free plan and redeploy, or the preview stops.
- Development mode turns on the email sign-in and drops the HTTPS-only flag on cookies. It is for demos and testing, never for real people's data.

To run Sesh for real, use production mode: set `SESH_HMAC_SECRET`, an `https://` `SESH_PUBLIC_URL`, and the Google settings, and mount a volume at `/data` so the board and the counts survive restarts. The variables are in [development.md](development.md).

## The pilot

- Sesh ran as a live pilot at seshx.app from 3 November to 14 December 2026. The app is called Sesh; seshx.app was only the domain.
- It ran on one Ubuntu 24.04 virtual machine on Azure, paid with a team member's student credits. Caddy served HTTPS, including HTTP/2 and HTTP/3, and forwarded requests to Sesh on `127.0.0.1:3000`.
- Sesh ran as the `sesh` systemd service (`deploy/sesh.service`) under an unprivileged `sesh` user. The unit was locked down: no new privileges, a read-only system, writes only to `/srv/sesh/data`, and an automatic restart if the process died.
- One small machine was enough. IITGN has about 3,000 people, few host at the same moment, and one core serves about 22,000 board pages a second.

## How a merge became a deploy

1. A merge to `main` started `.github/workflows/ci.yml`.
2. The check job ran formatting, Clippy, the tests, and the docs build. If anything failed, nothing shipped and the live site stayed as it was.
3. The deploy job built the release binary, `sesh`, and copied it with `deploy/activate.sh` to `/srv/sesh/releases/<UTC time>-<short commit>/` over SSH.
4. `activate.sh` pointed `/srv/sesh/current` at the new release, restarted the service, and polled `http://127.0.0.1:3000/health` for up to 15 seconds.
5. If the health check failed, it switched back to the previous release and the run failed. It kept the five newest releases.

The restart took about a second, and the saved board meant nobody lost a sesh or a seat. The deploy job is gone from CI now; `deploy/` keeps the scripts, and `sudo bash deploy/setup.sh <domain>` still prepares a fresh Ubuntu server: Caddy, unattended upgrades, the `sesh` user and its folders, `/etc/sesh.env` with a fresh secret, and the service.

## Retiring the pilot

Nobody on the team could run Sesh after leaving IITGN, so the pilot ended on 14 December 2026 ([decisions.md](../reasoning/decisions.md), entry 58). Retiring it took six steps, in this order:

1. Saved `daily_totals.json`, the anonymous counts per day and the only data meant to last.
2. Shut down the Google Cloud project. That deleted the OAuth client, after which Google refuses every calendar token Sesh held, so nobody's calendar stays reachable. Each person's Sesh calendar stays in their own account.
3. Archived the feedback sheet's Apps Script deployment, so its address stopped taking notes.
4. Deleted the virtual machine with its disk, which held the board and the calendar links, and its network pieces.
5. Deleted the deploy secrets: `DEPLOY_HOST`, `DEPLOY_KEY`, and `KNOWN_HOSTS`.
6. Turned off the domain's renewal and removed its address record. seshx.app lapses on 3 November 2027.

## Secrets and configuration

- Production settings lived in `/etc/sesh.env`, mode 600, owned by root, following `deploy/sesh.env.example`. Real values never entered the repo.
- Changing `SESH_HMAC_SECRET` signs everyone out and changes every arrival code, so change it only when no sesh is live.

## Google

- The OAuth client belonged to a Google Cloud project whose consent screen was Internal to IITGN's Google organization, so any `iitgn.ac.in` account could sign in, and approve calendar access, without a Google app review.
- The sign-in redirect address was `https://seshx.app/auth/google/callback`. Calendar sync returned through the same address, with the Google Calendar API enabled on the same project.
- IITGN's Google admin can restrict which apps reach calendars. Test calendar sync on a real account before relying on it.

## Feedback sheet

- `deploy/feedback-sheet.gs` was created from inside the team's sheet (Extensions, then Apps Script) and deployed as a web app. Its address went in `SESH_FEEDBACK_URL`.
- The script added a note only when the request carried the shared secret kept in its script properties, the same value as `SESH_FEEDBACK_SECRET`. It capped notes at 500 characters and stored each as plain text, never as a formula.

## Files on disk

- `daily_totals.json`: anonymous counts per day. Written atomically; an unreadable file is set aside, never overwritten.
- `board_snapshot.json`: the live board, written at shutdown and deleted once the next start is listening. Ignored if older than 15 minutes.
- `calendar_links.json`: the calendar link of each person with Google Calendar sync on, under their account ID. Created with mode 600, flushed to disk, and renamed into place on every change. A file that cannot be parsed is set aside; one that cannot be read at all is never overwritten, and sync for its links stays off until it is fixed. Deleting it turns sync off for everyone; Google keeps their Sesh calendars.

They sat in `/srv/sesh/data` on the pilot server and sit in `/data` in the container. Nothing else is written.

## Restarts and logs

- On SIGTERM, which systemd and container hosts send before stopping, Sesh saves the totals and the board, gives open requests a few seconds to finish, then exits.
- Logs went to the system journal on the pilot server and go to standard output in the container, with `RUST_LOG=info`. Logs never contain emails, names, tokens, or cookies, and request spans name the path only, so a sign-in code in a query string never reaches a log.
