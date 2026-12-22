# Health and investigations

Compared with Electron at `d1089ef`. The native Issues list filters, groups and expands descriptions. Audit has generic resource rows. The overview lacks the health summary, inspectors lack health findings, and there is no investigation shelf, recovery check, or CIS report. The shared Go health handler is GET-only in the native service. CIS is unregistered.

## Work plan

- Reuse the shared CIS service with the same GET-only boundary as the health report. Verify visible statuses, profiles, profile-local filters, control sections, scanner evidence, inaccessible information and retry. Never write provider preferences or exceptions.
- Add health summary, per-resource evidence and a session-local, cluster-scoped investigation shelf. Check recovery using the originally reviewed target and UID. Report replaced objects, absent status, stale generation and reset counters accurately.
- Recheck against synthetic responses only, including stale data and resource replacement. Never connect to the shared service, providers or clusters in this replay. No note persistence, clipboard or remediation action is exercised.

## Implementation and evidence

Added summary navigation, resource findings bound to the inspected identity, investigation links, a per-cluster case shelf, event, change and history views, a handoff preview, and opt-in recovery monitoring. CIS now uses the shared read-only handler with profile selection, scored and status filters, grouped controls and evidence. The offline Go service build succeeded. It was never started.

Six sandboxed Rust tests passed with synthetic fixtures. They exercised overview navigation, UID binding, stale request rejection, recovery across restarts and replacements, the case evidence and handoff flow, and CIS filters and disclosures. These checks cover state and rendered controls. They do not measure pixel differences.

Investigations and notes are in memory for the session. Cross-session restoration, every log and history deep link, external sharing, CIS exception writes, export and AI actions remain outside this coverage. Real provider behavior, live scan responses, timing and visual equivalence have not been verified.
