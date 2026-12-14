# Decisions

Every product decision, what it replaced, and why. Each entry states the decision in its heading, names what it replaced on the next line, then gives the reason, drawn from the survey, from theory, or from the questions in [principles.md](principles.md).

New entries go at the end. Past entries are never rewritten: a reversal is a new entry, and the old one points to it.

## Versions

- Team spec, 1 Nov 2026: the first agreed design. Entries 1 to 18.
- Pilot, 3 to 9 Nov 2026: Sesh went live at seshx.app and changed as people used it. Entries 19 to 32.
- Review responses, 10 to 15 Nov 2026: a code review, a usability review of the live app, and our own critique. Entries 33 to 52.

## Team spec (1 Nov 2026)

### 1. The app is called Sesh

Instead of Drop-In Bench and other names.

Students already call any study, jam, or gaming meetup a sesh. The name frames learning as something casual done together, not as getting help.

### 2. Every sesh is visible to everyone

Instead of visibility filters by class or batch.

Filters rebuild closed circles: batches grouped by year, branches kept apart. Only 17% of students learned in person with anyone outside their usual circle.

### 3. Places are typed

Instead of a fixed list of campus spots, or checking clashes with booked rooms.

Spots change, and students already describe them in shorthand, so there is nothing to compile. Academic Block rooms follow the Resource Booking System, which the posting reminder says.

### 4. No location of any kind

Instead of walk-time estimates, map pins, or an Open in Maps link.

Tracking who is where is surveillance. Per-person arrival codes and host check-ins confirm presence instead, and a map would not know a room such as AB 7/103. Entry 46 tests this again against a working map.

### 5. No penalties for not turning up

Instead of pausing people who repeatedly do not come.

Penalties need a history of people. Releasing a seat after 15 minutes is enough.

### 6. No dashboards for teachers or the institution

Instead of aggregate counts for teachers.

A dashboard turns participation into metrics, and metrics invite mandates.

### 7. No integrations with other platforms

Instead of a Google Classroom extension and a WhatsApp bot.

Integrations tie discovery to classes and existing groups. A Share button copies plain text and a link instead. Entries 20 and 48 refine this: exports a person starts for their own use, such as putting a sesh in their calendar, are allowed.

### 8. One free-text line describes a sesh

Instead of session types, categories, and tags.

It is simpler, and it asks nobody to be an expert: 64% of students with something to show hold back because they do not feel expert enough.

### 9. No "looking for" signal

Instead of letting people post what they want to learn.

At the time we thought requests would rarely match at campus scale. Entry 42 replaces this with asks.

### 10. Anyone can host

Instead of teaching-assistant drop-in hours.

Teaching assistants play a small role at IITGN. Faculty, seniors, and club leads post like everyone else, so there are no special roles.

### 11. Hosts set start and end times, up to 7 days ahead

Instead of fixed session lengths.

Hosts plan their own time and can extend, move, or end early. This entry also set no maximum length; entry 38 adds a 12-hour cap.

### 12. Hosts check in, answer Still here?, and respond to Can't find host

Instead of trusting that a posted host is there.

Anyone walking over must be able to trust that the host is actually there.

### 13. Each person on the way gets their own arrival code, changing every minute

Instead of one code per sesh.

Nobody elsewhere can enter a code to fake an arrival.

### 14. Public cards show no names

Instead of showing the host's name on the board.

A host is visible only to people who commit to coming.

### 15. No report system

Instead of a report button and a review process.

Reports need records of people. A host can remove anyone without giving a reason.

### 16. Seshes can run at any time

Instead of quiet hours.

Students work at all hours. Late-night seshes show a safety reminder instead.

### 17. No QR posters

Instead of posters at spots that open the board filtered to that spot.

They are out of scope, and spots are not fixed.

### 18. Hosts never have to merge

Instead of steering people with similar seshes into one.

