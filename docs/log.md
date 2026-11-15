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
- Opened everything as pull requests, merged in this order: #32 (CI), #22 (seat wording), #25 (maybe), #26 (seat stepper), #33 (review fixes), #34 (seat rules and wording), #35 (asks), #36 (Google Calendar), #38 (crate renamed to `sesh`), #39 (browser pass fixes), and #40 (desktop layout). #24 (README and USERS.md) and #37 (these notes) need only #32.
- CI runs the latest stable Rust. Rust 1.100's clippy flagged one line in the existing tests, so #32 fixes it and every pull request above it starts green.
- test-breaker broke seven of the new promises: S38, S63, S65, S66, S67, S69, and S70. The tests caught six. S67's test moved its clock by the same constant it checked, so cutting an ask's life to one day still passed; a new test pins the 7 days. S70 now says what the code does: once a sesh has started, its entry is never removed or marked Cancelled.
- A browser pass at phone size, in light and dark, with three people posting, saving seats, saying maybe, asking, and hosting an ask, found four small interface slips, fixed in #39.
- The two script fixes from #30 have no automated test, since the project has no JavaScript test runner. Both were checked in the browser by delaying and dropping responses: a refresh that arrives while someone types waits until they stop, and a dropped response to +15 min is never sent again.
- The desktop window (#40) was checked at five sizes in both appearances with two people, from picking a sesh to the arrival code reaching the host's full-window badge. One slip, a banner covering a sheet's close button, was fixed before the pull request.

## Open threads

- Approvals: each pull request needs one approval from someone other than its last pusher. Merge bottom-up in the order above.
- CI: once #32 merges, mark the `check` job as a required status check on main.
- Feedback secret: set `SESH_FEEDBACK_SECRET` on the server first, then add the same value as the `SECRET` script property and redeploy the Apps Script. The script refuses notes only once `SECRET` is set.
- Google Cloud: enable the Google Calendar API on the sign-in project before #36 deploys. It reuses the sign-in redirect address, so the OAuth client needs no change. Then try calendar sync with a real IITGN account, since a Workspace admin setting could block it.
- Replies: post the replies on #21 and #27 and close them. Reply on #19 and close it once calendar sync is live. Summarize the fixes on #31 once #33 merges.
- Monday 16 Nov: four more user sessions logged in USERS.md, and a timed feature request from outside the team, handled with the new-feature skill.
- Branches: delete merged and stale branches once the stack is in (feat/sesh-updates, fix/code-review-issues, fix/ui-layout, class20-test-breaker, class20-claude-md, feat/hosted-history, feat/campus-map).
- Reference: a compiled reference on learning and technology will go under `docs/reference/` once it is generated, and [reasoning/theory.md](reasoning/theory.md) will then be refined from it.
- After 17 Nov: hand Sesh over to InsIIT ([engineering/operations.md](engineering/operations.md)), and decide whether any notices should go through InsIIT's push.
