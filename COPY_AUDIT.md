# Copy and persuasion audit

Asset: the on-screen copy and interactions of QuoteMap as built. Every row quotes the interface. Evidence ids
(L01 …) and rule ids (DP-05 …) come from the audit's ledger and register; anything else is marked as not in
that ledger. No proof, count, review, deadline or stock level appears in the app, and none was added.

## 1. Behaviour statement

A site engineer or contractor (who) pins a site on the map and reads the landed-cost quotation (action) on
the first screen (where). Done = they copy the quotation or change the list to match their job.

## 2. Binding barrier

- **Ability: passes.** Friction count to a first quotation: 1 action (click the map, or one sample-place button).
  The list is pre-filled, the quotation recalculates itself, there are no fields, sign-ups or waits.
- **Prompt: passes.** "Click the map to pin your site" sits on the map at the moment the person can act, and
  leaves once the pin is down. "Quotation ready" appears only when a current quotation exists.
- **Motivation: binding for real use (assumed, not observed).** The top banner says "Stores, prices and delivery
  terms are generated placeholders, not real suppliers", so a real buyer has nothing to trust yet. What would
  confirm it: watching five engineers run a past canvass through the app and noting where they stop believing it.

## 3. Lever ledger

| # | Quote | Lever | Ledger id and grade | Legitimate only if | Register row and severity | Verdict |
|---|---|---|---|---|---|---|
| 1 | "Click the map to pin your site" (pin bobs three times) | Prompt at the moment of ability | L27, framework (no effect grade) | The hint goes away once a site is pinned | no rule in this register engages it | Keep |
| 2 | "Prototype. Stores, prices and delivery terms are generated placeholders, not real suppliers." | Expectation setting | not in this plugin's ledger | It is true: `world.rs` generates every store | no rule in this register engages it | Keep |
| 3 | Sample list switched on at load | Default | L01, A (strong when the choice is effortful or unfamiliar) | It is labelled as sample data and clearing it takes one click | no rule in this register engages it (nothing is paid, so DP-07 does not apply) | **Fix** (label added, see change 1) |
| 4 | The staff rail with a flag and stakes 1 to 5 | Position display | L08, B (needs real progress to a real reward) | The flag shows scroll position and gives no credit for steps not taken | no rule in this register engages it | Keep, as navigation only. It shows where you are on the page, not how much you have done, so L08 is weak support |
| 5 | "Quotation ready" with the total | Prompt | L27, framework | A current quotation exists; the bar hides otherwise | DP-11 Review (a bar that returns when you scroll away) | Keep: it is a shortcut, carries no offer and never blocks content |
| 6 | The total counting up to "₱84,910" | Presentation | not in this plugin's ledger | The final number equals the computed total, and reduced-motion shows it at once | no rule in this register engages it | Keep. Checked: the on-screen total equals the API total in the browser test |
| 7 | "₱13,290 less than the best single-store option." | Comparison with a real alternative | L02, A for estimates, B for price displays | Both figures come from the same list, stores and quantities | DP-05 covers former prices; this compares two live options, so no rule in this register engages it as written. A wrong figure would engage US-1 and EU-1 Arts. 6-7 | Keep. Both totals come from the same API response; arithmetic is unit-tested |
| 8 | "Canvassing Pro" and "Free while this is a prototype." | Zero price | L07, B | Nothing is charged and no card is asked for. The word "free" stays true while the label is shown | DP-10 not engaged (no billing). EU-1 Annex I point 20 and UK-1 Sch. 20 para 23 concern "free" that costs money | Keep. Re-check the wording the day a price exists |
| 9 | "This is the nearest store that has everything. Canvassing in step 4 compares up to five options and can split the order across stores." | Pointer to the paid tier | not in this plugin's ledger | Both statements are true (code: 5 options, up to 3 stores) | DP-11 Review (the line stays while Pro is off) | Keep: static text, no pop-up, and Pro off is respected |
| 10 | Pink square before a price, "Lowest nearby" | Descriptive marker | not in this plugin's ledger | The price is the minimum among the listed stores, and at least two stores list the item | no rule in this register engages it | Keep |

Not present, so not rated: countdowns, stock or activity messages, reviews, "was" prices, fees, pre-ticked paid
extras, trials, renewals, cancellation paths, consent banners, streaks.

## 4. Proof inventory

No proof elements exist (no testimonials, ratings, customer counts, logos, awards). None were invented.

