# Application-level review

Reference d1089ef. Starting native revision 509b9dd. Review uses in-memory profiles with no account, client, cluster, browser launch or update downloads.

## Reproductions before changes

- App.tsx schedules StarProjectDialog on an untouched first paint after backend readiness. The workspace previously had only a Report a bug toolbar link. Check the idle case, focus cancellation, dismissal, Escape, Maybe later and suppression on another launch. Inspect the URLs in code only.
- ViewErrorBoundary.tsx contains an exception to the affected view. A failure building a Rune leaf or inspector could bring down the entire window. Simulate a render failure with a split open and no services. Verify isolation, retry, repeated failure, reset on selection and focus in the unaffected pane.
- UpdateBanner depends on the Electron updater. No signed native update feed or installation service is configured. Keep release installation out of this run and avoid directing native installs to Electron packages.

## Scope

All user-facing recovery remains scoped to rendering. Worker panics, platform failures, out-of-memory aborts and invalid state outside guarded views require separate investigation.

## Results

Five fixture tests passed. They cover untouched and interrupted startup, dismissal and Escape, an in-memory preference round trip, a deliberately failed populated split and a failed inspector. The first retry test chose an empty split, so it now chooses the leaf by its active resource. The live prompt uses a 50 ms scheduled wake and skips an occupied workspace. The opt-out uses the native layout profile. First paint and OS interactions still need live verification.
