# Network page

## Audit before changes

At `b79613f` Electron keeps the Network title, four views, namespace select and reload in one header. Its Traffic view owns the time window. It mounts Coverage and Traffic independently and discards late reads. A network namespace selection is shared by the two reports. A coverage workload primes the path source. A deliberate traffic path check resolves source and destination from the target list and evaluates a snapshot when both endpoints resolve.

The original Rune page placed the namespace and time controls in a second row and replaced all content with an open namespace list or pending read. It preserved report-local state when changing tabs and coupled refresh to one request. Cached target rows and replies needed stronger checks when switching tabs, reports, scopes and clusters. A live probe has separate review and confirmation requirements that must remain in force.

## Work plan

1. Keep the existing Path and Port forwards capabilities and keys. Move the namespace menu to the header and add pointer and keyboard selection with explicit dismissal. Fit the report body into the remaining width.
2. Scope reload, target lists, coverage, traffic, time windows and errors by active context and request. Keep the latest request authoritative, preserve shared filters and reset tab-local filters and path state.
3. Validate current rows for coverage resource links and path handoff. On explicit Check path from Traffic, evaluate a read-only snapshot only if both endpoints resolve. Never invoke a probe or start a tunnel.
4. Exercise these interactions with the synthetic Network fixture and detached in-memory channels. The separate Coverage and Traffic component checks cover row presentation. The paired harness covers common controls and captures.

## Implementation

- Shared controls keep Coverage and Traffic in place while the report loads. The namespace selector supports pointer selection, arrows, Home, End, Enter and dismissal. Switching tabs preserves the shared namespace and traffic window, clears view-local filters and path state and retains the available target catalog. A manual refresh invalidates the target catalog before requesting fresh data.
- Report replies must match the request token, cluster, section, tab, namespace, window and, for path results, the submitted endpoints and settings. Target refreshes have an independent request token. Delayed responses from a replaced report, closed tab or disabled context cannot populate a new page. Changing the view cannot supersede a commit or port operation.
- Coverage links require a current report reference. Check path from Coverage sets only the source. Check path from Traffic resolves current targets and may request a path snapshot if both endpoints match. The synthetic fixture answers that request in memory. An unresolved pair needs manual selection. An active probe remains a separately reviewed action.
- Pinning or splitting a Network preview replaces the pane’s unpinned resource preview. Pinned lists and lists supporting retained details or streams stay open. Splitting keeps the pin control available in the original pane. Closing a lone Network tab leaves an empty pane and the Network sidebar selection. A pinned page uses the center tab strip and can be parked, reopened and closed. The pane split shortcuts use the workspace binding registry. Pending actions, open pickers, forward forms and probe review block promotion or a split.
- Session snapshots retain the pane association, preview status, view, namespace, time window and foreground flag. Restore validates the context and navigation values and remaps the pane. Endpoint fields, drafts, payloads, results, approvals and pending operations stay out of the saved Network state.

## Verification and limits

The focused tests cover navigation and filter resets, stale report and target responses, path handoffs, pointer pinning, closing and both split directions, user keyboard bindings, pending guards and sanitized restoration. They use local synthetic objects, Rune input events or detached in-memory channels. The paired checks cover the namespace selector and both reports at 1440 and 900 logical pixels.

The first shortcut regression exposed that the view-only test fixture omitted the desktop global key handler. The test now uses the production workspace specification to install that handler without starting any services. All four exact Network tab regressions passed in a disposable sandbox with network, process creation and writes outside the temporary home disabled. The pointer test covers both the pinned-list and unpinned-list cases, reopening Pods after closing Network, and pinning the retained preview after splitting.

In the first 1440-pixel capture the reports started one logical point lower than Electron. The adjusted header brings both report bodies to the same starting row. In the next 2× Traffic capture the Policy coverage and Traffic text bounds start at (963, 195) and (1186, 195) respectively in both renderers. The preview pin and title offsets were then adjusted by one point or less. Fonts, shadows and the custom namespace dropdown can still differ from the system control.

The current workspace model retains one promoted Network page per cluster. Independent duplicate Network pages and dragging this special tab between panes have no parity claim here. Session restore deliberately starts with fresh report data. These checks do not exercise an external cluster, probe, tunnel, credentials or other remote effects.
