# Principles

The boundaries Sesh never crosses, why each one exists, and the questions every new feature must pass before anyone builds it.

Sesh exists to start in-person meetings, not to host them. Every boundary below protects that. When a request seems to need crossing one, name the conflict and find the closest version that keeps the boundary. Never quietly work around it.

## The boundaries

### 1. Sesh only gets people to a meeting

After people meet, the screen shows the time left, a reminder to put the phone away, and Leave. Nothing else.

Hands-on skills, and the things you don't know you're missing, come from working alongside someone: watching, trying, and being corrected in the moment. Text can carry an explanation. It cannot carry a gesture, a tone of voice, or the feel of a tool in your hand. 86% of students we surveyed wanted to learn from someone and held back, and belonging is lower among those who learned with no one (2.6 against 3.7 out of 5). The app's job ends where the meeting begins.

### 2. Nothing about a person outlives their sesh or seat

Seshes, seats, asks, maybes, and notices delete themselves when they end. Email is checked at sign-in and never stored. The only lasting data on the server is five anonymous daily counts, and, for anyone who turns on calendar sync, the link to their Sesh calendar until they turn it off. That link is the one exception, made at the person's request: keeping a calendar up to date from every device needs a standing permission somewhere, and the server is the only place every device can reach. It names no one, reaches only the calendar Sesh made, and goes the moment sync is turned off. A person's other choices (display name, photo address, appearance) live in cookies on their own device and are cleared at sign-out. Sesh keeps no history, not even in the browser's storage. If someone turns on the calendar switch, their own Google calendar keeps a record of what they did, at their request, naming no one.

A record of who learns with whom invites watching. An institution that already counts marks and attendance could turn it into metrics, and metrics into mandates. Help that peers give freely is a commons, and Sesh must not turn meetings into product data. Two students also have no legitimacy to hold campus-wide social data that nobody agreed to. Finally, a promise people can repeat after one hearing, "nothing about you outlives your sesh", is what makes it safe to post something you are new at.

### 3. No location, ever

Sesh never requests, reads, infers, or stores location. Places are typed text. There are no maps.

Tracking who is where is surveillance, and the problem never needed it. People already describe campus spots in shorthand ("AB 7/103", "Library, 2nd floor") that a map would flatten into one pin. A map also invites choosing the nearest gathering, which on a residential campus means your own hostel or department. [decisions.md](decisions.md) has the full case.

### 4. Open to everyone at IITGN

Every sesh and every ask is visible to every signed-in IITGN account. Nothing filters by batch, branch, hostel, class, year, or group. The board is ordered by time, never by person or predicted interest. The only exclusion is that a host can remove someone from their own sesh.

Batches, branches, and hostels already decide who meets whom, and WhatsApp groups mirror them. Only 17% of students learned in person with anyone outside their usual circle this semester. Any filter by group rebuilds the circles Sesh exists to open.

### 5. Posting asks only what, where, when, and how many

A sesh is one line on what you are doing, plus where, when, and how many seats. Never expertise, skills, levels, categories, or tags.

63% of students with something to show hold back because they do not feel expert enough, and 44% because it feels like showing off. Asking people to list expertise turns learning into credentials. A sesh says what you are doing, not what you can teach.

### 6. Names stay private, and faces stay off

Public cards show no names and no photos. First names and how to find the host are shared only between a host and the people holding seats. A person sees only their own Google photo, as a sign of which account they are signed in with.

44% of students who held back found approaching a stranger awkward, and 38% doubted the other person would be open. Hiding names until someone commits lets a host invite anyone, and lets a joiner look without being seen. Photos invite judging people by appearance, and nobody needs one to join a sesh.

### 7. No social-media machinery

No chat, profiles, followers, ratings, likes, feeds, recommendations, streaks, badges, points, leaderboards, or history inside Sesh.

