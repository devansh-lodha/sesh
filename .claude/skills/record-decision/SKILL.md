---
name: record-decision
description: Record a product decision in docs/reasoning/decisions.md with what was chosen, what it replaced, and why, then update every note it affects and the log. Use whenever a feature, rule, limit, wording, or boundary is added, changed, removed, or declined.
---

# Record a decision

A decision is any product choice: adding, changing, removing, or declining a feature, rule, limit, piece of wording, or boundary. Declined ideas count as much as built ones; they show the reasoning.

## Steps

1. Read `docs/reasoning/decisions.md` for the next number and any earlier entry this one touches.
2. Test the choice against `docs/reasoning/principles.md`. If it crosses a boundary, stop and ask before recording it.
3. Gather the reasons from `docs/research/survey.md` (real figures only), `docs/reasoning/theory.md` (the ideas that explain it), and `docs/reasoning/critique.md` (the hard questions it must survive). Keep what the data shows apart from judgement and experience.
4. Append one entry at the end, never in the middle:
   - Decision: what Sesh does now, in one sentence.
   - Instead of: what it replaced, or what was declined.
   - Why: the data, the idea, and the question that settle it, then the strongest argument against and why it loses.
   If it reverses an earlier entry, name that entry. Never edit past entries.
5. Update every note the decision changes: behaviour, design, privacy, safety, limitations, theory, critique, and SPEC.md.
6. Add a line naming the decision's number to today's entry in `docs/log.md`.

Follow `.claude/rules/writing.md`. A good entry is short, concrete, and convincing to a skeptical reader.
