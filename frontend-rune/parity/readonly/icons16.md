# Resource and metrics icons · dd6e982

## Audit before changes

- Compare Electron `components/icons/kube.tsx` and `utils/resourceIcons.tsx` with the native picker and API catalog. Open the picker and check VerticalPodAutoscaler, disruption budgets and webhooks. Inspect a catalog with cert-manager, monitoring and workflow kinds. The native fallback either omits an icon or shows a generic icon. Scope markers for cluster issuers and the distinct storage or workflow shapes are lost.
- Compare Electron `components/metrics/metricsIcons.tsx` with the native Metrics panel and detail chart. Select each series and range. The selectors are text-only, and chart tools reuse general-purpose icons. The empty/error states lack the matching illustrations.
- Verify with mocked in-memory catalog and chart fixtures in the offline test sandbox. No cluster, real metrics credentials, app writes or external services are needed. Separate the presence of a glyph in a reachable control from parity of its surrounding workflow.

## Changes and limits

- `src/native/workspace/kube_icons.rs` contains the upstream 16×16, 1.25-stroke SVG bodies, explicit kind and alias registration, and ordered inference for API discovery. `picker.rs::resource_icon` now resolves the extra aliases in resource tree rows and tabs. `panels.rs::catalog` resolves API discovery records using their kind and plural name. Discovery can display kinds outside the built-in resource list. The existing nested-hexagon virtual-cluster vector is shared with `tree.rs`.
- Kinds covered by the new catalog selector include VerticalPodAutoscaler, PodDisruptionBudget, MutatingWebhookConfiguration, ValidatingWebhookConfiguration, Certificate, Issuer, ClusterIssuer, SecretStore (Rbac), Application (Package), AppProject (Folder), ServiceMonitor (Monitor), VolumeSnapshot (Archive), ClusterWorkflowTemplate (Pipeline), CiliumIdentity (Person), ControllerRevision (Clock) and VCluster (VirtualCluster). Generic Resource is the fallback. Other CRDs use name heuristics, which may differ from explicit Electron integrations such as third-party brand logos.
- `panels.rs::overview` uses the upstream Cpu and Memory vectors beside CPU cores and GiB reserved. It only displays supplied `resourceCapacity` records and uses the service percentage computed before integer rounding. This is reserved capacity. CPU usage in the separate time series has a different icon.
- `metric_icons.rs` and `inspector_charts.rs` use both metrics scales from Electron. CPU, memory, network receive/transmit and disk read/write appear on both sets of selectors. Refresh, Gear and ResetZoom are inside the inline chart buttons. The Unplugged illustration accompanies unavailable data. Search shows in-flight queries, Waveform shows missing samples or pods, and Key identifies Mimir tenant settings. The current generic inspector error cannot discriminate a tenant challenge. Those state placements are partial matches to Electron’s dedicated provider states. Clock labels existing preset durations. The custom From/To dialog remains outstanding.
- These checks exercise native in-memory render trees, hit targets and postconditions. They do not establish pixel equivalence, real provider discovery or cluster behavior.

## Verification

Run the offline workspace test build and restrict the sandbox runner to these tests.

- `view::kube_icons::tests::native_resources_match_registered_kinds_before_inference`
- `view::kube_icons::tests::discovery_row_keeps_api_target_after_icon_insertion`
- `view::kube_icons::tests::dashboard_capacity_only_renders_supplied_records`
- `view::metric_icons::tests::metric_panel_buttons_match_series_and_keep_range_action`
- `view::metric_icons::tests::provider_keys_and_artwork_use_distinct_scales`
- `view::inspector_view::inspector_charts::tests::inline_metric_icons_track_real_chart_states_and_controls`
- `view::inspector_view::inspector_resources::tests::node_chart_ranges_and_recovery` (existing regression)

The offline `cargo check --offline --locked --tests --bin kanivet-workspace` succeeded. The isolated release run passed all 7 selected tests, including all 16 catalog examples, the API selection click, 6 metric segment clicks, preset range, zoom and reset. The final vectors also parsed as 19 distinct Kubernetes SVG bodies and 14 distinct metrics SVG bodies. The checks are scoped to this pass. Logs are local under `target/readonly/icons16-check.log` and `target/readonly/icons16-self.log`.
