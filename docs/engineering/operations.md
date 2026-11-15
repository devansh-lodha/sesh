# Operations

Where Sesh runs, how a merge becomes a deploy, how to roll back, where secrets and files live, and the plan to hand Sesh to InsIIT.

## Where it runs

- Sesh is live at https://seshx.app. The app is called Sesh; seshx.app is only the domain.
- It runs on one Ubuntu 24.04 virtual machine. Caddy serves HTTPS, including HTTP/2 and HTTP/3 (UDP 443 is open), and forwards requests to Sesh on `127.0.0.1:3000`.
- Sesh runs as the `sesh` systemd service (`deploy/sesh.service`) under an unprivileged `sesh` user. The unit is locked down: no new privileges, a read-only system, writes only to `/srv/sesh/data`, and an automatic restart if the process dies.
- One small machine is enough. IITGN has about 3,000 people, few host at the same moment, and one core serves about 22,000 board pages a second.
- This hosting is temporary. The machine runs on a team member's personal student cloud credits and the domain sits on a personal registrar account. Both move at the handover below.

## How a merge becomes a deploy

1. A merge to `main` starts `.github/workflows/ci.yml`.
2. The check job runs formatting, Clippy, the tests, and the docs build. If anything fails, nothing ships and the live site stays as it was.
3. The deploy job builds the release binary, `sesh`, and copies it with `deploy/activate.sh` to `/srv/sesh/releases/<UTC time>-<short commit>/` over SSH.
4. `activate.sh` points `/srv/sesh/current` at the new release, restarts the service, and polls `http://127.0.0.1:3000/health` for up to 15 seconds.
5. If the health check fails, it switches back to the previous release and the run fails. It keeps the five newest releases.

The restart takes about a second, and the saved board means nobody loses a sesh or a seat. Each run appears under the repository's Actions tab.

The deploy job needs three repository secrets: `DEPLOY_HOST` (the server's name), `DEPLOY_KEY` (the private key for the `sesh` user), and `KNOWN_HOSTS` (the server's host keys, from `ssh-keyscan`).

## Rolling back by hand

As the `sesh` user on the server:

```bash
bash /srv/sesh/releases/<release>/activate.sh <release>
```

## Setting up a new server

`sudo bash deploy/setup.sh <domain>` installs Caddy and unattended upgrades, creates the `sesh` user and its folders, writes the Caddy site, creates `/etc/sesh.env` with a fresh secret, installs the service, and lets the `sesh` user restart it. Afterwards, add the Google credentials and the feedback settings to `/etc/sesh.env`, and the deploy public key to `/home/sesh/.ssh/authorized_keys`.

## Secrets and configuration

- Production settings live in `/etc/sesh.env`, mode 600, owned by root, following `deploy/sesh.env.example`. Real values never enter the repo. The variables are described in [development.md](development.md).
- Changing `SESH_HMAC_SECRET` signs everyone out and changes every arrival code, so change it only when no sesh is live.

## Google

- The OAuth client belongs to a Google Cloud project whose consent screen is Internal to IITGN's Google organization. Any `iitgn.ac.in` account can sign in, and approve calendar access, without a Google app review.
- The sign-in redirect address is `https://seshx.app/auth/google/callback`.
- Calendar sync needs the Google Calendar API enabled on the same project. It returns through the same sign-in redirect address, so the client needs no new address.
- IITGN's Google admin can restrict which apps reach calendars. Test calendar sync on a real account before relying on it.

## Feedback sheet

- `deploy/feedback-sheet.gs` is created from inside the team's sheet (Extensions, then Apps Script) and deployed as a web app. Its address goes in `SESH_FEEDBACK_URL`.
- The script adds a note only when the request carries the shared secret kept in its script properties, the same value as `SESH_FEEDBACK_SECRET`. It caps notes at 500 characters and stores each as plain text, never as a formula.
- The feedback box exists for the pilot and goes away once the team calls Sesh stable.

## Files on disk

- `/srv/sesh/data/daily_totals.json`: anonymous counts per day. Written atomically; an unreadable file is set aside, never overwritten.
- `/srv/sesh/data/board_snapshot.json`: the live board, written at shutdown and deleted once the next start is listening. Ignored if older than 15 minutes.
- `/srv/sesh/data/calendar_links.json`: the calendar link of each person with Google Calendar sync on, under their account ID. Created with mode 600, flushed to disk, and renamed into place on every change. A file that cannot be parsed is set aside; one that cannot be read at all is never overwritten, and sync for its links stays off until it is fixed. Deleting it turns sync off for everyone; Google keeps their Sesh calendars.

Nothing else is written. Release folders hold only the binary and `activate.sh`.

## Restarts and logs

- systemd sends SIGTERM and waits up to 20 seconds. Sesh saves the totals and the board first, gives open requests a few seconds to finish, then exits.
- Logs go to the system journal: `journalctl -u sesh`. `RUST_LOG=info` in production. Logs never contain emails, names, tokens, or cookies.

## Handing Sesh to InsIIT

After 17 Nov 2026, Sesh should move into InsIIT, the institute app maintained on campus, so that it outlives the people who built it and nobody has to keep a personal server running.

What InsIIT has today:

- A Rust backend on axum, the same framework as Sesh, with Postgres and Firebase sign-in.
- An Expo app with approved events, a campus map, and push notifications.

The plan:

1. Agree the boundaries in writing before any code moves.
2. Accept InsIIT's Firebase sign-in in place of Sesh's own Google flow, and derive the same anonymous account ID.
3. Move Sesh's domain code into InsIIT's backend as a module, or run Sesh beside it on their host. Either way the board stays in memory; seshes never become database rows.
4. Start with a Sesh tab that opens the web app inside InsIIT, and build native screens later.
5. Decide which notices, if any, go through InsIIT's push, under the same boundaries.
6. Retire the personal machine, and point the domain at InsIIT or let it lapse.

The handover carries the boundaries in [reasoning/principles.md](../reasoning/principles.md). The ones most at risk inside a larger platform:

- No admin view of seshes, seats, maybes, or asks, and no moderation dashboard.
- No analytics, attendance, or participation records, for anyone, the institution included.
- Nothing about a person outlives their sesh: no stored emails, no history, no record of who met whom.
- No location, and no seshes on the campus map.
- Events and seshes stay separate: events are approved announcements, while seshes are informal and need no approval.
