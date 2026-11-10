# Sesh: Architecture and Implementation Plan

Reference specification: `sesh_spec.md`.
Engineering standards: `AGENTS.md`.

## 1. System Overview

Sesh is a single-binary, server-rendered Rust web application (installable PWA) for IITGN. All active seshes, seats, arrival codes, and one-time notices live in memory and delete themselves when they end. Two things touch disk: anonymous daily totals (`seshes`, `seats`, `arrivals`), and a snapshot of the live board written on graceful shutdown and deleted as soon as the next start reads it, so deploys drop nothing.

## 2. Codebase Structure

Follow the `foo.rs` + `foo/bar.rs` leaf-module rule (`clippy::mod_module_files = "deny"`). Non-leaf files (`domain.rs`, `http.rs`, `views.rs`) contain only `pub mod` declarations and `pub use` re-exports.

```text
src/
├── main.rs              # Bootstrap: config, tracing, totals and board restore, ticker, listener, shutdown that saves both
├── lib.rs               # Crate root re-exports, used by integration tests
├── config.rs            # AppConfig from env; RunMode; GoogleConfig; public URL; feedback URL; ConfigError
├── error.rs             # AppError (thiserror) and its IntoResponse error page
├── domain.rs            # Re-exports for the domain layer
├── domain/
│   ├── types.rs         # Newtypes (Description, Place, FinderNote, SeatCapacity, ...), Timestamp with IST helpers, Notice, HMAC
│   ├── code.rs          # 3-digit per-seat arrival codes from HMAC(secret, sesh, seat, minute), collision-free within a sesh
│   ├── sesh.rs          # Sesh and Seat state, prompts, check-in window, overlap, code grace, per-person try limit
│   └── board.rs         # BoardState: every rule, timer (tick), notice, and daily total; BoardMutation; BoardSnapshot
├── state.rs             # AppState: RwLock<BoardState>, act/render, change version + recent buffer, shutdown, totals and snapshot I/O
├── http.rs              # Re-exports for the HTTP layer
├── http/
│   ├── auth.rs          # Signed session cookie, Google sign-in flow cookie (state, nonce, next), AuthSession extractor, safe redirects
│   ├── feedback.rs      # Sends pilot feedback, with no name, to the team's sheet (ureq on the blocking pool)
│   ├── google.rs        # OAuth code exchange (ureq on the blocking pool) and ID token claim checks for iitgn.ac.in
│   ├── routes.rs        # Router, security headers, cross-site post guard, and thin handlers for every screen and action
│   ├── sse.rs           # Long-poll Server-Sent Events for signed-in pages: which seshes changed; pages from before a restart refresh
│   └── pwa.rs           # Manifest, service worker, offline page, versioned static assets
├── views.rs             # Re-exports for the view layer
└── views/
    ├── assets.rs        # include_str!/include_bytes! of assets/ and their content-hash version
    ├── layout.rs        # Page shell (Theme, tab bar, back and sheet chrome, notices, confirm sheet), escaping, icons, components
    ├── auth.rs          # Screen 1: Google and development sign-in, and the one-time "How Sesh works" screen
    ├── board.rs         # Screen 2: the Now tab: urgent item, live and upcoming rows, search when busy
    ├── post.rs          # Screen 3: post sheet with preserved values on error
    ├── checkin.rs       # Screen 4: check-in with the window's opening time
    ├── host.rs          # Screen 5: full-screen table badge with live codes, people, and controls
    ├── detail.rs        # Screen 6: detail with a typed JoinState (Open, Full, Removed, HostingLive)
    ├── on_way.rs        # Screen 7: on the way, code entry, Can't find host, Cancel seat
    ├── in_sesh.rs       # Screen 8: timer only
    ├── you.rs           # Screen 9: the You tab: your seshes, display name, appearance, feedback, sign-out, end all
    ├── calendar.rs      # iCalendar export (RFC 5545 escaping and folding) with a 10-minute reminder
    ├── map.rs           # Campus map: board map with pins, sesh close-up, and the pin picker
    └── offline.rs       # Page the service worker serves when the network is gone
assets/
├── app.css              # The design system: iOS 27 tokens for light and dark, Liquid Glass, components, motion
├── app.js               # Live refresh, countdowns, confirm sheet, wake lock, theme, share, small helpers
├── icons.svg            # One-stroke SVG icon sprite
├── campus-map.svg       # Campus drawing layers from OpenStreetMap (ODbL), inlined by views/map.rs
├── sw.js                # Service worker: offline page and notification taps
└── icon*.png, icon.svg  # App icons for the manifest and iOS home screen
tests/
├── domain_lifecycle.rs  # Deterministic rules, timers, codes, notices, and formatting
├── concurrency.rs       # Last-seat race
├── http_flows.rs        # End-to-end flows, Google sign-in against a stand-in, privacy, headers, regressions
├── invariants.rs        # Seeded random actions with every board promise checked after each step
├── restart.rs           # Board snapshot save, restore, deletion, and age limit
└── totals_persistence.rs# Atomic saves and corrupt-file handling
deploy/
├── setup.sh             # One-time server setup: Caddy, sesh user, folders, service, env file
├── activate.sh          # Switches to an uploaded release; rolls back if the health check fails
├── sesh.service         # Hardened systemd unit
├── sesh.env.example     # Production environment template
└── feedback-sheet.gs    # Apps Script web app that adds feedback notes to the team's sheet
.github/workflows/
└── deploy.yml           # Push to main: fmt, clippy, test, release build, upload, activate
```

