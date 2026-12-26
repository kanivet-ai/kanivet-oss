# Path checker port selection

## Reference and gaps

Electron `dd6e982` uses `PathChecker.tsx`, `Combobox.tsx`, `AnchoredPopover.tsx`, `Network.css` and `primitives.css`. Rune had a free-text Port field, a single-port default and an Enter action. It lacked suggestions, matching port names, keyboard navigation, numeric input filtering and destination port chips.

## Implementation and verification plan

1. Read the selected destination from the current target list by kind, namespace and name. Match its declared ports and optional names by array position. Show every declared port after a pick and only matching rows after typing.
2. Keep the 84 × 28 input editable. Filter to five ASCII digits and preserve free input. Enter selects an active suggestion, or starts an eligible snapshot evaluation if there is no active suggestion. Verify Escape, blur, pointer selection, scrolling and arrow boundaries.
3. Render a wrapped group of named chips for multiple destination ports. Clear stale results and probe reviews on selection, endpoint change or editing. Exercise a handoff from multiple ports to one port and to an IP.
4. Use only a synthetic Rune runtime without a service connection, then compare the paired read-only journey. Never run the live probe.

## Changes and observations

The Port field now opens a scrollable list with the destination's port numbers and names. The 140-point requested menu width is subject to the 180-point minimum in the shared menu stylesheet. Selection keeps the field focused. Options use keys `net-port-option-{index}` in filtered order. The `net-port-chip-{index}` buttons use the full destination list. Both handlers revalidate the destination, context and selected option before applying it. Changing a destination with the same kind and name follows Electron's port-retention rule. A single port always sets the default, and clearing or changing endpoints invalidates the previous result, hops and probe review.

All eleven steps of the `ports` journey passed at both native widths. Each captured network state matched Electron, including auth to checkout, the 9090 metrics chip, the two open options, 8080 http by pointer, reversing endpoints and clearing each side. The synthetic runtime tests cover pointer and keyboard focus, clamped navigation, unselected Enter, Escape, filtering, named and unnamed ports, stale menu callbacks and endpoint changes. They use no connected transport.

The first dark `ports.options` and `ports.metrics` comparisons showed the chip group one physical pixel high at 2× and the port field and menu two pixels left. The group widths, option values, names and control colors matched. Follow-up changes adjust shared form caption height, button width and field text inset. The blinking insertion caret can differ between captures.
