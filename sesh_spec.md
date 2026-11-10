# Sesh: Build Spec v1.3

Nov 1, 2026 · @Devansh · updated Nov 9, 2026

Sesh is a live board where anyone at IITGN posts what they are doing and where, others walk over to join, and the app steps back. Each post is called a sesh.

## Principles and non-goals

The app exists to start in-person meetings, not to host them. Every rule in this spec protects that.

- Every sesh happens in person; the app only gets people there.
- Nothing about a person is kept: seshes and seats delete themselves when they end.
- A sesh says what you are doing, not what you can teach, so no one needs to be an expert to post.
- Every sesh is visible to everyone at IITGN; nothing limits who can see or join, except that a host can remove someone from their own sesh.
- Anyone walking over can trust the host is there: hosts check in, and the app checks back.
- Posting takes under 15 seconds and joining takes one tap.
- Once people meet, the app shows only a timer and steps back.
- It looks and behaves like a calm, native phone app: familiar controls, clear states, and nothing that needs explaining.
- People shape their own seshes: any spot, any length, any number of seats, with sensible defaults so the common case is still one tap.

Out of scope: chat or messaging; profiles, followers, or ratings, and showing anyone's photo to others; categories, tags, feeds, recommendations, likes, streaks, or badges; maps, or reading or tracking anyone's location; dashboards or analytics about people or places; reporting systems; integrations with other platforms; AI features.

## Core flows

Post a sesh:

1. Write one line on what you are up to (up to 100 characters).
2. Write where, the way you would tell a friend. Optionally, tap the campus map to pin the spot.
3. Optionally, add how to find you (up to 60 characters).
4. Pick a start (now, or any time in the next 7 days) and an end: one of three clock times about 1, 2, and 3 hours later, or Other for any end time.
5. Set the seats (1 to 20, or No limit), then post.

The fields carry labels but no example text, so the words are the poster's own. The form starts at now, about an hour, and 3 seats, so a typical post is two lines and one tap. If anything is wrong, the form says what and keeps everything typed.

Times read as clock times on natural boundaries: the quick end choices land on the nearest quarter hour ("until 7:30 PM", never "until 7:34 PM"), and typed times on 5 minutes. Countdowns appear only where a timer is running: a held seat, a host prompt, and the in-sesh screen.

The posting screen carries two short reminders:

- "Use a public spot, not a hostel room. Academic Block rooms follow the Room Booking System."
- "Follow your course's collaboration rules and any lab rules."

Check in (host):

- A sesh posted for now is live at once, since the host is already there.
- A scheduled sesh shows as upcoming. Anyone can reserve a seat ahead, and seat holders are told when the host checks in. A reserved seat shows the host's first name and the planned spot; arrival codes, Can't find host, and the 15-minute hold start at check-in. Anyone can tap Add to calendar: the phone's own calendar reminds them 10 minutes before, with nothing stored by Sesh.
- Check-in opens 10 minutes before the start. The host taps I'm here and confirms or updates the place. Only then does the sesh go live. A sesh that goes live early starts at check-in, so a host whose earlier sesh is still running checks in once it ends, or ends it first.
- If the host has not checked in 15 minutes after the start (or by the end time, if that comes first), the sesh is cancelled and the host is told why.

Join a sesh:

1. Browse the board, or search the descriptions.
2. Open a live sesh, and tap the arrival time (5, 10, or 15 minutes). This holds a seat for 15 minutes.
3. The joiner now sees where, how to find the host, and the host's first name. The host sees the joiner's first name and arrival time.
4. On arrival, the joiner enters their own 3-digit code, shown beside their name on the host's screen, or the host taps Arrived. Each code changes every minute and is visible only at the host's table, so entering it confirms that the person who joined actually came. The seat is then held until the sesh ends.
5. The app shows only the time left and a reminder to put the phone away. Leave frees the seat.
6. If the joiner reaches the place and cannot find the host, they tap Can't find host. The host is asked to confirm, and if there is no answer within 10 minutes, the sesh ends.

Joining a different sesh moves your seat in one step. The old seat is released only if the new join succeeds, so a failed join never costs the seat you hold.

Manage a sesh (host):

- Move the end time: +15 min, +30 min, +1 hour, +2 hours, or any exact time. Everyone holding a seat is notified.
- Change the place or edit the description at any time. Everyone holding a seat is notified.
- Remove anyone from the sesh without giving a reason. They cannot rejoin that sesh, though they still see it on the board. Removal covers that sesh only; there is no blocking across seshes.
- Answer Still here? every 2 hours. If there is no answer within 10 minutes, the sesh ends.
- End the sesh early. Everyone holding a seat is notified and seats are released.

Ending, cancelling, removing someone, and giving up a seat each ask once in a confirmation sheet.

## Sesh and seat lifecycle

&#91;embedded content: sesh and seat lifecycle\]

