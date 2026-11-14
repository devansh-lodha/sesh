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

## Open threads

- CI: checks on every pull request and push, deploy only from main after the checks pass. Once it merges, mark the check as required in branch protection.
- Teammates' pull requests, aligned to our standards and merged:
  - #22 keeps only the seat wording commit and closes #18.
  - #26 becomes a stepper with no No limit.
  - #25 is polished and merged with its empty-board message, closing #20.
  - #24 is trimmed to the lean README, with USERS.md kept.
  - #27 is closed with thanks.
- Product changes: room for 1 to 20, the half-seat rule, the hosting limit of 3, the wording pass, Light and Dark starting dark, asks, learner wording on the post form and How Sesh works, automatic Google Calendar, the desktop layout, and the crate renamed to `sesh`.
- Review fixes: #28 (save the board on shutdown even with a stalled request), #29 (closed by the calendar work), all six items in #30, then a summary on #31.
- Replies: #21 and #27 now; #19 once calendar sync is live. Delete merged and stale branches afterwards.
- Google Cloud: enable the Google Calendar API on the sign-in project before calendar sync ships. It reuses the sign-in redirect address, so the OAuth client needs no change.
- Monday 16 Nov: four more user sessions logged in USERS.md, and a timed feature request from outside the team, handled with the new-feature skill.
- Reference: a compiled reference on learning and technology will go under `docs/reference/` once it is generated, and [reasoning/theory.md](reasoning/theory.md) will then be refined from it.
- After 17 Nov: hand Sesh over to InsIIT ([engineering/operations.md](engineering/operations.md)), and decide whether any notices should go through InsIIT's push.
