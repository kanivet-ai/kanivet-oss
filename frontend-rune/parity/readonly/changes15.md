# Changes and incident timeline

## Findings before implementation

Compared Electron `d1089ef` with the current native report renderer. Changes and Incidents each use generic rows that expand a text description. Selecting a historical revision never opens a comparison, the history request fixes the API version to `v1`, and incident records never show related changes. The generic count discards the server summary. Timeline requests include routine events by default and have no severity, time window or cursor controls.

Electron `ResourceHistory` selects the next older snapshot from the same source, supports explicit comparison or showing one revision, and groups rows by day. `RevisionDiff` reads missing snapshots on demand and exposes split or unified YAML with up to 12 field changes. `IncidentTimelineSummary` shows pre-filter record counts, while `IncidentRelatedChanges` resolves marker IDs in order, displays four rows plus overflow and labels the correlation as uncertain. Helm release markers have no resource link.

## Plan

Use existing cluster-scoped GET routes for history, feed, snapshot and timeline. Keep all comparison data in the current panel. Test baseline selection, deferred snapshots, stale or mismatched identities, changing layout, navigation to supported resources, summary, marker ordering, filter and pagination behavior with generated values. No live event listener, service, provider or real workspace data will be used.

## Implementation

- `changes_state.rs` handles history queries, selected revision and baseline, serial snapshot reads and response identity checks. Feed entries link to their individual history. The data and diff disappear when the panel closes.
- `changes.rs` displays grouped history, source labels, current and baseline indicators, revision choices, field changes and Rune's read-only split or unified diff.
- `changes_incidents.rs` shows summary counts, group totals, warnings, frozen windows, server-side filters, cursors, event cards and links. Timeline reads first fetch events, then enrich the same window with related changes. A failed second pass preserves the events and displays a warning. A rolling window becomes eligible for refresh every 30 seconds while the live panel is open. A frozen window, cursor, pending response or open selection menu suspends refresh. No polling occurs in the demo.
- Report rendering and panel response routing use small hooks in `reports.rs`, `actions.rs` and `panels.rs`. The investigation shortcut applies the selected namespace in the timeline. Both features reuse the same UTC query formatter.

## Boundaries

This pass uses the existing GET routes. Opening the live timeline starts Kanivet's event listener, so live operation is deliberately outside this sandbox run. The native comparison uses Rune’s diff viewer. Timestamps use UTC, search is explicitly submitted, kind and namespace options come from returned rows, and unsupported inspector targets remain plain text. Show more reveals 60 additional rows from the loaded result. The AI investigation action, exact screenshot matching, service timing and visibility of live cluster data have not been verified.

## Verification

`cargo check --offline --locked --tests --bin kanivet-workspace` succeeded. The isolated release build ran eight exact synthetic tests in the macOS sandbox with process spawning and network denied. All eight passed. The test modules cover history API versions and baseline selection, scoped and cached snapshots, polling suspension, partial responses, feed navigation, revision controls, incident count cards, linked markers and cursor navigation. Tests invoked the polling method directly without connecting to a service.
