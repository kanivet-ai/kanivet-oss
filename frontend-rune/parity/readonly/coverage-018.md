# Policy coverage

Compare Electron at `dd6e982` with Rune at `b79613f`. Reference files are CoverageView.tsx, NetworkPage.tsx, networkUtils.ts, Network.css, ResourceLink.tsx and styles/primitives.css.

## Findings before editing

The native page separated workloads and policies into two tabs with a text filter. A workload click expanded a description. Electron shows both tables, filters the workload table by four isolation states and opens linked resources. The native summary omitted isolation rates, progress bars, policy counts and the enforcement provider. Coverage warnings appeared after the report. Policy selectors, policy type lists, default-deny badges and the Check path shortcut were missing. The native per-policy detail view remains useful.

## Plan and boundaries

1. Replace the summary with four responsive tiles and shared table, banner and empty-state styles. Match networkUtils threshold and rounding behavior. Preserve the existing policy detail view.
2. Keep the report's original row indices when filtering. Show each referenced resource separately. Check path must only switch to Path check and prefill the source. Never execute a path check, probe or authentication action from coverage.
3. Exercise filtering, empty and warning states, the two tables, navigation and source prefilling using isolated in-memory fixtures. Include narrow width and verify empty results preserve the policy list.
4. Use the paired offline scene to compare layout and behavior. Exclude real providers, service calls, cluster access, external navigation and submissions.

## Implemented behavior

Four responsive tiles show the pod total, the percentages isolated for ingress and egress with pod counts and meters, and the number of NetworkPolicies with the optional enforcer. The report uses the percentage thresholds from networkUtils, including the less-than-one-tenth display and JavaScript's rounding of exactly representable ties. Warnings precede the cards. The shared NetworkPage owns loading, stale and error states.

The workload table has All, Open, Partly isolated and Isolated filters. The policy table stays mounted when the workload result is empty. The snapshot index always identifies the original workload. Each workload, each matching ingress or egress policy and every policy name gets an individual link. The policy rule count opens the native summary. Default-deny badges and empty policy guidance are visible independently of the workload filter. Both tables scroll horizontally in narrow panes. Check path hands off a source to the path view and leaves the destination and port blank.

The test fixture contains one Deployment with partial isolation, three pods and one ingress policy. Open and Isolated therefore have no matches. Switching back to All restores the original workload. The platform scope is empty and shop hides the redundant namespace prefix.

## First verification and adjustments

The first five coverage renderer tests passed centrally, including both 900 × 560 light and 1440 × 900 dark scenes. The paired replay exercises all four filters, inclusion of policy rows after filtering, isolated empty states, scoped population and Check path. The path handoff verifies that the exact source reference still belongs to the current coverage report. It does not start a check.

I compared the 2× raster captures for isolation.report, isolation.open-only and net-scope.platform. The first paired capture had the whole report 1 logical point low. The shared NetworkPage strip was adjusted by that amount. The four tiles, meter endpoints, headings and numeric columns were aligned horizontally. I moved shadow painting outside the horizontal scroll clip, changed the resource underline stroke and adjusted label baselines. Text rasterization, rounded corners and shadows can still differ by renderer.

## Target picker

The path form previously disappeared while editing a target. TargetPicker.tsx and AnchoredPopover.tsx keep the form in place, show filtered options only when at least one exists, and allow leaving the field without changing the prior source or destination. The native picker now mounts a listbox after the page content, anchored 4 points below the input with placement constrained to the pane. Its preferred width matches the field with a 280 point minimum. Its height is capped at 320 points. Arrow keys, hovering, Enter, Escape, cancellation and focus loss operate on the current query. Activating an obsolete option is ignored when the current choice list no longer matches.

The two in-memory picker tests cover menu alignment, stable controls, no results, cancellation, focus loss, pointer selection, arrow navigation, Service port prefilling and IP selection without a port. These tests stop before checking the path. The small Cancel button remains available on hover to native users. The browser has no equivalent button when editing a query.

The Protocol select previously inserted a row of buttons into the report. It now opens a three-option anchored menu that keeps the selected protocol visible and highlights the current option. Arrow keys, Home, End and initial letters navigate. Enter or Space commits the highlighted option. Escape dismisses without changing the protocol. The active target and protocol menus are mutually exclusive.

## Verification details

The first target picker test caught a timing issue. The width was measured after mounting the query, so the first frame could still use the default menu width. Measuring the persistent cell before activation fixed the issue. The test compares the actual left edges, widths and 4-point gap. It also checks that the port control stays in place and that clicking Protocol immediately dismisses the target query and opens the protocol menu. Both picker tests and all five coverage tests passed in the offline 20-test network run. The continuous replay passed all 46 isolation, namespace and path steps across the two window sizes. Separate offline pointer checks passed all 22 attempts on target rows, Cancel, the Protocol trigger and all three menu options, including changing from UDP back to TCP.

For coverage, the second local capture was compared directly to the pinned Electron capture at 1440 × 900 with scale 2. A pixel counts here when any RGBA channel differs by more than 8 on the 0–255 scale. The rectangles start at (304, 141) in logical points and exclude the page toolbar and sidebar. These figures describe just the captured report content.

| Scene | Rectangle size | First pass | After alignment |
| --- | --- | ---: | ---: |
| isolation.report | 1120 × 296 | 6.748% | 1.119% |
| isolation.open-only | 1120 × 340 | 4.077% | 0.671% |
| net-scope.platform | 1120 × 427 | 2.413% | 0.599% |

The follow-up Path check captures showed a 0.5-point form offset and a 1-point difference in the Check path button width. Adjusted the caption line-height, action font, control baselines and width. Pixel-level inspection still shows small font and shadow differences. The protocol options are rendered in Rune in place of the browser and OS select popup. No live cluster, provider or external probe was involved.