Points and streaks push participation without giving anyone a reason to learn together, and they rebuild the marks-based merit that makes asking feel risky. Feeds and likes add screen time, reward self-promoters, and pull people back to the screen instead of into the room.

### 8. Notices only about your own activity

Sesh tells people only about their own seshes, seats, asks, and maybes, and only inside the app. No push notifications, no nudges to come back, no promotion.

Alerts arrive when they suit the sender, which spreads an app into the hours people use to rest. Push would also need a stored device address for each person. [decisions.md](decisions.md) explains the trade-off.

### 9. No outside tracking, ads, or AI

No third-party analytics, tracking scripts, ads, or AI features. Sesh talks to the outside world only through Google sign-in for IITGN accounts, the team's anonymous feedback sheet during the pilot, and exports the person starts: adding a sesh to a calendar, or sharing a link.

77% of students already start with an LLM or a search, and those tools push learning from collective to personal. Sesh's value is the human part. Integrations with class platforms or chat groups would tie discovery to classes and groups people already belong to.

### 10. No special roles, dashboards, or records

Faculty and students use the same app in the same way. There are no admin views and no attendance or participation records for the institution, for faculty, or for us.

Whoever runs a platform decides where and with whom people meet, so that power stays as small as possible. A tool that measures participation invites mandates, and the usual institutional answer to empty rooms is attendance marks. Faculty take part like anyone with something to share, and Sesh adds nothing to their workload.

### 11. Everything stays voluntary

No penalties, no records of who did not turn up, and nothing anyone can be required to use.

Penalties need a history of people. The 15-minute seat release already handles people who change their minds.

### 12. Groups, not audiences

A sesh holds at most 20 people besides the host. Talks, fests, and open houses belong on channels built for audiences.

An audience turns a sesh into a talk: one person speaks, everyone else listens. That brings back exactly the fears that stop people sharing, feeling not expert enough and looking like a show-off, and it buries small invitations under big events. [decisions.md](decisions.md) has the full case.

## What Sesh keeps

Sesh keeps only what a live sesh needs, deletes it when the sesh ends, and keeps five anonymous daily counts to report how the pilot went. [../product/privacy.md](../product/privacy.md) lists every piece of data.

## Questions every new feature must pass

If any answer is yes, stop and talk before building:

- Does it keep anything about a person after their sesh, seat, ask, or maybe ends?
- Does it read, infer, or show location?
- Does it add a feed, ranking, reward, chat, profile, or recommendation?
- Does it ask anyone to claim expertise in order to post or host?
- Does it keep people on their phones after they meet?
- Does it favour people who are already connected or already visible?
- Does it let anyone watch, measure, or compare individuals?
- Does it turn a group into an audience?
- Does it add an outside service or store a device identifier?
- Does it add duties for anyone, or make anything compulsory?

Then answer these, and record the answers in [decisions.md](decisions.md):

- Whose problem does it solve, and is technology needed for it at all?
- What new problem will it create?
- Who could it harm or leave out?
- What would people use it for that we did not intend?
- What words does it put in people's mouths about learning?
- Who gains power from it, and who loses some?
- Does it still work on an old phone, on a slow connection, and without scripts?

## Language

Words frame what people think they are doing. Sesh uses plain, social words for a casual thing done together: On my way, I'm here, Leave, Save me a seat, Can't make it, Room for 3, Maybe, I'd join, Host this.

- Avoid deficit words, which cast people as lacking: help, struggling, tutor, weak, behind, mentee.
- Avoid transaction words, which turn joining into a purchase: book, reserve, order, customer, rating, no-show.
- Proper names stay as they are, such as the institute's Resource Booking System.

The posting screen carries two reminders: use a public spot, not a hostel room, since Academic Block rooms follow the Resource Booking System; and follow your class and lab collaboration rules.

Related: [theory.md](theory.md), [critique.md](critique.md), [decisions.md](decisions.md), [../product/behaviour.md](../product/behaviour.md).
