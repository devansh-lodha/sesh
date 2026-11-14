# Users

People outside our group who used the live app at https://seshx.app for its real purpose: posting a sesh, or finding one and walking over to join it. We watched without helping and wrote down where they got stuck.

| # | Who (first name or role) | When | What they did | What confused them |
| --- | --- | --- | --- | --- |
| 1 | Prof. Neeldhara (course instructor) | 10 Nov 2026 | Reviewed the live app and opened the new sesh form to post one | Whether the number of seats counts the host or only other people ([#18](https://github.com/devansh-lodha/cs437-saab-hack/issues/18)); she could not try joining, because the board was empty ([#20](https://github.com/devansh-lodha/cs437-saab-hack/issues/20)) |

More sessions are planned for 16 November. Each one adds a row here.

## What we changed

The confusion we fixed, the users who ran into it, and the pull request that fixed it.

- Seat count (Prof. Neeldhara, #18): the post form now says Room for, with "Not counting you" under it, and every count reads "Room for N" so it means the same thing everywhere. [PR #22](https://github.com/devansh-lodha/cs437-saab-hack/pull/22), statement S44.
- Trying a join (Prof. Neeldhara, #20): an empty board now says how to see joining. [PR #25](https://github.com/devansh-lodha/cs437-saab-hack/pull/25), statement S46.
