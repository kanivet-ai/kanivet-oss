# Native desktop 0.13 review

GitHub main advanced from d1089ef to dd6e982, release 0.9.2, during this pass. The five changed files are release metadata and the changelog. The reference build and all 25 Electron journeys were refreshed. The native source for this report is 1bac3fe.

## Results

| Check | Result | Scope |
| --- | --- | --- |
| Native pointer replay | 2,094 transitions, four preserved focus checks and 20 disabled controls | 241 routes at 1440 × 900 dark and 900 × 560 light. No blocked, pre-existing or failed assertions. |
| Electron reference | 189 of 189 | 186 clicks and three pointer-down activations, 125 distinct targets. All network effects were intercepted before transport. |
| Additional isolated tests | 147 Rust and five Go | The Rust suite uses a fixed list. The Go tests cover review expiry, policy, taints, eviction eligibility and scope. No live operations. |
| Unmasked pixel comparison | 0 of 27 exact pairs | In 2880 × 1800 images, 0.60% to 5.57% of pixels differ by more than eight levels in at least one channel. The largest difference is the new probe review, which displays the disabled reason. |
| Source inventory | 280 files and 511 named components | Two missing files, 233 partial, 30 unverified and 15 support. Named components include 57 missing, 343 partial, 88 unverified and 23 support. Six inventory checks passed. |

The Fix chooser fell from 6.42% to 2.85% and attachment review from 5.35% to 2.67% above the same threshold. This does not measure typography fidelity. A small missing control may have a low impact on an entire image. Repeated Rune captures were byte identical for all 27 views.

## What to inspect

- Review [Node actions](node16.md), including exact target checks, force disabled and Pod disruption budgets. The change to budget-aware evictions differs deliberately from direct deletion in Electron.
- Review [Network](probe16.md) using the cached path, Live probe review, source label choice and cancellation. The native client limits active probes to named cluster targets and TCP.
- Check [terminal splits](term16.md), [startup and failed views](application16.md), [diagnosis](diagnosis16.md), [code locations](code16.md) and [client configuration](clients16.md). Live process creation, login, clipboard, installing, external browser handoff and durable mutations were excluded.

## Remaining work

Node shell and the desktop updater have no standalone counterpart. Node access can require elevated workload creation. Native release signing, a trusted update channel and rollout recovery still need design and validation. Client setup excludes the Claude Desktop bridge, automatic deep links and discovery without user action. AI code changes, worktrees, approvals, remote targets and live provider behavior remain incomplete. Other open items include resource-specific inspection, chat rendering, icon coverage, keyboard and accessibility behavior and cross-platform desktop integration.

The strict acceptance check still blocks release. Its 66 criteria are broader than these independent suites. No active production or lab cluster was used. Run any future live acceptance against an explicitly isolated disposable lab only.
