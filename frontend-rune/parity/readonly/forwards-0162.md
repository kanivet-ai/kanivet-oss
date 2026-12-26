# Network → Port forwards

After the pane pass, Network forwards had the largest remaining 120 × 120 difference. Rune showed a one-line message. The Electron list had a filter, namespace picker, active and total counts and New forward. Existing rows also need details, local port editing, restart and status behavior.

## Work order

1. Use the isolated network fixture. Open the empty list, open the form, select the cart Service with port 80, reopen the picker, switch to auth Pod and clear it. Cancel and return to Path check. Never submit the form.
2. Use synthetic rows only for namespace and text filtering, details, edit, empty results, status, busy and stale state. Do not start, restart, stop or remove a forward. Never open an address or copy it.
3. Review the existing service and keep identity and cluster checks intact. Use disconnected channels to verify reads and pure request construction. Reject stale reads when the current panel or identity changes.
4. Replay the two widths and compare signed CPU-mode captures to the exact same reference. Review source evidence separately from interactive coverage.

## Changes and evidence

This Apple silicon preview uses Rune `24d6842` against Electron 0.9.2 on GitHub main at `dd6e982`. The [0.16.1 review](panes-0161.md) covers split panes, workspace restoration and sidebar selection. The [0.16 review](status-016.md) covers Compare, Changes, History, Spaces and AI. Use the isolated Demo launcher. The standalone app includes the live service.

- The manager now filters by destination name, namespace, kind, Pod and port numbers. Totals and the Stop all confirmation refer to the current cluster across all namespaces. Disclosures follow the saved ID. A changed or removed row invalidates its editor. Read responses are scoped to the current cluster and operation token.
- A new draft loads Pod and Service destinations, excludes typed IPs, preselects the first port hint and checks the port range. Changing the local port uses the registry ID. Creating a forward resolves a fresh object identity first. See the [service map](forward-service-0162.md). The existing Go identity checks are unchanged.
- The initial Electron assertion expected opening the form to open the destination menu in a hidden window. It did not receive focus automatically. The replay now asserts that the form appeared and clicks the input explicitly before typing. Both runs passed all 218 actions across 143 targets, including 213 clicks and five pointer-down activations. Observations agreed. The two runs intercepted 146 and 148 reads, respectively. Each intercepted 26 context updates and five status queries. There were no rejected effects.
- Rune followed the 26 continuous journeys at 1440 × 900 in dark mode and 900 × 560 in light mode. The comparison reuses the 1440-pixel Electron reference for both widths. The synthetic rows are local fixtures. Tests never requested a tunnel, opened an address, used the clipboard or connected to an external provider, cluster or model.

## Results for preview 0.16.2

The isolated native run passed 2,558 control checks across 312 routes at two sizes. Of those checks, 2,514 asserted transitions, four preserved focus and 40 confirmed a disabled state. The forwards work added 44 transitions and four disabled checks. All 436 continuous steps passed across the two sizes. The allowlist passed 278 Rust tests, including 10,000 seeded workspace transitions with 477 in-memory restores. Six source audit tests passed. The ten Go results in the bundle come from the earlier 0.16 run of the unchanged service.

The mounted inventory has 1,026 unique keys. There is a transition in at least one route for 911. Six additional keys appear during the journeys outside that initial inventory, bringing the distinct count to 917. They correspond to three GitHub file entries, two forward destinations and a topology choice. Another two have focus checks only and 11 have disabled checks only. The remaining 102 were excluded because of editing, settings, operations or external effects. A control key can appear in many states. These counts do not establish coverage of every state.

### Screenshot comparison

All 57 captures from the packaged Rune binary using CPU rendering repeated byte for byte. Of 57 Electron images, 48 repeated exactly. At most three pixels per image varied by more than eight levels in any channel between Electron runs. Each full image contains 5,184,000 pixels at 2880 × 1800. Compared with 0.16.1 using the same reference for each step, six images improved, 48 were unchanged by this measure and three were new. None of the 57 complete images exactly matched Electron.

| Network view | 0.16.1 pixels over 8 | 0.16.2 pixels over 8 |
| --- | ---: | ---: |
| Open | 109,232 | 102,572 |
| Port forwards | 110,150 | 65,712 |
| New forward | — | 446,355 |
| Select Service | — | 87,018 |
| Select Pod | — | 91,380 |
| Path check | 98,244 | 86,108 |

The Port forwards list has 44,438 fewer mismatches. Across all screens the difference ranges from 0.287% to 8.610%. The largest full-frame difference and the largest 120 × 120 region (10,701 pixels) are in New forward. Rune shows results immediately and pushes the empty state down. Electron requests autofocus and opens its menu on focus, but the hidden reference window showed the input alone. Recheck initial focus in a foreground fixture window and compare the open menu as an overlay. Keep the hidden-window evidence. Selecting the Service shows port 80 in both clients. The namespace control, field widths, hover colors, empty state and text placement still differ.

### Performance

Two independent batches each ran five times with 50 observations per operation. The table shows the 95th percentile in milliseconds for each batch. The benchmark uses a disposable local directory with external network and child processes denied. The variation warrants repeat measurement under controlled load. These numbers do not predict latency on a live cluster or a Windows machine.

| Operation | First batch | Repeat |
| --- | ---: | ---: |
| Resize | 8.325 | 5.108 |
| Filter | 8.245 | 4.653 |
| Search | 9.035 | 5.041 |
| Append | 9.758 | 4.374 |
| Split | 10.075 | 3.528 |
| Restore | 0.249 | 0.134 |

## Remaining work

The searchable index directly associates actions with 31 of 280 Electron files. Another 234 need paired coverage and 15 are support files. The source audit lists 1,697 candidate interaction sites across 511 named components, including 401 partial, 87 unverified and 23 support. A source review alone cannot verify behavior.

- Recheck focus, keyboard selection, dismissal, loading and stale target handling. Test identity replacement, watch recovery, reconnect and process restart in an isolated lab. Start, restart, stop, remove, automatic binding, address opening and copying have no end-to-end approval from this run. Keep side effects out of the read-only suite.
- Continue paired checks for pinned details, mixed drag targets, terminal sessions, real provider authentication, remote Spaces tools and worktrees, model conversations, proposal review and approval. See the [earlier findings](status-016.md) and [pane checks](panes-0161.md).
- Verify typography, platform scaling, accessibility, Windows software rendering without a discrete GPU, Linux and signed installation and upgrade paths.

The strict acceptance review remains blocked. Of 66 broad criteria, 58 are partial, four failed and four are open. Visual comparison, window rendering, visual primitives and release decision failed. Spaces tools, proposal approval, platform readiness and distribution remain open. Keep the PR in draft.
