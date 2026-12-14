# Behaviour

How Sesh behaves, flow by flow, with every rule and limit. The checkable promises, each with its tests, are in [SPEC.md](../../SPEC.md); the reasons behind the rules are in [reasoning/decisions.md](../reasoning/decisions.md).

## What a sesh is

A sesh is one line about what someone is doing, a place, and a time, posted so others at IITGN can walk over and join. The app exists to start that meeting and then step back: once people meet, it shows only the time left.

Anyone with an `@iitgn.ac.in` Google account can post, ask, and join. Faculty, staff, and students use the same app in the same way.

## Post a sesh

1. Write one line on what you are doing, up to 100 characters. It can be something you know or something you want to learn.
2. Write where, the way you would tell a friend, up to 80 characters.
3. Optionally, add how to find you, up to 60 characters.
4. Pick a start (now, or any time in the next 7 days) and an end: one of three clock times about 1, 2, and 3 hours later, or Other for any end time.
5. Set Room for: 1 to 20 people, not counting you. The default is 3.
6. Post.

The form starts at now, about an hour, and room for 3, so a typical post is two lines and one tap. Fields carry labels but no example text, so the words are the poster's own. If anything is wrong, the form says what and keeps everything typed, including a custom end time.

Times read as clock times on natural boundaries: the quick end choices land on the nearest quarter hour ("until 7:30 PM", never "until 7:34 PM"), and typed times on 5 minutes. Countdowns appear only where a timer is running: a held seat, a host prompt, and the in-sesh screen.

The post form carries two reminders:

- "Use a public spot, not a hostel room. Academic Block rooms follow the Resource Booking System", linking to https://rbs.iitgn.ac.in.
- "Follow your course's collaboration rules and any lab rules."

## Ask for a sesh

Someone who wants to learn something, but has no time or place in mind, can ask for a sesh instead of hosting one.

- The Post sheet has two modes at the top: Host and Ask. An ask is one line, up to 100 characters, such as a topic or a skill, with the same collaboration reminder.
- Asks appear on the board under "Asked for", below live and upcoming seshes, newest first. Each shows its line, how many would join, and how long ago it was asked. No names are shown.
- Anyone can tap I'd join to add themselves, and tap again to take it back. The person who asked counts as the first who would join.
- Anyone can tap Host this. It opens the post form with the line filled in, and the host picks the place, time, and room as for any sesh.
- Once that sesh is posted, the ask disappears, and everyone who asked or tapped I'd join gets a notice that a sesh they asked for is on. The notice stays until they see it or the sesh ends.
- The asker can remove an ask. An ask expires 7 days after it was posted.
- A person can have up to 3 open asks.

## Join a sesh

1. Browse the board, or search the lines of seshes and asks.
2. Open a sesh.
   - If it is live, tap the arrival time (5, 10, or 15 minutes) under On my way. This holds a seat for 15 minutes.
   - If it is upcoming, tap Save me a seat. At most half the seats, rounded up, can be saved before the host checks in; the rest open when the sesh goes live. The sesh page counts both, for example Room for 2 now, 1 at check-in, and the board shows the first number. A saved seat shows the host's first name and the planned place. The 15-minute hold, the arrival code, and Can't find host all start when the host checks in, and seat holders are told when that happens.
3. Holding a seat, the joiner sees where, how to find the host, and the host's first name. The host sees the joiner's first name and arrival time.
4. On arrival, the joiner enters their own 3-digit code, shown beside their name on the host's screen, or the host taps Arrived. Each code changes every minute and appears only at the host's table, so entering it shows the person who joined actually came. The seat is then held until the sesh ends.
5. The app then shows only the time left and a reminder to put the phone away. Leave frees the seat.
6. If the joiner reaches the place and cannot find the host, they tap Can't find host. The host is asked to confirm, and if there is no answer within 10 minutes, the sesh ends.

Before arriving, Can't make it frees a held or saved seat.

A person holds at most one seat. Joining a different sesh moves the seat in one step, and the old seat is released only if the new join succeeds, so a failed join never costs the seat already held.

