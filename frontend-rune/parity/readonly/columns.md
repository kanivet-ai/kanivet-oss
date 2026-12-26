# Sidebar list columns

The reference is Kanivet 8c80f71. Compare the existing 11 native kinds with the distinct entries in `src/native/workspace/sidebar.json`. Two sidebar categories list PersistentVolumes and StorageClasses, and ReplicaSets already exists in Rune. This leaves 23 additional kinds. Use `src/store/utils.ts` and `utils/resourceListColumns.ts` in the pinned renderer for column order, `hooks/useResizableColumns.ts` for initial widths and `utils/resourceColumnValues.ts`, `columnFormatters.tsx`, `formatters.ts` and `nodeColumns.tsx` for cell text. Read only fields projected by `backend/internal/k8s/watcher/listadapters` or supplied by the existing renderer's row enrichment.

| Group | Additional kinds | Checks |
| --- | --- | --- |
| Networking | Endpoints, EndpointSlice, IngressClass, GatewayClass, Gateway, HTTPRoute, GRPCRoute, NetworkPolicy | First port per endpoint subset, three-address limit on slices, controller or class, conditions, hostnames, missing state |
| Configuration | Secret, ServiceAccount, LimitRange, ResourceQuota, HorizontalPodAutoscaler | Type aliases, numeric count, generic Status fallback. Exclude Secret data, keys, annotations and credentials |
| Storage | PersistentVolume, StorageClass, VolumeAttachment | Capacity, short access modes, reclaim policy, phase, class and generic Status fallback |
| Access | Role, RoleBinding, ClusterRole, ClusterRoleBinding | Name and age only for roles, plus namespace where applicable. Role references for bindings |
| Cluster | Node, Namespace, PriorityClass | Ready state and flags, provider label precedence, allocatable ratios, missing load, taints, kubelet version, namespace phase, priority class fallback |

Use synthetic compact rows in pure Rust tests. Assert schema and cell alignment for all 23, including absent fields. Infrastructure outside this file supplies the resource identity, namespace, age, sorting, resize and navigation. No transport, shell session or cluster is needed.

HPA v2 and the other kinds without a dedicated Electron column set fall back to Status. A missing phase or Ready condition displays `-`. HPA's ScalingActive and AbleToScale do not imply Ready. Electron shows ServiceAccount `secretsCount` or zero, even when the watcher supplies a `secrets` list. Never inspect that list to infer credentials. Node metrics use the optional `load` report, scoped separately from the compact watcher. A missing report renders `-` rather than treating missing usage as zero. The initial widths and text checks do not cover content-measured widths, badge colors, meter graphics, sort semantics or transport integration.

## Verification

Compiled the wired inventory module and compared its schema output with the pinned Electron column names and default widths. All 43 kind-specific fields across the 23 additional kinds matched in order, names after header capitalization, and initial widths. Six isolated Rust tests passed. Re-run just this group from a local checkout with cached dependencies.

```sh
cargo test --locked --offline --release --bin kanivet-workspace resources::extra::tests::
```

The sample rows cover missing and populated state. They include ready nodes with pressure and cordon flags, overloaded CPU requests, a missing load report, a zero request, a three-taint summary and a Secret with synthetic payload fields that must stay out of list cells. These tests exercise projection only. Rendering the rows and checking actual hit targets require separate evidence.
