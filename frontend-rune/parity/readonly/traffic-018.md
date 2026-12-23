# Network traffic

## Reference and gaps

The target is Electron `dd6e982`. Read `components/network/TrafficView.tsx`, `NetworkPage.tsx`, `networkUtils.ts`, `PathChecker.tsx` and `Network.css`. Tests use controlled synthetic responses and a workspace without a service connection.

- Electron has a count, source label and a window group for available telemetry. Rune had a separate time range row and a last-minutes caption that did not show the count. The window group should disappear without telemetry.
- A flow has separate source and destination names, a distinct service suffix, protocol, rate, error or drop percentage, p95 and an action column. Rune showed one text line and an optional disclosure, omitted p95 and used different rate units and precision.
- Electron offers Check path only for resolved endpoints. The destination service takes precedence over its workload when forming the reach query. The resulting path check is a snapshot evaluation. The separately confirmed live probe must remain untouched.
- The no-telemetry view needs its explanation, source status labels, diagnostic hints and warning. An empty window is different from missing telemetry. The Network page handles loading, stale responses and errors.

## Verification order

1. Test formatting boundaries for rates per second and per minute, percent precision, dots, and absent p95. Compare labels for Istio and Hubble.
2. Traverse the three windows and the existing row disclosure, then activate Check path in the in-memory fixture. Verify both endpoints, the path verdict, and absence of a live probe or service connection.
3. Render missing data, no telemetry, diagnostics, zero rows and unresolved workloads at both window sizes. Check the narrow table remains horizontally reachable and stable after refresh.
4. Compare the paired desktop captures and record unverified cases separately.

## Changes

`network_traffic.rs` uses the Network coverage table and section controls. With a 1440-point window the reference traffic card spans 1120 points. The two endpoint columns consume 300 and 340 points respectively. Four metric columns and the action column use 70, 80, 80, 70 and 96 points. The grid retains the CSS minimum of 820 points and scrolls horizontally in a narrow pane.

The summary reports the flow count and source. Istio uses Errors and Hubble uses Drops. Low request volumes display a per-minute rate. Percentages follow the same decimal formatting as coverage, with an explicit less-than reading below 0.1%. The error indicator uses green at zero, orange for a positive value below 5%, and red from 5%. An absent latency displays an en dash.

The table preserves the optional native row disclosure with service names and errors or drops per second. Clicking Check path is a separate action. The button rechecks the context, active tab, row index and captured response before invoking the path handler. An unknown endpoint does not expose a path button. A distinct destination service is shown after the workload.

## Replay targets

| Rune key | Expected result in the paired fixture |
| --- | --- |
| `net-flow-summary` | `1 flows · from Istio` |
| `net-15m`, `net-1h`, `net-5m` | Selected window index 1, 2 and 0 respectively |
| `net-flow-protocol-0`, `net-flow-rate-0` | HTTP and 4.5/s |
| `net-flow-errors-0`, `net-flow-p95-0` | 0.2% and 19 ms |
| `net-flow-0` | Optional native row details |
| `net-flow-check-0` | Path from shop/checkout to shop/cart, allowed on TCP 80 |
| `net-traffic-empty-text` | No traffic in this window. |

The isolated Electron `rates` sequence passed all six transitions, including returning to five minutes before checking the path. Switching to platform in coverage and then opening Traffic showed the empty-window message. That namespace remained selected until the next scope change.

## Observations

The initial synthetic Rust run passed all three traffic tests at the applicable fixture sizes, 1440 × 900 dark and 900 × 560 light. The narrow table was scrolled to reach Check path. No workspace in the tests had a service connection, a probe review or a probe response. The paired `rates` and `net-scope` journeys matched all 26 recorded network states across the two sizes.

The first 1440-point dark captures used a 2× raster. In the 2260 × 236 pixel body region beginning at (600, 274), 33,249 pixels (6.23%) in the populated report and 5,670 (1.06%) in the empty view differed by more than eight levels in at least one color channel. The controls and table began two physical pixels below Electron. Follow-up adjustments cover the shared title strip, card shadow and Check path baseline plus the traffic-specific namespace tone, status dot and percentage spacing. This measurement is for the initial captures.

The next paired captures in `staged18p` reduced those counts to 5,323 / 533,360 (1.00%) and 1,869 / 533,360 (0.35%) respectively, measured at the same coordinates without translation or a text mask. The populated table alone was 4,400 / 293,800 (1.50%). Remaining differences include text antialiasing and the Check path baseline. These figures measure this specific body region and fixture, not the entire application.
