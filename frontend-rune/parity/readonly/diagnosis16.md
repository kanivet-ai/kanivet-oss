# AI diagnosis sheet review

Reference at d1089ef in frontend/src/components/ai/DiagnosisSheet.tsx, chatUtils.ts, PaletteAsk.tsx and AIChat.css.

## Gaps recorded before implementation

1. Open a scoped Ask conversation with a completed assistant response. Rune has the transcript and evidence blocks but lacks the separate diagnosis sheet and its latest-question view.
2. Select an earlier exchange, minimize with Escape or Command+J and return to the same conversation. Rune has no equivalent path preserving pending work, draft and evidence.
3. Review a diagnosis with tools, referenced resources, findings and a long answer. Rune lacks the sheet's grouped timeline, limited references, full-answer disclosure and follow-up field together.
4. Use a resource in findings to inspect details, view logs or topology, or prepare a reviewed fix. Rune lacks scoped shortcuts from a diagnosis.

## Invocation and checks

The reference defines sheet behavior for an explicitly requested sheet with automatic submission. The current palette uses the panel and keeps review before sending. Keep its behavior. Add a native Open diagnosis control for an existing scoped Ask conversation so the sheet is reachable without adding automatic submissions.

Exercise controls with synthetic conversations and local demo fixtures only. Check stale and foreign identities, pending state, cancellation, draft preservation and navigation. Do not send messages, request live AI, write resources or run external commands from the UI.

## Native implementation

- Open diagnosis appears on a selected Ask conversation bound to the current cluster and chat identifier with MCP disabled. Opening, minimizing and reopening keep the same panel, pending operation, transcript and unsent question. The palette and cluster prompt keep their original submission behavior.
- The sheet shows the latest question and context labels, Access and permission details, earlier exchanges, elapsed time, paired tool results, up to eight deduplicated references, structured findings, evidence, an expandable Markdown answer, proposals, error states and the existing composer. Tool inputs, tool results and private thinking are excluded from the answer.
- The close control, outside press, Escape, Command+J and Continue in chat return to the conversation. Resource, topology and log navigation park the completed sheet in its owning grid until Back to diagnosis or explicit dismissal. This temporary session is excluded from saved layouts.
- Logs check the exact object identity before opening a stream. Resource links require a supported API and kind, valid names and matching cluster. The Fix with AI control prepares an unsent, bounded draft for the existing fix chooser. It does not submit a message or invoke a patch operation.

## Verification

The isolated release run uses only a demo workspace and synthetic chat JSON. Network, child processes and writes outside the temporary directory are denied. Five diagnosis tests exercise pointer and keyboard behavior, access disclosure, question preservation, scope, stale replies, pending runs, links, topology, logs, fix cancellation and compact-window scrolling at 900 × 560. The default viewport is 1440 × 900. Six existing Ask and evidence regressions exercise the shared controls. The first log replay exposed an uninitialized synthetic list. Initializing its local watch after detaching the sender resolved that failure.

## Limits

Pixel equality, live agents, live streaming, actual cancellation, external code changes and cluster writes remain unverified. The native entry button and Back to diagnosis affordance are additions. Active runs can be minimized but cannot be parked for a resource handoff. The sheet uses the existing native allowlists for resource inspection and log targets. Proposal cards retain the native preview-only approval boundary. Animation timing and tool wording can differ from Electron.
