# Port forward destination popover

## Reproduction and plan

The first [0.16.2 comparison](forwards-0162.md) left an ambiguity in New forward. In the hidden Electron fixture, clicking the empty input made it the active element but showed zero options before typing. Typing cart, selecting the Service and reopening the selected value reliably showed two options. The reopened state is the checkpoint for comparing the open menus. Keep the original New forward checkpoint as well.

Two extra runs of the read-only Network journey reproduced the same open-menu image in each client. The Electron form was 78 points tall. Rune stretched to 154 points, shifting content by 76 points. The menu in Electron began four points below its input and matched its width. Rune used a separate width estimate and left an eight-point gap. 363,580 pixels differed by more than eight levels on this reopened screen.

1. Assert the form keeps its height across opening, picking, reopening and dismissal. Measure the input and the menu. Use the actual pointer hit for both options at both window sizes. Do not start a forward.
2. Position the menu relative to the input with Rune's anchor and fit support. Render it over the results. Recheck active colors, spacing and the empty result.
3. Include the reopened state in the paired comparison. Rerun the isolated controls, continuous journeys and screenshots.

## Implementation

In Rune `27b0121`, the destination field reports its laid-out width to the current draft. A callback from a discarded draft cannot overwrite a later one. The list is the last child of the forward manager, anchored to the query field. Rune can fit it inside the network panel. The list matches the input width with a 280-point minimum where space permits. The highlighted row uses the selection color. Unmatched text hides the list. The New forward button stays blue during hover.

The regression test failed before the change with the measured 154-point form instead of the original 78. It now passes at 1440 × 900 in dark mode and 900 × 560 in light mode. It checks active option hit targets, width, the four-point gap, Escape preserving the selected Service, switching to the Pod, the unchanged form rectangle and cancellation. The existing tests cover the initial choice, keyboard selection and preserving list filters. No tunnel is started.

## Comparison with GitHub main

The ad hoc signed Apple silicon macOS preview uses software rendering for these captures. The reference is Electron 0.9.2 at `dd6e982`. A pixel counts in this table if at least one channel differs by more than eight levels. The full image is 2880 × 1800.

| Network view | 0.16.2 | 0.16.3 | Change |
| --- | ---: | ---: | ---: |
| Port forwards | 65,712 | 65,712 | 0 |
| New forward | 446,355 | 326,951 | −119,404 |
| Select Service | 87,018 | 87,018 | 0 |
| Reopen the Service choice | 363,580 | 91,690 | −271,890 |
| Select Pod | 91,380 | 91,380 | 0 |

The reopened view is new to the regular run. Its prior measurement is from the additional 0.16.2 capture above. The Electron image hash matches the regular 0.16.3 reference for this step. The 74.8% reduction applies to this view only. Of the 57 previously tracked images, one improved and 56 had unchanged above-threshold counts when measured against the same Electron images. No full frame matched exactly. Across the 58 pairs the above-threshold proportion ranged from 0.287% to 6.307%.

The initial form is still the largest difference. The 120 × 120 region with the most above-threshold pixels on that frame went from 10,701 to 11,160. It now contains the blue selection that is absent from the hidden Electron window. Electron requests autofocus and opens its list on focus. Verify this in a foreground fixture before changing focus behavior. The reopened menu still differs in row spacing for Pods without port hints, width, shadow and text rendering. The namespace control and empty-state text also differ.

Each of the 58 Rune images repeated byte for byte. Of 58 Electron captures, 51 repeated exactly. The largest variation above threshold was 108 pixels on Compare. The two runs both passed 218 actions over 26 journeys and 143 targets, with the same observations. These included 213 clicks and five pointer-down activations. The fixture intercepted 148 and 145 reads. Both runs intercepted 26 context updates and five status queries apiece, with no rejected effects.

## Checks and limits

- All 436 continuous steps passed across the two window sizes. Rune passed 2,558 control checks across 312 routes at both sizes combined, including 2,514 transitions, four focus checks and 40 disabled checks. The native suite passed all 279 allowlisted Rust tests. The seeded workspace run passed 10,000 transitions with 477 in-memory restores. Six source audit tests passed. The ten Go tests in the evidence are from the same service used in 0.16.
- Local benchmark p95 times are shown in milliseconds. Each batch used five runs of 50 observations per operation. The first overlapped UI testing and the repeat followed the captures. The benchmark cannot establish responsiveness on a live cluster.

| Operation | First batch | Repeat |
| --- | ---: | ---: |
| Resize | 5.171 | 4.624 |
| Filter | 4.940 | 4.446 |
| Search | 5.618 | 4.447 |
| Append | 4.406 | 4.145 |
| Split | 3.925 | 3.816 |
| Restore | 0.125 | 0.119 |

## Remaining work

Use the isolated Demo launcher. The standalone app includes live operations. This run used offline fixtures and did not connect to a real cluster, cloud provider or model, create a tunnel or perform a write through the UI.

The [0.16.2 coverage review](forwards-0162.md) and [service map](forward-service-0162.md) describe exclusions and the next lab checks. There are direct paired steps for 31 of 280 Electron files. Another 234 require paired coverage and 15 are support files. Of 511 named components, 401 are partial, 87 unverified and 23 support. The strict acceptance review remains blocked with 58 partial, four failed and four open criteria.

Test foreground focus, long destination lists, resizing, scrolling and assistive technology. Verify real authentication, identity and watch recovery, interrupted workspace restoration, the terminal and port-forward lifecycle in an isolated lab. Remote Spaces, model tools and approvals need their own end-to-end checks. Windows software rendering without a discrete GPU, Linux, distribution and upgrades still lack release evidence.
