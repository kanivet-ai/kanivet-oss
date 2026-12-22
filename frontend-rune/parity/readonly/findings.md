# Initial native pointer pass

The initial 95 routes produced 960 cases across two layouts against the synthetic desktop. There were 480 verified transitions, 411 observations pending a specific assertion, 54 mismatches, two outcomes already present and 13 inaccessible controls. These counts describe the first exploratory run, not the current release.

## Product defects to correct

1. Twenty-five sidebar entries (23 distinct resource types and two repeated under Cluster) open the API catalog instead of activating the list in the current pane. The quick path knows only 11 kinds. A separate catalog loses list selection, watch state, split navigation, sorting and history. Exercise every built-in kind, including autoscaling/v2 and cluster-wide requests with no namespace. Never treat a generic record as a Deployment or store Secret contents in a table cell.
2. Pods → Deployments → Back stays on Deployments. Forward already has its expected result before activation. A single physical click goes through both the drag completion and ordinary press paths. Verify one history entry per transition and preserve split and row history.
3. At 900×560 several topology controls and an Argo column are unavailable at their standard positions. Check the pointer hit after layout and list the remaining inaccessible states separately.
4. See [inspector](inspector.md) and [terminal](terminal.md) for missing access and terminal search behavior. Do not send terminal input or run a command to test search.

## Audit corrections

- The YAML banner's dismiss button hides the banner. Test the separate close-tab action for leaving the editor.
- Namespace choices are labeled “All namespaces” and “default”. The list has no cancel key. The portal form uses the add-portal toggle. Do not activate login or submit.
- A reselected default, focused header or changed screenshot alone cannot prove an operation. Add a precondition with a different value when testing reset actions. Preserve unresolved observations in the report.
- A passing native test verifies its named transition only. It does not certify pixels, live requests, arbitrary data, or matching behavior across the two clients.

## Second pass

- Electron changes the sort indicator in both directions for Containers. In Rune the header receives focus and performs no sort. Add a sortable container field and include its value in session restore. The fixture has identical containers, so a separate unequal-row test is required.
- The compact topology toolbar relocates controls into its menu. Follow that path and use the panel close button for the undocked editor. Nodes start hidden in the topology filter. Assert membership of the toggled layer while preserving that default.
- In the compact window the Helm list omits two headers and Argo omits four. Keep the table wider than the viewport and scroll the header and rows together. The Node table already scrolls. Its center lies outside the pane, so test visible points with the same hit check.
- Closing a pinned inspector clears the selection. Its pane ID can remain unchanged. The Argo overview uses an empty section ID.

## Linked and direct navigation

The first inspector patch covered opening a role through its service account. Selecting the same role as a table row still used the generic inspector. Use the same rule and subject views in both routes. Verify version, namespace, name and UID before reading a permission matrix. Include the UID in the response identity so a replacement at the same name cannot reuse the previous object's grants.

The shortcuts dialog exposes static hints. Electron also filters by shortcut and description and has a clear control. Add a search field and empty state for the available bindings. Editing bindings remains a separate preference workflow.

## Expanded traversal

Reset filters in an empty topology graph was covered by the transparent pan surface in both layouts. Omit the pan surface when no cards can be moved. Use Fit before pressing the last card of the full graph in the smaller window. The offline fixture has no Crossplane or virtual cluster installation. Those two rows looked dimmed but exposed enabled button semantics. Set their disabled state explicitly and check it without sending a click.

## Visual replay

Adding Shortcuts to the visual sample exposed the largest drift. The first searchable Rune dialog had 24.67% of pixels differing by more than eight channel levels across the full frame. It was too short, positioned too high in the compact layout, and omitted the grouped key caps and tree bindings. Match the reference sheet bounds and group sizes, filter by section as well as command, and support slash while navigating the tree. Leave editing and resetting key bindings out of the read-only run.

## Recheck at d1089ef

The upstream manual-login change made a saved context different from a signed-in context. Surface the cached status on restoration, show the reconnect action, and distinguish disabled rows without initiating login. [Reconnect notes](reconnect.md) cover the remaining lab checks.

The Mac replay verified 1,600 native transitions over 194 routes and two layouts, with 14 further clicks lacking an observable outcome and four disabled checks. 38 specific tests passed. Electron verified 162 outcomes in 20 journeys. The suites differ in scope. A matching key on two screens does not establish parity.

The packaged 0.11 build and Electron produced 18 corresponding screenshots at 2880 × 1800. None matched exactly. The share of pixels with a channel difference above eight dropped from 24.67% to 3.48% for the shortcuts dialog. The largest remaining differences by that measure were the chat review panel (5.35%), comparison (4.51%) and inspector overflow (4.20%). Inspect the menu behavior first. Small controls can be functionally wrong with little effect on a full-window metric.

Next, match the inspector menu actions and placement, and add assertions for the current detail tab, comparison jumps, repeated selections and logo. Align the chat and comparison panels, cover keyboard rebinding and reset in a separate preference test, and expand paired journeys to the remaining components. Keep live provider, authentication and watch recovery validation separate from this replay. No production cluster is eligible for testing.

## Inspector overflow reproduction

Opening More on the checkout Pod puts a titled dialog to the right of the trigger. Electron places the menu below the trigger and offers Delete, Compare, Explain this YAML, Optimize resources and Fix with AI. Rune lacks the last three drafts and has four additional tools in this location. Preserve access to those tools while comparing the first five actions. Compare exact prompt text and resource identity across renderers. Only the composer may open. A message submission, CLI launch or external request is a failure.
