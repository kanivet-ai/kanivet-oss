# Native desktop 0.12 review

Electron main at `d1089ef` and native source at `0f2ee2d`. The draft is suitable for offline regression testing. The evidence does not establish equivalence or production readiness.

## Results

| Check | Result | Scope |
| --- | --- | --- |
| Rune pointer replay | 2,058 transitions, four focus-only checks and 16 disabled checks | 233 routes at 1440 × 900 dark and 900 × 560 light. No failed, blocked or already-true assertions. |
| Mounted control keys | 750 with transitions, two focus only, six disabled and 81 excluded | 62 keys involving settings, edits or operations and 19 external actions were excluded. Key reuse means this is not coverage of every instance. |
| Electron replay | 186 of 186 verified across 25 journeys | 183 confirmed clicks and three pointer-down activations at 1440 × 900. These are separate checks with different inputs and counts from Rune. |
| Rust tests | 112 of 112 selected tests passed | Isolated fixture and model tests. Other test targets were filtered out. No live login or durable change. |
| Visual comparison | 0 of 26 exact matches | Unmasked 2880 × 1800 images. Across these windows, 0.60% to 6.42% of pixels differ by more than eight levels in at least one channel. Small controls can differ substantially inside a matching window. |
| Source review | 280 files and 511 named components | Files include 12 missing, 223 partial, 30 unverified and 15 support. Components include 71 missing, 329 partial, 88 unverified and 23 support. Six source audit tests passed. |

The window percentages are not a measure of font fidelity. The largest differences are in the Fix chooser, attachment review and Network verdict. Use the report slider to align the views and inspect the original-size difference maps. The static source inventory maps 1,697 candidate interaction sites. A candidate may represent many rendered buttons or no active control in the fixture.

## Work still open

| Area | Missing standalone implementations | Acceptance evidence needed |
| --- | --- | --- |
| Node administration | Node shell, drain dialog, drain results and taint dialog | Compare eligibility, disabled reasons, option validation, cancellation and scoped UID checks. Use disposable fixtures for shell startup, eviction outcomes, retries and changes. |
| Terminal | Nested split panes | Match independent streams, divider movement, keyboard focus, close and restoration. Exercise synthetic output under sustained load before trying an isolated terminal. |
| AI | Client installation list, code locations, code review and diagnosis sheet | Compare resource evidence and navigation. Use synthetic provider, repository and worktree fixtures for conflicting changes, approval, cancellation and failure. Chat proposals are read-only. |
| Application | Update banner, project star prompt and per-view error fallback | Test startup timing, repeated failure, dismissal, saved state and single-view recovery with isolated profiles. No real downloads or external actions. |

The partial files include additional gaps in active probes, context and permission handling, remote Argo destinations, independent dock lifetimes, cross-session recovery, provider integrations, keyboard behavior and visual details. Use the source inventory for each named component and the individual workflow notes for the last checked state. Match both clients on more identical fixtures before a team release. Keep all production contexts out of the replay.
