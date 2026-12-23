# Cluster picker review

Compare the cluster components in Electron 0.9.2 at `dd6e982` with Rune `27b0121` before editing. The scope includes ClusterSelectorModal, QuickClusterSearch, ClusterSelector, ClusterGroup, GroupForm and ClusterItem. Use in-memory context names only.

## Findings before editing

- Quick Find remounts on entering that tab. Selecting its active tab in Electron preserves the query. Rune clears it and queues a reload. The same issue can cause another discovery request on the active Cloud Discovery tab. Switching away from Manage Groups and returning via Cloud Discovery can retain its filter and pending form in Rune.
- Electron opens only groups with members when entering Manage Groups. Rune also opens empty groups and carries collapsed state to the next visit. The first Up and last Down controls look unavailable in Rune but lack the disabled state. The create form scrolls offscreen along with the group list.
- At a viewport width of 900 points or less, Electron stacks the groups and available clusters and scrolls the enclosing body. Rune renders two columns even at the compact test width. The existing 0.16.3 capture also shows the Available clusters count and status dot offset in the wide layout.
- ClusterItem shows the status provider and region when supplied. Virtual clusters display the host name in Manage Groups while Quick Find shows only the short name. Rune uses the same short name and parsed region in both places.
- Filtering by name, alias or group, cached status ranking, two-stage Escape and the five-point pointer threshold already exist. Check input focus and selection after search and cached status changes. Keep disabled contexts unavailable for opening and retain the service guards on all operations.

## Test order

1. Filter Quick Find to one result, then none. Click the active tab and verify the query survives. Enter Manage Groups, search available clusters, open a blank form, cancel and return. Confirm remount restores the full list and clears draft state.
2. Use synthetic groups with and without members. Check fold controls, counts, unavailable order controls and reentry. Test compact and wide geometry and keep the creation field outside the scrollable group list.
3. Exercise status changes and provider and virtual-cluster labels in memory. Confirm alias and group matches preserve full context identities. Compare paired captures with the reference.
4. Exclude real refreshes, authentication, cluster selection, group changes, alias submissions, context toggles, drag drops and imports from the read-only run.

## Drag review

Electron makes the cluster row draggable and highlights the accepting group. Rune only listened on the handle and scanned group rectangles after pointer release. Use Rune's typed in-process payload for the row, cluster name and handle. Bind the gesture to this picker, source assignment and current group list. Recheck the target before dispatch. Exercise highlighting, cancellation, stale assignments and cross-window rejection without submitting a move.

## Refresh and disabled contexts

The first six focused checks passed. A second source pass traced changes in inventory. Both Electron tabs fetch the current list on mount. Rune's Quick Find requested metadata but left the original names in place, and Manage Groups refreshed only aliases and assignments. A deleted group could hide its assigned contexts until the next assignment response. An old cached disabled status could outlive re-enabling a context in another window.

Compare complete inventory snapshots against partial metadata. Check that removed contexts and groups lose pending drafts and click targets. Exercise a disabled-only search, a mixed list, re-enabling through a fresh snapshot and reloading a group against older assignments. Keep disabled names searchable, identify them explicitly and exclude them from activation. Electron's Quick Find includes disabled names while its session loader excludes them. Retain the native activation guard and the explicit Enable control in Manage Groups.

## Changes and observations