Nobody is booked in two places at once. A person cannot save a seat in, or say maybe to, an upcoming sesh that overlaps one they host, and cannot post, extend, or move a sesh they host onto the time of an upcoming sesh they hold a seat in. A live sesh is for now, so its seat never clashes: its holder leaves in time for their own, and checking in to their own gives the seat up. When another host moves or stretches an upcoming sesh onto the time of a sesh one of its seat holders hosts, that seat is freed and its holder is told why; a guest never blocks the host's change. Posting a sesh that starts now still gives up the poster's seat. A sesh at the time they host says so on its page, with a link to their own, instead of offering a seat.

## Maybe

Someone unsure whether they can come can tap Maybe instead of taking a seat.

- A maybe holds no seat, so seats stay with people who are sure.
- Only the host sees how many maybes a sesh has, never who said them.
- A maybe ends 30 minutes after it was said, or 30 minutes after an upcoming sesh starts. Taking a seat replaces it, and Not anymore withdraws it.
- A person can have up to 3 maybes at once, never on their own sesh, a full one, or one they were removed from.
- People who said maybe are told if the sesh is cancelled or ends early, and hear nothing else.

## Check in (host)

- A sesh posted for now is live at once, since the host is already there.
- A scheduled sesh shows as upcoming. Check-in opens 10 minutes before the start. The host taps I'm here and confirms or updates the place, and only then does the sesh go live. A sesh that goes live early starts at check-in, so a host whose earlier sesh is still running checks in once it ends, or ends it first.
- If the host has not checked in 15 minutes after the start (or by the end time, if that comes first), the sesh is cancelled and the host is told why.

## Manage a sesh (host)

- Move the end: +15 minutes, +30 minutes, +1 hour, +2 hours, or any exact later time. Everyone holding a seat is told.
- Change the place or edit the line at any time. Everyone holding a seat is told.
- Remove anyone without giving a reason. They cannot rejoin that sesh, though they still see it on the board. Removal covers that sesh only; there is no blocking across seshes.
- Answer Still here? every 2 hours. If there is no answer within 10 minutes, the sesh ends.
- End the sesh early. Everyone holding a seat or a maybe is told, and seats are released. The host gets no notice for their own action.

Ending, cancelling, removing someone, and giving up a seat each ask once in a confirmation sheet.

## Lifecycle

A sesh is upcoming until its host checks in, and is cancelled if they do not. A live sesh moves between having room and being full, and ends when its time is up, when the host ends it, or when the host does not answer Still here? or Can't find host. An ended sesh disappears from every board at once.

A seat is saved (upcoming sesh), on the way (held for 15 minutes), or arrived (held until the sesh ends). It is freed when the hold runs out, the joiner gives it up or leaves, the host removes them, or the sesh ends, and its record is deleted at once.

## Rules and limits

| Rule | Value |
| --- | --- |
| Line | Up to 100 characters |
| Place | Up to 80 characters |
| How to find you | Optional, up to 60 characters |
| Room for | 1 to 20 people, not counting the host; default 3 |
| Saving seats ahead | At most half the seats, rounded up, before the host checks in |
| Scheduling ahead | Up to 7 days |
| Length | Chosen at posting, up to 12 hours; the host can extend by up to 12 hours at a time, set any later end, or end early |
| Time rounding | Quick end choices to the nearest 15 minutes; typed times to 5 minutes |
| Check-in | Opens 10 minutes before the start. Without it, the sesh is cancelled 15 minutes after the start, or at its end if that comes first |
| Still here? | Every 2 hours; no answer within 10 minutes ends the sesh |
| Can't find host | The host has 10 minutes to confirm, or the sesh ends; an earlier Still here? deadline still applies |
| Seat hold before arrival | 15 minutes, counted from check-in for a saved seat |
| Arrival code | 3 digits, one per person on the way, changing every minute; the previous code still works for 10 seconds after a change |
| Wrong codes | 5 per person per sesh, counted across leaving and rejoining; after that only the host's Arrived tap confirms arrival |
| Seshes per host | Up to 3 on the board at once, live and upcoming together, never overlapping |
| Seats per person | 1; joining another sesh moves it |
| Maybes per person | Up to 3 at once; each ends after 30 minutes or when an upcoming sesh starts |
| Asks per person | Up to 3 open; each expires after 7 days, or when hosted or removed |
| Hosting and seats | Going live (posting for now or checking in) releases any seat you hold; scheduling ahead does not |
| Removed people | Cannot rejoin that sesh |
| Not turning up | No penalty and no record; the 15-minute release handles it |
| Hours | Any time; a sesh that touches 22:00 to 06:00 shows a reminder to meet in well-lit, busy places |
| Times | Shown and entered in IST |

