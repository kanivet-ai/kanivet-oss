# Network inspector review against dd6e982

## Gaps before work

Open a Pod inspector, then expand Network. Rune currently lists scalar Pod and host addresses, DNS settings and a port-forward shortcut. The read-only policy analysis shown in Electron is absent. Deployment, StatefulSet, DaemonSet, ReplicaSet, Job, Service and NetworkPolicy details also lack this integrated view. Native API routes already expose GET /network/resource and GET /network/policy with a data envelope.

The Electron section contains five component responsibilities. ResourceBody groups warnings, exposing Services, mapped ports, ready endpoint counts and prefilled path shortcuts. Direction reports isolation and allowed peers. Rules displays peer and port expressions with counts. Link opens a referenced resource. PolicyBody displays policy summaries, selected workloads, allowed ingress and egress or explicit deny-all states and namespace coverage.

## Reproduction and safeguards

- Exercise closed and expanded sections, both read paths, timeouts, failures, retries, wrong subjects, changed resource versions, switched contexts, selection replacement and linked policy navigation in a disconnected runtime.
- No path check, active probe, forwarding operation, workload creation, provider query or external connection is required. Path controls only prefill an existing Network screen. Test requests are observed on an in-memory receiver with no worker attached.
- Preserve the existing Pod detail and Port forwards controls. Start closed for all supported resources except NetworkPolicy. Respect the 30-peer and 40-selected-workload limits from the source.

## Implementation and verification

The Rune inspector now renders the five components in `src/native/workspace/inspector_network_view.rs`. `object_link` handles verified resource links, `rules` formats policy rules, `direction` renders isolation and permitted peers, `resource_body` presents Service exposure and path shortcuts, and `policy_body` handles the policy selector, workloads, rules and namespace shortcut.

`inspector_network.rs` validates the request's cluster, kind, namespace, name, UID, detail and list versions, and operation ID. It drops a late response if the context changed or the section closed. A mismatched response subject or incomplete direction is shown as an error with a retry button. All requests made here are GETs. Opening Path only loads targets and preselects one endpoint. Coverage loads the policy namespace. No path check or active probe is submitted.

The offline locked Rust check passed. Five pointer-driven tests passed in the macOS sandbox, using only disconnected in-memory request receivers with synthetic responses. All eight supported kinds were exercised, along with an unsupported CronJob.

| Test under `view::inspector_view::inspector_network_view::tests` | Coverage |
| --- | --- |
| `workload_ports_rules_and_linked_policy` | Lazy read, warning, ready endpoints, rule text, CIDRs, policy drilldown and coverage namespace |
| `service_destination_and_workload_path_prefills` | Service destination only, Pod source, Job destination and retained selection after loading targets |
| `policy_auto_open_and_invalidated_reads` | Wrong policy, synthetic timeout, retry, folding, stale version and replacement UID |
| `peer_limits_and_workload_navigation` | Invalid peer, 30 and 40 row limits, links to Pod and Deployment |
| `service_link_and_context_change_discard` | Switched cluster, malformed directions, StatefulSet and DaemonSet Service links, unsupported CronJob |

No live requests, writes, clipboard access, probes or forwards were performed. The network fixtures do not establish live service behavior. The compact Rune rows stack when presenting peers and shortcuts, while Electron uses wrapping inline groups. Pixel identity has not been measured. Fold state follows the current inspector selection and resets when the subject changes.
