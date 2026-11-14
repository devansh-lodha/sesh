---
paths:
  - "src/views/**"
  - "assets/**"
---

# Interface rules

The full design is in `docs/product/design.md`; this is what every change to screens, styles, and scripts must keep.

## Feel

- Design in operate mode, in the spirit of Apple's platform guidelines: scannable screens, familiar controls, calm surfaces, and the task done at once. No decorative noise.
- Follow the current iOS look (iOS 27): content on calm solid surfaces in inset grouped lists, and Liquid Glass only on the floating layer (the Post and You buttons, banners, alerts, sheets, the desktop toolbar). Every glass surface has a solid fallback when transparency is reduced or unsupported.
- Compose Light and Dark separately. Appearance is a Light or Dark switch on You, remembered on the device; a first visit starts dark.
- Keep clutter low: one primary action per screen, short lists, no stacked explanations.
- Let people shape their seshes freely (any spot, any length, any seat count within the limits) with defaults that make the common case one tap.
- Show clock times on natural boundaries: quick choices on the quarter hour, typed times on 5 minutes.
- Design phone and desktop together. Desktop puts the board and the chosen sesh side by side; it never adds furniture the content does not need.

## Type and surfaces

- One system sans-serif stack (`-apple-system, BlinkMacSystemFont, SF Pro`) on a fixed rem scale. Body and input text are at least 16px so iOS Safari never zooms.
- Balance headings with `text-wrap: balance`. Use tabular numerals (`font-variant-numeric: tabular-nums`) for every timer, count, and code.
- Build hierarchy from subtle tonal layers (canvas, elevated surface, recessed control track, hairline separator) in both appearances. Declare elevation once and never nest cards in cards.
- Never use coloured side borders thicker than 1px on cards or callouts, eyebrow or kicker labels above headings, arbitrary section numbers, gradient text, or hard offset shadows.

## Use and access

- Every interactive control is at least 44 by 44 points, with comfortable space between neighbours.
- Never show status or capacity by colour alone. Pair colour with a shape, border, or words. Arrival codes are always in large text.
- Every text pair meets 4.5:1 contrast in both appearances. Respect reduced motion, reduced transparency, increased contrast, and forced colours.
- Every flow recovers inline or redirects naturally. No dead-end permission or conflict screens; a refused action explains why on the screen it came from and keeps what was typed.
- Every action works without scripts, as a plain link or form. Scripts only enhance, and each newer browser feature is detected with a plain fallback.

## Words

- Short, plain, social words: On my way, I'm here, Leave, Save me a seat, Seat saved, Can't make it, Room for 3, Maybe, I'd join, Host this.
- No deficit words (help, struggling, tutor, mentor, expert) and no transaction words (book, order, reserve, rating, no-show). Proper names such as the Resource Booking System stay as they are.
- Inputs carry labels, never example or placeholder text, so the words are the person's own.
- Notices never name other people.

## Before a pull request

Run the test-in-browser skill on every changed flow: two people, phone and desktop sizes, Light and Dark.
