# Architecture

How the code is built: one Rust binary that serves server-rendered pages, keeps the live board in memory, and touches disk only for anonymous daily totals and a short-lived save across restarts.

## Overview

Sesh is a single axum server and an installable web app. Every sesh, seat, maybe, ask, arrival code, and notice lives in memory under one lock and deletes itself when it ends. Two things touch disk: the daily totals (counts only) and a snapshot of the live board, written on a clean shutdown and deleted as soon as the next start reads it, so a deploy loses nothing.

Three layers keep each change small:

- `src/domain/` holds every rule and timer, with no HTTP or HTML. Rules are tested in microseconds with an injected `Timestamp`.
- `src/http/` extracts input, runs one board method through `AppState::act`, and redirects. A refused action queues a one-time notice and returns to the screen it came from.
- `src/views/` holds one pure function per screen, and `assets/app.css` holds the whole visual system, so design work never touches the domain.

## Code layout

Leaf modules are named after their main item (`foo.rs` with `foo/bar.rs`, enforced by `clippy::mod_module_files`). Non-leaf files (`domain.rs`, `http.rs`, `views.rs`, `lib.rs`) contain only module declarations and re-exports.

```text
src/
├── main.rs                Bootstrap: config, tracing, restore totals and board, starting ids, listener
├── server.rs              Serving until a stop, the ticker, a capped wait for open requests and background work, then saving totals and board
├── lib.rs                 Crate root re-exports for integration tests
├── config.rs              AppConfig from the environment: run mode, Google client, public URL, feedback URL and secret
├── error.rs               AppError and its single IntoResponse error page
├── domain.rs
├── domain/
│   ├── types.rs           Newtypes (Description, Place, FinderNote, SeatCapacity, ...), Timestamp with IST helpers, Notice, HMAC
│   ├── code.rs            Per-seat 3-digit arrival codes
│   ├── sesh.rs            Sesh, Seat, and maybe state; prompts; check-in window; overlap; code grace; per-person try limit
│   ├── ask.rs             Ask state: the line, the asker, who would join, expiry
│   └── board.rs           BoardState: every rule, timer, notice, and daily total; BoardMutation; BoardSnapshot
├── state.rs               AppState: RwLock<BoardState>, act and render, change versions and recent buffer, shutdown, calendar links, file I/O
├── http.rs
├── http/
│   ├── auth.rs            Signed cookies (session, sign-in flow, name, photo, calendar), AuthSession extractor, safe redirects
│   ├── feedback.rs        Sends anonymous feedback to the team's sheet with a shared secret and a per-account limit
│   ├── google.rs          OAuth code exchange and ID token checks for iitgn.ac.in
│   ├── google_calendar.rs Calendar permission, the Sesh calendar, and entry sync
│   ├── routes.rs          Router, security headers, cross-site post guard, thin handlers for every screen and action
│   ├── sse.rs             Long-poll live updates for signed-in pages
│   └── pwa.rs             Manifest, service worker, offline page, versioned assets
├── views.rs
└── views/
    ├── assets.rs          Compiled-in assets and their content-hash version
    ├── layout.rs          Page shell, back and sheet chrome, where a page opens on a wide screen, link preview tags, notices, confirm sheet, escaping, icons, shared components
    ├── auth.rs            Sign-in and How Sesh works
    ├── board.rs           The board: urgent item, live, upcoming, asks, search when busy
    ├── post.rs            Post sheet in Host and Ask modes, keeping values after an error
    ├── ask.rs             Ask detail: line, would-join count, I'd join, Host this
    ├── checkin.rs         Check-in, with the window's opening time
    ├── host.rs            Host badge with live codes, people on the way, the maybe count, and controls
    ├── detail.rs          Sesh detail with a typed JoinState (Open, Full, OpensAtCheckIn, Removed, HostingLive)
    ├── on_way.rs          On the way: code entry, Can't find host, Can't make it
    ├── in_sesh.rs         Time left and Leave, nothing else
    ├── you.rs             You: seshes, seat, asks, name, appearance, calendar switch, feedback, sign-out, end all
    ├── calendar.rs        iCalendar export (RFC 5545 escaping and folding) and per-device calendar links
    └── offline.rs         The page the service worker shows offline
assets/
├── app.css                Design tokens for Light and Dark, Liquid Glass, components, motion
├── app.js                 Live refresh, countdowns, confirm sheet, wake lock, theme, share, the wide-screen window, small helpers
├── icons.svg              One-stroke icon sprite
├── sw.js                  Service worker: precached assets and the offline page
└── icon*.png, icon.svg    App icons for the manifest and home screens
```