Two seshes at one place are normal, and starting a separate one is the host's choice. Whoever finds a spot free uses it.

## Pilot (3 to 9 Nov 2026)

### 19. Seats in upcoming seshes can be saved before check-in

Instead of upcoming seshes that nobody could join, with a Notify me button.

People plan their days, and a saved seat lets them commit early. Notify me would have needed push notifications (entry 40). A saved seat shows the host's first name and the planned spot. Arrival codes, Can't find host, and the 15-minute hold start only once the host checks in, so nobody walks to a host who is not there yet. Entry 37 limits how many seats can be saved.

### 20. Add to calendar replaces Notify me

Instead of a Notify me request stored by Sesh.

The phone's own calendar reminds people 10 minutes before a sesh, so Sesh stores nothing and sends nothing. The export is one-way and happens only when the person taps it. Entries 48 and 49 build on it.

### 21. Seats from 1 to 20, or No limit

Instead of 1 to 5 seats.

We wanted people to shape their own seshes. Entry 35 removes No limit.

### 22. Up to 10 seshes per host on the board, never overlapping

Instead of one sesh at a time.

Hosts wanted to plan a week ahead. Entry 39 lowers the limit to 3.

### 23. Quick end choices

Instead of typing an end time.

The post form offers three end times about 1, 2, and 3 hours ahead, on the quarter hour ("until 7:30 PM"), plus Other for any time. Posting should take under 15 seconds, and a round clock time reads more naturally than "until 7:34 PM".

### 24. Share opens the phone's share sheet

Instead of only copying a link.

People choose where to share: a friend, a group, a club. On a computer, Share copies a short text and the link. Sesh connects to no platform.

### 25. The host's screen stays awake

Instead of letting the phone dim on the table.

While the host badge is open, the browser keeps the screen on, so the phone can lie on the table as a sign with the arrival codes in large type, and the host does not have to keep touching it.

### 26. Daily totals

Instead of no usage data, or analytics about people.

The server keeps a few counts per day (seshes, seats, arrivals; entry 42 adds asks), never linked to anyone. Evaluating the pilot needs evidence of use, and counts give it without knowing who did what. [../research/evaluation.md](../research/evaluation.md) says what they can and cannot show.

### 27. The live board survives a restart

Instead of losing every sesh and seat whenever the server restarts.

Every deploy restarts the server. On the way down it writes the live board to a file; the next start reads it, deletes it, and ignores it if it is more than 15 minutes old. The file holds only what is live, and only until the next start, usually seconds later, so nothing outlives a sesh.

### 28. A feedback box during the pilot

Instead of no channel for feedback.

The people using Sesh should shape it. Tools imposed from above, without listening to the people who use them, tend to be abandoned. Entry 34 makes the notes anonymous.

### 29. A person sees their own Google photo

Instead of no picture at all.

Many students have both a personal and an IITGN Google account, and seeing their own photo tells them which one they signed in with. Nobody else ever sees it. The address lives only in a cookie on their device and is cleared at sign-out.

### 30. Display names

Instead of always showing the Google first name.

People choose how they are addressed: a nickname, a chosen name, a shorter form. It stays one word, and it is still shared only between a host and the people holding seats.

### 31. Hosts could block people from all their seshes

Instead of removal from one sesh.

It seemed safer for hosts. Entry 33 reverses it.

### 32. Light, dark, and automatic appearance

Instead of a single theme.

People wanted to choose. Entry 50 simplifies it.

## Review responses (10 to 15 Nov 2026)

### 33. Removal applies to one sesh only

Instead of letting hosts block people from all their seshes (entry 31).

A block list has to remember who blocked whom after the seshes end, which keeps names and links between hosts and guests. Removing someone from one sesh needs nothing kept: they cannot rejoin that sesh, they still see it on the board, and the record disappears with the sesh.

### 34. Feedback goes to the team anonymously, with limits

Instead of storing each note on the server with the sender's first name (entry 28).

