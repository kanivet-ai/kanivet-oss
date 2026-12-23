# Network port forwards in 0.16.2

The existing Go API supports creation from Network. No backend route or UID check needs to change. Electron uses the shared forward handlers directly. The native create routes first run `verifyTarget` from `backend/actions.go`.

## Request map

Each route below is relative to `/api/v1/`. The native engine supplies the session header. Encode each variable segment and query value with `engine::enc`. Use the selected cluster even where the shared handler permits omission.

| Operation | Method and path | Request body | Successful response |
| --- | --- | --- | --- |
| List | `GET cluster/portforwards?cluster={cluster}` | None | `{"portForwards":[...]}` |
| Destination choices | `GET network/targets?cluster={cluster}` | None | `data.targets[]` holds `ref.kind`, `ref.namespace`, `ref.name`, pod counts and optional port hints. There is no UID. Check `data.truncated`. |
| Read an identity | `GET cluster/resource/%5F/v1/{kind}/{namespace}/{name}?cluster={cluster}&fresh=1` | None | The object itself contains `apiVersion`, `kind`, `metadata.namespace`, `metadata.name` and `metadata.uid`. There is no `data` wrapper. |
| Create for a Pod | `POST cluster/pods/{namespace}/{name}/portforward?cluster={cluster}&uid={uid}` | `{"remotePort":8080,"localPort":0}` | Forward row |
| Create for a Service | `POST cluster/services/{namespace}/{name}/portforward?cluster={cluster}&uid={uid}` | `{"port":80,"localPort":0}` | Forward row |
| Start or restart a saved row | `POST cluster/portforward/start?cluster={cluster}` | `{"id":"…"}` keeps the saved local port | Forward row |
| Change local port or request automatic assignment | `POST cluster/portforward/start?cluster={cluster}` | `{"id":"…","localPort":8081}` or `{"id":"…","localPort":0}` | Forward row |
| Stop or remove | `POST cluster/portforward/stop?cluster={cluster}` | `{"id":"…","remove":false}` stops. Set `remove` to true to forget the row. | `{"success":true}` |

Each forward row includes `id`, `cluster`, `namespace`, `kind`, `name`, `port`, `podName`, `localPort`, `remotePort`, `active`, `busy` and `createdAt`. The user chooses `port`. A Service can map it to a different Pod `remotePort`. The actual bound address is `127.0.0.1:{localPort}`.

## Target and command checks

1. Restrict destinations to listed Pods and Services with a namespace and name. Electron preselects the first port hint and leaves it editable. Its picker matches every whitespace-separated search term against the lowercase kind and namespace/name, shows up to 60 results and excludes typed IPs. Remote port and explicit local port must be integers from 1 through 65535. A blank local field maps to numeric zero.
2. Use `inspection::Link::core(kind, name, namespace)`, validate the link and call `.path(cluster)`. The encoded underscore selects the core API group. `fresh=1` bypasses the normal ten-second detail cache. Match the response to the pending request, current panel, tab, cluster, destination and submitted ports before proceeding. Check `.identifies(&object)` and the nonempty UID. Keep only the identity needed for this operation. Cancel or fail closed on stale, failed, malformed or changed responses. Routine refreshes must never initiate a tunnel.
3. For Services, the target list can include non-TCP ports. Compare the chosen Service port with the fresh object's `spec.ports` and TCP protocol. The shared handler requires a selector and a matching TCP port, resolves numeric or named target ports and selects a running, ready, non-deleting Pod. Pod forwards can use a port absent from container declarations.
4. Native create requires both a cluster and UID. The middleware resolves and reads the named v1 object again. Missing inputs return HTTP 400, resolution or read failure returns 422 and a changed UID returns 409. This check occurs before the shared handler opens a name-based connection. It does not make the entire connection atomic.
5. Existing rows use the registry ID and cluster. Disable actions while busy. Omitting `localPort` preserves it, while explicit zero asks the listener to choose a port. A restart can replace an active tunnel. When switching to a different port, the backend retains the prior listener if the new bind fails. A same-port restart releases the old listener first. A duplicate create for an active destination with another explicit local port returns 409. The registry matches cluster, namespace, kind, name and logical port.
6. Refresh the list after success or failure. Invalid ports return 400, an unknown or cross-cluster start ID returns 404, a busy row returns 409 and tunnel or Service resolution failures return 502. Stop and remove are idempotent and can return success for missing or cross-cluster IDs. Validate the selected row locally. Stop all covers every active row in the selected cluster, across filters, after confirmation.

## Evidence and limits

Source review covered Electron `components/network/{PortForwards.tsx,TargetPicker.tsx,forwardStore.ts,networkUtils.ts}` and `services/api/resources.ts`, native `backend/{main,actions,reports}.go`, `src/native/workspace/{inspection,network,inline_forwards,actions}.rs`, and shared Go `internal/api/{resource_handlers,port_forward_handlers}.go`, `internal/network/{handler,types,views}.go` and `internal/k8s/local_forward.go`.

This was a source-only check. No app, cluster, credential, port listener, network request, build or test was used. Outstanding runtime checks include a denied identity read, replacement between read and submission, selection or tab changes during a read, a named TCP Service port after rollout, duplicate and busy rows, automatic binding, failure to change ports and partial Stop all failures. The shared Go tests `TestUserForwardServiceRollout` and `TestUserForwardIsolationAndRestart` exercise simulated tunnels and bypass native UID middleware. They do not establish end-to-end native behavior.