Why this structure supports fast iteration:

- `src/domain/` has no HTTP or HTML code. Rules are tested in microseconds with an injected `Timestamp`.
- `src/views/` holds pure functions per screen; `assets/app.css` holds the whole visual system. Design work never touches `src/domain/`.
- `src/http/` handlers extract input, run one board method through `AppState::act`, and redirect. Failed actions queue a one-time notice and return to the screen they came from.

## 3. Domain Design and Key Algorithms

### Parse, Do Not Validate

- `Description` (1..=100 chars), `Place` (1..=80), `FinderNote` (optional, 1..=60), `FirstName` (first word, 1..=40), `SeatCapacity` (1..=20 or open, with an internal cap of 200), `EtaMinutes` (5, 10, 15).
- `Timestamp` is Unix seconds with IST formatting and parsing (`YYYY-MM-DDTHH:MM`, real calendar days only), natural labels (`Today 6:30 PM`, `Tomorrow`, weekday, date), rounding to 5- or 15-minute steps, the next occurrence of a clock time, and UTC calendar stamps.
- Snapshot types deserialize through validating conversions (`UserId` from hex, `SeatCapacity` from an optional limit).

### Arrival Codes

- One 3-digit code (`100..=999`) per seat on the way, from `HMAC-SHA256(secret, sesh_id, seat_id, unix_minute)`, with collisions inside a sesh stepped past.
- The previous minute's code is accepted for 10 seconds after a rotation. Each seat gets 5 wrong tries; then only the host's Arrived tap confirms.

### Lifecycle Ticker

`BoardState::tick(now)` runs every second (and before every action and page) and advances every timer:

- Scheduled sesh 15 minutes past its start (or past its end, if sooner) without check-in: cancelled; the host gets a notice.
- Check-in window opening (10 minutes before start): recorded so open pages refresh.
- Live sesh past its end, or with an unanswered prompt past its deadline: removed, linked notices purged, participants told.
- Live sesh 2 hours after the last confirmation: Still here? prompt with a 10-minute deadline.
- Seat on the way past its 15-minute hold: released; the joiner gets a notice.
- Notices older than an hour: deleted.

### Notices

One-time messages (title and body) per person. They are consumed when a page renders them, never name other people, lose their link when the sesh ends, and expire after an hour. End notices are worded for guests and for the host separately; a host who ends their own sesh gets none.

### Sign-in

Google's authorization code flow with `hd=iitgn.ac.in`. State, nonce, and the return path ride in a signed, ten-minute cookie scoped to `/auth/google`. The ID token comes straight from Google's token endpoint over TLS, so its signature need not be checked (OIDC Core 3.1.3.7); issuer, audience, expiry, nonce, verified email, `hd`, and the email domain are all checked. The user ID is an HMAC of Google's stable subject; the email is never stored.

### Restarts

On SIGTERM the server stops accepting requests, ends long polls, saves totals, and writes the live board (seshes, seats, notices, id counters, live-update version) atomically. On start it binds its port first, so a start that cannot listen leaves the file for the next one, then reads and immediately deletes that file, ignores it if older than 15 minutes, restores the board, and lets the next tick end whatever expired meanwhile. Pages left open keep their version numbers; a page that has seen a later version than the server knows refreshes at once.

### Live Updates

Every published change gets a version number and a scope (one sesh, or the whole board). `AppState` keeps the latest version in a `watch` channel and the last 256 changes in a buffer. `/events` answers only signed-in pages and is a long poll: it answers with the scopes of every change after the connection's `Last-Event-ID` (or the page's `?since=` on first connect), or with a keep-alive after 20 seconds. Pages re-fetch themselves only for changes that concern them, and swap content in place without interrupting typing, taps, open disclosures or sheets, or submits; held-back refreshes run once those end.

### Client

`assets/app.js` is progressive enhancement: every screen works as plain links and forms without it. It adds the confirm sheet (a native `<dialog>`, since in-app browsers suppress `window.confirm`), the screen wake lock on the host badge, instant theme switching, quick end labels that follow a later start, banners that leave on their own, device 24-hour clock formatting, and the in-app browser hint on sign-in. Each newer API is feature-detected with a fallback (dialog, wake lock, `requestSubmit`, `submitter`, `replaceChildren`), and CSS pairs newer features with older equivalents (`svh` with `vh`, `overflow-wrap: anywhere` with `break-word`, `:has()` and `backdrop-filter` with solid, static versions).