A scheduled sesh goes live only when its host checks in, and is cancelled if they do not. A live sesh moves between Seats free and Full, and ends when time is up, the host ends it, or the host does not answer a check. A seat is held for 15 minutes until arrival, then until the sesh ends, and its record is deleted once it is freed.

## Rules and limits

| Rule | Value |
| --- | --- |
| Description length | 100 characters |
| How to find you | Optional, 60 characters |
| Seats per sesh | 1 to 20, or no limit (an open sesh takes up to 200, which keeps arrival codes unique) |
| Scheduling ahead | Up to 7 days |
| Sesh length | Chosen at posting (up to 12 hours); the host can extend by up to 12 hours at a time, set any later end, or end early |
| Time rounding | Quick end choices to the nearest 15 minutes; typed times to 5 minutes |
| Host check-in | Opens 10 minutes before the start; cancelled if missing 15 minutes after the start |
| Still here? | Every 2 hours; no answer within 10 minutes ends the sesh |
| Can't find host | The host has 10 minutes to confirm, or the sesh ends; an earlier Still here? deadline still applies |
| Seat hold before arrival | 15 minutes, then released |
| Arrival code | 3 digits, one per person on the way; changes every minute; the previous code still works for 10 seconds after a change |
| Wrong codes | 5 per person in each sesh, so leaving and rejoining does not reset them; after that only the host's Arrived tap confirms arrival |
| Seshes a person can host | Up to 10 at once, live and upcoming together, as long as their times never overlap |
| Seats a person can hold at once | 1; joining another sesh moves the seat |
| Hosting and seats | Going live (posting for now or checking in) releases any seat you hold; scheduling ahead does not |
| Removed people | Cannot rejoin that sesh |
| No-shows | No penalty and no record; the 15-minute release handles them |
| Host ends early | Everyone holding a seat is notified; seats are released; the host gets no notice for their own action |
| Hours | Seshes can run at any time; any sesh that touches 22:00 to 06:00 shows a safety reminder |
| Times | Shown and entered in IST |

## Location and safety

Places are typed, not picked from a list. Students already describe campus spots in shorthand, and the spots themselves change, so there is nothing to compile or maintain. The app never reads location.

A campus map helps people see where seshes are at a glance:

- The host can pin the spot by tapping the map. The pin is optional and the typed place stays required, since a pin shows the building but not the floor, room, or table.
- The map is drawn from OpenStreetMap data and served by Sesh itself, credited to OpenStreetMap contributors. No map service, script, or image is loaded from another site, so viewing it tells nobody else anything.
- The board has a List and a Map view; List is the default. On the map, each live and upcoming sesh with a pin links to its page, and seshes without a pin stay listed below it.
- A sesh page with a pin shows a close-up of the map around it.
- A pin on an upcoming sesh is a plan like its place: the host can move or clear it at check-in or from the host screen.

- A scheduled sesh's place is only a plan until check-in, when the host confirms or updates it. Joiners can only head over after that, so they always walk to where the host actually is.
- Academic Block rooms follow the Room Booking System. If a planned room is in use, the host picks another spot at check-in, and the sesh shows the new spot once live.
- Two seshes at the same place are normal; the library, canteens, and Jal Mandap hold many groups. Hosts who planned the same spot never have to merge: whoever finds it free uses it, and the other updates their place.

Safety features:

- Only verified IITGN Google accounts can sign in.
- Public cards show no names. First names and how to find the host are shared only between a host and the people holding seats.
- A host can remove anyone from their sesh without giving a reason, and that person cannot rejoin it.
- Check-ins, Still here?, and Can't find host make sure a host is actually there.
- Arrival codes allow 5 tries per person in each sesh, even across leaving and rejoining, so nobody can guess their way to "arrived".
- Late-night seshes show a one-line reminder to meet in well-lit, busy places.

## Discovery and notifications

The board is an installable web app. Its Now tab shows the one thing that needs you most (a host prompt, a held seat, your live sesh, or a due check-in), then live seshes, then upcoming ones by start time. Each row shows the description, where, the time, and seats left.

- Search appears once the board holds five or more seshes, and matches words in descriptions; there are no other filters.
- Upcoming seshes have Add to calendar.
- A Share button opens the phone's share sheet, or copies a short text and link that people can paste into their own groups. A shared link opens that sesh right after sign-in.
- Notices cover only a person's own seshes and seats: someone is on the way, or a sesh they are heading to changed or ended. Hosts also get Still here? and Can't find host on their screen.
- Each notice shows once as a banner, leaves on its own after a few seconds, and is then deleted. Unseen ones expire after an hour. They never name other people, and they never link to a sesh that has ended.
- Open pages update live: a change to a sesh refreshes the screens showing it, without interrupting typing, taps, open sheets, or form submits.
- While the host badge is on screen, the phone is asked to keep the display on, so it can sit on the table.
- No push notifications at launch. The core loop happens with the app open: joiners arrive within 15 minutes and hosts keep the badge on screen. Calendar reminders cover upcoming seshes without storing anything. iPhones deliver web push only to apps added to the home screen, and a push subscription is a device identifier the privacy promise would have to account for. Revisit if pilot use shows hosts missing prompts.