A note now goes straight to the team's sheet with no name, and Sesh keeps no copy. Each person can send a few notes an hour, and the sheet accepts notes only from Sesh, so nobody can flood it. The box stays until the team calls the app stable.

### 35. Seats from 1 to 20: groups, not audiences

Instead of 1 to 5 seats (the team spec), and 1 to 20 or No limit up to 200 (entry 21).

Most seshes involve no teaching at all: music or dance practice, a reading group, a film, a game, a study session. People pick up a practice by doing it next to others, and these activities build belonging, which the survey ties to learning beyond one's circle (2.6 against 3.7 out of 5).

Twenty fits any activity a group does together, and five was too few for a study group or a jam. No limit turned a sesh into an audience: one person speaking and everyone else listening, the familiar talk at the front of a room. An audience also brings back the fears that stop people sharing. 64% of students with something to show do not feel expert enough and 44% worry about showing off, and both fears grow with the crowd. The arrival flow assumes a group as well, since the host checks one code per person. A cap spreads hosting across more people instead of a few popular hosts. The count never includes the host.

### 36. Events stay off Sesh

Instead of letting Sesh double as a board for talks, fests, and open houses.

A board of everything happening on campus would be popular, but it would stop being Sesh. Big events would bury small invitations, the way an open invitation gets buried in a WhatsApp group, and clubs, with more members and more practice at promotion, would fill the space. Events already have homes: email, and InsIIT's events feature, which lists approved events with posters. The 20-seat cap enforces the line.

One teammate worried that without events the board would stay empty, because nobody leaves their room to help others. The survey disagrees about the cause: 81% of students have something they would happily show, and only 4% of them hold back for fear of helping competitors. What holds people back is permission and confidence, which asks address (entry 42). An empty board early on is a real risk, recorded in [limitations.md](limitations.md).

### 37. At most half the seats can be saved before check-in

Instead of letting every seat be saved ahead (entry 19).

Half the seats, rounded up, can be saved before the host checks in, and the rest open at check-in. Close friends coordinate in their own chats and rarely need Sesh. The case this guards against is narrower: a host posts publicly, also drops the link in a group chat, and the chat fills every seat before anyone walking past sees it. Keeping half the seats for check-in costs the friends nothing, since they can still come, and keeps the promise that anyone nearby can join.

### 38. A sesh lasts at most 12 hours at a time

Instead of no maximum length (entry 11).

Still here? already ends a forgotten live sesh about two hours and ten minutes after the host's last answer. The cap stops all-day posts ("library, 9 to 9") from sitting on the board. Hosts can still extend by up to 12 hours at a time or set any later end.

### 39. Up to 3 seshes per host on the board

Instead of one at a time (the team spec) and 10 (entry 22).

Three lets someone plan a few sessions ahead. Ten let one person or club fill the board.

### 40. No push notifications

Instead of push reminders, join alerts, and host prompts on a closed phone.

Push reaches a phone while the app is closed, and three things make it the wrong tool here. On iPhones, a web app can push only after someone adds it to the home screen, so reminders would reach some students and not others. Each subscription is a device address Sesh would have to store and send through Google, Apple, or Mozilla, which breaks the promise to keep no device identifiers. And alerts arrive when they suit the sender, late at night included, which pulls the app into the hours people use to rest.

The moments that matter are covered without push. The phone's own calendar reminds people before a sesh, the host's badge stays open on the table during one, and in-app notices catch the rest the next time Sesh is open. If Sesh moves into InsIIT (entry 52), its existing push channel reopens the question as a choice of which notices to send, not a new store of data.

### 41. Maybe

Instead of choosing between taking a seat and saying nothing.

