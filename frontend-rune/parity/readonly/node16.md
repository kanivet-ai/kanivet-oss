# Node operations review at d1089ef

## Reproduction before work

Open a Node from a synthetic list, then open More actions. The native menu has generic editing and deletion, but no Drain Node or Taint Node. Taints appear in list columns only. No native result view explains which Pods left a node and which could not be evicted.

Electron's ResourceList starts drain with Ignore DaemonSets on, emptyDir deletion off and a 30-second grace period. DrainDialog displays a 0–3600 range. ResourceListDialogs always passes force as false and the API does not send a force option. TaintDialog requires a key, accepts an optional value and offers NoSchedule, PreferNoSchedule and NoExecute. DrainResultsDialog groups successful, skipped and failed Pods with reasons and an empty state.

## Safety and verification plan

Keep Force visibly disabled and label its lack of support. Validate the Node identity at selection, review and submission. Only allow cluster-scoped v1 Nodes. Use the existing per-context Kubernetes client and RBAC. Require a reviewed plan, dry-run validation, explicit confirmation, immutable Node UID and resourceVersion, and Pod UID and resourceVersion preconditions. Preserve the kube-system, DaemonSet and emptyDir exclusions. Deliberately use budget-aware Kubernetes evictions instead of upstream name-only Pod deletion. No fallback to forced deletion.

Use in-memory fixture objects and pure request planning. Check pointer clicks, invalid options and disabled submissions, review cancellation, results and stale targets. No live access, backend operations, terminal, writes or clipboard interactions during this replay.

## Implementation and intentional differences

- A right-click binds Drain, Cordon, Uncordon, Taint and Edit to the clicked Node's current watcher, name and UID. The four lifecycle actions are also available under More. An inactive list, changed resource version, context switch, disabled cluster, demonstration mode or disconnected runtime prevents submission.
- Review validates the exact draft through the current Kubernetes client. The server requires explicit drain options, rejects unknown input, checks the current Node, performs dry-run validation, and issues a single-use two-minute review for the exact command and eligible Pod identities. Commit checks the target and eligible Pod set again. Resource version churn can invalidate a review.
- This differs from Electron's name-only deletes. Native evictions honor disruption budgets, include both Pod UID and resourceVersion preconditions and never fall back to deletion. System, mirror and already terminating Pods stay out of the plan. A zero-second grace period and local data removal have explicit warnings. Taint updates match key and effect together so an unrelated effect with the same key survives.
- Drain outcomes distinguish accepted evictions, skips and failures. Acceptance does not guarantee termination has finished. The Node can remain cordoned after an interrupted or partially failed drain. Check the Node and Pods before retrying. This replay does not validate live RBAC, admission, network latency or mutation outcomes.

## Replay results

All six `actions::node_actions::tests` passed with a disconnected Rune fixture. They exercised Node menu targeting, drain controls and validation, taint effects and key/value validation, disabled and pending states, replacement rejection, cancellation, and empty and partial outcomes. No submit control was clicked. All three pure Go cases (`TestNodeReviewScope`, `TestNodePodEligibility`, `TestNodeTaintPreservation`) passed under the same network and process restrictions. The native backend was compiled offline and never run.
