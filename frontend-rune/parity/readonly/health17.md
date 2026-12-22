# Health and cost component review

Reference is Electron dd6e982, specifically HealthParts.tsx, HealthSummaryCard.tsx, AuditPage.tsx, CISView.tsx and CostBadge.tsx.

## Observed gaps and plan

- In Issues, look at the collapsed reference, then expand a group with two affected pods and multiple containers. Rune uses text and repeats investigation buttons. Electron supports direct links, a member and container choice, restart comparison, logs, inspection, investigation and reviewable AI drafts. Preserve the existing case buttons and guard navigation against a changed target or cluster.
- Open an empty Issues or Audit snapshot and filter a populated report down to zero matches. Match Electron's title, secondary text and recovery actions.
- Compare Overview, Audit and CIS scores. Replace plain score text with labelled circular indicators using the same thresholds and dimensions.
- Check cost breakdown and history data availability against the Electron widgets. Render only where there is supporting data. Keep estimates clearly labelled.

## Validation plan

Use synthetic in-memory workspaces for a scoped offline test run. Exercise links, selections, disclosures, empty-state recovery and read-only handoffs. No live clients, external agents, terminal actions or persistence.

## Implementation

- `src/native/workspace/health_parts.rs` draws labelled Rune canvas paths for Audit, Overview and CIS scores, including category, namespace and section rows. It supplies the common empty-state view, resource links and issue actions.
- `reports.rs`, `health.rs` and `health_cis.rs` wire separate disclosure and reference targets, filter recovery, score views, restart comparisons, container choices, Ready sibling navigation, Inspect, Logs and the in-session investigation shelf. The group review works without choosing a member. Prepare fix requires one occurrence with no group.
- `health_state.rs` tracks the selected container and correlates a pending log lookup. A live click requests the single resource by GET. Responses must still match the active cluster, disclosed issue, target, container and any known UID. Only the matching object can open its stream.
- `cost_finops.rs` now renders `cost_visuals.rs` inside expanded Pod and workload details. The estimated 70% CPU and 30% memory split follows Electron's CostAnalysisTab. Hover text shows the amounts. Unknown, unpriced and zero totals are omitted. The 60 × 20 sparkline requires at least two valid points. Electron exports this widget without a caller, and the standard backend supplies no history. A synthetic datapoints array exercises this path.

## Limits

Investigations retain the existing session scope. They do not persist across launches. Inspect uses the native linked inspector. The selected container goes to the investigation, log stream and draft, without adding an inspector banner. AI opens a reviewable draft with validated identifiers, counts, reason and a bounded affected list. Raw event messages and hints are excluded. Clipboard copy and live reads were left unexercised. These checks cover behavior, not a rendered pixel comparison or live cluster validation.


## Scoped evidence

13 tests passed in the isolated release binary with temporary HOME, no sender, denied network and denied process forks. Log is `target/readonly/health17-test.log`. The six new cases use the `view::panels::reports::` prefix.

| Test suffix | Covered interaction |
| --- | --- |
| `health::parts::tests::choose_compare_and_remember` | Select member and container, compare restarts, then save an in-memory case |
| `health::parts::tests::group_draft_peer_and_inspection` | Review a group's unsent context, inspect the member and navigate to the correct peer |
| `health::parts::tests::logs_preserve_target_and_reject_stale_identity` | Follow the chosen Pod and container, reject stale UID and unrelated cluster |
| `health::parts::tests::references_and_drafts` | Direct resource link, selective context, guarded single-object fix draft |
| `health::parts::tests::score_ring_and_empty_recovery` | Clear a filter, navigate to Audit and render real score fields and empty state |
| `cost::tests::breakdown_and_trend_require_cost_data` | Expand a priced Pod, render valid points, omit missing prices and broken series |

Seven existing tests also passed across Issues, Overview, CIS, investigation recovery, FinOps routing and price calculations.
