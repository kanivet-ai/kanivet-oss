# Cluster and workspace navigation

## Starting evidence and order

The [0.16.3 review](forwards-0163.md) ended with 31 Electron files directly named by a paired step. The first priorities are the user's reported cluster and sidebar behavior. Use the same offline desktop fixture on Electron main at `dd6e982` and Rune. Capture a mismatch before adjusting behavior. Keep failures visible if there is no equivalent safe route.

1. Enter a partial cluster name in Quick Find, check the exact result, enter a query with no matches and recover by switching tabs. Exercise Available clusters search independently. Check the underlying group form cancel and modal buttons against their owning source files.
2. Select a namespace, filter options, reset to All, and check that the sidebar continues to show the cluster totals. Check the active list, changes of resource kind and per-pane selection. Use synthetic HTTP and stream results to test stale values and late messages.
3. Open the palette from the tab bar. Search only for a local command. Inspect category selection and context expansion. Never execute a command. Compare normal and compact widths, keyboard dismissal and focus.
4. Review the remaining source files by feature, including stale data and restoration. Record per-action assertions, compare screenshots and verify the whole offline suite. Keep approval, clipboard, provider sign-in, forwards, terminal input, settings and write actions outside the UI replay.

## List failures

The React resource list places a connection overlay over the failed table and leaves the other panes available. Rune has a status chip but no equivalent overlay. The reference store clears the active list on Retry now. That suggested that old rows would vanish. The first paired retry failed this prediction. Electron continued displaying all 13 rows while changing its warning to Syncing. Preserve the cached rows and verify the actual message and count in both renderers. The native banner also reports a partial list when the age of a previous snapshot is unavailable.

Reproduce with deterministic Pods fixtures for a stopped service, a lost stream, syncing rows and stale rows. Never start the service or a WebSocket. Keep tab and sidebar input available while the failed table blocks stale selection. Test retry, a late stream message and recovery through a memory-only receiver. Retry on the reference must use only the disconnected fixture store and its in-memory subscriptions. Confirm the stale and syncing descriptions and preserve the previous split retry test.

## Follow-up from the screenshots

The first retry capture showed a blank strip. Electron had updated the DOM, but the banner CSS reserves the space, waits 500 ms and fades in. The controls read **0 items** while all **13 cached rows** remain visible. These are three separate assertions. Rune now reserves the strip, delays its entrance and clears the focused count until the replacement subscription starts returning its list. The timing check advances Rune's renderer clock. The Electron check waits for the reference animation and verifies visibility. A narrow, clipped description retains its tooltip.

The connection card initially wrapped the lost-stream message to a second line. Correcting the card and text metrics restored the single line. Failed watches carry the subscription identifier. The rest of the window remains available, the affected namespace selector dismisses and a late error from a previous watch cannot disable the next list. The offline replay holds the spinner at a fixed phase. The live UI requests animation frames only for a visible lost watch.

## Changes and reproducible checks

The reference is Electron 0.9.2 at `dd6e982`. The Rune implementation and replay source are at `7cdf896`. Use the [read-only plan](PLAN.md) and the committed manifests. The [four negative controls](test_badges.py) catch missing inactive counts even if both clients lose them, duplicate nodes, a repeated width, an incorrect header and dropped cached rows.

| Area | Paired steps | What the replay checks |
| --- | ---: | --- |
| [Quick Find and Manage Groups](picker-017.md) | 14 | Filter, empty results, remount, expand, collapse, empty drop target, open alias and group drafts in separate windows |
| [Namespace selector](namespace-017.md) | 5 | Filter, select, reopen, clear and count the rows under each selection |
| [Command palette](palette-017.md) | 16 | Local command query, type filters, four Network entries, Pod query, select another context, reset to all and dismiss |
| [Tab menu](tab-menu-017.md) | 3 | Verify the secondary click target and eight entries, split right and close the new pane |
| Service and watch failures | 5 | Compare card, header, banner and cached rows for offline, lost, syncing, stale and retry |
| Existing journeys | 218 | Previous detail, logs, network, comparison, shell, discovery, topology, navigation and layout checks |

Both Electron replays passed all 261 steps in 38 journeys at 1440 × 900. Rune passed all 522 steps across that dark layout and 900 × 560 in light mode. The comparison checks 250 individual badge labels in 34 paired states. It compares all 10 interruption states. The additional 324 native routes produced 2,568 verified pointer results, four focus checks and 40 disabled checks. A key passing on one route does not establish that every handler sharing that key works.

All 317 selected native tests passed. The stress run completed 10,000 transitions with 477 decoded restores. Two further sets of five local CPU benchmarks measured the following 95th percentiles in milliseconds. Each cell covers 250 samples from the synthetic burst test. Window presentation, real transport, live cluster load and user input latency are outside this measurement.

| Operation | First set | Second set |
| --- | ---: | ---: |
| Append | 3.523 | 3.533 |
| Filter | 4.526 | 4.417 |
| Resize | 4.786 | 4.642 |
| Restore | 0.118 | 0.121 |
| Search | 4.634 | 4.670 |
| Split | 3.106 | 3.084 |

## Visual and functional limits

The ad hoc signed Apple silicon build ran in an isolated profile with CPU rendering. The 90 comparisons use the entire 2880 × 1800 image. Each original is retained with a difference image. All 90 Rune captures repeated byte for byte. Of the 90 Electron captures, 69 did. The largest reference variation above eight levels per channel was 12,460 pixels on the Network category in the palette. Treat small changes as observations until the reference is stable.

No pair was pixel-identical. The share of pixels differing by more than eight levels on at least one channel ranged from 0.287% to 6.307%. The largest difference is still the initial [New forward destination menu](forwards-0163.md). Electron autofocus in the hidden fixture differs from Rune. Typing, selecting and reopening are separately tested. This is a raw screen comparison. It cannot establish a percentage of typographic or functional parity. Against the 58 prior views, 35 had fewer pixels above that threshold, 13 were unchanged and 10 had up to 216 more. The other 32 captures are new.

The audit examines 280 files, 511 named components and 1,697 possible interaction sites. Direct replay now names 40 files, up from 31. The generated remaining list contains 225 application files with 1,217 candidate sites and excludes 15 support files. Of the 225, 21 have unverified source reviews and 204 have partial reviews. Paired coverage of a file is not proof of every path through it. The strict acceptance decision stays blocked with 58 partial, four failed and four open criteria.

The initial command-context experiment uncovered an additional difference. Electron reruns indexed search on context changes even when the query starts with `>`. It can lose a local command list when the index is unavailable. Rune keeps local commands visible. The final replay separately verifies local category filtering and changes of context for an actual Pod query. It does not claim that the command-query edge case matches. The [palette review](palette-017.md) describes the remaining search work.

No live cluster, kubeconfig, login, import, provider operation, terminal, tunnel, clipboard or mutation action entered the replay. The existing Go checks in the local report are prior evidence for an unchanged service. They were not rerun here. Windows, Linux, physical shortcuts, hardware rendering, authentication and real-service behavior still need separate evidence.