## Places

Places are typed, not picked from a list or a map. Students already describe campus spots in shorthand, and the spots change, so there is nothing to compile or keep current. Sesh never reads location.

- A scheduled sesh's place is only a plan until check-in, when the host confirms or updates it. Joiners head over only after that, so they walk to where the host actually is.
- Academic Block rooms follow the Resource Booking System. If a planned room is in use, the host picks another spot at check-in.
- Two seshes at the same place are normal; the library, the canteens, and Jal Mandap hold many groups. Hosts who planned the same spot never have to merge.

How Sesh guards against misuse is in [safety.md](safety.md).

## The board

The board is the home screen. From the top:

1. The one thing that needs you most: a host prompt, a held seat, your live sesh, or a check-in that is due.
2. Live seshes.
3. Upcoming seshes, by start time.
4. Asks, newest first.

Each sesh row shows its line, where, the time, and the room left. Search sits at the top whenever the board holds anything and matches words in the lines of seshes and asks; an empty board offers only Post. Beside search, a Show menu narrows the board by time: All (the default), Live, Today (live seshes and those starting later today), Later (upcoming seshes after today), and Asked for, which shows only asks. Each choice shows how many it holds, the button names the current one, and a choice and a search work together. On a wide screen, the edge between the list and the pane can be dragged to make the list wider or narrower, the arrow keys do the same, a double click resets it, and the width is remembered on that device. There are no topic categories, and nothing is ranked by person or predicted interest.

- Share opens the phone's share sheet, or copies a short text and link on a computer, so people can pass a sesh into their own groups. A shared link opens that sesh right after sign-in. In a chat app, the link previews as Sesh's own card, with its name, one line, and its icon, never the sesh's line, place, or people.
- While the host's badge is on screen, the phone is asked to keep the display on, so it can sit on the table.

## Notices and live updates

- Notices cover only a person's own seshes, seats, maybes, and asks: someone is on the way, a sesh they are heading to changed or ended, a sesh they asked for is on. Hosts also see Still here? and Can't find host on their screen.
- Each notice shows once as a banner, leaves on its own after a few seconds, and is then deleted. Unseen notices expire after an hour, except a hosted-ask notice, which stays until seen or until the sesh ends. Notices never name other people and never link to a sesh that has ended.
- Open pages update live: a change to a sesh refreshes the screens showing it, without interrupting typing, taps, open sheets, or form submits.
- Sesh sends no push notifications. The phone's calendar reminds people before a sesh, the host's badge stays open during one, and in-app notices catch the rest the next time Sesh is open. The reasons are in [reasoning/decisions.md](../reasoning/decisions.md).

## Calendar

### Keep my seshes in Google Calendar

An opt-in switch on You, also offered the first time someone posts or saves a seat. The switch belongs to the person's account: turned on from one device, it is on for every device they use.

