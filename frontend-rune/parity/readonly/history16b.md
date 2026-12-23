# Changes feed and inspector History at dd6e982

## Findings

Electron’s `ChangesFeedPage.tsx` requests up to 1,000 entries for the most recent 24 hours by default. It supplies four independent server-side filters and can freeze the end of the window. The previous native panel requested 500 entries with no time range or server-side filters. A text search and collapsed rows hid the source details and the relation between changes and resources. Both native timelines sliced the source timestamp for their clocks and grouped days in UTC.

## Native changes

| Reference | Rune behavior |
| --- | --- |
| `ChangesFeedPage.tsx`, `services/api/changes.ts` | `changes_feed.rs` sends the 1h, 6h, 24h, 7d or 14d window, namespace, kind, category and source to the existing GET route. Freeze preserves the upper and lower bounds until Resume or a range change. Namespace options combine the active cluster’s loaded namespace list with the selected value and the subjects on screen. Kind options preserve the selection and use the kinds supplied by the service. |
| `hooks/useEvidence.ts` | `changes_state.rs` refreshes a mounted, unfrozen feed 60 seconds after a response. A repeated read keeps the previous results visible. A new filter clears them and supersedes the earlier response token. Cluster mismatches are rejected. The status bar shows collection time, result count and refresh state. A partial response, empty result, loading state and failed read have distinct messages and retry behavior. |
| `ChangeEntryRow.tsx` | The feed and inspector share day cards, categories, actors, fields, current and baseline badges, age, origin links and a draft action. A subject opens a pinned inspector. Helm releases remain plain text. The linked inspector accepts namespaced ControllerRevisions, Argo CD Applications and Flux Kustomizations under their respective API versions. The native workload row retains a separate shortcut to resource history. |
| `utils/changes.ts`, `ResourceHistory.tsx`, `RevisionDiff.tsx` | `changes_clock.rs` uses each timestamp’s system offset for local calendar days, including daylight-saving transitions. Demo timestamps use a fixed clock in UTC. Both timelines reveal the next 60 rows automatically when scrolling reaches the end of the rendered group. Revision choices include local times, and the inspector uses a 360-point diff viewport. |
| `ai/aiContext.ts` | The unsent change draft includes the resource identity, summary, actor, fields and at most 60 field deltas. Snapshot text stays out of the draft. Secret resources have no draft action and secret-category changes omit deltas. |

## Read-only checks

The synthetic fixtures cover local midnight, two daylight-saving transitions, encoded query parameters, the refresh interval, superseded reads, a mismatched reply, combined filters while frozen, incomplete coverage, a 62-row feed, namespaced links and safe draft content. The button manifest exercises the filters and their resets, Freeze and Resume, retry, subject and origin navigation, the history shortcut, and baseline and layout controls at desktop and compact sizes. The isolated pointer run passed all 71 Changes checks at each of 1440 × 900 and 900 × 560. The parent run report contains the individual results. No fixture starts a service, sends a conversation or contacts a cluster.

## Outstanding comparisons

The desktop and compact button checks establish behavioral evidence. Feed geometry, typography, keyboard behavior of native selectors and the exact colors still need paired captures. The clock uses a 24-hour English day-first format. Electron follows the user’s locale. Freeze uses second precision and superseded network requests are ignored on arrival. The native refresh timer has no browser visibility callback. Draft details appear in the editable prompt rather than separate context chips. Testing service timing, cancellation and authorization failures against an isolated lab remains open.
