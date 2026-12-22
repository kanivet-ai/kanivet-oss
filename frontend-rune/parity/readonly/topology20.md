# Topology search and filters

Electron reference dd6e982, ResourcePicker.tsx, TopologyPage.tsx, TopologyView.tsx and topologyNav.ts.

## Findings and plan

- In a resource graph, type a Pod name into Go to. The native view hides unrelated nodes, and submitting navigates to a different graph. Electron keeps the graph intact. A choice under In this view selects the existing node, including a group matched by a member name.
- From the cluster view, choose a namespace or focus a resource outside the graph. The native input only sees the data already loaded. Add bounded local, namespace and Resources sections, use the existing read-only index with the active cluster, reject stale replies and exclude unsupported targets.
- Check empty input, repeated Escape, pointer and arrow selection, compact layouts, graph filter visibility and reset. Retain the graph's pane ownership and back/forward history. Keep picker data ephemeral.

## Verification plan

Use only offline synthetic fixtures and isolated headless tests, including adversarial identity changes and simulated search replies. No live search, app window or service use.

## Implementation

- `graph_picker.rs` lists up to six drawn hosts or Pod groups, five matching namespaces (eight before typing), then deduplicated Resources. Local matches use names or exact kind. Groups match individual Pod names. Picking a host selects and centers it in the current layout. Choosing another namespace or indexed resource navigates through ordinary topology history.
- `topology_picker.rs` consumes the active desk's namespace inventory and falls back to the overview data. The picker schedules a 160 ms Rune wake for two or more characters. Online lookup uses a GET scoped to the current cluster with a 40-result limit. Up to 12 supported, namespaced results survive the kind, API group and address checks. Only the resource address is retained. The demo has no search transport.
- The response hook verifies the operation token, query, cluster and owning pane. Pointer selection rechecks the presented target, including member UIDs for groups. Parking the view clears searches and cancels pending UI results. New searches supersede older results without interrupting unrelated topology refreshes.
- `graph.rs` separates picker input from graph filters, exposes active filter counts and adds compact scope navigation and Fit to view in the menu. Empty searches can be cleared without changing the graph filters. A fully hidden graph offers a separate filter reset. `topology.rs` owns the ephemeral picker state. The integrating agent wired the poll and response hooks in workspace.rs and actions.rs.

## Manual replay steps for the synthetic detail scene

| Steps after opening Topology | Expected result |
| --- | --- |
| `topo-search=service`, `topo-pick-0` | Select Service/shop/checkout without replacing the active Pod graph |
| `all-namespaces`, `topo-search=shop`, `topo-pick-0` | Navigate to Applications in shop |
| `topo-search=zzzzz`, `reset-graph-filter` | Clear the search and preserve active graph filters |
| Compact `full-graph`, `graph-filter`, `goto-resource` | Reopen the previous resource graph |
| Compact `graph-filter`, `topo-fit-view` | Fit the current graph and close the menu |


## Verification

The isolated release run passed 22 scoped tests. The seven existing session/navigation checks and seven layout checks passed alongside the following new cases.

- `actions::topology::picker::tests::debounce_uses_latest_term_and_bounds_search` exercises the timing and result cap without a transport.
- Under `view::panels::graph::go_to::tests::`, the cases are `local_selection_preserves_graph_and_clears_search`, `namespace_keyboard_navigation_and_escape`, `compact_no_match_and_filter_recovery`, `grouped_member_and_replaced_local_identity`, `indexed_scope_deduplication_and_navigation`, `changed_query_and_park_discard_results` and `compact_mode_switch_and_filtered_selection`.
- The tests exercise 1440 × 900 and 900 × 560 layouts. They use pointer hit tests, keyboard events and synthetic response injection. The existing assertion that typing hides unrelated nodes changed to require both a picker choice and an unchanged graph.
- Evidence is in `target/readonly/topology20-test.log`. Offline compilation succeeded. The sandbox denied network and forks and used a fresh temporary HOME. No app, real cluster, cloud, index or AI service was contacted.

## Remaining verification

The live search transport and index content were not exercised. Late results are discarded in the client. A GET already submitted to the existing worker can finish. Namespace choices reuse the current desk inventory instead of fetching it twice. Visual alignment and animation timing still need independent comparison. No claim of pixel parity follows from these interaction tests.
