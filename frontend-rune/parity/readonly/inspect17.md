# Image, release and specification review against dd6e982

## Findings before implementation

1. Inspect a Deployment or CronJob with init and main containers. Electron shows an expanded Images group with a count, init badges, abbreviated references, full-reference tooltips and Inspect controls. Native image tabs currently require an existing Pod. The registry API accepts template service-account and image-pull-secret **names**, but Rune does not send this context. A template has no running Pod or digest.
2. Select a release in Helm and wait for History, Values or Manifest. Electron renders three history placeholders or a six-line code placeholder. The native panel currently intercepts pending reads and shows only a loading label. Empty values can also render as the YAML null literal.
3. Open Specification with nested selectors, affinity or policy rules. Electron keeps top-level objects open, previews nested fields and exposes clickable collapsed items. Rune omits complex fields and some resource kinds have no generic specification at all.

## Plan

- Support Deployment, ReplicaSet, StatefulSet, DaemonSet, Job and CronJob templates. Revalidate every click against the current cluster, namespace, resource identity and exact template before opening or focusing the tab. Preserve Pod behavior. Send only the names the API expects, with no Secret contents.
- Keep existing Helm review and write gates. Display placeholders only on the three read operations, preserve existing content when refreshing, and check clean transitions on success and failure.
- Render nested specification fields for standard resources. Keep expensive trees lazy, exclude container and volume details handled elsewhere, and limit disclosure of sensitive values. Use inspector-scoped expansion state.
- Exercise Rune pointer controls using disconnected fixtures and an in-memory receiver. Permit only synthetic GETs. No providers, registries, clipboard access, shell via app, live clusters or mutations.

## Implemented

- `inspector_images.rs` contains `workload_images` and the shared `inspect_image_button`. `inspector_templates.rs` derives a verified template owner and pull references. `images.rs` rechecks the context before focusing or creating a tab, carries the running image ID for Pods only, and keeps workload source references in memory. `image_view.rs` returns to the corresponding owner with a UID check.
- `inspector_helm.rs` contains `skeleton_line`, `history_skeleton` and `code_block_skeleton`. `helm_view.rs` handles pending reads and empty results. The shared panel dispatcher routes only the three release reads through the loading UI. Existing validation and commit paths are unchanged.
- `inspector_smart.rs` contains `expandable_complex_value`, `preview` and `specification`. It displays top-level fields, type-aware counts, previews, nested named elements, unlabeled arrays and scalar values. The linked and direct inspectors use the same renderer. Container templates and volumes stay outside this renderer. Secret resources never enter it.

## Verification

The offline, locked check for the workspace and its test target passed. Eight new tests and eight regressions ran in the macOS sandbox with no network or child processes. The tests use a detached in-memory channel for scoped request assertions, or explicitly disconnected demo data.

| Rust test module | Cases |
| --- | --- |
| `view::inspector_view::inspector_images::tests` | `template_image_context_and_return_link`, `cronjob_image_context_and_stale_template`, `template_kinds_and_empty_groups`, `pod_status_image_id_and_replaced_uid` |
| `view::panels::helm_view::inspector_helm::tests` | `release_history_values_and_manifest_loading`, `release_empty_and_failed_reads` |
| `view::inspector_view::inspector_smart::tests` | `expand_nested_selectors_and_named_items`, `bounded_spec_rows_hidden_fields_and_previews` |

The regression pass also exercised all three Pod image tests and the five network inspector cases. No registry, real Helm release, cluster, clipboard or write action was used.

## Remaining differences

Helm keeps the native tab arrangement. Its six loading lines use fixed widths within the Electron range to avoid jitter. Workload image tabs are scoped to the verified owner and pull context so a different owner cannot reuse a private pull context. Generic specification fields load 48 siblings at a time with a Show more action. Sensitive key names are masked conservatively. Disclosure state resets on resource changes. The checks cover geometry-independent interactions and state, without a pixel comparison or live provider verification.
