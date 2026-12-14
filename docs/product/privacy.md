# Privacy

Everything Sesh knows about people, where it lives, how long it lasts, and who sees it. The rule behind every row: Sesh keeps only what a live sesh needs, deletes it when the sesh ends, and keeps anonymous daily counts to report on the pilot. Why that rule exists is in [reasoning/principles.md](../reasoning/principles.md).

The pilot ended on 14 December 2026. Its server was deleted with everything on it, the board and every calendar link included, and the Google project behind sign-in and calendar access was shut down. Only the anonymous daily counts were kept.

## What Sesh holds

The live board lives in the server's memory. Nothing about a sesh, seat, maybe, or ask is written to disk while it runs, apart from the saved board described below.

| What | Where it lives | How long | Who sees it |
| --- | --- | --- | --- |
| Email address | Checked during sign-in only | Never stored | Nobody |
| Account ID | A keyed hash of Google's stable account number, in the session cookie and on the board | As long as the session, on the board while the person's sesh, seat, maybe, or ask is active, and beside their calendar link while calendar sync is on | The server only |
| First name, or the chosen single word | The session cookie, and the board while active | As above | The host and the seat holders of the same sesh |
| Sesh: line, place, how to find you, times, room | Board | Until it ends or is cancelled | Everyone sees the line, place, times, and room left; seat holders also see how to find the host and the host's first name |
| Seat: holder, arrival time, status | Board | Until it is freed or the sesh ends | The host sees the holder's first name and arrival time |
| Arrival code | Computed each minute from a server secret, never stored | Gone once the seat is confirmed or freed | The host's screen and the joiner who types it |
| Wrong-code counts and the removed list | Board | Until the sesh ends | Nobody |
| Maybe | Board, as the person's account ID on the sesh | 30 minutes after it is said, or 30 minutes after an upcoming sesh starts | The host sees only how many |
| Ask: line, asker, people who would join | Board | Until it is hosted, removed, or 7 days old | Everyone sees the line and the count; nobody sees who |
| Notice | Board, for its one recipient | Shown once, then deleted; unseen ones expire after an hour, except a hosted-ask notice, which stays until seen or the sesh ends | The recipient |
| Feedback note | Sent to the team's sheet | Sesh keeps no copy; the sheet keeps the text until the team deletes it | The team |
| Feedback times | Server memory, per account: when each note was sent, never the note | One hour, to limit notes to five an hour | Nobody |
| Calendar link: the Sesh calendar's ID and a Google refresh token that reaches only that calendar | A file on the server, readable only by the server, under the account ID | Until the person turns calendar sync off, ends all their activity, or Google stops accepting it | Nobody; the server uses it only to update the person's Sesh calendar |
| Daily totals: seshes, seats, arrivals, asks posted, asks hosted | A file on the server | Kept to evaluate the pilot | The team |
| Saved board across a restart | A file on the server | Written when the server stops, deleted once the next start is listening, ignored if older than 15 minutes | Nobody |
| Server logs | The server's system journal | Per the server's journal settings | Operators; logs never contain emails, names, tokens, or cookies |

## Cookies

| Cookie | Holds | Lasts | Notes |
| --- | --- | --- | --- |
| `sesh_session` | The account ID and first name, signed | 7 days | HttpOnly; HTTPS-only in production |
| `sesh_google` | The sign-in handshake (state, nonce, return path), signed | 10 minutes | Sent only to the sign-in routes |
| `sesh_name` | The chosen single word, signed | 1 year | Cleared at sign-out |
| `sesh_pic` | The address of the person's Google photo, signed | 7 days | Cleared at sign-out; the photo is shown only to its owner |
| `sesh_welcomed` | That How Sesh works was seen | 1 year | |
| `sesh_theme` | Light or Dark | 1 year | Absent means a first visit, which starts dark |
| `sesh_list_width` | How wide the list is beside the pane on a wide screen, in pixels | 1 year | Set only when someone resizes it; a double click on the edge clears it |
| `sesh_gcal` | Only on a device that turned sync on before 15 Nov 2026: the calendar link from when it was kept per device, signed and tied to the person | Read once on the next visit, moved to the account, and cleared | HttpOnly; useless without the server's Google client secret |
| `sesh_gcal_sync` | When this device last synced the calendar | 2 minutes | Keeps page loads from syncing more than once every two minutes |

## Outside services

- Google sign-in. Sesh asks Google for the person's name, email, and photo address only to confirm an `@iitgn.ac.in` account, take a first name, and derive the account ID. The email is never stored.
- Google Calendar, only for people who turn on Keep my seshes in Google Calendar. The permission covers only calendars Sesh creates, entries name no one, and the server uses the permission only while that person has Sesh open.
- Google profile photo. The person's own browser loads it from Google to show them which account they are signed in with. Nobody else sees it.
- The feedback sheet. A note goes to the team's sheet with no name or account attached, through a web app that accepts only requests carrying a secret shared with the server.
- Google Calendar and Outlook links. Tapping one opens that provider with the sesh's line, time, and place filled in. Nothing is sent unless the person taps.
- Share. The phone's share sheet sends a short text and link wherever the person chooses. A chat app that previews the link fetches it without signing in, so its card shows only Sesh's name, one line, and icon, never the sesh.

## Never collected

Location, contacts, device identifiers, browsing activity, and any history of who met whom. Sesh loads no third-party analytics or tracking scripts, shows no ads, and sends no push notifications.
