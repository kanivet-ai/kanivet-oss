# Rightsizing feature tour

At d1089ef, Electron introduces Rightsizing after the sidebar is available for 1.5 seconds and no foreground dialog, sign-in or connection issue is present. It waits up to 20 seconds for a report, then follows setup, errors, computing or results. Back follows visited steps. Skip, Close and completion remember rightsizing-v1.

The native dashboard already exposes progress, configuration, workload history and controls. Add a guided overlay attached to these existing controls. The normal offline fixture should remain deterministic. Exercise the tour explicitly in synthetic memory, including keyboard navigation, pause/resume, timing, layout, and history branches. Never save a preference, connect to a cluster, dispatch a write or use the clipboard in tests.

## Results

All three new tour tests and seven existing cost and sizing tests passed in an isolated release binary with blocked network and subprocesses. No credentials, real accounts, file preferences or cluster connections were used.

- `tour_keyboard_history_and_workload` begins in a synthetic focused window. It opens Rightsizing, navigates forwards and back, verifies the centers of the real controls and enters workload evidence through the spotlight.
- `tour_skipping_pause_and_timeout` covers an obstructing dialog, resume, Not now and the 20-second loading fallback.
- `tour_timing_placement_and_report_branches` covers initial timing, seen state, placement, unavailable sources, an error, a computing report and results.

The existing native layout snapshot records the seen ID. The demo suppresses automatic start, while the tests start the tour in memory. The native evidence step describes the available evidence and omits the Electron promise of clipboard export. Live activation, screen-reader output, compact layouts, saved preference restoration on disk and exact styling still need verification.
