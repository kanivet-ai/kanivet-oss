# Command palette

## Source review before implementation

Electron 0.9.2 at `dd6e982` groups rows by category and places kind definitions first. It offers a context dropdown and a chip for each result category. The selection index follows the painted sections. The current context starts selected. Home and End go to the ends, and typing a command cancels a content search. An answer to an older query must never replace a newer one. A stale hit has an age label.

Rune at `4a10d9f` walks the visible rows of the current grid and four commands. It has no context, category or indexed search flow in the palette. The command index can target a different row when grouping, filtering or switching contexts. Home and End are missing. Tab even routes blank queries and commands to chat. The Go sidecar already offers a scoped search endpoint when the index is available.

## Work order

1. Reproduce in the offline Pods fixture. Open Search, type `>compare`, select Commands and All, open Context, inspect options and close the dropdown. Keep this command-only path independent of backend access. Do not select a remote context or submit a chat.
2. Share a result model between rendering and keyboard selection. Verify explicit commands, row ordering, context transitions, category counts, arrow and boundary navigation, stale selection and result replacement. Preserve shortcut-editor behavior.
3. Exercise the request and response path with a disconnected receiver and synthetic records. Reject late, malformed, unknown-context and disabled-context results. Protect the current workspace and UID when a list changes under the selection.
4. Compare the same read-only steps in Electron and Rune at the tested sizes. Record gaps separately from verified controls. No cloud accounts, real clusters, terminal sessions, credentials, external tools or mutation handlers belong in this check.

## Implemented

- Search, pointer activation, keyboard movement and category filters share one ordered list. Sections are contiguous even when the command registry interleaves Network and Commands. Home, End, arrows, Enter, Escape, Tab and the modified Enter shortcut use that list. Type and Context are separate controls.
- The current context starts checked. Empty selection means all contexts. Disabled contexts cannot be selected. A context switch requires an explicit choice. Typing, filtering and hovering never activate an image, shell, provider or AI request.
- Ordinary live queries use the sidecar’s scoped search endpoint with a 100 ms delay. New input, a different pane, cluster or filter, and dismissed dialogs invalidate previous requests. The palette retains only a supported identity and freshness marker. Unknown contexts, invalid paths and unexpected API groups are discarded. Indexed hits marked stale show their age and lose quick actions.
- Local selection verifies the originating pane, watch, namespace, kind, name and UID. For indexed quick actions on supported objects, an explicit choice starts a fresh identity read and waits for a complete live list. The resulting UID must match both sources. A replaced object, disabled context, changed selection or watch, disconnect, reopened palette or timeout cancels activation. The tests stop at the existing confirmation dialog.
- The command registry routes to the existing native pages, including the selected access panel, Flux tab, in-place issue refresh and inspector history. Network questions prepare a path without probing it. Image references are inspected only on activation. AI questions prepare a draft. A validated inspector identity can be added as a suggestion or inferred from a reference such as “this pod”. No manifest is copied to the draft.
- The staged comparison of the filtered command and context picker exposed a mismatched icon, footer overlap, active-context ordering, contrast and vertical offset. The updated view uses the resource glyph, paints menus after the footer and adjusts the geometry, colors and context order.

## Verification scope

The paired replay and image report track the search dialog, typed command, category selection and context menu. The focused Rust tests under `view::palette` use the Pods fixture and in-memory channels. They cover keyboard order, checkbox filtering, disabled and stale rows, deferred reads, context transitions, matching UIDs, draft questions, Flux selection, refresh and reachability parsing. They never call a real service.

The integrated offline run passed all eight palette tests, including the cross-context confirmation and fresh-UID checks. The complete targeted run passed 31 tests. Visual verification is tracked separately.

## Remaining differences

Recent selections currently live in process memory. Image suggestions come from the inspected workload. Search navigation is limited to the native kind catalog and does not render arbitrary index match fragments. The AI draft handles one resource and the cluster. Separate namespace chips and autonomous investigation are not reproduced. Indexed Secret actions do not fetch raw Secret bodies for verification. A fresh Secret can be selected in the watched list, where ordinary list actions remain available. Mutation paths retain the native confirmation flow. Real-provider behavior, terminal sessions, writes and visual equality of every result state remain unverified.
