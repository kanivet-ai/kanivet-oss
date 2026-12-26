# Resource detail review at d1089ef

## Reproduction before changes

- Selecting Endpoints showed compact watcher columns. Compare Electron's service reference, readiness counts, first subset open by default, port badges, and Pod links for ready addresses only.
- Selecting a Secret exposed generic metadata and retained the entire decoded JSON response in the native desk. Keep key names, byte counts and safe metadata only. Exclude value reveal, editing and clipboard actions from the replay.
- Opening a ConfigMap through a Pod was unavailable. Check direct volumes, projections, init and ephemeral containers, named keys, missing data and optional references. Load a map only when explicitly expanded, and discard results on navigation.
- A Node link showed scalar fields without the Pods section or bound Pod reads. Verify sort and filter semantics, stale reports, unavailable usage, failed reloads, polling while open and release on a target change.
- CRD display was limited by catalog routing. Compare storage-version selection, required fields and nested array schema disclosures against CRDDefinitionView.
- Pending detail requests displayed plain loading text. Exercise the metadata, status and conditions skeleton independently from a successful result.

Use the in-memory runtime and synthetic data only. No cluster connection, CLI, preference save, editor submission, clipboard operation or credentials are required.

## First replay

All seven synthetic cases passed in a network-denied native runner. They cover pending metadata, multiple endpoint subsets, ready links and unavailable rows, Secret key names and sizes, direct ConfigMap filtering and expansion, recursive CRD schema disclosure, projected ConfigMap references, and node report filtering and request ownership. No secret value enters the selected desk detail. The ordinary backend detail request may still include the Secret and the upstream API may cache it. The editor and upstream cache are separate from this projection.

## Metrics and logs follow-up

Node and workload details still miss the inline charts. Logs are limited to Pod selections. Check metric, range, latest value, multi-pod selection and error recovery in a disconnected runtime. Verify workload type and query ownership against the upstream request handler. Keep all logs synthetic, invoke no provider, and issue no real Kubernetes requests.

## Second replay

Eleven synthetic cases passed in the disconnected test runner, including node chart range switches, provider recovery, source-specific log requests, session restoration of a workload log tab, workload series selection, stale response handling and drilldown to a Pod with aggregated CPU requests. Inline charts use GET requests to the existing metrics service. The replay covers sampled labels and controls. Screenshot fidelity, live streams and provider selection still need verification. The zoom control shows the most recent half of the interval. Fine-grained drag zoom and saved preferences are outstanding.

## Host mapping and relationship views

- VClusterHostRows currently has a backend route but no Pod inspector rows. Verify host identity including contexts containing colons, invalid mismatched responses, a Pod that has yet to sync, scheduling, revalidation after a UID or phase change and navigation to the host Node and Pod.
- Application detail has overview, inventory, diff and history. The upstream topology section also groups descendants, abbreviates Kind, indicates health, sync and ready counts, and supports resource navigation. Verify stale application results and destination safety before enabling links.
- Check whether a supported resource can enter CrossplaneTrace without entering credentials or running an operation. Retain metadata and relationships only and explicitly report unsupported discovery paths.


## Relationship view replay

- Host rows are scoped to a validated virtual Pod. The current context determines the host cluster and host namespace. A different returned host or namespace disables navigation. An unscheduled host Pod shows `Not scheduled`. Unresolved rows poll every 10 seconds while visible. A phase, node or UID change invalidates the response. The replay uses a synthetic host and opens its Node inspector.
- Argo detail has a Topology tab with a recursive count, status labels, disclosure state, refresh and supported resource links. The 15-second polling loop ignores requests for another application or a closed tab. The Go adapter verifies application UID and local destination. The upstream topology handler may establish a remote tunnel. This adapter does not open one, so remote destination graphs remain outstanding.
- Custom resources can open Crossplane Trace through the API resource catalog or the application graph. Trace shows available readiness and sync indicators, retains disclosure state during 10-second polling and checks each reply against the original identity. Back navigation preserves the listing and the selected row. The upstream response identifies the trace root by API version, kind, namespace and name only. The catalog guard checks the locally selected UID. Crossplane deployment in an independent bottom dock and automatic navigation for arbitrary custom kinds are outstanding.
- These checks exercise read-only controls on synthetic models and validate GET paths over in-process channels. No provider, cluster, live log stream, clipboard, write or actual tunnel was exercised. The private Go service was built offline without running it. Visual identity, real provider responses and mutation workflows remain unverified.

The final isolated replay passed all 15 named inspector and relationship tests, with 0 failures.