## Privacy and data

| Data | How long it exists |
| --- | --- |
| Email address | Checked at sign-in to confirm an IITGN account; never stored |
| First name | While the person's sesh or seat is active |
| Session cookie | Signed, holds only an opaque ID and first name; expires after 7 days |
| Sesh (description, where, how to find you, times) | Until it ends or is cancelled |
| Seat | Until released or the sesh ends |
| Arrival code | Changes every minute; gone once the seat is confirmed or released |
| Removed list and wrong-code counts | Until the sesh ends |
| Map pin | A point on the campus map, as public as the typed place; deleted with the sesh |
| Notice | Shown once, then deleted; unseen ones expire after an hour |
| Appearance choice | A cookie on the device saying light or dark; absent means follow the phone |
| Display name choice | A signed cookie on the device holding the one word shown instead of the Google first name; cleared on sign-out |
| Profile photo | The address of the person's Google photo, in a signed cookie on the device, shown only to them; cleared on sign-out and after 7 days |
| Feedback note | Only the text, sent to the team's feedback sheet with no name; Sesh keeps no copy |
| Board saved across a restart | Written only when the server stops, deleted as soon as the next start is listening, and ignored if more than 15 minutes old |
| Daily totals (seshes, seats, arrivals) | Counts only, never linked to people; kept on the server to evaluate the pilot |

Never collected: location, contacts, device identifiers, browsing activity, or any history of who met whom. The app loads no third-party analytics or tracking scripts.

## Screens

A floating tab bar switches between Now and You, with a separate Post button beside it.

1. Sign in: Continue with Google for IITGN accounts, then, once per device, one screen on how the app works. Development builds also offer an email form.
2. Now: the most urgent item, live and upcoming seshes, and search once the board is busy. A List and Map switch shows the seshes on the campus map.
3. Post sheet: the posting steps, an optional pin on the campus map, and the two reminders on one screen.
4. Check in: I'm here, with the planned place and pin shown to confirm or edit, and when check-in opens if it has not yet.
5. Host view: the table badge in large type with each arrival code, people on the way with Arrived and Remove, and Manage (end time, details, map pin, end). Codes refresh on their own each minute.
6. Sesh detail: description, where, a close-up of the map when pinned, time, seats left, and On my way (5, 10, or 15 minutes), or Add to calendar when upcoming.
7. On the way: where, how to find the host, the host's first name, code entry, Can't find host, and Cancel seat.
8. In sesh: time left, a reminder to put the phone away, and Leave. Nothing else.
9. You: your seshes and seat, the name others see (any single word, your Google first name until changed), Appearance (Automatic, Light, Dark), pilot feedback (shown only when it has somewhere to go), How Sesh works, Sign out, End all my activity, and one line on what is never kept.

Design follows iOS 27: content on calm solid surfaces in inset grouped lists, and Liquid Glass only on the floating layer (tab bar, bar buttons, banners, alerts), with solid fallbacks when transparency is reduced or unsupported. Light and dark are composed separately. The badge never relies on colour alone; codes are always shown in large text. Every status pairs colour with a shape and words, every text pair meets 4.5:1 contrast, and every control is at least 44 by 44 points.

## Reliability and security

- Sessions are HTTPS-only in production and end after 7 days.
- Live updates reach only signed-in pages, and form posts that the browser marks as coming from another website are refused.
- Development sign-in exists only in development builds; production refuses to start without a server secret.
- An action that cannot finish explains why on the screen it came from. There are no dead-end error pages.
- A page that lost its connection catches up on exactly what changed when it reconnects.
- Offline, the app shows a clear message instead of a browser error.
- It works in any current browser on any platform: Chrome, Safari, Firefox, Edge, and Samsung Internet, on phones and computers. Newer effects (glass, sliding controls, page cross-fades) fall back to plain solid versions where unsupported, and every action still works without scripts.
- Inside other apps' built-in browsers (Instagram, Facebook, and similar), where Google refuses sign-in, the sign-in screen says so and offers the link to open in a real browser.
- Time fields accept any minute the phone's picker offers; the server rounds to 5 minutes.
- Daily totals are saved with an atomic write, and an unreadable file is set aside, never overwritten.
- The server stops cleanly on Ctrl-C or SIGTERM, saving totals and the live board. A restart, such as a deploy, brings back every sesh, seat, and pending notice, and pages left open refresh on their own.
- Deploys are push-to-main: checks run, the new build goes live, and it is rolled back automatically if it fails its health check.

## Expected behaviour

The checkable statements, each with the tests that cover it, are in [SPEC.md](SPEC.md).
