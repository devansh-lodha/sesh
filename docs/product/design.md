# Design

How Sesh looks and reads on phone and desktop. What each screen does is in [behaviour.md](behaviour.md); the rules every interface change must keep are in `.claude/rules/interface.md`.

## The feel

Sesh should feel like a calm, native phone app: familiar controls, clear states, and nothing that needs explaining. Every screen has one job and one primary action, and the common case is a single tap.

The look follows current iOS (iOS 27). Content sits on calm, solid surfaces in inset grouped lists. Liquid Glass appears only on the floating layer, where it has something to refract: the Post and You buttons, banners, alerts, sheets, and the desktop toolbar. Each glass surface falls back to a solid one when transparency is reduced or unsupported.

Light and Dark are composed separately rather than inverted. A switch on You picks one, and the device remembers it; a first visit starts dark. Pages render in the chosen appearance from the first paint, the missing-page screen included; only a rare server-failure page keeps the dark start.

Inputs carry labels and no example text, so the words people post are their own. Clutter stays low: no stacked explanations, no decorative sections, no lists of rules on screen.

## Visual system

- Type: one system sans-serif stack (`-apple-system, BlinkMacSystemFont, SF Pro`) on a fixed rem scale. Body and input text are at least 16px, so iOS Safari never zooms into a field. Headings are balanced, and every timer, count, and code uses tabular numerals so digits do not jitter.
- Surfaces: hierarchy comes from tonal layers (canvas, elevated surface, recessed control track, hairline separator) in both appearances. Elevation is declared once, and cards never nest. Cards use a 24px radius and blocks 18px.
- Colour: green marks live seshes and primary actions, indigo marks upcoming ones, and a neutral grey marks full ones. Amber warns and red marks destructive actions. Every text pair meets 4.5:1 contrast in both appearances.
- Status: colour never works alone. Every state pairs its colour with a shape and a word, and arrival codes always appear in large type.
- Nothing imitates a notification badge. The You button shows only the person's photo, with no dot: a dot reads as something waiting, and the activity at the top of the board already shows what they host or hold.
- Never used: coloured side borders thicker than 1px, eyebrow labels above headings, section numbers, gradient text, or hard offset shadows.
- Motion: short and quiet, with page cross-fades where the browser supports them. Reduced motion turns it off.
- The mark: a white S on Sesh's green, its tail stopping a step short of a dot, the spot people walk to. The stroke is heavy enough, and the gap wide enough, to read at 16px. It is the favicon, the app icon, and the picture in a shared link's preview.

## Phone layout

- The board is the home screen. A title row holds the Sesh mark, a feedback pill while the pilot runs, and your photo, which opens You. Below it come the one thing that needs you, then search with a Show menu beside it, then live seshes, upcoming seshes, and asks. Search and the menu appear once the board holds anything; an empty board offers only Post.
- A floating glass Post button opens the Post sheet, with Host and Ask modes at the top.
- Sesh detail, ask detail, check-in, and You open one level down with a back button.
- Scrolling slides the large title away under the top strip, which shows the page name only once the title, or the board's whole title row, has passed beneath it.
- A live update keeps the row being read at the same place on screen, so a sesh posted above it never pushes the list down.
- Confirmations (ending, cancelling, removing someone, giving up a seat) appear once, as an alert-style glass sheet.
- The host badge fills the screen with large arrival codes and keeps the display awake, so the phone can sit on the table as a sign.
- The in-sesh screen shows the time left, a reminder to put the phone away, and Leave. Nothing else.

## Desktop layout

A laptop adds width and a pointer, but Sesh still has only two places to go: the board and You. A sidebar would be furniture, so desktop keeps one window and uses the width for what people actually do there: compare seshes while reading one.

- From 1024px wide, the board and the chosen sesh or ask sit side by side. Picking a row on the left opens its detail on the right without losing your place. The address updates, Back and Forward step through picks, and a reload or shared link rebuilds the window around the page.
- One toolbar holds Sesh, search with the Show menu once the board holds anything, Post, and your photo for You.
- The edge between the list and the pane can be dragged to make the list wider or narrower, or moved with the arrow keys once it has focus. It shows only on hover or focus, a double click resets it, and the width is remembered on that device.
- Post and You open as sheets over the board. A refused post stays in its sheet with everything typed, and joining or saying I'd join keeps the pane.
- The host badge and the in-sesh timer fill the window. A laptop open on a library table makes a good badge.
- Keyboard: N to post, / to search, Esc to close a sheet or the pane, with focus going back to the row it came from. None of them fire while typing. Every control shows a clear focus ring (plain list fields tint their label instead), and pointer hover gets quiet feedback.
- Glass stays on the toolbar and sheets only. As the pane scrolls, content fades out under its Close and Share buttons.
- Without scripts, every row and button is a plain link or form that opens its own page, and the board stays one column.

## Wording

App text is short, plain, and social: the words a friend would use. It avoids deficit words that cast people as lacking (help, struggling, tutor, mentor, expert) and transaction words that make joining feel like a purchase (book, order, reserve, rating, no-show). Proper names stay as they are.

| Moment | Words |
| --- | --- |
| Join a live sesh | On my way, with 5, 10, or 15 minutes |
| Hold a place in an upcoming sesh | Save me a seat |
| After saving | Seat saved |
| Give up a seat before arriving | Can't make it |
| Room left | Room for 3; Full |
| Room on the post form | Room for, with "not counting you" beneath |
| Not sure yet | Maybe; Not anymore |
| Request a sesh | Ask for a sesh; I'd join; Host this; 3 would join |
| Arrive | I'm here (code entry and host check-in); Arrived (host) |
| Go | Leave |
| Host checks | Still here?; Can't find host |
| Calendar | Keep my seshes in Google Calendar; Add to calendar |
| Rooms | Resource Booking System |

How Sesh works and the post form both say plainly that people can post what they are doing or ask for what they want to learn. Notices never name other people.

## Accessibility

- Every control is at least 44 by 44 points, with comfortable space between neighbours.
- Status never depends on colour alone, and codes are always large.
- Every text pair meets 4.5:1 contrast in Light and Dark.
- Reduced motion, reduced transparency, increased contrast, and forced colours are each respected.
- Every control has a label, and banners announce themselves to screen readers.
- On desktop, everything works from the keyboard.
- Every action works without scripts.

## Browsers

Sesh works in every current browser on phones and computers: Chrome, Safari, Firefox, Edge, and Samsung Internet. Each newer feature is detected and paired with a plain fallback: the native dialog, the screen wake lock, form submit helpers, background blur, `:has()`, and small-viewport units. Inside other apps' built-in browsers, where Google refuses sign-in, the sign-in screen says so and offers to open the page in a real browser. The desktop window needs the `scripting` media feature (Chrome 120, Safari 17, Firefox 113, and later); older browsers keep the plain wide board, where everything still works.
