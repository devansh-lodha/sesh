---
name: test-in-browser
description: Run Sesh locally and try every changed flow in a real browser as two people, at phone and desktop sizes, in Light and Dark, before a pull request. Use after any change to screens, wording, styles, scripts, or flows, and before opening a pull request that touches them.
---

# Test in the browser

Tests prove the rules; this proves people can use the app. Run it after the full check passes and before opening a pull request. A browser pass has caught bugs the tests missed, such as stale wording and a reload that hit an error page.

## Start the app

1. Run on port 4000, since 3000 is often taken on development machines:
   `SESH_DEV=1 SESH_DEMO_SESHES=1 cargo run -- --port 4000`
2. If 4000 is taken, pick another port and set `SESH_SNAPSHOT_PATH` and `SESH_DAILY_TOTALS_PATH` to files under `target/`, so the run never reads, deletes, or overwrites anything in `logs/`.
3. CSS, JS, and icons are compiled into the binary. Restart the server after editing anything in `assets/`.

## Act as two people

- `http://localhost:4000` and `http://127.0.0.1:4000` keep separate cookies, so one window can host while the other joins.
- Sign in with any `@iitgn.ac.in` address on the development form. Scripted requests can skip the welcome screen by sending the cookie `sesh_welcomed=1`.
- Real Google sign-in and Google Calendar need a person at the keyboard; ask the user to do those steps.
- Feedback needs `SESH_FEEDBACK_URL`. Point it at a small local stand-in that answers a POST.

## Check

For every changed flow:

- Phone size (about 375 by 812) and desktop size, in both Light and Dark.
- The happy path first, then the edges: a full sesh, an expired hold, a wrong code, a refused form that keeps what was typed, and a page left open while the other person acts.
- Text fits, every control is at least 44 by 44, status never depends on colour alone, and nothing dead-ends.
- With scripts off, every action still works as a plain link or form.

Some embedded browser panes wake background tabs for a moment every few seconds. Code that reacts to visibility changes must tolerate those flips instead of refreshing on each one.

## Report

List what you checked, at which sizes and appearances, what you found, and what you fixed. Put the same summary in the pull request's Testing section.
