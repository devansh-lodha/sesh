# Sesh notes

Each note answers one question. Read them in this order for the whole picture, or jump to the one you need. Product notes describe Sesh as decided; [log.md](log.md) tracks the work still landing.

## Research: why Sesh exists

- [research/problem.md](research/problem.md): what the problem is, whose it is, why it persists, and what people use today.
- [research/survey.md](research/survey.md): how we surveyed 64 students and 4 faculty, every figure, the quotes, and what the sample cannot show.
- [research/evaluation.md](research/evaluation.md): how we judge whether Sesh works, how to run a user session, and what the evidence cannot show.

## Reasoning: why it is built this way

- [reasoning/principles.md](reasoning/principles.md): the boundaries Sesh never crosses, why each exists, and the questions every new feature must pass.
- [reasoning/theory.md](reasoning/theory.md): how ideas about learning, teaching, and technology shape each design choice.
- [reasoning/critique.md](reasoning/critique.md): Sesh under hard questions about new problems, harm, language, power, other uses, tensions, and futures.
- [reasoning/decisions.md](reasoning/decisions.md): every product decision, what it replaced, and why, newest last.
- [reasoning/limitations.md](reasoning/limitations.md): what Sesh does not solve, what we accept, and what would change our minds.

## Reference: what the reasoning draws on

- [reference/learning-and-technology.md](reference/learning-and-technology.md): what we know about learning, education, and technology, idea by idea, with an example, why it matters for a design like Sesh, and the questions it raises.

## Product: what it does

- [product/behaviour.md](product/behaviour.md): the flows, rules and limits, lifecycle, notices, calendar, and screens.
- [product/design.md](product/design.md): how Sesh looks and reads on phone and desktop: visual system, layout, wording, accessibility.
- [product/privacy.md](product/privacy.md): everything Sesh knows about people, where it lives, for how long, and who sees it.
- [product/safety.md](product/safety.md): how Sesh can be misused and how it responds.

## Engineering: how it is built and run

- [engineering/architecture.md](engineering/architecture.md): modules, the rules engine, live updates, restarts, and calendar sync.
- [engineering/testing.md](engineering/testing.md): test layers, how tests map to SPEC.md, and how we check they are honest.
- [engineering/development.md](engineering/development.md): running locally, configuration, testing as two people, agent setup, and the branch and pull request workflow.
- [engineering/operations.md](engineering/operations.md): running Sesh today from its container image, how the pilot ran and deployed, retiring it, secrets, and files on disk.

## Journal

- [log.md](log.md): dated entries on what happened, the open threads, and what comes next.

At the top of the repo sit [SPEC.md](../SPEC.md) (the user and every checkable statement), [USERS.md](../USERS.md) (people who used the live app), and [CLAUDE.md](../CLAUDE.md) (the rules every contributor and agent follows).

## Adding or changing a note

- One question per note. The opening line says what it answers.
- Put it in the folder that matches its question and list it above, in reading order.
- Link to related notes instead of repeating them.
- Change notes in the same pull request as the work they describe. Rename, split, merge, or delete notes whenever that keeps the set clean.
- Product decisions go only in [reasoning/decisions.md](reasoning/decisions.md), appended and never edited.
- Write every note to the writing rule in `.claude/rules/writing.md`.
