# Inspector History audit at dd6e982

## Findings before work

Open a resource and click History. Native previously launched the separate Changes panel. Overview could only unfold Metadata. The linked inspector omitted the switch, and unsupported resources showed controls. The palette lacked the resource history command.

Electron's components/changes/InspectorViewSwitch.tsx excludes Event, events, CustomResourceDefinition and APIResourceDefinition. It resets on a UID change. ResourceHistory.tsx replaces only the inspector body, groups entries by day and filters All, Revisions, Edits or Events. It reads on mount, generation changes and explicit Refresh. A resourceVersion-only change should leave the timeline in place. RevisionDiff.tsx defaults to the next older snapshot from the same source, supports arbitrary baselines or no baseline, and toggles side-by-side and unified layouts. The current native Changes feature already implements the revision comparison model, so the inspector can reuse that logic with its own local state.

The Pod inspector has one-click inline port actions and a port-forward manager shortcut. Neither opens the generic local/remote port form. The generic form needs a secondary inspector entry point to accompany removal of its menu duplicate.

## Plan

1. Preserve the resource header and actions. Share the segmented switch between direct and linked inspection while keeping cluster Changes independent.
2. Scope in-memory history and snapshot reads to the active inspector. Drop stale results on resource or cluster changes and never serialize response bodies. Use existing read-only API paths.
3. Exercise pointer controls, palette routing, conditional visibility, retries, old requests, revision comparisons and the unsubmitted forward form using the disconnected sandbox only. No live service, writes, clipboard, external provider or real cluster access.

## Native implementation

- `inspector_view.rs` and `view.rs` retain the inspector title and actions while `history` and `overview-mode` switch the scrollable body. Overview leaves existing disclosure state intact. Unsupported kinds, unresolved identities and loading details do not offer the switch.
- `commands.rs` routes “show resource history” to this inspector and “open changes feed” to the full feed. The previous action that converted an Actions panel into a Changes panel was removed.
- `inspector_history.rs`, `inspector_reads.rs` and `inspection.rs` own temporary state, match read results to the inspected cluster, API version, kind, namespace, name, UID and active operation, and refresh after generation changes. `changes_state.rs` and `changes.rs` share source labels, day grouping, default baseline and snapshot validation with the standalone feed.
- `inspector_history_view.rs` renders grouped entries, filters, source names, partial warnings, retries, selected and baseline badges, revision fields, origin links and a read-only Rune comparison. The AI action prepares an unsent draft with the resource reference, title, source, actor, summary and field names. It excludes snapshot bodies and field values. Secret history discards snapshots, diffs and revision tokens, and offers no draft button.
- `inspect-group-ports` is open by default for Pods. Scroll to `open-forward` and click it to review the local and remote port fields. Cancel via `panel-close`. Starting forwarding and all service calls are outside the test scope.

## Synthetic checks

All cases are in `view::inspector_view::inspector_history_view::tests`.

| Case | Checks |
| --- | --- |
| `inspector_palette_visibility_and_overview` | Unsupported kinds, palette pointer routing, filter empty state, overview preserving folds, draft only |
| `inspector_timeline_revision_baselines` | Filters, warnings, default older revision, manual/no baseline, both layouts, refresh preserving selection by ID |
| `inspector_history_generation_and_late_reads` | Wrong cluster, retry, generation refresh, resourceVersion-only change, replacement UID and late reads |
| `inspector_snapshot_retry_and_stale_target` | Deferred GET, rapid target changes, rejected snapshot ID, retry and no saved body |
| `inspector_linked_origin_and_secret_projection` | Origin drilldown, new object resetting to Overview, empty timeline, Secret metadata only |
| `pod_forward_form_open_and_cancel` | Ports group, remote default, local entry, cancel without submission |

## Limits

The [0.15 replay](status-015.md) compares History, Revisions and Events at full width. Revision diffs and linked origins still need separate visual comparisons. Dates use the current native Changes formatter and UTC day buckets. The inspector paginates at 60 entries and uses the native Rune diff editor. Linked origins use supported Kubernetes inspector references. Projection guards intentionally limit Secret history and draft context. The integration assertion in `integration.rs` was updated to wait on the inspector read token, but the live integration suite was not run. No provider, cluster, forwarding operation, clipboard or mutation was exercised.

## Results and control keys

The locked offline workspace and test-target compilation passed. The isolated run passed all 11 reviewed cases, comprising six new controls and state tests plus five existing inspector and Changes regressions. Local output is in `target/readonly/testrunhist20d.log`.

| Surface | Native control keys |
| --- | --- |
| Inspector | `history`, `overview-mode`, `inspector-history` (body) |
| Timeline | `history-filter-all`, `history-filter-revisions`, `history-filter-edits`, `history-filter-events`, `history-refresh`, `history-more`, `history-retry` |
| Entry actions | `history-entry-{n}`, `history-origin-{n}`, `history-ask-{n}` |
| Comparison | `history-baseline`, `history-choose-{n}`, `history-none`, `history-split`, `history-unified`, `history-revision-retry` |
| Pod ports | `inspect-group-ports`, `open-forward`, `local-port`, `panel-close` |

Entry indices refer to the unfiltered data. Only snapshot-backed rows offer revision selection. The fixture uses no backend. Detached response tests intentionally invoke the inspector reply dispatcher directly so unrelated sidebar refreshes cannot enter the assertion channel.
