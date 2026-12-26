# FinOps and Rightsizing read-only audit

Compared with Electron at d1089ef. The existing generic report shows a single cost label and expands raw JSON. The shared Go handler returns arrays directly under `data` for pod and workload costs. The native view treats those arrays as objects, so real rows disappear. The sizing view also defaults to seven days while Electron uses fourteen days. Opening the only generic workload row cannot request evidence. A computing response has no progress or refresh path.

## Checks to add before shipping

1. Exercise pricing gaps, health badges, allocation, idle cost, virtual-cluster sharing and stale pod warnings with synthetic summaries. Compare the first five namespaces plus other namespaces and keep idle and control plane outside filtered totals.
2. Check nested namespace search, no requests, usage thresholds, cost bounds and unpriced rows. Check a pod or workload array returned by the real handler contract. Follow a row to its cost details and its HPA bounds.
3. Preserve the active sizing profile and range across report reads. Verify compound facets, dismissals, urgency and resource cut order, grouping, zero matches and clear. Cover disabled history, computing and stale reports.
4. Open evidence while preserving the original list. Reject replies for any other namespace, workload, virtual namespace or cluster. Verify candidate requests, charts with gaps, findings and explanatory notes using fixtures only. Cancel and discard a late reply. No clipboard access, external agents, mutation, saving or live reads in the tests.
5. Confirm the full and compact layouts and measure polling in a lab before declaring parity.

## Results

All seven selected Rust tests passed in a local release binary. The replay used an isolated home, absent kubeconfig, blocked network and blocked subprocesses. No cloud API or cluster was used.

- `dashboard_and_array_routes`, `nested_usage_and_prices` and `loading_and_history_states` cover response shapes, expanding costs, usage and price filters, loading and unavailable history. They also verify instance group sort, average requested CPU, mixed spot and missing prices, and hidden host-node navigation on shared virtual clusters.
- `sizing_compound_filters` and `sizing_clicks_and_preserved_evidence` cover combining filters, group behavior and returning from evidence without replacing the table.
- `evidence_scope_and_late_reply` and `estimate_and_gaps` cover identity checks, cancellation, estimates and gaps in hourly samples.

The dashboard, workload and pod rows now read their own response shapes. The sizing report defaults to 14 days. The evidence view uses a separate request. Polling, sizing evidence and inspector links still need a connected lab check. FinOps CPU fields are formatted as millicores and sizing history as whole cores. In-memory filters, grouped node rows, hourly charts, step controls and refresh behavior need a pixel and interaction comparison. The tests do not establish parity for saved preferences, dismissal writes, clipboard exports, combined sizing savings, streamed cost updates or shared caches.
