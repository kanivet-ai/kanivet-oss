# Pane lifecycle after the first split

0.16 paired captures showed a close control in the Electron header and a Split Horizontal tooltip in Rune after the sibling closed. The surviving pane receives its parent's identity in CenterPaneSplitContainer. ResourceList shows a close control for any non-root identity. The close handler must leave the last pane intact. Rune used a fixed root ID for both tab ownership and the visibility decision.

## Checks before changing the implementation

- Reproduce both orientations in the isolated Pods fixture. Close the new pane. Click Close again and confirm that the sole pane and its resource tab survive. Split again and close the original side. Verify the other side survives and can be split again.
- Exercise the same transitions with native pointer events at both sizes. Save and reopen a memory-only snapshot across each change of identity. Check focus returns to the adjacent survivor in a nested split.
- Keep existing data subscriptions and stable native keys. Test old snapshots and reject invalid layouts. Leave terminal input and external resources untouched.

## Implementation

- Keep the numeric pane key and resource watches stable. Track when the original list has inherited the identity of a split container. Closing the original side becomes possible on the next split. Reject attempts to close a missing pane, the initial root, or the sole pane before clearing any tabs, dock or comparison.
- A focused pane that closes now returns focus to the adjacent surviving branch. The native session records promotion when it happened. Existing snapshots without the flag still require the original root. A snapshot of an actual secondary survivor can restore without that root.
- Match the accessible names, 26-pixel buttons, 15-pixel icons, two-pixel gaps and red hover treatment. At 400 pixels and below, reduce the padding. At 300 and below, reduce buttons to 22 pixels and icons to 13 pixels and remove the gap.
- The first reference assertion was already true before the second close. Checking DOM focus also failed in the hidden renderer. The replacement verifies a delivered click and the same connected tab element with a mounted resource table. Rune checks that its session snapshot, active list and watch identifier survive the hit. Both clients then split again and close the previously protected side.
- The initial two reference captures of the network probe review differed by 20,961 pixels above threshold while the overlay was fading. Reference capture now waits for short running animations and two painted frames, with a timeout. It skips perpetual animations. This affects recording only. The dialog was cancelled without requesting a probe.

- Two new captures revealed a lost sidebar selection after closing the original side. Rune now remembers the resource kind independently from the closed list, including its API group. Reopening an empty workspace preserves the selection. A disconnected request receiver observed a Pods watch for a populated snapshot and no list watch for the empty one. The test switched to Deployments and back to Pods and verified both row counts.

## Results for preview 0.16.1

The ad hoc signed macOS Apple silicon preview uses Rune `f1ce7ee` against GitHub main and Electron 0.9.2 at `dd6e982`. The [0.16 review](status-016.md) describes the wider comparison, Changes, History, Spaces and AI work. Use the isolated demo launcher. This follow-up exercised fixtures only, with no cluster, credential, clipboard, terminal, cloud or model operations.

| Check | Result |
| --- | --- |
| Native controls | All 2,510 checks passed across 301 routes and two sizes. There were 2,470 transitions, four preserved focus checks and 36 disabled checks. |
| Mounted control keys | 1,002 distinct keys across these fixtures. Of these, 896 have verified transitions, two have focus checks, 11 have disabled checks, 70 edits, settings or operations were excluded and 23 external effects were excluded. |
| Continuous journeys | All 422 steps passed across 26 journeys at 1440 × 900 dark and 900 × 560 light. Both sizes use the desktop Electron reference. |
| Electron | Both runs passed all 211 actions, including 208 clicks and three pointer-down activations across 138 targets. Each run intercepted 145 reads, 26 context updates and five status queries. There were no rejected effects. |
| Synthetic cases | 274 allowlisted Rust tests and six component audit tests passed. The ten Go tests recorded in 0.16 cover the unchanged service. |
| Workspace stress | 10,000 seeded state transitions included 477 in-memory restores. Every restored layout retained its semantic pane contents, focus and close button availability. These runs do not establish recovery after a real process crash. |
| Performance | With 10,000 resources and an initial 50,000 log lines, the 95th percentiles over 250 samples were 5.966 ms to resize, 5.121 ms to search, 4.833 ms to filter, 5.673 ms to append, 3.734 ms to split or close and 0.116 ms for in-memory restore. These measurements cover updates and layout only. |

## Visual results

All 54 packaged Rune captures repeated byte for byte. Of the 54 reference captures, 41 repeated exactly. The largest reference variation above the threshold was 11 pixels in the probe review. Both versions of Rune were compared with the same Electron image for each matched step. Among 52 comparisons with 0.16, 42 improved and ten were unchanged. None regressed at this threshold. Two new images cover removal of the original side. No full frame matched Electron exactly.

| Pane step | 0.16 pixels over 8 | 0.16.1 pixels over 8 |
| --- | ---: | ---: |
| Vertical split | 104,744 | 100,487 |
| Close new vertical pane | 97,417 | 88,442 |
| Horizontal split | 103,366 | 99,109 |
| Close new horizontal pane | 83,548 | 81,484 |
| Close original vertical pane | — | 29,506 |
| Close original horizontal pane | — | 36,926 |

After closing the original side, correcting the sidebar selection removed 30,074 mismatches from each new frame. The Close button now has the red hover treatment and the expected position. Rune still shows a tooltip sooner than the hidden Electron capture. The empty pane text also has small baseline and color differences.

Across all 54 full windows, 0.287% to 3.937% of the 5,184,000 pixels differed by more than eight levels in at least one channel. Compare with… has the largest full-window difference. The largest 120 × 120 region is in Network forwards, with 7,064 pixels over the threshold. Neither measurement is a functional parity score.

## Remaining work

The new file view lists all 280 reviewed Electron sources. The action manifest attributes paired steps directly to 30 files. Of the rest, 235 need paired steps and 15 are support files. This is separate from the source audit of 511 named components, which counts 401 partial, 87 unverified and 23 support. Candidate interaction sites, rendered keys and distinct workflows are different counts.

The strict release review is blocked with 58 partial, four failed and four open criteria. Priorities include transfer of pinned inspector details between panes, keyboard focus, mixed drag targets, real watch recovery and restoration after a process restart. Network forwards, remote Spaces, provider authentication, model operations and proposals still require isolated lab coverage. Visual primitives, accessibility, Windows software rendering, Linux, signed installation and upgrade validation remain unresolved. Keep the draft and the [wider release checks](status-016.md) open.
