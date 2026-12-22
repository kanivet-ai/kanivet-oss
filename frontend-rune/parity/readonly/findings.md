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

## Inspector overflow reproduction

Before the follow-up, opening More on the checkout Pod put a titled dialog to the right of the trigger. Electron places the menu below the trigger and offers Delete, Compare, Explain this YAML, Optimize resources and Fix with AI. Rune lacked the last three drafts and had four additional tools in this location. Preserve access to those tools while comparing the first five actions. Compare exact prompt text and resource identity across renderers. Only the composer may open. A message submission, CLI launch or external request is a failure.

The first two actions create unsent prompts. The first attempt to verify Fix as a third composer failed. The reference actually opens a distinct chooser. Test that the exact resource appears in each prompt, review attachments, switch the fix mode in both directions and cancel. Check that the selected resource and cluster survive opening the chooser and that cancellation clears the fix request. The native chooser can prepare an unsent proposal, with no repository selection, agent patch dry-run or approval. These remain functional gaps. The additional native shortcuts still appear below a separator.

## 0.11 pass at d1089ef

The upstream manual-login change made a saved context different from a signed-in context. Surface the cached status on restoration, show the reconnect action, and distinguish disabled rows without initiating login. [Reconnect notes](reconnect.md) cover the remaining lab checks.

The Mac replay verified 1,618 native transitions over 197 routes and two layouts, with 14 further clicks lacking an observable outcome and six disabled checks. 39 specific tests passed. Electron verified 173 outcomes in 23 journeys. The suites differ in scope. A matching key on two screens does not establish parity.

The packaged 0.11 build and Electron produced 22 corresponding screenshots at 2880 × 1800. None matched exactly. The share of pixels with a channel difference above eight dropped from 24.67% to 3.38% for the shortcuts dialog. Correcting the inspector menu reduced the same measure from 4.20% to 3.76%. The largest remaining differences were the two fix modes (6.28% and 6.20%) and attachment review (5.35%). Small controls can be functionally wrong with little effect on a full-window metric.

## 0.11 backlog before the [continuation](continuation.md)

1. Reconcile the 67 missing, 168 partially implemented and 30 unverified Electron source files in the component review. The other 15 are support files. Start with the controls reachable from the default inspector, the resource table and the cluster selector. Keep the 1,697 source interaction sites separate from actual pointer outcomes. Some sites are conditionally rendered or share a single control.
2. Add meaningful preconditions for comparison jumps, repeated selections, the current detail tab and the logo. Verify the prediction for each route, including intended no-ops. Pair the same cases across clients, including empty and failed reads, recovery and restoration. Cover the remaining extension, provider and access routes.
3. Match the chat and comparison panels, keyboard binding editor and remaining inspector controls. Validate compact and full widths in both themes and verify scrolling, focus, shortcuts and text rendering. Repeat on Windows and with software rendering.
4. Keep credential, preference and write paths out of the replay. Use synthetic services first. Live authentication, real watches and recovery need a separate disposable lab run with a pinned context and explicit identity check. Never use production.
