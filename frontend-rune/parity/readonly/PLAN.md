# Read-only desktop transition plan

The [current review](network-views-018.md) compares Electron 0.9.2 at `dd6e982` with the Rune workspace at `9b9f30f`. The initial baseline used Electron 0.9.1 at `8c80f71` and native `d4068de`. Verify the upstream pin before reporting. Preserve existing behavior when a test exposes an error in the harness. Record both the initial failure and the replay after fixing it.

## Scope and isolation

- Use local source archives, offline simulated data and fresh process profiles. Never use a user's kubeconfig, cloud credentials, live app windows, production clusters, shell sessions, real agents or external services for UI tests.
- Work from an explicit list of actions whose paths have been read. Clicking a control may only change ephemeral test UI state. Avoid actions that write to a cluster, disk outside the lab, the real clipboard or platform settings. Exclude commands, imports, authentication, browser launches, file transfers, terminal input, forwards and submissions. Opening a form is separate from submitting it.
- Treat an unknown effect as unreviewed. Never infer safety solely from a label or HTTP verb. Do not run broad integration suites that exercise mutations. Record unavailable and skipped targets separately.
- A live transport test, if needed, must use a pinned disposable lab context with an explicit read-only boundary. This pass starts with offline fixtures and no connection to any Kubernetes API.

## Work order

1. Reconcile the Electron source inventory, rendered buttons and existing replay traces. Preserve source, screen, action, scope and expected result. Distinguish an interaction candidate, a rendered control and a completed click.
2. Run isolated pointer replays on the reference and native clients. Verify the actual hit target and a meaningful result such as a selected tab, a disclosure opening, a filter result or a panel closing. Record inaccessible, unchanged, blocked and untested controls. Capture screenshots for visual checks.
3. Triage discrepancies by workflow. Prioritize a wrong target or lost state over cosmetics. Write an expected-result test or a recorded reproduction before changing the implementation. Keep the implementation in Rune.
4. Re-run the failing paths after each change. Exercise both successful and empty states, cancellation and repeated use. Test navigation back to the original resource. Check compact and full window layouts where feasible.
5. Refresh the source review, measure skipped coverage and publish an offline evidence bundle with a reproducible command. Keep the PR in draft. Do not mark a parent criterion complete from a button click alone.

## Workstreams

| Owner | Scope | Deliverable |
| --- | --- | --- |
| Lead | Native navigation and read-only inventory | Click outcomes, missing coverage, corrections and evidence review |
| Reference | Electron desktop | Isolated interactions with a reviewed action list and observed postconditions |
| Inspectors | Resource drilldowns | Read-only details and regression tests |
| Terminal | Search within captured output | Search and navigation with a synthetic buffer only |

## 0.18.0 work and evidence

[Network reports and path handoff](network-views-018.md) adds eight continuous journeys. The reference uses the actual Coverage, Traffic, Path, combobox, AI draft and pane controls. Tests compare rendered cells, destination chips, empty scopes, retained ports, review and cancellation. The native run also tests restoration and rejects stale replies. See the [common shell and panes](network-018.md), [Coverage and target inputs](coverage-018.md), [Traffic](traffic-018.md) and [Port chooser](ports-018.md) notes.

The independent checks include a double press on the Network preview and a click followed by typing checkout in the source and destination queries. The native CSV records these gestures. No clipboard or cluster operation is part of these cases. The new Go helper tests are limited to `^TestMCPNetworkAttachment` in the staged backend package. They validate new chat evidence without opening a conversation store, invoking a provider or sending a message.

## 0.17.0 work and evidence

[Cluster and workspace navigation](navigation-017.md) covers 38 journeys and the limits of the measurements. The focused reviews cover [Quick Find and Manage Groups](picker-017.md), [namespaces](namespace-017.md), [command search](palette-017.md) and [tab context menus](tab-menu-017.md).

Use `python3 parity/readonly/test_badges.py` to test the count checks themselves. Follow the offline build and replay order below. The report now checks the header, row count and banner independently, and generates `remaining.html` and `remaining.csv` alongside the component audit. The list excludes support files and any file with a directly assigned action. Check the full component inventory for incomplete behavior within the files that already have a step.

## 0.16.3 work and evidence

[Forward picker placement](forwards-0163.md) adds an image after selecting the cart Service and reopening the destination. Check both choices, the gap below the input, form height, Escape and cancel. Record the initial empty form separately so an initial focus difference cannot be hidden by reopening the menu.

## 0.16.2 work and evidence

[Network → Port forwards](forwards-0162.md) covers empty and synthetic registry states. Open the empty list and the draft in both clients. Search for cart, select the Service, change to a Pod and clear it. Cancel and return to Path check. On synthetic native rows inspect details, search, filter, inspect the local port edit, review the scope of Stop all and cancel. Test disabled submit states without pressing the control. Use an in-memory receiver for read paths and construct expected port request bodies without sending them. See the [service map](forward-service-0162.md).

## 0.16.1 work and evidence

[Pane lifecycle](panes-0161.md) extends both split journeys through a protected second close, a second split and removal of the original side. The protected step has a different postcondition from ordinary transitions. Require a real activation, a populated single pane before and after it and the same resource tab. Compare the native watch identifier and the serialized session before and after the click. Verify the empty sibling in the final frame. Recheck the separate nested restoration case and all ten fixed simulation seeds.

The interactive report joins the reviewed Electron source on each paired step with the component inventory. Use **Evidence by component file** to filter by file name or step, review the next manual check and jump to a captured state. The file receives one step when Electron and both native sizes pass their own assertions. A file with no assigned steps may have independent native tests. Only count direct evidence for its assigned source. Never credit neighboring files, all child components or all potential interactions in that file.

## 0.16 work and evidence

