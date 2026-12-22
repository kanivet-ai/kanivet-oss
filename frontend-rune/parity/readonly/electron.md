# Read-only Electron button replay

Use the pinned desktop fixture, the same source and data as the pixel captures. The first pass covers these routes.

| Entry | Actions | What must change |
| --- | --- | --- |
| Picker | Manage Groups, open and cancel a blank form, Cloud Discovery, AWS profile fold and selection, Azure subscriptions, GCP projects, reveal and hide an empty SSO form, return to Quick Find | Active tab, form visibility, checked controls and restored source selection |
| Header and tree | Show controls, open and dismiss the new-tab picker, search and clear shortcuts, open command search, toggle sidebar sections and expand resource groups | Buttons, palette, resource labels |
| Resource list | Sort columns, select individual rows and all rows, clear, filter, open and close both pane splits and open Compare | Sort marker, checked rows, counts, pane count and picker names |
| Comparison | Swap the two fixture objects, toggle status and metadata, switch layouts, switch live and last applied | Picker identities and active controls |
| Inspector drafts | Open Explain and Optimize separately. Open Fix, review attachments, switch modes and cancel | Exact prompt for the selected Pod, attachment visibility, active mode and dismissal. Do not select a directory, start a fix or submit a message. |
| Inspector | Toggle sections, History and Overview, More, topology and read-only AI panels | Expanded states, contents, menu items, selected view |
| Log viewer | Filter by severity, toggle display options, pause and resume, search, cycle matches, follow latest, previous logs, request review without a selection and dismiss, close logs | Counts, active position, warning and dismissal |
| Topology | Open the sample resource graph, change graph display controls | Node count, minimap state or overlays |

Only use the listed local UI paths. Never submit the forms. Never start discovery, log in, change cluster configuration, run a terminal, send a prompt, execute a bulk mutation, interact with credentials, install anything, copy data or download files. Compare uses a pure in-memory response. Log review runs without a selection and stops at validation. Treat origin requests as blocked even if the UI can still render an unavailable state.

The machine-readable result records an actual pointer target, precondition and observed postcondition. Open forms, read-only views and filter options are separate from writes. Hidden, disabled or off-screen targets without a verified hit test must remain visible as gaps.

## Running the reference

Run from `frontend-rune` with the prebuilt fixture at `target/reference/build/index.html`. Use `parity/build-reference.sh` separately to refresh it if needed. The replay verifies the listed component sources against the pinned Git object and checks the fixture files before loading. Use Electron 28.3.3, which defaults to the sibling frontend installation. Set `ELECTRON_BIN` to an absolute executable path for a different installation.

```sh
bash parity/readonly/electron.sh
bash parity/readonly/electron.sh --only=groups,cloud,accounts
```

The full run writes `target/readonly/electron.json` and selected PNGs under `target/readonly/electron-shots`. A subset writes separate outputs. Each journey starts with a fresh in-memory session and the same 1440 × 900 dark fixture, with the renderer sandbox enabled and a temporary profile. The session accepts only GET requests to files in the local build. The application tries to sync MCP context and query cluster health automatically. Both calls are canceled before transport and counted. Network-backed views can show empty or unavailable states. The renderer intercepts clipboard access, submissions, downloads, navigation and unexpected pointer targets.

The result's `distinctTargets` counts unique activated selectors. Some are inputs and some represent different states of one control. The route name, fixture scene and selector identify a test. Treat `nativeKey` as a candidate match for review. A shared key alone cannot demonstrate parity. The inventory includes candidates from intermediate states, even if they are disabled or covered by an overlay. It cannot serve as a denominator for app-wide coverage.

## First pass and corrections

The initial 156-step plan produced 117 passes, five failed outcomes and 34 blocked steps, including dependent steps stopped after a failure. The following observations refine the replay.

- Manage Groups renders Cancel as an icon with a title. Cloud Accounts opens on pointer-down, which consumes the later click. The original pointer-down exception requires the account list to appear.
- Sorting shows uppercase headers. Specification starts expanded. More keeps a hidden menu mounted. Closing a split leaves a close button on the remaining pane, so the check counts pane leaves.
- A new log search starts with no selection. Next jumps to the last match, wraps around on another Next, and Previous returns to the last match.
- Integrations has only Helm in this fixture. A disabled integration is needed to exercise the two Not detected transitions. They remain listed as unavailable. Added separate journeys for New Tab and shortcut search, and checked Follow latest after match navigation.

Actions that require a live connection, unrepresented fixture states, other window sizes, keyboard navigation and visual equivalence remain separate checks. The replay verifies the named state changes in the reference renderer only.

## 0.12 replay

The full reference run now covers 25 journeys with 183 confirmed clicks and three pointer-down activations, including two Network target selections. The matcher hovers before locating the input or edit control and checks the real activation target. The shortcut editor enters capture mode, then cancels. Network checks all four tabs, selects both targets and verifies the cached-path verdict. The fixture captures navigation history in memory, and uses synthetic targets, coverage, flows and path data. The network guard stays active throughout the run.
