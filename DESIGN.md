# QuoteMap design notes

## Subject and job

Civil engineers and site contractors canvassing materials for a job. The screen's one job: get from
"where is my site" to "who should I buy from, and what will it cost delivered" without leaving the map.

## Direction: the surveyor's field sheet

The vocabulary comes from site work, not from software.

- **Levelling staff.** The rail along the panel's left edge is a surveyor's staff: banded graduations that
  turn from formwork to flag colour as you scroll, a flag that rides down it, and numbered stakes for the
  five steps. This is the one memorable device. On a phone it lies on its side under the map.
- **Survey stake and flagging tape.** The site pin is a stake with a flag. Store markers are square survey
  tags lettered A, B, C, matching the list.
- **Drafting-sheet structure.** Each step opens with a heavy rule, like a title block, not a card.
- **Quotation as the loudest thing.** The landed total is set in the display face at 88 px (68 px on small
  phones). Nothing else on the page competes with it.

## Tokens

| Role | Name | Value |
| --- | --- | --- |
| Ground | Concrete | `#E4E6E1` |
| Raised surface | Dust | `#F3F4F0` |
| Structure | Slab | `#C9CCC5` |
| Text and controls | Formwork | `#15302E` |
| Secondary text | Ink soft | `#40585A` |
| Marks, selection, progress | Flag | `#FF3E86` |
| Flag on text and buttons | Flag deep | `#C8124F` |

Measured contrast (WCAG relative luminance):

| Pair | Ratio | Use |
| --- | --- | --- |
| Formwork on Concrete | 11.2:1 | body text |
| Formwork on Dust | 12.7:1 | text in inputs and tags |
| Ink soft on Concrete | 6.1:1 | secondary text |
| Flag deep on Concrete | 4.6:1 | the only pink allowed as text (error messages) |
| Dust on Flag deep | 5.2:1 | text on pink buttons, pills and used tags |
| Flag on Formwork | 4.2:1 | switch knob, graphics only |
| Flag on Concrete | 2.7:1 | never text; every flag mark carries a Formwork outline |

Type: **Big Shoulders Display** (condensed signage lettering) for step titles, tags and the total.
**Public Sans** for everything else. Sentence case throughout. All fonts are bundled locally. Neither face has
the peso sign in its Latin subset, so a one-glyph `Peso` face (from Big Shoulders' extended subset) sits first
in the stack and the ₱ looks the same at every size.

## Review against the generic defaults

First pass: concrete grey, flag pink, deep teal ink, hairline-ruled field sheet.

1. **Hairline rules and zero radius read as the "broadsheet" default.** Replaced with 3 px title-block rules,
   8 to 12 px radii on controls and pill switches. Data stays squared, controls are rounded.
2. **Per-step cards would have become the SaaS card kit.** Steps are plain bands on the sheet, no shadows,
   no card chrome. The only large filled block is the peek bar.
3. **Eyebrow labels, spaced-dash labels, mono data labels and arrow-suffixed buttons** were all dropped.
   Numbered markers stay because the five steps really are a sequence.
4. **Motion budget.** No entrance fades on sections. Motion either answers an action (pin drop, switches,
   segmented controls, accordions, count-up) or is scroll-linked and shows position. One looping cue exists:
   the pin hint bobs three times, then stops.

Changes after looking at real screenshots:

- The flag pennant overlapped body text by a few pixels. Narrowed it and widened the content gutter.
- Mobile step labels ran off the right edge ("Qu5tatio"). Dropped visible names on mobile; the heading
  directly below already says the step, and the names stay available to screen readers.
- Store dots showed through dimmed tags as a stray circle. A store with a tag is no longer also drawn as a dot.
- On a phone, one route disappeared behind the layer switches. Route fitting now pads clear of the switches
  and the attribution.
- The range-ring fill tinted the whole map when zoomed in. Reduced to 4%.
- The numeral "1" in the condensed face read as a capital I inside the step stakes. Stakes now use Public Sans.
- On first load the staff started below the header, so stakes 4 and 5 ran off the bottom of the screen. The
  staff now runs the full height of the panel from the top of the page.
- Stake 5 sat behind the "Quotation ready" bar. The rail now stops 112 px above the bottom edge on desktop.
- A rule that moved the staff beside the header was overridden by an earlier base rule and collapsed the steps
  column to 0 px. Found by the browser test (the materials rows were "not visible"); the desktop rules now
  come after the base rules they override.

## Motion inventory

Scroll-linked:

- The staff flag and fill follow scroll position through the five steps; passed stakes turn pink.
- The step in focus is marked, and the map answers it: step 2 frames the search radius, step 5 draws a route
  from the stake to each store in the chosen option and dims the stores that are not used.
- The total counts up the first time the quotation heading scrolls into view, then eases to new values.
- A "Quotation ready" bar rises from the bottom while you are away from the quotation.

Toggles:

- Switches (Canvassing Pro, split orders, include material, the two map layers) with a spring knob.
- Canvassing Pro collapses the split and ranking controls with a height animation.
- Segmented controls (radius, ranking, delivery) with a sliding thumb.
- Accordions (store listings, stops, assumptions, the calculation) animate height.
- The range rings ease to their new size when the radius changes.

Everything collapses to instant state changes under `prefers-reduced-motion`, and the count-up shows its
final value immediately.

## Accessibility floor

Visible keyboard focus everywhere; every control reachable and operable by keyboard (segmented controls and
quotation tabs use arrow keys); switches are real `role="switch"` buttons; closed accordions are removed from
the tab order, and so are the extras hidden when Canvassing Pro is off; the map has a keyboard alternative
(coordinate fields and the sample-place buttons); choosing a step from the staff or the "Quotation ready" bar
moves focus to that step's heading; the map note, coordinate messages and the copy result are live regions.
The quotation total is plain text in reading order; it is not announced frame by frame while it counts up.

Checked in a browser test (`cargo run`, then drive the page): 50 checks covering the pin, store tags, store
list, on-screen total against the API total, the Pro switch, segmented controls, steppers, scroll-linked
progress, routes, the peek bar, accordions, copy, persistence, bad input, a 390 px phone and reduced motion.
Not yet checked: a screen reader, and real map tiles (the sandbox had no internet, so tiles were stubbed).
