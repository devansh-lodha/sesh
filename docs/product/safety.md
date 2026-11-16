# Safety

How Sesh can be misused, and how it responds. Sesh asks people to walk up to strangers, so the people who walk over and the people who host both need to trust what they find. The rules referenced here are in [behaviour.md](behaviour.md); the data each one touches is in [privacy.md](privacy.md).

## Who can get in

- Someone outside IITGN tries to join. Only Google accounts on `iitgn.ac.in` can sign in: Google's hosted-domain claim and the email domain are both checked, and look-alike domains are refused.
- Someone forges a session. Session and preference cookies are signed with a server secret, HTTPS-only in production, and expire after 7 days. Production refuses to start without a strong secret, and the email sign-in form exists only in development builds.
- Another website tries to act for a signed-in person. Form posts the browser marks as coming from another site are refused, a strict content policy blocks outside scripts, and live updates go only to signed-in pages.

## Who turns up

- Someone claims to have arrived without coming. Each person on the way has their own 3-digit code that changes every minute and appears only on the host's screen at the table. Typing it shows they are there. Five wrong codes per person per sesh, counted across leaving and rejoining, lock code entry, after which only the host's Arrived tap confirms arrival.
- A joiner walks to an empty spot. Hosts check in before a scheduled sesh goes live, confirm the place as they do, and answer Still here? every 2 hours. A joiner who cannot find the host taps Can't find host, and the sesh ends if the host does not answer within 10 minutes.
- Someone unwelcome joins. The host can remove anyone without giving a reason, and that person cannot rejoin that sesh.

## Who learns what

- Someone wants to know who is hosting or attending. Public cards show no names or photos. First names and how to find the host are shared only between a host and the people holding seats, and notices never name anyone.
- Someone wants to track where a person is. Sesh never reads location and shows no map. Places are typed words, a scheduled place is only a plan until check-in, and nothing records who met whom, not even the calendar entries Sesh writes for people who turn that on.
- Someone looks at a shared or borrowed phone. Sesh keeps no history on the device, and signing out clears the remembered name and photo address. The calendar permission lives on the server, never on a device, so a borrowed phone never holds it.

## Where and when people meet

- Hostel rooms. The post form reminds hosts to use a public spot, not a hostel room.
- Booked rooms. The post form points to the Resource Booking System for Academic Block rooms, and the host confirms or changes the place at check-in.
- Late nights. Any sesh that touches 22:00 to 06:00 shows a reminder to meet in well-lit, busy places.
- Assignments. The post and ask forms remind people to follow their collaboration rules and any lab rules.

## Flooding and abuse of the system

- One person fills the board. A person can host 3 seshes at once, hold 1 seat, keep 3 maybes, and have 3 open asks.
- Feedback spam. Each account can send five notes an hour, and the feedback sheet accepts only requests carrying a secret shared with the server.
- A deploy wipes the board. On shutdown the server saves the live board before waiting on open requests, and caps that wait, so a stalled request cannot block the save.
- Old links open the wrong sesh. Sesh numbers are never reused, so a stale link or calendar entry never lands on someone else's sesh.

## What Sesh deliberately does not do

- No reporting system, ratings, or blocking across seshes. Each would need a lasting record about people, which Sesh refuses to keep.
- No review of the host's removals. A host can remove someone unfairly, and that person has no appeal. We accept this: removal reaches only one sesh, leaves no record, and the person can join any other sesh. The trade-off is discussed in [reasoning/limitations.md](../reasoning/limitations.md).
- No check on display names. A person can choose any single word; only the host and seat holders of the same sesh see it.