## Domain

### Parse, do not validate

Input becomes a type that cannot be wrong: `Description` (1 to 100 characters), `Place` (1 to 80), `FinderNote` (optional, 1 to 60), `FirstName` (one word, 1 to 40), `SeatCapacity` (1 to 20), and `EtaMinutes` (5, 10, or 15). `Timestamp` is Unix seconds with IST formatting and parsing (real calendar days only), natural labels ("Today 6:30 PM", "Tomorrow", weekday, date), rounding to 5 or 15 minutes, the next occurrence of a clock time, and UTC calendar stamps. Snapshot types deserialize through the same validating conversions.

### Arrival codes

Each seat holds a slot, fixed when the seat is taken and distinct within its sesh. Its code, from 100 to 999, is the slot times a per-sesh multiplier that shares no factor with 900, plus a per-minute offset, all taken from `HMAC-SHA256` with the server secret. Distinct slots therefore never share a code, a code depends on nobody else's seat, so another person arriving or leaving never shifts it, and each minute's offset is chosen to differ from the previous minute's, so every code changes at every minute. The previous minute's code is accepted for 10 seconds after each change. Each person gets 5 wrong tries per sesh, kept across leaving and rejoining; after that only the host's Arrived tap confirms.

### The ticker

`BoardState::tick(now)` runs every second, and before every action and page, to advance every timer:

- A scheduled sesh 15 minutes past its start (or past its end, if sooner) without check-in is cancelled, and the host is told.
- A check-in window opening is recorded, so open pages refresh.
- A live sesh past its end, or with a prompt past its deadline, is removed with its linked notices, and the people in it are told.
- A live sesh 2 hours after its last confirmation gets a Still here? prompt with a 10-minute deadline.
- A seat on the way past its 15-minute hold is released, and the joiner is told.
- A maybe is withdrawn 30 minutes after it was said, or 30 minutes after an upcoming sesh starts.
- An ask 7 days old is removed.
- A notice older than an hour is deleted, except a hosted-ask notice, which lasts until seen or the sesh ends.

### Rules held by the board

The board enforces every limit in one place: room for 1 to 20, at most half the seats saved before check-in, 3 seshes per host with no overlap, 1 seat per person with an atomic move, 3 maybes and 3 asks per person, removal per sesh, and the 12-hour length cap. Sesh and ask IDs keep counting across restarts and quiet periods, so an old link never opens a new sesh.

### Notices

Notices are one-time messages (a title and a body) for one person. A page render consumes them; they never name other people, lose their link when the sesh ends, and expire after an hour unless they announce a hosted ask. End notices are worded separately for guests and for the host, and a host who ends their own sesh gets none.

## HTTP

### Sign-in

Google's authorization-code flow with `hd=iitgn.ac.in`. The state, nonce, and return path ride in a signed, ten-minute cookie scoped to `/auth/google`. The ID token comes straight from Google's token endpoint over TLS, so its signature need not be checked (OIDC Core 3.1.3.7); issuer, audience, expiry, nonce, verified email, `hd`, and the email domain are all checked. The account ID is an HMAC of Google's stable subject, and the email is never stored.

### Google Calendar sync

`src/http/google_calendar.rs` adds one opt-in flow and a sync step:

- Turning the switch on (`/auth/google/calendar`) starts a separate authorization for one scope that covers only calendars Sesh creates, with offline access. It never folds in the sign-in scopes, so the stored token cannot read a name, email, or photo. It returns through the same `/auth/google/callback` as sign-in, with the signed flow cookie recording which trip it is, so Google's console needs no new address. The callback exchanges the code, creates a calendar named Sesh (Google's narrow scope does not allow looking one up, so a person reconnecting while sync is on keeps their calendar), and keeps the refresh token and the calendar's ID in `AppState` under the account ID, saved atomically to `calendar_links.json` beside the daily totals with mode 600. The token is useless without the client secret. A device that still carries the older `sesh_gcal` cookie has its link moved to the account on its next visit, and the cookie is cleared.
- Posting, saving or taking a seat, checking in, changing a sesh, leaving, and ending each sync the acting person's entries at once, from any device. Other changes reach a person's calendar the next time they open Sesh, through a reconcile that compares the Sesh calendar's upcoming entries with the board, at most every two minutes per device (tracked in the `sesh_gcal_sync` cookie). While nobody has sync on, requests skip the lookup entirely, and a post that changed nothing (its live-update version did not move) starts no call to Google. Syncs take turns, and each plans from the board only when its turn comes. Otherwise a sync planned at a page load could read the calendar after a newer post's sync wrote to it, take the new entry for one that no longer belongs, and mark it Cancelled.
- Entry IDs are derived from the sesh and the account, so a sync never duplicates an entry. Entries carry the line, the place, the person's role, a link back, and a 10-minute reminder, and never anyone's name or "how to find" note. A cancelled sesh's entry is kept and retitled "Cancelled: ".
- Google calls run as tracked background work through `ureq` on the blocking pool, so they never delay a page or hold the board lock across a wait, and a stop gives work in flight up to five seconds. If Google stops accepting a link, the server deletes it, unless the person has connected again since, and leaves a notice for their next page on any device.
- Turning the switch off (`/you/calendar/off`) or ending all activity deletes the link and revokes the token, after one last sync when ending everything; the Sesh calendar stays in the person's account. Signing out of one device leaves sync on for the account.

### Live updates

Every published change gets a version number and a scope (one sesh or the whole board). `AppState` keeps the latest version in a `watch` channel and the last 256 changes in a buffer. `/events` answers only signed-in pages and is a long poll: it returns the scopes of every change after the connection's `Last-Event-ID` (or the page's `?since=` on first connect), or a keep-alive after 20 seconds. Pages re-fetch themselves only for changes that concern them and swap content in place without interrupting typing, taps, open sheets, or submits; a refresh held back by typing runs once the typing ends, and the check happens again just before the swap. A swap keeps the row being read at the same place on screen, so a sesh posted above it does not push the list down.

### Security headers

Every response carries a strict content security policy (scripts, styles, and fonts from Sesh only; images also from Google's photo host), and form posts the browser marks as cross-site are refused before any handler runs.

## Client

`assets/app.js` is progressive enhancement: every screen works as plain links and forms without it. It adds the confirm sheet (a native `<dialog>`, since in-app browsers suppress `window.confirm`), the screen wake lock on the host badge, instant theme switching, quick end labels that follow a later start, banners that leave on their own, the device's 24-hour clock preference, the in-app browser hint on sign-in, and the wide-screen window. Each page says where it belongs with a `data-wide` marker: a sesh or ask opens in the pane beside the list, and Post and You open in a sheet over it. Pages are fetched, parsed, and moved in as nodes, never as HTML strings, so the strict content security policy holds. A post that fails in transit is never sent again, so an action never applies twice; the page says Sesh could not be reached, and live updates show the real state once the connection is back. Each newer API is feature-detected with a fallback, and CSS pairs newer features with older equivalents (`svh` with `vh`, `overflow-wrap: anywhere` with `break-word`, `:has()` and `backdrop-filter` with solid versions).

## Restarts

On SIGTERM the server stops accepting requests, gives open requests five seconds to finish and drops any still open, gives background calendar syncs up to five more seconds, and then saves the totals and the live board (seshes, seats, maybes, asks, notices, ID counters, live-update version) atomically, so a stalled upload can never block the save. A start with no saved board seeds ids from the clock, so none from an earlier run is reused. On start it binds its port first, so a start that cannot listen leaves the file for the next one. It then reads and immediately deletes the file, ignores it if older than 15 minutes, restores the board, and lets the next tick end whatever expired meanwhile. Pages left open keep their version numbers, and a page that has seen a later version than the server knows refreshes at once.

## Performance

- No database: board reads and changes run in memory under one `RwLock`.
- A board page is about 1.5 KB compressed, with one stylesheet, one script, and one icon sprite: about 17 KB for a first visit. No frameworks, web fonts, or third-party scripts.
- Static assets carry a content hash and are cached for a year. Pages send `Cache-Control: private, no-cache`, so shared caches never keep them while the browser can still restore them instantly on Back; the live-update connection closes on `pagehide` for the same reason.
- The service worker precaches this deploy's assets, so repeat visits fetch only the page, and navigation preload means the worker never adds latency.
- Measured on one laptop core: about 22,000 board pages a second at 1.4 ms each. In the browser, a page is interactive about 20 ms after a tap, before network time.
- The release profile uses thin LTO, one codegen unit, `panic = "abort"`, and stripped symbols. The binary is named `sesh`.

How it is tested is in [testing.md](testing.md); how it runs in production is in [operations.md](operations.md).