[The work order](continuation16b.md) covers the gaps selected after the [0.15 review](status-015.md). The [0.16 report](status-016.md) records the source revision, results and unresolved checks. Read the focused notes for [Changes and History](history16b.md), [AI proposal review](proposal16b.md) and [Spaces](spaces16b.md).

- Start from the checkout Pod. Open More, select Compare and inspect both choices. Verify the blank B side, disabled source selectors, the namespace menus and the source retained after selecting a result. Test stale replies with in-memory operations. Keep live requests out of the replay.
- Start from a two-row selection. Swap the two targets, toggle normalizations, compare both layouts, select Helm and toggle Undeclared on each side. Check that the drift control disappears when both sides return to Live.
- The mounted inventory includes links and combo boxes. A verified key means one or more successful routes. Inspect disabled, compact and repeated instances independently. A disabled-state assertion for Send does not authorize or verify sending.
- Keep each screenshot tied to its passing activation. Rerun the same package and compare hashes independently. Re-run Electron with all reviewed scopes through the subset runner, and compare the two sets of observations and decoded bitmaps.

## 0.12 work and evidence

[The continuation plan](continuation.md) records the gaps found before implementation. Match the source pin against GitHub and compare the build from the draft branch. Keep each click local to its isolated fixture. The fixture replaces Electron navigation history and the Network report APIs with in-memory data. The transport guard still rejects unknown mutations.

| Area | Replay and remaining checks |
| --- | --- |
| Navigation, shortcuts, tabs and Network | [Control and state checks](continuation.md) |
| Inspectors, metrics and topology | [Scope checks](inspectors15.md) |
| Changes and incidents | [Revision snapshots and timeline filters](changes15.md) |
| Investigations and CIS | [Health](health15.md) |
| FinOps, Rightsizing and onboarding | [Cost and evidence](reports15.md) and [tour](feature-tour15.md) |
| Certificates and upgrade readiness | [Report filters and resource identities](security-reports15.md) |
| Argo CD | [Overview, review and application navigation](argo-widget15.md) |
| Spaces | [Repository, files and suggestions](spaces15.md) |

Use the report to distinguish actual state changes from disabled controls, excluded effects and focus-only clicks. A focus-only case must gain the intended keyboard focus, retain all other observed state and belong to the explicit allowlist. Counts by key apply to the inventoried fixture states only. Some components can only be reached with a different provider, resource, role, error or history.

## Exit criteria

A workflow is complete only when actions, state transitions, relevant read requests, keyboard behavior, errors, close and recovery all agree. Compare visual output separately. Retain the list of remaining work and report anything that could not be exercised. Destructive or external paths need a separate test scope.

## Reproduce the final pass

The baseline above records where the work started. GitHub main advanced through `d1089ef` to `dd6e982` during the review. The reference build, interaction checks and screenshots use `dd6e982`. See [the reconnect changes](reconnect.md) for the behaviors added upstream.

On macOS, run from `frontend-rune` with the locked Rust dependencies cached, Python 3.11 or newer, Node, GitHub CLI and Electron installed. Set `ELECTRON_BIN` to an absolute executable path if Electron is outside the adjacent frontend. The first two commands verify the pin and prepare dependencies. The interaction runners use isolated fixtures. A fresh checkout needs a local copy of the pinned Git object.

```sh
node parity/check-main.cjs
bash parity/build-reference.sh
bash parity/readonly/electron.sh
python3 parity/readonly/test_badges.py
python3 parity/readonly/test_network_reports.py
python3 parity/readonly/run.py
cargo build --offline --release --locked --bin kanivet-workspace
python3 parity/readonly/visual.py
node parity/components/report.cjs
python3 parity/readonly/report.py
```

Open `target/readonly/report/index.html`. Set `KANIVET_NATIVE_BIN` for screenshots of a packaged binary. Keep the tests and screenshots from the same revision together. The component inventory step validates the source and adds a searchable index. When the revision changes, review the source and refresh the component evidence before publishing a report.

The continuous replay uses a second, fixed manifest in `journeys.json`. It opens one fresh Rune scene per reference journey and window size. Each step must hit the reviewed control and satisfy its transition or explicit preservation check. Preserve the order of the Electron actions. Stop that route on an unavailable target. The manifest is static and never generated from runtime observations during testing. The report verifies the ID and scene of every step against the independent Electron replay. Compare each side's assertion in `journeys.csv`. The clients sometimes reach a similar state through different controls.

To measure changes since another build, set `KANIVET_PREVIOUS_REPORT` to an earlier report directory when running `visual.py`. The two builds must share the same Electron revision. The comparison verifies the prior native image hashes, then measures both builds against the exact same new Electron image. The report lists comparable frames in `before-after.csv`. A new frame has no historical baseline.

The visual runner requires a pair for every captured Electron checkpoint. In addition to direct click paths, it can replay reviewed prefixes from `journeys.json`. Both pointer activations and modifiers must have passed the native replay first. Typed text is limited to the approved fixture searches. Two long views need a wheel event before a keyed hit. The script refuses an offscreen click.

Each screenshot must have a matching action record and image digest. If either is missing, repeat the reference run and visual comparison. Never fill gaps from an older capture. See [continuous journeys and recapture results](sequence18.md).

Each entry in `native.json` specifies a starting scene, navigation steps and control expectations. An expectation of `?` records delivery only. A disabled-state check must leave the target untouched. The test allowlist in `tests.json` includes only synthetic cases. Review the reachable code before adding any action. Never use a broad suite as a substitute for this list.

For each remaining component, compare both renderers with identical inputs. Record which controls have no counterpart, add postconditions on both sides and replay empty, loading, denied, retry, success and restoration states. Resolve menu contents and keyboard access before measuring final geometry. Track per-control results separately from source review and whole-window pixel differences.
