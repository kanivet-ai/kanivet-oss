# Network search and probe review

Electron `dd6e982` was recorded on a disconnected profile. The 0.14 Rune build put the query below the form, showed pod counts instead of ports and did not update keyboard selection when hovering. Its probe availability warning pushed the buttons below the Electron positions. The goal was to preserve the warning and focus while matching the form, dialog and actions. No live probe or cluster access is part of these checks.

## Behavior

- Activate **To** in the empty path form. The input must appear at the field and receive focus. Hover over the cart Service, press Enter, reopen the field, type another query and press Escape. Both widths now keep cart selected with port 80. The test checks the field centers and the focused target.
- Source options exclude Services and typed addresses. Destination search accepts valid IPv4, IPv4 with a port hint and IPv6. Selecting an IP never infers a TCP port from the hint. Invalid addresses are rejected. The picker shows up to three ports and an ellipsis for longer lists.
- The probe dialog emphasizes the effect, uses monospace for the namespace and tool, and keeps the short demo warning beside Cancel and the disabled Create button. Longer errors wrap above the actions. Replay verifies the checkbox, Cancel, backdrop and disabled state without submission.

## Image checks

The comparison uses identical Electron bytes for 0.14 and 0.14.1. Percentages count pixels with a change above eight channel levels at 2880 × 1800. Each tile is 120 × 120 pixels. The two worst tiles in a row may be at different locations.

| View | Window before | Window after | Worst tile before | Worst tile after |
| --- | ---: | ---: | ---: | ---: |
| Probe review | 5.456% | 3.024% | 64.22% | 31.20% |
| Path check | 4.096% | 3.374% | 45.46% | 39.07% |
| Network open | 2.561% | 2.107% | 33.88% | 31.39% |
| Port forwards | 2.306% | 2.125% | 51.22% | 49.06% |

Only these four Rune screenshots changed. Network open is also one of the four variable Electron frames. All 27 repeated native captures matched byte for byte. Remaining differences include the anchored option menu, blur behavior, compact wrapping, tab pinning, font rendering and the native offline warning. Live probes remain limited to named TCP destinations with explicit confirmation.
