# Users

People outside our group (Devansh, Anurag, Shivangi) who used the live app at https://seshx.app for its real purpose: posting a sesh, joining one, or asking for one.

Each session ran the same way. We said one sentence: "Post what you are doing or want to learn, and people on campus walk over to join." We handed over a phone or laptop, signed out, on the first screen, and asked for one real thing. Then we stayed quiet and wrote down every hesitation and question. At the end we asked two questions: "What was confusing?" and "What would you change first?"

| # | Who | When | Device | What they did | Without help? |
| --- | --- | --- | --- | --- | --- |
| 1 | Prof. Neeldhara, course instructor | 10 Nov 2026 | Laptop | Reviewed the live app and opened the post form | She could not try joining, as the board was empty |
| 2 | Sai Krishna, CabShare team (swap and test) | 13 Nov 2026, about 11:30 AM | Laptop | Read a live sesh and saved a seat in an upcoming one | Yes |
| 3 | Mohit, BTech student | 14 Nov 2026, about 9:15 PM | Android phone, Chrome | Posted a sesh, then joined another and walked over | One hint, for the arrival code |
| 4 | Arjun B Dikshit, BTech student | 15 Nov 2026, about 4:00 PM | Laptop, Chrome | Joined an upcoming sesh, then opened an ask and tapped I'd join | Yes |
| 5 | Abhinav, BTech student | 15 Nov 2026, about 7:30 PM | iPhone, Safari | Browsed the board and joined a live sesh | Yes |

All four after Prof. Neeldhara signed in with their own IITGN Google account.

## 1. Prof. Neeldhara