## 4. Performance and Optimization Strategy

- No database: board reads and mutations run in memory under one `RwLock`.
- Server-rendered HTML of about 1.5 KB compressed, one stylesheet (8.5 KB), one script (6 KB), one icon sprite (0.75 KB): about 17 KB for a first visit. No frameworks, web fonts, or third-party scripts.
- Static assets are versioned by content hash and cached for a year (`immutable`); HTML is gzip-compressed.
- Pages send `Cache-Control: private, no-cache`: shared caches never keep them, and browsers may still restore them instantly on Back (`no-store` would forbid that). The live-update connection closes on `pagehide` for the same reason.
- The service worker precaches this deploy's assets and answers them from the cache, so repeat visits fetch only the page. Navigation preload starts the page request while the worker boots, so the worker never adds latency.
- The blur behind the top strip runs only while the strip shows.
- Measured on one laptop core: about 22,000 board pages a second at 1.4 ms each; in the browser, a page is interactive about 20 ms after a tap, before network time.
- In production, Caddy serves HTTP/2 and HTTP/3 (UDP 443 open).
- Release profile: `lto = "thin"`, `codegen-units = 1`, `panic = "abort"`, `strip = "symbols"`.

## 5. Testing Workflow

1. Domain tests (`tests/domain_lifecycle.rs`): every rule and timer with synthetic timestamps; no `sleep`.
2. Concurrency (`tests/concurrency.rs`): concurrent claims of the last seat; exactly one wins.
3. HTTP flows (`tests/http_flows.rs`): `tower::ServiceExt::oneshot` against the router for flows, privacy, auth, redirects, headers, and each fixed regression. Google sign-in runs end to end against a local stand-in for the token endpoint.
4. Invariants (`tests/invariants.rs`): 64 seeded runs of 400 random actions by six people, checking after every step that nobody holds two seats, seats never exceed capacity, hosts never overlap or sit in their own sesh, removed people stay out, nothing outlives its end, and notices never dangle; each run also round-trips through a snapshot.
5. Persistence (`tests/restart.rs`, `tests/totals_persistence.rs`): atomic saves, restores, deletion on read, age limits, and corrupt files, in `target/` scratch directories.
6. Unit tests in `src/http/auth.rs`, `src/http/google.rs`, `src/views/calendar.rs`, `src/views/map.rs`, and `src/domain/types.rs`: cookies, ID token claims, base64url, iCalendar folding, the map close-up near its edges, and pins off the map.
7. Gate commands before every commit (CI runs the same on every push):
   - `cargo fmt --check`
   - `cargo check --all-targets --all-features`
   - `cargo clippy --all-targets --all-features`
   - `cargo test`
   - `cargo doc --no-deps`

## 6. Hosting and Deployment

Recommended: an Azure for Students VM (free for students with an iitgn.ac.in account, no card; Central India region for low latency), with Caddy for automatic HTTPS and a domain name (a domain of your own, or a free DuckDNS name). Every push to `main` runs the gates in GitHub Actions, builds the release binary, uploads it to `/srv/sesh/releases/<name>`, and `deploy/activate.sh` flips the `current` symlink, restarts the service, and rolls back if `/health` does not answer. The restart takes about a second, and the board snapshot means nobody loses a sesh or seat. Fallbacks: AWS's free plan in Mumbai with the same recipe (six months), or Railway Hobby (5 USD a month, push to deploy).

Hostname rules from Google OAuth: redirect URIs need HTTPS, no raw IP, and a name under a public suffix (any registered domain, or `duckdns.org`). Choose the name once; installed PWAs are tied to it.

## 7. Next Steps

- Measure posting time and board load on real phones during the pilot.
- Revisit push notifications only if hosts miss Still here? or Can't find host prompts in practice; the design notes in `sesh_spec.md` say what it would cost.

### Campus map

`assets/campus-map.svg` holds only the drawing layers (land, green, water, paths, roads, buildings, and place names) for the core campus, 1000 by 1199 units, generated once from an OpenStreetMap extract of the campus (bounding box 23.2064 to 23.2172 N, 72.6820 to 72.6918 E) with an equirectangular projection. `views/map.rs` inlines it inside its own `<svg>`: the whole campus on the board, a 400-unit square around the pin on a sesh page, and a picker in forms. Inlining keeps the map on Sesh's own origin and lets `app.css` colour it for light and dark. Pins are stored as `MapPin` in thousandths of the width and height, so redrawing the map at another size keeps them in place. To redraw it, export the area from openstreetmap.org, regenerate the layers with the same classes, and keep the OpenStreetMap credit.