- Quick Find keeps the query on active-tab clicks, preserves keyboard navigation while moving the text caret, and resets the selection on text edits. Both picker tabs reconcile the full context list on mount. Partial startup metadata keeps the current list. New snapshots invalidate missing drafts, out-of-range navigation and stale drag targets.
- Manage Groups now uses a compact stacked layout, a group form outside the scrolling list, population-based initial expansion and disabled order controls at the boundaries. Virtual contexts include their host in this view. The inline editors retain the group count or cluster status. Dragging a name, row or handle uses a typed Rune payload and rechecks the context, group and originating picker at drop time.
- The paired staged journey passed all six transitions in Electron at 1440 and Rune at 1440 and 900. With three synthetic contexts, typing `demo-west` matched one and appending `404` matched none. Entering Manage Groups reset the available list to three. Filtering repeated the one and zero results. Quick Find returned with all three choices. The separate group route opened and cancelled the creation form and returned to Quick Find in both Rune sizes.
- I inspected all five staged 2× image pairs. Before the final spacing adjustments, 0.599% to 0.944% of pixels in the 1100 × 720 dialog at (170, 90) differed by more than eight levels in at least one RGBA channel. The largest visible difference was the blue ring on focused Rune inputs. The Electron capture shows the fields without focus styling. Both reference CSS selectors explicitly add the same three-point ring on focus. The implementation retains the focus indication. The comparison also informed adjustments to icon positions, input baselines, heading tracking and empty messages.

## Focused verification

The central release test run passed all seven `manager::picker_tests` cases and both `view::picker::drag::tests` cases. They cover tab remounts, text caret movement, status and alias labels, compact and wide group geometry, disabled-only filtering and Enter, stale inventory and drafts, missing groups, drag hover and Escape, stale drag payloads and cross-window rejection. The in-memory tests used synthetic states without a transport. The result applies only to these nine checks. Rust formatting and whitespace checks passed for the picker changes.

## Remaining checks

Quick Find renders disabled names as unavailable and offers a Manage Groups hint. Electron can still pass a disabled name to its open-tab handler. Rune blocks that action. Rune keeps explicit save and cancel controls for keyboard and pointer access while editing aliases and group names. Locale-sensitive collation, platform tooltip timing, long inventories, screen readers and final screenshot equality remain unverified. No authentication, cloud queries, real kubeconfig enumeration, imports, cluster activation, preference changes, group submissions, alias saves, reorder or completed drag drops were exercised in this review.

## Populated group review

The initial paired fixture had no groups. For the next pass use Engineering with an aliased member and a disabled member, an empty second group and an unassigned sign-in candidate. The reference row in ClusterItem keeps a visible removal control for grouped members, displays the alias actions beside the name, hides the drag handle and remove button while editing, and reduces its height when metadata is replaced by the alias input. The first Rune pass still hid Remove, vertically centered the alias controls and retained the normal row height while editing.

Check fold and expand, member counts, the empty drop target, disabled opening, provider and status labels, edit entry, select-all behavior and Escape. Escape must dismiss the draft without submitting. Keep the final React group editor focused because its blur handler submits even unchanged values. Exclude settings, save, reset, deletion, reordering and actual drops.

The populated reference exposes two members under Engineering, an alias of East lab, the shortened kubeconfig label lab, an AWS region and an 8ms response time. The second row offers Enable and reads Disabled. The unassigned context shows Sign in. The empty group starts closed. Expanding it reveals a dashed drop target. The two editor entries were each the last action of their own Electron journey. All eight Electron steps passed with the offline fixture.

The native checks inspect the order buttons and labels, fold and reopen both groups, verify the disabled row cannot activate through its open button, and cancel typed drafts via Escape. While editing an alias, the status remains visible and the row no longer offers removal or dragging. The reference measures 32 points for this shorter row, leaving the following member 16 points higher. In Rune, Escape clears the corresponding draft and keeps the group picker open.

Both new editor and group-control tests passed in the central 35-test run. All eight group steps passed in Rune at 1440 and 900. Comparing the four staged 2× captures using the same dialog crop and channel threshold as Quick Find gave differences of 0.507% for the populated group, 0.760% for the empty target, 0.674% for the alias input and 0.607% for the group rename input. The staged empty group had a tooltip above its drop target. The last presentation pass limited that tooltip to the group name, adjusted name and count spacing, aligned the metadata line and clipped hover highlighting to the card. The percentages describe the staged captures before those adjustments. The native editors still show explicit save and cancel icons. Selection and focus colors differ between an active Rune text field and the captured Electron window.
