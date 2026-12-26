# Native desktop 0.14.1 review

**Release remains blocked.** GitHub main at `dd6e982` is the Electron 0.9.2 reference. The native audit and the packaged app use `4d0b8b5`. Git ancestry and the reference pin both passed. The review uses disconnected macOS fixtures. No production cluster, real lab, cloud account, running terminal or live provider was used for these tests.

## Measured results

| Check | Result | Interpretation |
| --- | --- | --- |
| Rune pointer replay | 2,156 transitions, four preserved focus checks and 24 disabled assertions | 246 routes at 1440 × 900 dark and 900 × 560 light. All 2,184 assertions passed. |
| Mounted control inventory | 782 distinct keys changed state, two preserved focus, ten checked as disabled | 66 settings, edit or operation keys and 22 external effects excluded. Every key in the mounted inventory has a disposition. A key can appear in more than one view. |
| [Continuous journeys](sequence18.md) | 378 of 378 Rune steps | Replayed 25 ordered journeys with 189 steps in each Rune layout. The clients can use different controls and measurements. The reference ran at full width only. |
| Electron reference | 189 of 189 activations | 25 journeys with 125 distinct targets, 186 clicks and three pointer-down activations. The harness intercepted 139 reads, 25 MCP context updates and five health checks. |
| Isolated regressions | 210 Rust, nine Go and six source audit checks passed | Only the fixed synthetic allowlist was run. Unreviewed and live integration suites were excluded. |
| Full-frame comparison | 0 exact matches in 27 pairs | At 2880 × 1800, 0.598% to 4.514% of each window differs by more than eight levels in at least one channel. Repeat captures matched byte for byte in 27 of 27 Rune images and 23 of 27 Electron images. See [the four variable frames](sequence18.md). |
| Local benchmark | Five runs, 250 samples per operation | The slowest operation at p95 was resize at 4.565 ms. Includes local layout over 10,000 rows and an initial 50,000 log lines. Excludes real screen presentation, live transport and provider latency. |

The independent pointer suites do not cover the same actions. The source inventory identifies 1,697 possible interaction sites. Those sites are distinct from the keys in the rendered fixtures. There is no one-to-one coverage percentage.

The audit covers 280 files and 511 named components. File review now records 235 partial, 30 unverified and 15 support files. Named component review records 400 partial, 88 unverified and 23 support entries. No entry is still classified as wholly missing. Some changes reflect better source mapping, including an existing FolderIcon. A mapped component can still lack important behavior.

## What changed

- [Network search and probe review](network19.md) now use inline search, arrow keys and pointer highlighting, port lists and an aligned dialog with a visible offline warning. The largest full-window difference is now Compare at 4.514%.
- [Details](detail17.md) can move to the center, return to the sidebar and reopen by identity. [Deletion and replacement](replacement16.md) now give an explicit status. [Environment lists](environment16.md) filter and expand per container without resolving Secrets.
- [Inspectors](inspect17.md) cover template images, nested values, Pod image IDs and Helm loading states. [Network](netinspect16.md) links policies, rules, workloads and Services. The probe backdrop now dismisses the modal. Creating the probe stays disabled offline.
- [Health and cost](health17.md), [Rightsizing previews](evidence17.md), [topology](topology17.md) and [icons](icons16.md) have new fixtures. At compact width six topology controls required Fit before selection.
- [Chat](transcript16.md) handles inline resources, Markdown, timing and grouped activity. [Spaces](repository17.md) can review local GitHub repositories with the user's active GitHub CLI account. Login is external.
- [Node shell](node-shell17.md) requires explicit confirmation. Connection can create or reuse a privileged Pod. Only rejection, review and cancellation were tested. [Updates](updates17.md) can check public release metadata on request. The preview has no trusted automatic installer.

## Prioritized remaining work

1. **Identity and writes.** Validate context changes, reauthentication, restoration after process death, terminal disconnects, privileged Pod ownership and cleanup, port forwards and agent approvals in a disposable lab. Run read-only checks first. Keep tests with side effects separate from the read-only replay. Keep production credentials and contexts out of the test environment.
2. **Functional gaps.** Complete proposal editing and approval, worktrees, remote Spaces, in-app account switching, topology search and grouping, more than one centered inspector and persistent placement. Review unsupported resource types, keyboard behavior and accessibility. Node drain deliberately respects disruption budgets using evictions.
3. **Visual differences.** Compare focused regions as well as full windows. The largest 120 × 120 region in the probe review differs at 4,493 pixels, or 31.20%. The inspector More menu has the highest local difference at 7,860 pixels, or 54.58%. These concentrations are obscured by the whole-window percentages. Prioritize Compare, the shortcut editor and the inspector menu. Keep the offline warning visible. Measure font metrics independently.
4. **Platforms and release.** Validate Windows and Linux including software rendering, accessibility and fractional scaling. Confirm the native package naming convention, signed distribution, installation and recovery. The local Apple silicon preview is ad hoc signed only.

The strict gate remains at 58 partial, four failed and four open criteria. The failed decisions are visual comparison, window rendering, visual primitives and release readiness. The open items are Spaces tools, proposal approval, platform readiness and distribution. These judgments are broader than individual test results.
