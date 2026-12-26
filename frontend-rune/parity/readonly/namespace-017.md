# Namespace selection in the resource list

Electron on `dd6e982` uses `common/NamespaceSelector.tsx`, `common/ResourceControlsBar.tsx`, `hooks/useResourceListState.ts` and `store/resourceListTabSlice.ts`. Check the 13-Pod fixture locally without any service, context or namespace changes outside memory.

## Findings before the change

- The Electron list starts without a highlighted option. Arrows wrap and skip the current selection. Enter without a highlight closes unchanged. Typing clears the highlight and hover changes it. Rune initialized a shared index to zero, clamped the arrows at each end and defaulted to the first result on edit. Hover did not affect the selection committed by Enter.
- The Electron list anchors below the search field. All namespaces and the divider stay fixed when the choices scroll. Rune offset the field using pane coordinates, showed one scroll area and omitted the divider and open-state caret.
- An existing Electron list keeps its own selection. Replacing an unpinned preview creates a new list with an empty filter. Rune could reuse the old filter, narrowing a new resource kind unexpectedly. Repeating an existing namespace choice also restarted the watch. The item count always used the plural.
- Electron filters its cached objects in memory. Rune uses namespace-specific watches and a local filter for the synthetic fixture. Keep that transport boundary intact while checking equivalent visible rows, fresh list identity and focus.

## Test order

1. Compare both clients on opening the input, typing shop, choosing the option, reopening the filtered list and clearing to All namespaces. Inspect rows and totals independently of sidebar counters.
2. Check Down, Up, Enter, Escape, hover, no matches and keeping an existing selection. Exercise the selected row when it is hidden by a query.
3. Switch resource kinds, preserve pinned list namespaces, open another pane with a different selection and ensure late events cannot redirect a selection. Check both test sizes.
4. Re-run the paired checks and compare the resulting geometry. Verify real namespace watch changes and reconnection separately in an isolated lab.

## Changes

- `src/native/workspace/namespace.rs` anchors the input and dropdown to the active list's own trigger. The initial reference capture revealed that `ResourceList.css` overrides the common menu width. At desktop size the trigger measured about 186 points wide, the dropdown 240 and the option pitch 29.5. The dropdown keeps All namespaces above the scroll viewport. The same geometry applies to a pane with a narrower input.
- The active option is stored by name. A removed row cannot cause Enter to select a different item at its former position. Typing clears the highlight and Escape discards the query. The arrows cycle through the filtered choices and skip the current one. The menu closes unchanged on Enter without a valid target. A no-match search keeps All namespaces available by pointer.
- A same-namespace selection no longer clears inspection, selection or the current watch. Replacing an unpinned preview starts the new resource type with no namespace filter. Existing lists return before the reset. Session decoding continues to restore the saved namespace for each list. The one-row total now uses the singular.
- The synthetic Pod fixture has nine rows in shop, two in platform, one each in kube-system and monitoring and none in default. All namespaces has 13. The list count excludes out-of-scope namespaces while the sidebar continues to show the cluster total.
- Opening the selector binds it to the currently focused tab and watch ID. Refresh, reconnect or focus changes invalidate stale choices. The namespace endpoint must match a live watch. Invalid namespace names are discarded before sorting and deduplication. Restored selections are checked against the same DNS label rules.
- The inventory records the namespace passed to the watch request. A scoped watch ignores snapshots and deltas for other namespaces, even inside batches with no topic. The existing topic comparison stays intact. If the reported snapshot count includes rejected entries, the list remains incomplete. Watches across all namespaces and cluster-level resources keep their existing behavior.

## Test references

`view::namespace::tests` covers keyboard focus, cycling, Enter after hover, Escape, stale option removal, choosing an already-selected namespace, a 100-name virtual list and replacement of a preview next to a pinned list. Existing cases in `tests.rs` and `table_view.rs` cover independent panes, cluster switching, filtering by a cell, clearing checks and recovering from an empty namespace. The paired journey runs the same five header actions in the two clients.

All six namespace tests passed in the isolated 0.17 run. Two covered synthetic watch updates and session restoration. Four exercised the renderer at 1440 × 900 in dark mode and 900 × 560 in light mode. The menu aligned with the trigger and started four points below it. The list scrolled to its last virtual row while All namespaces stayed fixed. Removing that last row before Enter left the original selection intact. The staged Electron fixture and both Rune widths showed 13, 13, 9, 9 and 13 visible rows across the five steps. The six Workloads sidebar badges matched by name at every step. Pods stayed at 13 while shop had nine rows.

The staged captures showed aligned menu and row geometry. The initial native pointer focus ring and divider contrast were adjusted after that comparison. Foreground desktop focus, keyboard accessibility tools and real service recovery still need independent evidence.

## Reopening the filtered picker

A follow-up isolated Electron probe recorded mouse, input focus and Enter events in three runs. Each run opened the input, typed shop, selected the only filtered row and reopened the picker. In both the direct-click and explicit mouse-move runs the pointer was over the input at (475, 99). No option was hovered. The input retained focus, shop was checked, and default was highlighted. Enter selected default and showed zero rows. In the third run, moving to platform at (502, 266) before Enter selected platform and showed two rows. All 12 clicks reached their specified controls and the fixture rejected no side effects.

The pointer selection handler now retains the former filtered row position when the query clears. It resolves that position to a name immediately and restores it only for the same focused trigger and watch. A blur or a refresh discards it. The native reopen test covers these two guards and the two Enter outcomes at both window sizes.
