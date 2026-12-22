# Read-only inspector checks

## Before implementation

At Electron 8c80f71, a Pod's Permissions group and service-account inspector show an interactive permission matrix. An allowed verb opens the paths that grant it. Each path names its binding, role, scope, restrictions and source. Bindings link to their role and service accounts. Roles allow grouped and rule-by-rule views, filtering, and aggregate selector disclosure.

At native d4068de, permission rows and grant chains render as text. The linked-inspector validator cannot follow Role, ClusterRole, RoleBinding or ClusterRoleBinding. The native inspector lacks dedicated views for those resources. A user cannot explain why a particular service account can read a resource or follow the grant.

Reference files under frontend/src/components include access/PermissionMatrixView.tsx, access/PathList.tsx, access/RefLink.tsx, detailView/resourceTypes/RoleDetailView.tsx and detailView/resourceTypes/RoleBindingDetailView.tsx.

## Test plan

Use Rune's real layout and pointer dispatch with scoped synthetic Pod, ServiceAccount, RoleBinding and ClusterRole data. Intercept requests in memory and provide fixture responses. No service process, shell, cloud, clipboard or Kubernetes connection is needed.

1. Open a Pod's permission group. Confirm a denied cell is inert, a granted verb opens an explanation, a second click closes it, and named-object and aggregation details survive rendering.
2. Follow the binding. Check the exact read request, namespace and cluster. Open the role and go back. Verify the original list selection stays intact and users and groups are text only.
3. Filter grouped permissions, switch to numbered rules, search verbs, and expand aggregation selectors. Verify deduplication, wildcard handling, API groups and non-resource URLs.
4. Exercise a service-account link, a cluster-scoped role, a missing role, invalid references, a stale response and a replacement UID. Keep only validated links in snapshots. Do not fetch any Secret objects or display their contents.
5. Check full-size and compact layouts and report remaining differences. Dispatch no mutation verbs. A permission verb button only explains a grant.

The standalone Access page, terminal, and node-pods API are outside this inspector slice.

## Additional probe coverage

Electron's AccessPermissionsSection loads a default-open matrix on linked roles and bindings in addition to the grouped rules or subject list. Test the Go GET handlers for /rbac/role and /rbac/binding through the intercepted transport. The former returns the matrix and the latter returns a matrix plus subject references. Cover closure, retry, stale responses, missing roles, and the independence of the two role filters. Binding subject chips must be clickable only for validated service accounts.

## Replay results

All seven new checks and five existing inspector regressions passed in release mode. Six new tests use Rune pointer events and one checks RBAC data and scope rules. The two filtered runs executed 12 tests in total. Local logs are in `target/inspector-rbac.log` and `target/inspector-regression.log`.

Before any implementation changes, the Rune replay failed at `missing permission-0-get`. After adding the compact grid, the same click opened the grant path and clicking again dismissed it. Two new checks then failed because no GET was dispatched to `rbac/binding` or `rbac/role`. Both reads now run after the resource passes its kind, API, namespace, name and UID checks.

The replay also revealed two issues in the test itself. Rune retains exiting text during transitions. Checking live, visible text plus the actual fold state resolved an incorrect failure after closing Role Info. Back briefly reselects the underlying Pod and requests its account's permissions. The test now verifies this extra read explicitly and delivers the stale result after navigation to prove it is discarded.

| Fixture and window | Interactions and checks |
| --- | --- |
| Pod, 1440 × 900 | A denied cell stays disabled. A named-object grant toggles without a request, with its rule, source, namespace and group membership. |
| RoleBinding, 1440 × 900 | Open from a grant, collapse the permission matrix while loading, reject a late result and reopen. Collapse and restore Binding and Subjects, follow a ClusterRole, return and open a ServiceAccount in another namespace. Check the original Pod UID. User and Group entries have no links. |
| ClusterRole, 1440 × 900 | Check grouped resources, wildcard and non-resource URLs. Expand aggregation, collapse Role Info and Permissions, search for a verb and switch to individual rules and back. |
| Pod to aggregation source, 1024 × 720 | Filter a 16-row grid, inspect its final row, follow the source, reload twice and reject stale responses. Check the role's permissions error, filter by API group, then reject a replacement UID without displaying the prior rules. |
| ClusterRoleBinding, 1440 × 900 | Inspect a wildcard grant, follow its cluster-wide binding and click the subject's ServiceAccount chip. Verify its namespace in both reads. |
| Role, 1440 × 900 | Follow a namespaced Role from a binding. Verify the missing role warning and failed detail request. Refresh, open an empty role and check the matrix's empty state. |
| Direct ClusterRole, 1440 × 900 | Follow a role link from a grant, filter the grouped list by API group and the role matrix by resource. Verify that both fields retain their own values and the selected cell explains the role. |
| Scope and formatting | Reject invalid kind, path and namespace combinations. Check extra verbs, disabled, wildcard and limited cell colors by category, deduplicated verbs and grouped URL keys. |

Run from `frontend-rune` with the preloaded toolchain and dependency cache.

```sh
export PATH="$PWD/target/toolchain/bin:$PATH" CARGO_HOME="$PWD/target/cargo-home" CARGO_NET_OFFLINE=true
cargo test --release --locked --offline --bin kanivet-workspace inspector_rbac
cargo test --release --locked --offline --bin kanivet-workspace inspection::tests::
```

## Remaining differences

These tests dispatch real Rune input over synthetic data and assert the emitted reads. They do not measure screenshot or font differences, exercise the Go transport over a network, or verify desktop accessibility and keyboard focus order. The standalone Access page, events in the linked role inspectors and direct RBAC discovery lists still require separate review. Grant chains use separate lines for long references in narrow panes. No clipboard or write actions were dispatched.