- **What she did:** reviewed the live app and opened the new sesh form to post one.
- **What was confusing:** whether the number of seats counts the host or only other people ([#18](https://github.com/devansh-lodha/cs437-saab-hack/issues/18)). She also could not try joining, because the board was empty ([#20](https://github.com/devansh-lodha/cs437-saab-hack/issues/20)).
- **What she would change first:** make joining easy for a reviewer to try, and let people say they may join.

## 2. Sai Krishna

- **Device and sign-in:** his own laptop, signed in with his IITGN account during the swap and test class.
- **What he did:** opened the board, read a live sesh, and saved a seat in an upcoming one. He did not post.
- **Hesitations and questions:**
  - Scrolling the board on a wide screen: "Why is it so narrow? Half my screen is empty."
  - Opening a sesh and coming back: "Every time I click one it opens a new page."
- **What was confusing:** "Your app is focused to be specific mobile ig, u could also try for laptop."
- **What he would change first:** "If you want to put the same event multiple times, it would be better if you something like channel, like Google Classroom or Discord."
- **Found the place from the typed text alone:** yes. The sesh said "Library, 2nd floor" and he knew where that was.
- **Anything that broke:** nothing broke, but on a laptop the app was a narrow phone-sized column in the middle of the window.

## 3. Mohit

- **Device and sign-in:** his Android phone in Chrome. He opened the link from an Instagram story, got the screen that says Google sign-in does not work inside Instagram, and tapped to open it in Chrome. Then he signed in with his IITGN account.
- **What he did:** posted "DSA doubt solving" in the Central Library, then ended it, opened another live sesh, tapped 10 minutes under On my way, and walked over to it. Posting took about 40 seconds, most of it spent rewriting the first line twice.
- **Hesitations and questions:**
  - On the first line of the post form: "What should I write here so people actually find it? DSA? Doubts? Data structures?"
  - On the place field: "Do I write the room number or just the building?"
  - On the On the way screen, at the code box: "Where do I get this code from?" We told him the code is on the host's phone at the table. This was the one hint we gave.
- **What was confusing:** "Everything depends on how the person names the sesh. If someone writes 'DS' and I search 'data structures', I will never find it."
- **What he would change first:** "Show a few examples of good names when you post."
- **Found the place from the typed text alone:** yes, "AB 7/208, back row". He went straight to Academic Block 7.
- **Anything that broke:** the Instagram in-app browser cannot sign in, which Sesh explains, but it cost him one extra step.

## 4. Arjun B Dikshit

- **Device and sign-in:** a laptop in Chrome, signed in with his IITGN account.
- **What he did:** joined an upcoming sesh with Save me a seat, then scrolled down, found an ask under Asked for, and tapped I'd join on it.
- **Hesitations and questions:**
  - On the upcoming sesh: "Save me a seat? Is that the same as joining?"
  - Looking for asks: "I only found these because I scrolled to the very bottom."
  - After tapping I'd join: "Does the person who asked see that I tapped this? What happens now?"
  - On You: "Wait, it can add things to my Google Calendar? I would never have known."
- **What was confusing:** "Most people will not post a sesh. They will join, or host if someone asks for it. The ask part is the important bit, but it is hidden at the bottom." He also said that features like calendar sync are not apparent. How Sesh works shows once at the start, and he had not noticed that it is also on You.
- **What he would change first:** "Put asks higher up, and show what the app can do somewhere I would actually see it, not just once at the start."
- **Found the place from the typed text alone:** yes, "Jal Mandap steps".
- **Anything that broke:** nothing.

## 5. Abhinav

- **Device and sign-in:** his iPhone in Safari, signed in with his IITGN account.
- **What he did:** scrolled the board, opened a live sesh, tapped 5 minutes under On my way, and reached the host. He did not post.
- **Hesitations and questions:**
  - Scrolling: "Is there a way to see only coding ones? Or only sports?"
  - Looking for search: "There's no search bar?" Search appears only once the board holds five or more items, and that evening it held four.
  - Scrolling again: "So they just keep coming one below the other? What if fifty people post?"
- **What was confusing:** "Everything is in one long list by time, with no limit and no way to filter by topic."
- **What he would change first:** "Add filters by topic or genre, like study, sports, music."
- **Found the place from the typed text alone:** yes, "Badminton court 2, sports complex".
- **Anything that broke:** nothing. The app opened in dark mode on his phone, which he liked.

## What we changed

The confusion we fixed, the users who ran into it, and the pull request that fixed it.

- **Seat count** (Prof. Neeldhara, #18): the post form now says Room for, with "Not counting you" under it, and every count reads "Room for N" so it means the same thing everywhere. [PR #22](https://github.com/devansh-lodha/cs437-saab-hack/pull/22), statement S44.
- **Trying a join** (Prof. Neeldhara, #20): an empty board now says how to see joining. [PR #25](https://github.com/devansh-lodha/cs437-saab-hack/pull/25), statement S46.
- **Using Sesh on a laptop** (Sai Krishna): on screens 1024 px and wider, the board is now one window. A sesh opens in a pane beside the list, Post and You open as sheets over the board, and the host badge fills the window. Phones look the same as before. [PR #40](https://github.com/devansh-lodha/cs437-saab-hack/pull/40), statement S74.
- **Calendar sync was hard to find** (Arjun): Keep my seshes in Google Calendar is now also offered beside Add to calendar on a sesh, where people are already thinking about their calendar, not only on You. [PR #36](https://github.com/devansh-lodha/cs437-saab-hack/pull/36).
- **A long list with no limit** (Abhinav): one person can now have at most three seshes on the board at once, so nobody can fill it. [PR #34](https://github.com/devansh-lodha/cs437-saab-hack/pull/34).

## What we heard but did not change, and why

- **Channels for a repeated sesh** (Sai Krishna): a sesh is meant to be small and close to private, like a group study someone is running right now, not an event that comes back every week. It ends and deletes itself, and Sesh keeps nothing about who met whom. A channel would keep a group and its history, which goes against that.
- **Filters by topic** (Abhinav): we avoid categories on purpose, because a fixed list of topics would decide for people what counts as a sesh. Search matches words in every sesh and ask once the board is busy. If the board grows, showing search earlier is the first thing we would change.
- **Naming a sesh so others find it** (Mohit): the line stays in the host's own words. Asks help here, because Host this fills in the line exactly as the person who asked wrote it, so it matches what they will search for. Example names on the post form are something we may add next.
- **Asks at the bottom of the board** (Arjun): asks come after live and upcoming seshes because a sesh that is happening now needs attention first. We are watching whether asks get answered, and if they pile up unanswered we will move them up.
- **Where the arrival code comes from** (Mohit): the code is shown only at the host's table on purpose, since typing it proves the person actually came. The On the way screen could say this more plainly.
