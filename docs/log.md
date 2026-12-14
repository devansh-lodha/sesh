# Log

What happened, newest last. Each entry says what changed, what is open, and what comes next. The open threads at the end are kept current.

## 2026-11-14

- Caught up on everything in flight: the code on main (92 tests, all passing), the open pull requests (#22, #24, #25, #26, #27), the usability review (#18 to #21), the code review (#28 to #31), and the draft notes.
- Found that the product spec had drifted past the agreed boundaries, and that several survey figures in the drafts did not match the data. Recomputed every figure from the final export: 64 students and 4 faculty. The faculty quote in SPEC.md is real, from 2 Nov.
- Decided, with the reasons recorded in [reasoning/decisions.md](reasoning/decisions.md):
  - Room for 1 to 20 people, with no No limit, so seshes stay groups and big events stay off Sesh.
  - At most half the seats can be saved before the host checks in.
  - A host can have 3 seshes on the board at once. The 12-hour cap stays.
  - Maybe, built from #25. Asks, so people can request a sesh on something they want to learn.
  - Automatic Google Calendar in a separate Sesh calendar, which also answers the request for a history (#19). The per-device Add to calendar stays for other calendars.
  - No push notifications. No map (#21, #27).
  - Light and Dark, starting dark. New wording without transaction words. A desktop layout with the board and the chosen sesh side by side.
  - The Resource Booking System link points to https://rbs.iitgn.ac.in.
- Settled the repo layout: CLAUDE.md and `.claude/` for agents, grouped notes under `docs/`, and a lean README.

## 2026-11-15

- Started execution: notes and agent setup first, then CI, the teammates' pull requests, the product changes, and the review fixes.
- Replaced AGENTS.md, sesh_spec.md, and plan.md with CLAUDE.md, `.claude/rules/`, and the notes under `docs/`.
- Opened everything as pull requests: #32 (CI), #22 (seat wording), #25 (maybe), #26 (seat stepper), #33 (review fixes), #34 (seat rules and wording), #35 (asks), #36 (Google Calendar), #38 (crate renamed to `sesh`), #39 (browser pass fixes), #40 (desktop layout), #24 (README and USERS.md), and #37 (these notes).
- CI runs the latest stable Rust. Rust 1.100's clippy flagged one line in the existing tests, so #32 fixes it and every pull request above it starts green.
- test-breaker broke seven of the new promises: S38, S63, S65, S66, S67, S69, and S70. The tests caught six. S67's test moved its clock by the same constant it checked, so cutting an ask's life to one day still passed; a new test pins the 7 days. S70 now says what the code does: once a sesh has started, its entry is never removed or marked Cancelled.
- A browser pass at phone size, in light and dark, with three people posting, saving seats, saying maybe, asking, and hosting an ask, found four small interface slips, fixed in #39.
- The two script fixes from #30 have no automated test, since the project has no JavaScript test runner. Both were checked in the browser by delaying and dropping responses: a refresh that arrives while someone types waits until they stop, and a dropped response to +15 min is never sent again.
- The desktop window (#40) was checked at five sizes in both appearances with two people, from picking a sesh to the arrival code reaching the host's full-window badge. One slip, a banner covering a sheet's close button, was fixed before the pull request.
- Merged all of it: #32, then #37, then #25 (which carried #22), then #40 (which carried #26, #33 to #36, #38, and #39), then #24. Every merge passed CI and deployed, and seshx.app runs the result.
- Merging one pull request of a stack left every one above it stuck. GitHub dismissed each new approval with "The merge-base changed after approval", because a pull request's recorded base only refreshes when its branch is pushed. Re-pushing the branches onto the new main, with identical files, made approvals stick. Under these branch rules, a stack lands best by approving everything and then merging the top pull request.
- CI's `check` job is now a required status check on main.
- The feedback sheet now checks the shared secret, and calendar sync works with a real IITGN account.
- Replied to and closed #19 (answered by calendar sync), #21 and #27 (maps stay out), and #31 (the code review summary). The repo has no open issues or pull requests, and main is its only branch.
- From using the live app, three more changes, in #42. Calendar sync turned on from a phone showed as off on the same person's laptop, and turning it on there would have made a second Sesh calendar, since Google's narrow permission cannot look a calendar up by name. The calendar link now lives on the server under the account, which changes the rule on lasting data (decision 53). Nobody can be booked in two places at once (S75, decision 54). The dot on the You photo is gone, since it read as a notification.

## 2026-11-16

- Stress-tested #42 before the final presentation: a security and logic review of account-wide calendar sync and the one-place rule, an interface audit of every screen at five sizes in both appearances, and a browser pass of every fix as three people.
- Security: nothing critical. Fixed in #42: the stored calendar token no longer carries the sign-in scopes that read a name, email, or photo (S68); a refused or empty post never calls Google (S79); a links file the server cannot read at start is never overwritten, and the file is private from its first byte; an old device cookie seen without a session waits for a signed-in visit (S77); a failed sync tells only the person whose current link failed.
- Logic: another host could still book someone twice by moving or stretching an upcoming sesh onto the time of a sesh one of its seat holders hosts. That seat is now freed and its holder told why (S78). The one-place rule covers upcoming seshes only, and maybe follows it (S75). The random-actions test now reschedules and says maybe, checks the rule, and holds each person to three seshes; it fails with either fix removed.
- Interface: on phones the top strip frosted the large title as soon as a page moved, which looked like a blur over the top of the app. The page name now appears only once the title, or the board's whole title row, has passed under the strip. Also fixed: a live update no longer pushes the list down under the reader, the board and the sesh page count seats the same way, the check-in prompt comes first, days read "today" mid-sentence, the missing page follows the chosen appearance, and smaller fit, contrast, and touch-size slips at 320 and 375.
- CI then caught a race the local runs had missed: a sync started by a page load could read the calendar after a post's own sync wrote to it, and mark the new sesh Cancelled. Syncs now take turns and plan when their turn comes (S80, in #42). A test pauses the stand-in Google's listing so the race happens every time; it failed three runs of three before the fix.
- Known limits, left for after the presentation:
  - Turning sync off can be undone by a second device that still carries an old `sesh_gcal` cookie from before #42, since the account then has no link and the cookie moves to it. Only people who turned sync on from two devices before the deploy can hit this.
  - A turn-off the server cannot save comes back after a restart, and the person is not told.
  - Reconnecting after deleting the Sesh calendar in Google reuses the deleted calendar, fails at once, and revokes the new grant.
  - Two devices connecting at the same moment make two Sesh calendars.
  - A calendar link has no expiry beyond turning sync off or ending all activity.
- The learning and technology reference was compiled section by section, which left gaps flagged at the end of each section and repeated end notes. It is now one consistent document in #43, under `docs/reference/`.
- Merged #41 to #44. #44 brought Anurag's log of five sessions with people outside the team into USERS.md.
- From those sessions, three pull requests:
  - #45: How Sesh works covers the features people missed (S81, decision 55), a fourth sesh says the limit and how to make room (S82), and You is titled with the display name (S83).
  - #46: search and a Show menu that narrows the board by time (S84, S85, decision 56), and a list beside the pane that can be resized (S86). In review, search and the menu now stay off an empty board, Later replaces Later this week since seshes run up to 7 days ahead, and S86 claims only the separator its test checks. Dragging, the arrow keys, and the double click were checked by hand.
  - #47: USERS.md says what changed for each person and what we declined, with reasons. Checked against merge and deploy times: #34 to #36 and #40 merged at 6:46 PM on 15 Nov and were live by 6:53 PM. Aditya's session was logged at 4:00 PM that day, yet used asks and calendar sync. Anurag confirmed it came after they went live, and USERS.md now says so. Entries crediting changes that were live before a session now say so.
- #48: Anurag's new logo, an S whose tail stops short of a dot, refined in review to a heavier stroke and a wider gap so it still reads at 16px. Shared links now preview in chat apps as Sesh's own card (S87, decision 57).
- The comment on the code limit claimed a guesser's odds stay under 1%. For 10 seconds after each change the previous code also works, so a guesser who times every try into those windows reaches 1 in 90. The comment now says so.
- A recount of the survey export found two rounding slips: 33 of 52 is 63%, not 64%, and 47 of 55 is 85%, not 86%. Corrected in #47; older decision entries keep their figures.

## 2026-12-14

- The pilot ends. Nobody on the team can run Sesh after leaving IITGN, so the live service is retired and the repository stays public as a finished project, with a demo (decision 58). The move into InsIIT (decision 52) is dropped, along with the sign-in through InsIIT built for it, which was never merged.
- Kept from that work: a container image holding only the static binary, 4.8 MB, which CI publishes to `ghcr.io/devansh-lodha/sesh` for the demo and for `docker run`. Request spans in the logs now name the path only, so a sign-in code in a query string never reaches a log.
- The deploy job is gone from CI. `deploy/` keeps how the pilot ran, and [engineering/operations.md](engineering/operations.md) lists the six steps that retire it.
- USERS.md, and the entries that cite its sessions, now use changed names. Older commits, issues, and pull requests keep the real ones.
- The README is now a landing page, with screens of the app composed for it in `docs/images/`.
- Full check: formatting, Clippy, 144 tests, and the docs build, all passing.
- Retired the pilot the same day: saved the counts, shut down the Google Cloud project, archived the feedback script, deleted the Azure virtual machine with its disk, deleted the deploy secrets, and turned off the domain's renewal. seshx.app now resolves to a parking server and lapses on 3 Nov 2027.
- Free hosts for the demo, checked against their own pages: Render asks for a card even for free services, Hugging Face's Docker Spaces need a paid plan, Koyeb and Northflank want a card, and Streamlit runs only Python apps. Back4App's free containers need no card and block instead of charging past the free limits. Railway's free plan needs no card either, and runs the published image as it is.
- The public preview runs on Railway at https://sesh-production-3c295c96.up.railway.app. Its first deploy answered every request with a 502: Railway gives each service a `PORT` of its own, so the app listened there while the domain pointed at 3000. Setting `PORT=3000` fixed it. `deploy/demo/` is gone, since Railway pulls the image itself.
- The preview signs each new visitor in as a guest with a made-up first name, with no sign-in screen, and the You tab calls them a guest (S88, decision 59). Production ignores the setting.
- The first check of the live preview found a loop. A client that keeps no cookies, such as a chat app building a link preview, bounced between sign-in and the explainer, so a link to the preview would have shown no card. A new guest now gets the explainer in the first response, with Sesh's card, and the S88 test checks for both.
- Full check after the preview: formatting, Clippy, 145 tests, and the docs build, all passing. Browser pass as two guests, at phone size in Dark and desktop size in Light, including a shared link opened signed out and signing out.
- The published image is x86-64 only, so `docker run` needs `--platform linux/amd64` on Apple Silicon. Checked on an M-series Mac: without the flag it fails, with it the app serves.
- The anonymous counts are not reported as use. Sesh was never announced widely, so they mostly record our own testing and demos.

## Open threads

- Put the preview's address in the repository's About, then archive the repository.
- Switch Railway to the Free plan before the trial ends on 13 January 2027.

Left open when the project ended:

- Refine [reasoning/theory.md](reasoning/theory.md) from the reference in #43.
- The calendar sync limits listed on 16 Nov.
