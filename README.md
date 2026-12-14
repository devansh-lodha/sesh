<p align="center">
  <img src="docs/images/hero.jpg" alt="Sesh: finding people, not just answers. A phone shows the board, with live seshes, an upcoming one, and asks." width="100%">
</p>

# Sesh

A live board for IIT Gandhinagar. Post what you are doing and where, or ask for a sesh on something you want to learn. Others walk over to join, and once you meet, the app steps back.

Sesh ran as a live pilot on campus in November and December 2026. The pilot is over and this repository is archived, but the app still runs: [run it yourself](#run-it-yourself) with one command.

## The problem

<p>
  <img src="docs/images/problem-story.jpg" alt="A third-year wants to learn the laser cutter. A fourth-year uses it every week and would happily show someone. They never meet." width="49%">
  <img src="docs/images/problem-path.jpg" alt="The knowledge was on campus. The path to it was not." width="49%">
</p>

We surveyed 64 students and 4 faculty at IITGN from 31 October to 5 November 2026. 55 of the 64 students had wanted to learn something from someone on campus and didn't ask, and 47 of those 55 gave a social reason: they didn't know who knew it, felt awkward approaching a stranger, or weren't sure they'd be welcome. Of the students with something to show, 94% held back, many afraid of showing off. And 77% go first to an AI chatbot or a search.

<img src="docs/images/survey.jpg" alt="Both sides hold back. 86% wanted to learn from someone and didn't ask. Of those with something to show, 94% hold back. Faculty wait too: 3 of 4 would welcome more contact." width="100%">

## How it works

A staged example on the real app, with invented names.

<p>
  <img src="docs/images/story-1-ask.jpg" alt="Riya, a third-year, finds no laser-cutter sesh, so Riya asks for one." width="49%">
  <img src="docs/images/story-2-host.jpg" alt="Kabir, a fourth-year who uses it every week, taps Host this. The form asks what, where, when, and how many, never expertise." width="49%">
  <img src="docs/images/story-3-board.jpg" alt="Everyone at IITGN sees the sesh, and nobody is named." width="49%">
  <img src="docs/images/story-4-join.jpg" alt="Riya taps to be there in 10 minutes. Only now does Riya see the host's first name and how to find them." width="49%">
  <img src="docs/images/story-5-meet.jpg" alt="At the table, Riya types the code shown on Kabir's phone, which proves they met without location." width="49%">
  <img src="docs/images/story-6-step-back.jpg" alt="Then Sesh steps back: only the time left, and one line, put your phone away." width="49%">
</p>

## What it leaves out, on purpose

<img src="docs/images/leaves-out.jpg" alt="What Sesh leaves out, on purpose: profiles, ratings, and attendance; feeds, likes, and points; maps and location; topic categories; history in the app." width="100%">

Each of these was asked for or weighed, and each refusal is in the [decision log](docs/reasoning/decisions.md) with its reasons. The rules underneath are short: no location, no names or photos on public cards, nothing about a person kept once their sesh ends, and no chat, feeds, streaks, or ratings.

<img src="docs/images/decisions.jpg" alt="Two decisions that keep Sesh simple on purpose: get people together, then step back; and prove the meeting without tracking anyone, with a 3-digit code on the host's phone." width="100%">

## How it is built

<img src="docs/images/architecture.jpg" alt="Small, fast, and private by design: one Rust binary, no database, Google sign-in, and optional Google Calendar. 17 KB for a first visit, 20 ms from a tap to a usable page, 22,000 board pages a second on one laptop core, 144 tests, and 0 trackers." width="100%">

- One Rust binary: axum and server-rendered HTML, with no database. The board lives in memory, is saved at shutdown and restored at start, and a sesh's data is deleted when it ends.
- Every action works as a plain link or form, so Sesh runs on any phone, even with scripts off.
- [SPEC.md](SPEC.md) holds 81 numbered statements, each tied to the tests that prove it. 144 tests run on every change, and an agent that breaks each promise in the code checks that the tests notice.
- During the pilot, every merge to main deployed itself to one Azure virtual machine, with a health check and automatic rollback. Now a 4.8 MB container image, nothing but the static binary, runs it anywhere.
- Built with Claude Code under written rules: [CLAUDE.md](CLAUDE.md), and the rules, skills, and agents in [.claude/](.claude/).

<img src="docs/images/reviews.jpg" alt="Two code reviews: every bug fixed, each with a test that would catch it again. When reviewers broke the code on purpose, the tests caught 4 of 5 breaks." width="100%">

## What people taught us

Six people outside the team used the live app while we watched, and each session changed it: clearer seat counts and a Maybe button, a layout for laptops, search and a filter by time, and a first visit that shows every feature. [USERS.md](USERS.md) has each session, what changed, and what we declined, with reasons.

## What could go wrong

<img src="docs/images/limits.jpg" alt="Who it serves, and what could go wrong: it helps anyone who wants to learn beside others, may miss anyone less at ease in English or with strangers, assumes people will host without rewards, and gives hosts the power to remove someone." width="100%">

More in [limitations](docs/reasoning/limitations.md) and the [critique](docs/reasoning/critique.md).

## Run it yourself

With [Docker](https://docs.docker.com/get-docker/):

```bash
docker run --rm -p 3000:3000 -e SESH_DEV=1 -e SESH_DEMO_SESHES=1 ghcr.io/devansh-lodha/sesh
```

Open http://localhost:3000 and sign in with any address ending in `@iitgn.ac.in`. Development mode never verifies it, and nothing leaves your machine. To be a second person at the same time, open http://127.0.0.1:3000 in another tab, which keeps separate cookies.

With Rust, using the latest stable from https://rustup.rs:

```bash
SESH_DEV=1 SESH_DEMO_SESHES=1 cargo run -- --port 4000
```

Then open http://localhost:4000. On Windows PowerShell, set the variables first: `$env:SESH_DEV=1; $env:SESH_DEMO_SESHES=1; cargo run -- --port 4000`. Run the tests with `cargo test`.

## Learn more

- [SPEC.md](SPEC.md): who Sesh is for, and every checkable statement with its tests.
- [USERS.md](USERS.md): the people who used the live app, and what changed because of them.
- [docs/README.md](docs/README.md): the notes, from the problem and the survey to the design, the decisions, and the code.

## Team

Built at IIT Gandhinagar in 2026 by Devansh Lodha, Anurag Singh, and Shivangi Thaker. Released under the [MIT License](LICENSE).