- **Outcome concreteness of the main promise** ("Pin your site and compare what it costs to build from the
  stores around it."): 1/3. It names the result, but gives no time and no "who".
- **Needs-evidence list.** "Compares up to five options": backed by code (`MAX_OPTIONS = 5`). "up to three
  stores": backed (`max_stops = 3`). "Cheapest total, hauling included": backed by the ranking code. Every
  peso figure on screen is computed. Contradictions found: none.
- **Missing proof** the real reader needs: evidence that the ranking matches what a careful buyer would pick.
  Collection plan (steps from the audit's proof guide):
  1. Ask each engineer for one past canvass sheet right after a project closes, with prices and the supplier chosen.
  2. Ask everyone you can reach, not only the keen ones.
  3. Ask permission to quote name, role and company, and keep the original sheet.
  4. Run each sheet through the app with the real quoted prices.
  5. Record the date and what matched: whether the app's top option equals the buyer's pick, and the gap.
  Placeholder, to fill only with real results: [measured result from past canvass sheets: number of sheets,
  how often the top option matched, size of the gap, dates, used with permission].

## 5. Levers to add (at most 5, all aimed at the motivation barrier)

| Lever | Ledger id and grade | Where | Legitimate only if | Register row |
| --- | --- | --- | --- | --- |
| Show the date and source beside every listed price | L28 enablement (framework, no effect grade) | Store listings and the quotation lines | The dates and sources are real | no rule in this register engages it |
| Let the user type the price a real store quoted them, and recalculate with it | L28 enablement | Store listing rows | The recalculation uses exactly the typed figure | no rule in this register engages it |
| A measured-result line from the calibration sheets above | L05, B (descriptive norm; replications mixed) | Under the step 5 total | Real sheets, real counts, stated period and basis | DP-03 High if invented; Medium if the basis is not stated |

## 6. Top changes

| # | Before (quoted) | After | Mechanism | Legitimate only if | Ethics tests |
|---|---|---|---|---|---|
| 1 | "Switch on what you need and set the quantity. The quotation updates as you go." | "Sample quantities are switched on so you can see a quotation straight away. Change them to match your job, or clear the list and start from nothing." **Done.** | L01 default, A; friction first, L32 | The quantities really are sample ones and "Clear list" empties them in one click | Disclosure pass, Reversal pass, Truth pass |
| 2 | The total and "Split across 3 stores: ₱82,390 of materials plus ₱2,520 to get them to site." | Adds "Built from sample store prices. This is not a supplier quotation." **Done.** | Truthful labelling at the point of use; no effect grade | The prices really are generated | Disclosure pass, Reversal pass, Truth pass |
| 3 | Listing rows show "₱245 per bag" with no date | Add price date and source once real data exists | L28 enablement, no effect grade | Dates and sources are real | Disclosure pass, Reversal pass, Truth pass |
| 4 | "Switch on what you need…" | Allow a typed store quote per item | L28 enablement | The typed figure is used unchanged | Disclosure pass, Reversal pass, Truth pass |
| 5 | (nothing) | Measured-result line, once the calibration exists | L05, B | Real, dated, with the basis stated | Cannot tell until the data exists; fails if the figure is invented |

### Hypothesis cards (top 3)

**Change 1**
```
Hypothesis: Because a pre-filled list (L01, A) addresses effort before the first quotation
("Switch on what you need and set the quantity"), labelling it as sample data
(before -> after in the table above) should raise the share of visitors who edit at least one
quantity, for first-time visitors.
Legitimate only if: the quantities really are sample ones and "Clear list" empties them in one click.
Variant: one change against the current version
Guardrails: complaints about confusing numbers, support messages asking whether the figures are real
Decision rule: a lift on the primary metric together with a guardrail breach counts as a failed test.
How to test: To size and read this test, use a conversion-rate-optimisation (A/B testing) skill,
a sample-size tool or your experimentation platform.
Feasibility: At scale, nudge-type changes averaged +1.4 percentage points, an 8.0% relative increase (L21).
Effects that small usually take more than ten thousand visitors per version to detect. On lower traffic,
ship only honest, low-risk changes and claim no lift.
```

**Change 2**
```
Hypothesis: Because the loudest number on screen could be mistaken for a real quotation
("Split across 3 stores: ₱82,390 of materials plus ₱2,520 to get them to site."), and this is a
friction and trust fix (L32, no effect grade), adding "Built from sample store prices. This is not
a supplier quotation." should reduce copies of the quotation that are mistaken for real ones,
for first-time visitors.
Legitimate only if: the prices really are generated.
Variant: one change against the current version
Guardrails: complaints, support messages
Decision rule: a lift on the primary metric together with a guardrail breach counts as a failed test.
How to test: To size and read this test, use a conversion-rate-optimisation (A/B testing) skill,
a sample-size tool or your experimentation platform.
Feasibility: At scale, nudge-type changes averaged +1.4 percentage points, an 8.0% relative increase (L21).
Effects that small usually take more than ten thousand visitors per version to detect. On lower traffic,
ship only honest, low-risk changes and claim no lift.
```

**Change 3**
```
Hypothesis: Because a buyer cannot judge a price without knowing how old it is (framework L28,
no effect grade), showing a date and source beside "₱245 per bag" should raise the share of
quotations that are copied or acted on, for engineers running a real canvass.
Legitimate only if: the dates and sources are real.
Variant: one change against the current version
Guardrails: complaints, support messages
Decision rule: a lift on the primary metric together with a guardrail breach counts as a failed test.
How to test: To size and read this test, use a conversion-rate-optimisation (A/B testing) skill,
a sample-size tool or your experimentation platform.
Feasibility: At scale, nudge-type changes averaged +1.4 percentage points, an 8.0% relative increase (L21).
Effects that small usually take more than ten thousand visitors per version to detect. On lower traffic,
ship only honest, low-risk changes and claim no lift.
```

## 7. Register line

Not legal advice. Rules last read on 2026-10-03; re-check any rule read more than 6 months before today
(they turn stale after 2027-04-03). The register covers US, EU and UK rules only; it does not cover national
rules, and none for the Philippines.

## 8. Assumptions

- The audience is civil engineers and contractors in the Philippines (inferred from the peso currency and the
  brief); no real users or analytics exist yet.
- No billing exists, so "Pro" is a switch and there is no paywall to audit.
- The facts marked "legitimate only if" above are true today; each can be checked in the code.

## 9. Questions

1. Will real prices come from stores listing them, from engineers typing quotes they were given, or both?
2. Who pays for Canvassing: the engineer, the contractor firm, or the stores?
3. Do you want anonymous usage events (pin placed, quotation viewed, quotation copied) so changes 1 to 3 can be measured?