A reviewer who used the live app asked for a way to say "I may join" without breaking fixed seat counts ([#20](https://github.com/devansh-lodha/sesh/issues/20)). Anyone can tap Maybe on a live or upcoming sesh. A maybe holds no seat, and only the host sees how many maybes there are, never who. A maybe ends 30 minutes after it is said, or 30 minutes after an upcoming sesh starts, and taking a seat clears it. A person can hold three at a time, never on their own sesh, a full one, or one they were removed from. Maybes hear if the sesh is cancelled or ends early.

It does three jobs. It lets an unsure person signal interest without taking a seat, which matters now that seats are capped and half are held for check-in. It reassures hosts: 15% of students with something to show worry nobody would come, and "3 maybe" is often what gets a host to show up. And it is the smallest possible first step, since the host sees a count, never a name. The one risk, a public popularity number like "interested" on event pages, is avoided by showing the count only to the host.

The same review led to a clearer empty board, which explains how to see joining when nobody has posted yet.

### 42. Asks

Instead of no way to request a sesh (entry 9).

Anyone can ask for a sesh with one line, such as "Laser cutter basics", with no time, place, or name shown. Others tap I'd join, and the ask shows how many would. Anyone can tap Host this, which opens the post form with the line filled in, and choose the time, place, and seats. When it is posted, everyone who asked or said I'd join gets a notice, and the ask disappears. Asks expire after 7 days, and a person can have three open.

The survey shows that the people who could answer exist and are waiting for a reason: 81% have something they would happily show, and 94% of them hold back. A request removes the reasons they give. If someone asked, offering is answering, not showing off (44%). A request from someone who knows nothing sets a low bar for feeling expert enough (64%). "3 would join" settles the worry that nobody would come (15%) before anyone posts. Learners, in turn, can name what they want without naming a time or a place, and without being identified.

People host because they were asked, because a group is already waiting, because explaining something deepens your own grasp of it, and because they meet people who share the interest. Being asked meets two needs that make people generous: feeling capable and feeling connected.

Asks do not become a help desk. An ask requests a group activity, not a private favour. Nobody is assigned or obliged, and nobody's answers are counted or rated. The host keeps control of the time, place, and seats. Unanswered asks expire quietly instead of piling up. Counts go only to whoever can act on them: an ask's count is public because anyone might host it, while a sesh's maybe count goes only to its host. [theory.md](theory.md) works through the reasoning.

### 43. The app says learners can post too

Instead of wording that implied hosting means showing what you know.

Sesh has no teacher or learner roles. A sesh is an activity, and who teaches whom gets settled at the table. Someone who wants to learn the laser cutter can post "First time trying the laser cutter" as easily as an expert can, and someone a step ahead may walk over. The post form and How Sesh works now say plainly that you can post, or ask for, something you want to learn.

### 44. Social words, not booking words

Instead of Reserve a seat, Seat reserved, Cancel seat, and "3 seats left".

The app now says Save me a seat, Seat saved, Can't make it, and Room for 3. Words frame the act: booking words turn joining a group into a transaction, while these are what friends say to each other. The post form also says the count is for others, not counting the host, after a reviewer could not tell ([#18](https://github.com/devansh-lodha/sesh/issues/18)). Deficit words such as help, struggling, and tutor stay out as well.

### 45. The Resource Booking System, by name

Instead of calling it the Room Booking System, with the wrong link.

The posting reminder names the institute's service correctly and links to https://rbs.iitgn.ac.in, where Academic Block rooms and auditoriums are booked.

### 46. No map

Instead of a campus map with optional pins on the board and on each sesh.

A reviewer suggested a 2D or 3D map of where seshes are ([#21](https://github.com/devansh-lodha/sesh/issues/21)), and a teammate built a working 2D version ([#27](https://github.com/devansh-lodha/sesh/pull/27)) that never read anyone's location. Tested against what Sesh is for, maps stay out.

- Distance decides who meets whom. People mostly form ties with whoever is physically nearest, and contact drops off sharply with distance. A map invites picking the nearest sesh, which on a residential campus means your own hostel or department, the very circles Sesh exists to cross. The list leads with what someone is doing; a map leads with where.
- Places identify people. Research on location data shows that a few time-stamped places are enough to single out most individuals. A live map of who gathers where, all day and easy to screenshot, builds that record even when no single pin looks sensitive.
- Live location features in social apps have drawn sustained criticism for enabling stalking and unwanted contact, and Sesh allows late-night seshes.
- Floors do not fit. "AB 7/103" and "Library, 2nd floor" become one pin each, while the typed place and the host's "how to find me" line already give the floor and the table.
- For finding a building, InsIIT already has a campus map.
- A map needs upkeep as the campus changes, is hard to use with a screen reader, and makes Sesh look like a location app, which makes "never reads location" harder to believe.

3D views and hybrid meetings stay out because Sesh is about walking over to someone nearby. User sessions record whether anyone fails to find a sesh from the typed place; that evidence would reopen the question.

### 47. No history inside Sesh

Instead of an opt-in list of past seshes kept in the browser ([#19](https://github.com/devansh-lodha/sesh/issues/19), built in [#23](https://github.com/devansh-lodha/sesh/pull/23)).

A reviewer suggested letting people keep a history of their seshes, with notes and photos, unless keeping nothing was deliberate. It is deliberate, and entry 48 meets the need in the person's own calendar instead.

- "Nothing about you outlives your sesh" is a promise people can repeat after hearing it once, and it is why posting something you are new at feels safe. A history inside the app turns it into a promise with a footnote.
- A list with counts ("hosted 12, 31 joined") invites keeping score, the first step toward the streaks and badges Sesh refuses.
- Students lend phones and use lab computers, and a list in the browser shows whoever holds the device what someone did.
- Sesh's job ends when people meet, and a history is a reason to reopen the app to look back.

The best argument for a history is reflection, since looking back on what you learned helps you learn. We agree, and we put that record in the person's own tools rather than in a meeting app that promised to forget.

### 48. Seshes can go into the person's Google Calendar automatically

Instead of a history inside Sesh (entry 47), or adding each sesh by hand.

A switch, Keep my seshes in Google Calendar, is offered the first time someone posts or saves a seat. Turning it on is the only time Google asks for permission, and the permission covers only calendars Sesh creates. Sesh creates a separate calendar called Sesh in the person's own account, so seshes get their own colour, sit apart from classes, and hide with one click. Every sesh they host or join appears there with a 10-minute reminder. The title is the sesh's line, with "Hosting:" in front for their own; the location is the typed place; the note gives their role and a link back. Changes they make sync at once. Changes others make, such as a new time or a cancellation, sync the next time they open Sesh on that device. Cancelled entries stay, marked "Cancelled:", and past entries stay as their history.

Entries name no one. There are no host names and no "how to find" notes, so the calendar records what someone did, never whom they met. Sesh keeps nothing on its server: the permission lives in a signed cookie on the person's device, useless without the server's own secret, and switching off or signing out revokes it. The calendar stays theirs to keep, annotate, hide, or delete. Sesh's Google sign-in belongs to IITGN's own Google organization, so any IITGN account can grant this without an outside review.

### 49. Add to calendar picks the right path on each device

Instead of the same menu of choices everywhere ([#29](https://github.com/devansh-lodha/sesh/issues/29)).

For people not using the automatic calendar, each sesh keeps an Add to calendar button. On an iPhone, iPad, or Mac it opens the device's calendar with the event and its 10-minute alert. On Android it opens Google Calendar with the event filled in. On other computers it offers Google, Outlook, or a file for any other calendar. The Google and Outlook links cannot set a reminder, so the menu says they use the person's usual one rather than promising an alert they cannot deliver.

### 50. Light and Dark, remembered, starting dark

Instead of Automatic, Light, and Dark (entry 32).

A two-way switch in the app, remembered on the device, starting dark on a first visit. Following the phone's setting would work in every current browser, but an explicit choice is simpler to explain and to test, and a hidden automatic state is one more thing people have to wonder about.

### 51. A desktop layout built for wide screens

Instead of the phone layout stretched wide.

On a laptop, the board and the chosen sesh sit side by side, so people can read and join without losing their place. One toolbar holds the title, search, Post, and the person's photo for You. Post and You open as sheets over the board, and the host badge and the in-sesh timer fill the window: a laptop open on a library table makes a good badge. Keyboard shortcuts cover posting, searching, and closing. Sesh has only two places to go, so a sidebar would be furniture; an earlier desktop sidebar was removed during the pilot because it repeated the board. A good laptop layout also matters for people who spend their day on a laptop in the library, and for anyone without a reliable phone.

### 52. Sesh moves to InsIIT after the pilot

Instead of running on the team's own server indefinitely.

Sesh runs on one small server and a domain in a team member's personal accounts, and nobody on the team will maintain it after the semester. InsIIT, the institute app that a campus team maintains, already has sign-in, events, a campus map, and push notifications, and its server uses the same language and web framework as Sesh. Moving Sesh there lets it outlive us. The handover must carry the boundaries in [principles.md](principles.md): no admin view of seshes, no analytics, and nothing kept after a sesh ends. Handing Sesh to a platform with admin roles is exactly the takeover risk named in [critique.md](critique.md). [../engineering/operations.md](../engineering/operations.md) has the plan.

### 53. Calendar sync follows the account

Instead of a link kept on each device (entry 48).

On 15 Nov, calendar sync turned on from a phone showed as off on the same person's laptop. Turning it on there too would have made a second Sesh calendar with every entry doubled, because Google's narrow permission does not let Sesh look a calendar up by name, so a second device can never find the first one's calendar. Signing out of a lab computer also withdrew access for every device. Each device keeping its own link could not give one person one calendar.

So the link (the Sesh calendar's ID and a refresh token) now lives on the server, under the person's opaque account ID, in a file only the server can read. One switch covers every device, any device's action updates the calendar, and there is one Sesh calendar. It stays until the person turns sync off, ends all their activity, or Google stops accepting it; signing out of one device leaves it on. Links that phones already held move to the account on their next visit.

This crosses the rule that the only lasting data is anonymous counts, and we changed the rule to say so rather than hide it. The crossing is narrow: only people who ask for calendar sync, only what syncing needs, a token that reaches only the calendar Sesh made and is useless without the server's own secret, gone the moment they turn it off. The alternative that kept nothing on the server, asking Google to let Sesh see the names of all of a person's calendars, would have meant more access to their data, not less. The welcome screen and You now say plainly that a calendar link is the one thing kept.

### 54. Nobody is booked in two places at once

Instead of stopping a join only while the person's own sesh is live.

A host of an upcoming 6 PM sesh could save a seat in someone else's 6 PM sesh, and someone holding a 6 PM seat could post or move their own sesh onto 6 PM. Either way two groups would expect the same person. Now a seat or a maybe in an upcoming sesh cannot overlap a sesh the person hosts, and a sesh they host cannot be posted, extended, or moved onto the time of their upcoming seat.

Two cases needed care. A live sesh is for now: someone sitting in a long one leaves in time for their own sesh, and checking in to their own gives the seat up, so live seats never clash and a long sesh can still be joined. And another host can move their sesh onto the time of one their guest hosts. Refusing that would let a guest block a host, so the host's change stands, the clashing seat is freed, and its holder is told why. Posting a sesh that starts now still gives up the poster's seat, as before.

### 55. How Sesh works shows every feature

Instead of three lines on posting, walking over, and putting the phone away.

In his user session, Aditya joined an upcoming sesh and tapped I'd join on an ask, then said the features were not apparent: he found asks only by scrolling to the bottom, did not know he could ask for a sesh, and learned that Sesh can keep his seshes in Google Calendar only by stumbling on You. The three-line welcome described posting, though, as he put it, most people will join, or host when someone asks.

How Sesh works now covers, in a sentence or two each, joining with On my way, Save me a seat, and Maybe; the arrival code; posting and the three-sesh limit; asking; Google Calendar; and sharing. It is still shown once per device and opens again from You. The case against is a longer first screen before the board. It loses because Continue is always one tap away, each row is a short title and a sentence or two under one of three headings, and each screen still explains itself when it is used, so the welcome is a map of the app, not a manual.

### 56. The board narrows by time, never by topic

Instead of search only from five items, and no other way to narrow the board.

In the user sessions, Varun looked for search on a board of four items and found none, and asked for filters by topic: study, sports, music. Aditya found asks only by scrolling past every sesh. So search now appears as soon as the board holds anything, and a Show menu beside it narrows the board to Live, Today, Later, or Asked for, each with how many it holds.

The choices narrow by time, never by topic or by person. A topic filter works only if every host files a sesh under a category first, which is the form entry 8 refused: one free-text line that asks nobody to label what they know. Time sorts nobody into a circle, so the board stays one board for every account (entry 2). The case against is one more control on a calm board. It loses because the menu is a single button that names its choice and starts at All, and an empty board shows neither search nor the menu.

### 57. A shared link previews as Sesh's own card

Instead of a bare link, or a preview of the sesh itself.

Share passes a sesh into a person's own groups, mostly WhatsApp, where a bare link looks unfinished and is easy to scroll past. Chat apps build a preview from tags on the page, so the sign-in page, which is where any link lands for someone not signed in, now carries Sesh's name, the line on what it is, and its icon.

The card never shows the sesh. The app that builds a preview fetches the link without signing in, and a card with the sesh's line, place, or host would show it to everyone in the group, IITGN or not, while the board is for signed-in IITGN accounts only (entry 2). The case against is that a generic card says less about the sesh. It loses because the text the person shares carries the line, by their own choice, and the card only has to say what Sesh is.

### 58. The pilot ends, and Sesh stays public as a demo

Instead of moving Sesh into InsIIT (entry 52), or leaving it running with nobody to answer for it.

Nobody on the team can run Sesh after leaving IITGN. A move into InsIIT would still need someone on campus to look after it, answer requests, and hold the boundaries in [principles.md](principles.md), and nobody is left to do that. A live service with nobody responsible for it is worse than none, so the pilot ends: the server and its data are deleted, the Google project that held calendar access is shut down, and the domain lapses. Sign-in through InsIIT, built for the move, was never merged.

The code stays public as a finished project, and a demo keeps it usable. A container image holding only the static binary, 4.8 MB in all, runs Sesh in development mode with sample seshes, on a laptop with one `docker run` or on a free container host. The binary is built against musl, whose memory allocator served about 25,000 to 30,000 board pages a second on one CPU, against about 35,000 for the usual glibc build; a demo needs neither, so the image 22 times smaller wins. The case against a demo is that its board has no real people on it. It loses because every rule the pilot ran on is still in the code and its tests, and anyone can watch them work.

### 59. The public preview signs visitors in as guests

Instead of the development sign-in form, which asked every visitor for an `@iitgn.ac.in` address.

People who find Sesh through its repository mostly have no IITGN account, and the form asked them to type an address they do not own before they saw anything. With `SESH_PREVIEW` on, a visitor who is not signed in becomes a new guest with a made-up first name and goes straight to the explainer, then the board. The You tab calls them a guest rather than a Google account. Every new visitor is a different person, so a second private window is a second person, and signing out makes a new guest.

The case against is that guests are not IITGN accounts, while the board is for signed-in IITGN accounts only (entry 2). It loses because the preview runs in development mode, where the form already let anyone type any address, so guests open nothing new. Its board holds only sample seshes and what visitors post, and production ignores the setting. The preview runs the published image on Railway's free plan, which needs no card.
