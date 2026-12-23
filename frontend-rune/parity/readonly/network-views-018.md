# Network reports and path handoff

The 0.17 review at `7cdf896` tested that the Coverage and Traffic tabs opened. It did not compare the reports or their individual controls against Electron at `dd6e982`. Initial source inspection showed that the native workload and policy tables were mutually exclusive. The reference keeps both mounted. The native summary lacked isolation filters and the reports lacked the Check path handoffs.

## Order of checks

1. Open Network, then Policy coverage. Test the four filter choices. Compare the summary, the number of workload rows and the policy rows independently. Keep the policy visible when no workload matches. Check the namespace scope and return to All.
2. Follow the checkout workload into Path check. The source must be set, and the destination and verdict must be empty.
3. Open Traffic. Change the time repeatedly. Look for an HTTP flow at 4.5/s, 0.2% errors and p95 of 19 ms. Compare scopes with and without results.
4. Use Check path on that fixture row. Expect Deployment shop/checkout to Service shop/cart on TCP port 80. The reference responds only to this fixture pair and the native test must have no transport. Never start a live probe, tunnel or workload, and never invoke an agent.
5. Review the consistency of the namespace, selected filters, and scope after tab changes. Cancel any open menus. Keep denied, unavailable and late arrivals separate from complete snapshots. Run the previously approved actions again, compare both native widths and the desktop captures, and recheck the main pin.

## What changed in 0.18.0

The reference is Electron 0.9.2 at `dd6e982`. The app and replay sources are from `9b9f30f`. The checks use a synthetic cluster in disposable profiles. Network requests for the tested reports resolve to in-memory fixture data. The test binary has no live Kubernetes receiver, provider, clipboard adapter or interactive agent.

| Area | Finding and change | Regression evidence |
| --- | --- | --- |
| [Policy coverage](coverage-018.md) | The previous report offered mutually exclusive lists. Rune now shows workload counts and both tables together, with filtering confined to workloads. | No match, partial match, empty namespace, scoped links, resetting filters and source-only handoff. |
| [Traffic](traffic-018.md) | Traffic now owns its window selector and shows telemetry source, protocol, rate, errors and latency. | Three windows, empty platform scope, repopulated shop scope, unresolved endpoints and the cached path. |
| [Inputs](ports-018.md) | The old destination list replaced the path page. Both target lists now stay anchored and named ports are available through suggestions and chips. Swap used to clear the port. | Filter to auth and checkout, choose 9090 metrics then 8080 http, swap and clear independently. Also test target dismissal, keyboard selection and numeric filtering. |
| Path details | Match connector lengths, vertical lines, statuses, multi-object links and policy details. Keep a matching report visible during refresh. | Expand and collapse warnings, select a linked resource and refuse late changes to the wrong port. |
| [Network tabs](network-018.md) | The first split retained an extra unpinned Pods tab, and the narrow form had only two lines. Restore now distinguishes pinned tabs and previews. | Both split directions, replacement, close to an empty pane, pin alongside an existing tab, key remapping and validated snapshot restoration. |
| Ask drawer | Move the evidence out of the editable message. Both the cluster and the path are removable. Closing returns to the cached path. | Compare the exact Explain prompt, inspect and remove evidence, close standalone and pinned drafts. The backend checks cluster scope and scrubs text before accepting an attachment. |

## Results

- The two Electron runs each passed 306 steps over 46 journeys. Each run recorded 295 clicks, seven pointer-down activations, three keyboard selections and a context menu. The fixture intercepted 214 reads, 46 MCP context updates and 12 status requests before transport. No external effect was requested.
- Both Rune layouts passed all 612 paired steps. The report compares 25 additional Network observations at each width with the renderer and independently specified expected values. Five negative controls cover shared wrong answers, stale traffic, lost ports, unconfirmed selections and missing rows. The existing four count and recovery checks also passed.
- The selected Rune tests passed 339 of 339. The fresh-scene checks recorded 2,654 transitions, four preserved-focus cases and 40 disabled controls. Three Go attachment tests passed, including 25 invalid-input subcases. Opening a probe review was permitted only inside the disconnected fixture. No probe, port forward, chat submission, cloud operation or cluster mutation ran.
- A separate stress replay completed 10,000 transitions with 477 decoded restores. Performance samples come from two batches of five CPU runs. They omit real service latency and OS presentation.

## Pixels and timing

The comparison uses all 5,184,000 pixels in each 2880 × 1800 image. A pixel counts in the threshold metric if any channel differs by more than eight levels. No masks or resizing are applied. This is a whole-window metric. It does not measure glyph accuracy or imply the same degree of functional coverage.

| Checkpoint | Pixels above threshold | What to inspect |
| --- | ---: | --- |
| Coverage report | 1.131% | Counts, filter spacing, rows, links and shadows |
| Traffic report | 0.892% | Titles, text widths, error marker and p95 |
| Check path from Traffic | 1.635% | Form, verdict, connectors, step labels and rules |
| Port suggestions | 0.764% | Menu offsets, numeric text, hints and focus |
| Review path attachment | 3.592% | Drawer, attachment preview, context chips and tool availability |
| Vertical split | 1.776% | Three-row form, split controls and hover help |
| Horizontal split | 1.482% | Pane height, clipping and controls |
| Close pinned Network | 0.569% | Empty pane and sidebar selection |

The 119 Rune files were byte-identical across two captures. Electron repeated 89 of 119 exactly. The largest reference repeat difference was 12,460 pixels above threshold on `categories.all`. All 119 cross-renderer pairs had changed pixels. The threshold range was 0.287% to 6.073%. Compared with 0.17.0, ten shared checkpoints improved, 80 were unchanged and none increased. The other 29 are new. For example, `path.check` fell from 168,243 to 93,797 pixels above threshold.

The biggest difference remains `network.create`. Rune focuses the destination and displays its choices immediately. The hidden Electron capture shows the input without the menu although its source requests autofocus. Keep both captures and compare focus in a foreground fixture before changing that interaction. Small differences in text, shadows, focus rings and tooltip timing remain. The local image comparison process logged an Electron network-service restart in the offline environment. The comparison completed and all recorded inputs, original images and repeat hashes were checked.

| Local CPU time in milliseconds | First p95 | Second p95 |
| --- | ---: | ---: |
| Append | 5.150 | 4.670 |
| Filter | 6.287 | 5.080 |
| Resize | 6.039 | 5.581 |
| Restore | 0.205 | 0.118 |
| Search | 7.715 | 6.790 |
| Split | 4.433 | 4.355 |

Each column covers 250 samples per operation. These timings do not establish frame rates on other GPUs, devices or operating systems.

## Remaining work

The audited inventory contains 280 files, 511 named renderers and 1,697 candidate interaction sites. The paired replay now names 44 application files. The remaining queue lists 221 other application files with 1,158 candidate sites. The other 15 files are support code. A passed step covers its own result, not a component's entire surface.

Network currently supports one promoted page per cluster. Duplicate Network tabs, moving one between panes and active probe behavior still need separate verification. The local chat drawer has no live cluster tool access. Draft checks stop before submission. The standalone preview can still make writes if launched live.

The strict assessment remains blocked with 58 partial, four failed and four open criteria. The failed criteria cover whole-window comparison, window rendering, visual primitives and the release decision. Open items cover Spaces tools, proposal approval, platform readiness and distribution. The next large unpaired areas include Spaces, Rightsizing and Argo CD. Keep session creation, fixes, provider operations and sync actions out of the read-only suite.
