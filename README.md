<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/hero-dark.jpg">
    <img src="docs/images/hero-light.jpg" alt="Sesh: find people, not just answers. Three phones show a sesh, the live board, and the timer that runs once people meet." width="100%">
  </picture>
</p>

Sesh is a live board for learning together in person at IIT Gandhinagar. Post what you are doing and where, or ask to learn something. Someone walks over, a three-digit code shows that you met, and then the app gets out of the way.

It ran as a pilot on campus in November and December 2026. The pilot is over and this repository is archived, but you can still [try Sesh in your browser](https://sesh-production-3c295c96.up.railway.app) without signing in, or [run it yourself](#try-it) with one command.

## Why

We surveyed 64 students and 4 faculty at IITGN between 31 October and 5 November 2026. 55 of the 64 students had wanted to learn something from someone on campus and didn't ask. Most gave social reasons: they didn't know who knew it, felt awkward approaching a stranger, or weren't sure they'd be welcome. Of the students with something to show, 94% held back. Meanwhile, 77% go first to an AI chatbot or a search.

The knowledge is on campus; the path to it is not. Sesh makes the first meeting cheap.

## How it works

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/steps-dark.jpg">
  <img src="docs/images/steps-light.jpg" alt="Four phones. Ask: anyone who knows it can host. Join: tap how soon you can get there. Meet: the host's code shows you came. Step back: then only the time left." width="100%">
</picture>

Anyone can post what they are doing now or later, or ask to learn something, and anyone who knows it can host the ask. Others tap how soon they can get there, which holds a seat and shows them the host's first name and how to find them. At the table, each person types the code beside their name on the host's phone. From then on, Sesh shows only the time left.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/desktop-dark.jpg">
  <img src="docs/images/desktop-light.jpg" alt="Sesh on a laptop: the board on the left, and the picked sesh open in a pane beside it." width="100%">
</picture>

On a laptop, a sesh opens beside the board.

## What it leaves out, on purpose

- No location, maps, or GPS. Places are typed words, and the code is how a host knows you came.
- No names or photos on the board. First names reach only the host and the people holding seats.
- Nothing kept once a sesh ends: no history, no attendance, no record of who met whom.
- No chat, profiles, feeds, likes, streaks, or ratings, and no notifications that pull anyone back.
- No filters by batch, branch, hostel, or year. Everyone signed in sees the same board.

Each of these was asked for or weighed, and every refusal is in the [decision log](docs/reasoning/decisions.md) with its reasons.

## How it is built

```mermaid
flowchart LR
  B["Phone or laptop<br/>any browser, even with scripts off"] <-->|"pages and live updates"| S["One Rust binary<br/>axum, board in memory"]
  S -->|"sign-in"| G["Google<br/>IITGN accounts only"]
  S -.->|"optional"| C["Google Calendar"]
```

- One Rust binary, with axum, server-rendered HTML, and no database. The board lives in memory, survives a restart through a snapshot, and drops each sesh's data when it ends.
- Every rule is a numbered statement in [SPEC.md](SPEC.md), tied to the tests that prove it: 81 statements and 144 tests, run on every change. An agent that breaks each rule in the code checks that the tests notice.
- During the pilot, every merge to main deployed itself to one Azure virtual machine behind Caddy, with a health check and automatic rollback.
- The whole app ships as a container image under 5 MB: the static binary and nothing else.
- Built with Claude Code, under the written rules, skills, and agents in [.claude/](.claude/).

## What testers changed

Six people outside the team used the live app while we watched, and each session changed it: clearer seat counts and a Maybe button, a layout for laptops, search and a filter by time, and a first visit that explains every feature. [USERS.md](USERS.md) has every session, what changed, and what we declined, with reasons.

## Try it

The [public preview](https://sesh-production-3c295c96.up.railway.app) signs you in as a guest with a made-up name, on a board of sample seshes. To be a second person, open it again in a private window. It sleeps when nobody visits, so the first page can take a few seconds.

To run it yourself, with [Docker](https://docs.docker.com/get-docker/):

```bash
docker run --rm -p 3000:3000 --platform linux/amd64 \
  -e SESH_DEV=1 -e SESH_DEMO_SESHES=1 -e SESH_PREVIEW=1 \
  ghcr.io/devansh-lodha/sesh
```

Then open http://localhost:3000. To be a second person at the same time, open http://127.0.0.1:3000 in another tab, which keeps its own cookies. Nothing leaves your machine. The image is built for x86-64, and the platform flag lets Apple Silicon Macs run it too.

With Rust, using the latest stable from https://rustup.rs:

```bash
SESH_DEV=1 SESH_DEMO_SESHES=1 SESH_PREVIEW=1 cargo run -- --port 4000
```

Then open http://localhost:4000. Leave out `SESH_PREVIEW` to choose who you are on a sign-in form, with any `@iitgn.ac.in` address. Run the tests with `cargo test`.

## Read more

- [SPEC.md](SPEC.md): who Sesh is for, and every rule with its tests.
- [USERS.md](USERS.md): the sessions with people outside the team.
- [docs/research/survey.md](docs/research/survey.md): every survey question and answer, with the anonymous responses.
- [docs/reasoning/principles.md](docs/reasoning/principles.md): the boundaries Sesh keeps, and why each exists.
- [docs/](docs/README.md): everything else, from the problem to the design, the decisions, the limits, and the code.

## Team

Built at IIT Gandhinagar in 2026 by Devansh Lodha, Anurag Singh, and Shivangi Thaker. Released under the [MIT License](LICENSE).
