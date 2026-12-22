# Paired continuous journeys

The initial replay reset the app for each independent button check. That can miss state that leaks from one action to the next. The paired run keeps the same runtime for every step of a journey. It starts fresh once per journey and layout.

The ordered actions are pinned in `journeys.json` and compiled into the Rust tests. They are never read from a runtime capture. Only the sandbox runner invokes the sequence. Clicking a control must hit the reviewed target, produce its declared effect and change the observation relative to the previous step. An absent control blocks all later steps on that route. IDs, starting scenes and order must agree with the reference before the report can be assembled.

The reference is 1440 × 900. Rune runs at 1440 × 900 and 900 × 560. At the smaller width the initial replay could not find the topology Minimap button. Both clients move it under Filters when the pane is narrower than 720 pixels. The compact replay opens Filters, checks Minimap on and off and dismisses Filters before continuing.

## What the comparison can prove

- The sorting journey verifies all seven column names and both directions, including reversing an existing sort.
- The Logs journey checks the counts after each level filter and reset, typed search text, forward and backward wraparound, case and regular-expression changes, filtering and resuming follow mode.
- The paths use the same search terms for checkout and cart. The initial Rune replay used a separate search field. [The updated picker](network19.md) opens the input at the selected field. Both selections are checked by name before checking the verdict. The last two interactions change a checkbox in the review and cancel. No probe runs.
- The draft steps check the initial prompt strings without submitting them. Compare runs against in-memory content. Changes to menus and inspector folds have explicit state checks.

## Where the measurements differ

A matching outcome alone cannot certify interaction parity. In 0.14.1 Rune opened History as a Changes panel. Closing it returned to the inspector. [Version 0.15](history20.md) switches the inspector body in place. The More menu and topology filter had separate dismissal controls in this earlier replay. The compact topology replay takes the menu route. A source badge, option count or DOM attribute in Electron may correspond to a native selection, key, counter or state property. Compare the individual assertions in the generated `journeys.csv`. The Electron desktop capture is reused as the reference for the compact run.

## Screenshot provenance

An early run skipped the screenshot after `path.check`. The comparison could reuse a file from an older run. The Electron recorder now captures that step, waits for fonts and two paint opportunities, and records the image path and SHA-256 digest on the action. The native replay checks that record before comparing the images. Report generation verifies the action and all three image digests again.

We repeated the 25 Electron journeys in two fresh profiles. All 189 action results agreed. Of the 27 screenshots, 23 matched byte for byte. `network.open`, `draft-fix.prompt`, `draft-fix.ask` and `topology.open` differed between runs. The comparison uses the first capture for every pair. Treat changes on these four screens as provisional until the variable regions have been isolated. All 27 Rune screenshots matched on the second capture.
