# Topology and dashboard audit · dd6e982

## Findings before changes

- In a synthetic namespace, create an owner with two or more Pods and several configuration or policy edges. Native `graph.rs::canvas` ranks all nodes individually, even in namespace mode. Electron `components/topology/{graphModel,appModel,layout}.ts` combines sibling Pods, summarizes their health worst first, and groups namespace resources into application lanes.
- In Electron `TopologyCanvas.tsx` connected ConfigMaps, Secrets, service accounts, PVCs, HPAs, disruption budgets and policies are compact chips below the top visible workload. With five or more dependencies, row four gives the hidden count. Selecting it opens the workload summary. Rune currently displays each dependency as a standalone card.
- The native summary treats every selection as a real Kubernetes object. A derived Pod group needs its own summary, member selection and ungroup action. It must never be treated as a real resource address. Preserve existing identity checks, namespace history, pan and zoom.
- `ClusterDashboard.tsx` uses cloud-specific header icons and a generic cluster fallback. Native overview only has counts and cluster information.
- Plan to exercise these interactions and regressions with synthetic sandbox fixtures only. No cluster calls, kubeconfig access or changes to remote resources.

## Implemented

- `topology_layout.rs::layout` derives a per-render model from filtered topology objects. A visible controller with at least two visible children gets a grouped Pod card, excluding a focused Pod. A single ReplicaSet folds into its Deployment in application mode. Duplicate edges collapse and a direct Service selector is suppressed when its exposed controller already represents that path.
- `health_bar` uses error, warning, unknown and healthy segments with a 54 × 5 base and a text breakdown. `group_summary` offers inspection of the original owner when available, opening each of the first 50 Pod members, and Show each pod. The summary and double-click expansion never submit the synthetic group ID as a resource. `graph.rs::popover` has a global Show each pod switch. Only the explicit switch is persisted. The per-owner expansion set resets on scope changes.
- `frame` draws application lanes only in namespace mode. Lane labels come from the app field, top workload or a related workload. Failing lanes precede degraded ones and Other resources comes last. Satellite statuses are excluded from health totals. The layout uses the upstream lane padding, gap, header, card sizes and shelf-width formula. Rank assignment is a native directed graph pass with a safe fallback for cycles. Dagre’s network-simplex positions and edge routing are still different.
- `dependencies` stacks 168 × 26 chips beneath visible workloads. It checks edge direction for scales, protects and applies-to, favors the controller above a referencing Pod, and orders the chips by kind and name. The fourth row becomes +N more if five or more exist. Selecting it opens the owning card. Hidden items can also be selected from that summary even if the original relation points to a Pod. Referenced missing objects expose neither Inspect nor Focus.
- `panels.rs::overview` uses the existing cluster-name parser and provider map for the AWS, GCP, Azure or cluster header vector. The short caption never replaces the context ID. Version remains in the existing Kubernetes line.
- Scope limits include the exact position of cards and connectors, group-owner logs, and Electron’s find-and-dim behavior. Native search still filters cards. These tests establish behavior for synthetic inputs and do not compare live pixels or real clusters.

## Scoped native tests

New names under `view::panels::graph::layout::tests` are

- `application_model_folds_one_revision_and_aggregates_visible_pods`
- `satellite_selection_missing_guard_and_overflow_open_real_summary`
- `group_selection_and_show_each_pod_do_not_use_a_synthetic_target`
- `focused_pod_remains_a_card_and_focus_does_not_create_lanes`
- `member_selection_opens_the_real_pod_with_its_uid`
- `lane_order_and_service_edges_use_the_owner_chain`
- `overview_header_resolves_provider_without_replacing_context`

Regression coverage also includes the seven existing `actions::topology::tests` and `view::kube_icons::tests::dashboard_capacity_only_renders_supplied_records`.

Final offline `cargo check --offline --locked --tests --bin kanivet-workspace` succeeded. The isolated release snapshot passed all 15 selected tests with 0 failures. Local logs are `target/readonly/topology17-dev.log` and `target/readonly/topology17-self.log`.
