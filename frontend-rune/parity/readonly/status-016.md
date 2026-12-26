# Native desktop 0.16 review

**Release remains blocked.** This offline Apple silicon preview uses Rune source `667047a`. GitHub main and the pinned Electron 0.9.2 reference resolve to `dd6e982`. The app bundle is ad hoc signed. Use the isolated demo launcher. The live executable can contact clusters and perform writes.

## Changes since 0.15

- **Compare.** The inspector used to open a live versus last-applied comparison immediately. Its menu now opens an empty second reference, compares with the first other available context, or offers available Last applied and Helm baselines. Declared references are on A and the live reference is on B. In-memory replies cover stale tokens, resource replacement, no second context and dismissal. Clicking a resource name now opens the matching inspector. The A and B badges retain manual reference editing. A parked comparison retains its layout. Narrow panes stack the selectors, and incomplete resources disable their source buttons.
- **Compare search and diff.** Each mounted remote context has one namespace read. Searches wait 150 ms after the last edit and ignore replies after dismissal. A disconnected receiver checks the exact encoded requests. Source switching, drift options and both diff layouts have paired captures. Rune now paints change markers and the initial active line alongside the memoized diff. Long lines, advanced editor commands and unsupported inspector kinds still require verification. The unsent reconciliation draft contains the bounded diff summary as text.
- **[Changes and History](history16b.md).** The feed now has range and filter controls, Freeze and Resume, refresh and partial coverage indicators. The timeline groups by local calendar day when available and reveals more rows on scroll. In the first replay a lower filter choice was offscreen and a noninteractive event lost its row identifier. Scrolling the menu before the hit and restoring the event identifier resolved both failures. The new namespace request test initially expected an unescaped hyphen. The service client encodes it as `%2D`, so the test now verifies the encoded path.
- **[Spaces](spaces16b.md).** The session finder searches on submission, follows matches across soft wraps and returns focus to the session. Program icons and colors now follow the selected program and theme. The responsive file viewer recognizes PNG, JPEG, GIF and WebP files through the existing guarded local review path. Native decoding has additional memory and size limits.
- **[AI](proposal16b.md).** Review cards track identity and show independent YAML comparisons or patches. Local questions can be edited, reset or discarded. The first paired screenshots exposed a cluster attachment left on a blank chat after Cancel. Cancel now removes that attachment or restores the previous diagnosis. Blank questions leave Send disabled. No chat was sent. The live tools toggle remains unavailable, and proposal operations are still incomplete.

## Test evidence

The [work order](continuation16b.md) and [test plan](PLAN.md) define the isolation and replay method. UI actions used only fixtures. No Kubernetes API, real cloud account, terminal session, clipboard, model or external write was exercised in the replay. The packaged build was exercised in CPU rendering mode with network and process launches denied.

| Check | Result | Scope |
| --- | --- | --- |
| Native controls | 2,500 of 2,500 passed | 300 routes across 1440 × 900 dark and 900 × 560 light. 2,460 state changes, four preserved focus checks and 36 disabled-state checks. The Changes routes contribute 142 checks and the Compare routes 134. |
| Mounted inventory | 997 distinct keys | 891 have a verified transition, two have verified focus and 11 have disabled checks. 70 editing, setting or operation keys and 23 external effects were excluded. Links and combo boxes are included. No unclassified key remains in these fixtures. |
| Paired journeys | 410 of 410 native steps | 26 ordered journeys with 205 steps per width. The reference ran at desktop width. |
| Electron replay | 205 of 205 passed twice | 202 clicks and three pointer-down activations across 137 targets. Observed outcomes agree. Each run intercepted 147 reads, 26 context updates and five status queries. There were no unexpected effects. |
| Scoped tests | 269 Rust, 10 Go and six source audit tests passed | Only explicitly reviewed synthetic tests ran. |
| Local performance | 250 samples per operation | The 95th percentile was 5.557 ms for resize, 5.313 ms for search, 4.929 ms for filtering, 4.595 ms for log append, 4.319 ms for splits and 0.148 ms for in-memory restore. Five runs with 10,000 rows and an initial 50,000 log lines measure updates and layout. Network, presentation and full process restoration remain unmeasured. |

The source audit covers 280 files and 1,697 candidate interaction sites. Of 511 named components, 400 remain partial, 88 unverified and 23 support. Each verified key may occur in multiple components and states. The fixture counts do not measure app-wide functional parity.

## Visual comparison

All 52 packaged Rune captures were byte-identical across two runs. For Electron, 43 repeated exactly, and the other nine differed by at most one pixel per frame above the threshold. No Rune screen matched Electron exactly. Between 0.287% and 3.956% of the 5,184,000 pixels in a 2880 × 1800 frame differed by more than eight levels in at least one color channel.

Of the 47 screens with the same Electron reference image in 0.15, 20 improved by this measure, 27 stayed unchanged and none regressed. Five new captures cover choosing a baseline, comparing with another context, inline mode and both drift controls. The largest whole-window difference is now the new Compare with… capture at 205,064 pixels.

| Screen | 0.15 | 0.16 | Fewer pixels above threshold |
| --- | ---: | ---: | ---: |
| Compare | 4.072% | 2.674% | 72,492 |
| Switch B back to Live | 4.126% | 2.728% | 72,517 |
| Inspector More | 3.576% | 3.249% | 16,977 |
| Cancel Fix | 3.474% | 2.018% | 75,474 |

A small whole-window percentage can hide a missing control. In the worst 120 × 120 region, More improved from 7,623 changed pixels above the threshold to 3,473 and Cancel Fix from 7,383 to 2,925. The AI live tools switch is still unavailable in Rune. After closing a vertical split, both apps show a single pane. At the same pointer position Electron shows a red close affordance and Rune displays a Split Horizontal tooltip. This is the largest remaining regional difference at 7,313 of 14,400 pixels. Review the surviving pane identity, last-pane close guard and hover geometry together.

## Remaining work

The strict release review still has 58 partial, four failed and four open criteria. None of the 66 broad criteria has complete evidence. Visual comparison, window rendering, visual primitives and release readiness fail. Spaces tools, proposal approval, platform readiness and distribution remain open. The acceptance index describes broader suites, some of which require writes. Only the scoped checks above were run for this review.

1. Reproduce the surviving-pane hover state, verify focus and keyboard actions, inspect long Compare lines and complete the remaining inspector types, text metrics and localization checks. Extend the read-only journeys to components without direct coverage.
2. Check auth changes, watch recovery, interrupted workspace restoration, terminal and forward lifecycles in an isolated lab. Remote Spaces, worktrees, GitHub integrations, live model tools and approvals need separate evidence. Keep production and write actions out of this replay.
3. Exercise keyboard and screen reader access, scaling, Windows software rendering without a discrete GPU, Linux and macOS. Verify signed installation, upgrade and recovery before release.
