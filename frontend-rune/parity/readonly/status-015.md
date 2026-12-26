# Native desktop 0.15 review

**Release remains blocked.** GitHub main and the pinned Electron 0.9.2 reference both resolve to `dd6e982`. The ad hoc signed macOS Apple silicon preview and source audit use `459df4c`. This build is suitable for disconnected evaluation. Keep it away from production.

## Behavior verified in this pass

The [implementation plan](continuation20.md) records the gaps found before the changes. The [test plan](PLAN.md) explains how to replay the checks and compare two native builds.

- **Empty workspace.** Closing Cloud Discovery with no active cluster now shows the blue tile, title, wrapped text and button. The prompt reflects a remapped cluster shortcut. Clicking the button reopens the picker. The replay verifies both widths. The native gradients now match the Electron sRGB mixing rules more closely.
- **Resource table.** Shift-click now extends the previous checkbox in either direction and preserves earlier selections. Both apps selected five rows, then six, then seven. Rune also checked the actual keys and UIDs, a hidden anchor, name reuse, clearing, sort changes and switching resource kinds. The screenshot script verifies that the packaged build displays seven selected rows. No bulk operation was submitted.
- **Pod status.** Ready now considers completion separately from phase. The list shows the first waiting reason from init containers, then regular containers. Waiting reasons affect the badge without changing phase search. Workload badges use reported replica counts. Restart counts turn orange at three and red at six. Tests cover both themes, selected rows, missing data and a reported replica count of zero.
- **[Inspector History](history20.md).** History and Overview switch the inspector body in place. The command palette opens resource History or the full Changes feed. The timeline groups entries, filters by type, guards against stale replies, and supports revision baselines, retry and split or unified comparisons. The Pod More menu has five secondary actions. After dismissing More, its tooltip stays hidden until the pointer leaves the button. Ports opens the unsubmitted forward form.
- **Compare.** Pending, errors on either or both sides, identical resources and real differences have distinct states. Summary cards reveal the corresponding change. No reconciliation or model request ran.
- **Keyboard shortcuts.** Simply editing a context-specific `/` shortcut used to flag a conflict. The editor now waits for input. A first styling pass put rows outside the scrollable viewport, blocking 94 checks. Building the list before attaching the scrollbar fixed all 94. Tests also open a lower row, cancel and confirm the bindings remain unchanged.
- **[Topology](topology20.md).** A grouped picker keeps the graph intact while searching. Fixture tests cover namespace scope, member choice, keyboard navigation, empty results and stale index replies.
- **[Spaces](repository20.md).** Repository review tracks viewed files, restores history filters and selections, resizes the list and navigates sparse patches. The in-memory GitHub fixture covers renames, multiple hunks, missing text and incomplete responses. No account login, external repository or terminal session was needed.

## Evidence and scope

| Check | Result | Scope |
| --- | --- | --- |
| Rune control replay | 2,274 of 2,274 checks passed | 272 routes at 1440 × 900 dark and 900 × 560 light. Includes 2,246 transitions, four preserved focus checks and 24 disabled assertions. |
| Mounted control inventory | 922 distinct keys | 817 changed state, two preserved focus and ten were disabled. 70 settings, edits or operations and 23 external effects were excluded. No unclassified keys remained in these fixtures. |
| Ordered journeys | 392 of 392 Rune steps passed | 25 journeys with 196 steps at each width. State carries between steps in a journey. The Electron reference ran at full width only. |
| Electron replay | 196 of 196 checks passed twice | 193 clicks and three pointer-down activations across 132 targets. Observations agreed between runs. The harness intercepted 136 and 137 reads respectively, 25 context updates and five health requests per run. No unexpected effects were observed. |
| Focused checks | 237 synthetic Rust tests, nine selected Go tests and six source audit tests passed | No live app session, provider, Kubernetes API, real credentials or writes to external systems in the UI tests. |
| Local performance | 250 samples per operation. The highest p95 was 5.274 ms for resizing | Five runs with 10,000 rows and an initial 50,000 log lines. The measurement covers local updates and layout. It excludes screen presentation and network time. Restore uses an in-memory layout. |

The source audit covers 280 files, 511 named components and 1,697 candidate interaction sites. It records 235 partial, 30 unverified and 15 support files. Named components include 400 partial, 88 unverified and 23 support entries. A mounted key can occur in multiple views. These figures cannot be converted into a functional parity percentage.

## Image comparison

The report contains 47 pairs of full, unmasked 2880 × 1800 images with a slider, difference maps and regional zoom. All 47 Rune captures repeated byte-for-byte. Of the 47 Electron frames used here, 32 repeated byte-for-byte. Among the remaining 15, the largest repeat difference above eight channel levels was 11 pixels. The reference images are from the first run.

No screen matched exactly. The fraction of pixels differing by more than eight levels in at least one channel ranged from 0.287% to 4.126%. The largest whole-window difference is Compare after switching the second source back to Live. The most affected 120 × 120 region in the inspector More menu differed at 7,623 pixels (52.94%). Whole-window numbers can hide large local errors and do not establish text fidelity.

Both native builds were compared with the same Electron image for each of 27 shared screens. Fifteen improved, 12 had the same count and none regressed at that threshold. The first comparison showed small regressions for topology, dock dismissal and Spaces log review. Correcting the inspector gradient resolved all three. Twenty additional frames include History, Shift selection, sorting, network, log filters and closing panes. All 47 successful Electron captures have a native comparison. Many intermediate steps have state checks only.

| Selected screens | 0.14.1 | 0.15 | Change in pixels above eight levels |
| --- | ---: | ---: | ---: |
| Compare | 4.514% | 4.072% | −22,916 |
| Shortcut editor | 3.905% | 3.385% | −26,957 |
| Shortcuts list | 3.356% | 3.303% | −2,744 |
| Inspector More | 3.770% | 3.576% | −10,044 |
| Topology | 2.986% | 2.936% | −2,578 |
| Closing the dock | 3.045% | 2.983% | −3,218 |
| Dismissing Spaces log review | 3.764% | 3.702% | −3,217 |

## Outstanding work

1. **Visual and keyboard review.** Revisit the densest regions in More, Compare, pane splits and the network view. Verify typography, hover, keyboard focus, accessibility, compact layouts and unsupported resource types individually.
2. **Remaining workflows.** Complete proposal editing and approval, worktrees, remote Spaces, application-managed GitHub sign-in, larger PRs and persistent inspector placement. History uses UTC day boundaries and pages of 60. Secret history deliberately excludes snapshot bodies and drafts.
3. **Isolated lab verification.** Exercise identity changes, reauthentication, watch recovery, index search, reload and restoration after process death. Test terminal and port-forward lifecycles, provider integration and write paths separately in a disposable lab, with production credentials absent.
4. **Packaging and platforms.** Verify Windows and Linux including software rendering, scaling and accessibility. Validate signed installation, upgrade and rollback. This local build is ad hoc signed only.

The strict acceptance ledger still records 58 partial, four failed and four open criteria. The failed decisions concern visual comparison, window rendering, visual primitives and release readiness. The open decisions concern Spaces tools, proposal approval, platform readiness and distribution. These are broad review decisions separate from the test assertions above.