- Turning it on is the only moment Google asks for permission, and the permission covers only calendars Sesh creates. Sesh never asks for calendar access at sign-in.
- Sesh creates a separate calendar called Sesh in the person's Google account, so seshes keep their own colour, sit apart from everything else, and can be hidden with one click.
- Every sesh they host or hold a seat in becomes an entry: the sesh's line as the title, with "Hosting: " in front for their own; the typed place as the location; a short description with their role and a link back; and a reminder 10 minutes before.
- Entries name no one. They carry no host names and no "how to find" notes, so the calendar records what someone did, never whom they met.
- Their own changes sync at once, from any device. Changes others make, such as a new time or place, a cancellation, or an early end, sync the next time they open Sesh.
- A cancelled sesh's entry stays, marked "Cancelled: ". Past entries stay as the person's own record, where they can add notes, hide the calendar, or delete it.
- Turning the switch off, or ending all activity, revokes the permission on every device. Signing out of one device leaves sync on. The Sesh calendar and its entries stay with the person. Turning sync on again later starts a new Sesh calendar, since Google's narrow permission does not let Sesh find the old one.

### Add to calendar

Every upcoming sesh, including a host's own, has Add to calendar for any calendar:

- On iPhone, iPad, and Mac, it opens the device's Calendar with the event and its 10-minute alert.
- On Android, it opens Google Calendar with the event filled in.
- On other computers, it offers Google Calendar, Outlook, or a file for any other calendar app.

The Google Calendar and Outlook choices say they use the calendar's usual reminder, since those links cannot set one.

## You

The You screen is titled with your display name and says you are signed in with your IITGN Google account, or in a public preview that you are a guest, never showing the email. It holds:

- Your seshes, your seat, and your asks.
- The name others see: any single word, up to 40 characters, your Google first name until changed.
- Your own Google photo, shown only to you so you know which account you are signed in with.
- Appearance: Light or Dark, remembered on this device. A first visit starts dark.
- Keep my seshes in Google Calendar.
- Pilot feedback, shown only while it has somewhere to go.
- How Sesh works, Sign out, and End all my activity, which ends the seshes you host, frees your seat, and withdraws your maybes and asks.
- One line on what Sesh never keeps.

## Screens

1. Sign in: Continue with Google for IITGN accounts. Development builds also offer an email form. A public preview, a development build with `SESH_PREVIEW` on, skips this screen: each new visitor becomes a guest with a made-up first name and gets How Sesh works in its place, with the same card for chat apps. Inside other apps' built-in browsers, where Google refuses sign-in, the screen says so and offers to open the link in a real browser.
2. How Sesh works: shown once per device, and again from You. In a few lines each, it covers joining (On my way, Save me a seat, and Maybe), showing you came with the host's code, hosting (up to 3 seshes at once), asking for a sesh you want to learn, and keeping seshes in Google Calendar.
3. Board: the urgent item, search with the Show menu once the board holds anything, live seshes, upcoming seshes, and asks.
4. Post: Host and Ask modes, with the reminders, on one sheet.
5. Check in: I'm here, with the planned place to confirm or edit, and when check-in opens if it has not yet.
6. Host view: the table badge in large type with each arrival code, people on the way with Arrived and Remove, the maybe count, and Manage (end time, details, end). Codes refresh each minute.
7. Sesh detail: the line, where, the time, room left, On my way or Save me a seat, Maybe, Add to calendar, and Share.
8. Ask detail: the line, how many would join, I'd join, and Host this.
9. On the way: where, how to find the host, the host's first name, code entry, Can't find host, and Can't make it.
10. In sesh: time left, a reminder to put the phone away, and Leave. Nothing else.
11. You: as above.

How these look on phone and desktop is in [design.md](design.md).

## Reliability

- An action that cannot finish explains why on the screen it came from. There are no dead-end error pages.
- A page that lost its connection catches up on exactly what changed when it reconnects.
- Offline, the app shows a clear message instead of a browser error.
- Sesh works in every current browser on phones and computers: Chrome, Safari, Firefox, Edge, and Samsung Internet. Newer effects fall back to plain versions where unsupported, and every action works without scripts.
- Time fields accept any minute the phone's picker offers; the server rounds to 5 minutes.
- A restart, such as a deploy, brings back every sesh, seat, maybe, ask, and pending notice, and pages left open refresh on their own.
