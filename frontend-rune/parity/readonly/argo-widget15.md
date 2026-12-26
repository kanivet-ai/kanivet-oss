# Argo CD overview widget

Electron d1089ef has a dashboard card linking to Apps Overview and directly to the top five unhealthy applications. Rune has an application list and details, but no dashboard card. The existing read-only workspace projection returns sync, health, operation and timestamp fields. It also supplies the UID needed by the native detail read.

## Planned checks

1. Match the counts, bar segments, 24-hour boundary and attention ranking from the Go summary. Hide the widget on missing installations or failed initial reads.
2. While the overview is active, reuse the existing application inventory query every 15 seconds. Keep the last populated summary on a transient empty or failed response. Discard replies when changing clusters or leaving the page.
3. Exercise list and detail navigation in a synthetic runtime. Validate namespace, name and UID. Use only a local in-memory channel to inspect read requests. No Argo server, Kubernetes credentials, operations or production contexts.

## Application row follow-up

Electron opens a four-action context menu for a single row. Native Apps Overview exposes bulk review only. The row also hides remote target names in a tooltip, replaces sync status while an operation runs and leaves an empty project blank. Add the target label, preserve sync status during operations and route context actions to reviews scoped to the clicked UID and resource version. Exercise the secondary pointer path, dismissal, changed identities and Open using only demo rows.

## Results

Seven new release tests and three existing regression tests passed with a temporary home, absent kubeconfig, blocked network and blocked subprocesses.

- `totals_and_attention_match_service` checks the 24-hour boundary, missing status, health ranking, five-row limit and projection of presentation fields.
- `dashboard_links_and_empty_installation` opens Apps Overview and an unhealthy application, returns to the list and checks the healthy and absent states.
- `overview_reads_are_scoped_and_late_results_dropped` inspects the read-only request path via a local channel, keeps a populated summary on a transient empty read and rejects replacement identities and stale replies.
- `context_preserves_selection_and_rejects_replaced_rows` uses Rune secondary pointer events, opens and cancels Sync, Sync and prune and Refresh reviews, checks each targets only the clicked row, rejects a changed resource version, then opens the app.

The widget uses the existing projected Argo application list every 15 seconds on the active overview. It keeps counts and the top five identities and labels in the panel. This avoids separate detection and stats requests. The request size and refresh cost on a large installation need a lab check. Exact appearance, cross-panel pin restoration, persisted filters and operation animation still need comparison. No Argo operation was dispatched.

## Navigation follow-up

Native single-click originally replaced the list with a full-width detail, so a second click could not reach the same row. Electron previews on single click and pins on double-click or Enter. Preserve the list while previewing, keep pinned identifiers within the active Apps Overview panel and verify row keyboard movement skips collapsed groups. Keep text typed into search out of shortcut handling. Exercise review-and-cancel only for the S and R shortcuts.

- `double_click_preserves_pinned_application` sends two pointer clicks at the same row coordinates. It checks preview on the first click and pinning on the second, opens another row, returns to the pinned application and closes its tab.
- `keyboard_selection_search_and_review_scope` exercises J, K, Up, Down, Space, Enter, slash, S and R. It checks that selected rows take precedence, collapsed groups are excluded, review cancellation works and typing in search never triggers a review.

Pins are scoped to one Apps Overview panel and carry the cluster, namespace, name, UID and resource version. A fresh list drops pins after a UID change. The list shares the preview area until a detail tab is selected. Compact and large-screen measurements still require visual comparison. Sync and Refresh both require explicit confirmation in the native client.

## Integration regression

The first split layout allowed intrinsic table sizing to interfere with detail controls. The application list can now shrink to its available width and both columns explicitly fill the preview height. The details reserve 444 points in the side-by-side layout.

`preview_and_full_width_tabs_accept_pointer` verifies that the Back, Sync, Refresh, Hard Refresh and five tab centers each hit the expected interactive control in both preview and full view. It also opens Topology with the pointer. The check runs at 1440 × 900 and 900 × 560. Both existing topology tests and the application list selection test passed in the same isolated ten-test run.
