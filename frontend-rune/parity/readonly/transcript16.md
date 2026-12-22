# Ask transcript review

Pinned Electron source dd6e982dfad8ff7ad8931af9546eb2d4bf60ae45. Compared components/ai/ChatParts.tsx, ChatThread.tsx, AIIcons.tsx and aiUtils.ts to the native Ask drawer.

## Reproductions recorded before editing

1. Load a synthetic assistant answer with bold text, inline code and a backtick resource reference. Rune strips the formatting marks and resource references are plain text. Structured finding descriptions have the same limitation.
2. Open a running exchange with an assistant start time. Rune prints a raw status string. The elapsed Working line and activity status are missing.
3. Include thinking and tool events. Rune has no safe thinking indicator. The activity disclosure uses dots, raw tool names and some raw error text. The sheet can repeat tool arguments, while tool details need to be limited to display-safe state.
4. Try malformed references, untrusted links and a resource outside the current cluster. No link may open an external URL, execute an action or jump to another cluster. Do not follow links while the current draft or running exchange is at risk.

## Verification plan

Use only in-memory chat data in the offline fixture. Check visible spans, press targets, disclosures, elapsed status, tool pairing and timing, withheld provider fields and preservation of the draft. Keep thinking payloads, private provider diagnostics, tool inputs and tool results out of visible text, hover hints and accessible labels. Leave the existing evidence and proposal approval checks intact.

## Native behavior

- Chat answers and structured findings use Rune spans for bold and inline code. The only pressable text ranges are recognized Kubernetes identifiers, each resolved through a local index. No URL, script, command or external application is dispatched. Invalid resource references remain inert. The same renderer handles fenced code and tables, including ragged rows, in the answer and diagnosis views.
- A running assistant message displays Working with elapsed seconds, minutes or hours. The existing chat poll drives updates. Earlier user messages support More and Less. Completed turns display Done, Stopped or Failed and the reported cost if available.
- Tool cards use the Electron wrench icon, allowlisted action descriptions, elapsed time and completion state. Adjacent reads collapse into a group. File changes remain separate. The active call and failure count appear in the collapsed group. Opening Thinking or a tool step reveals safe state information only. Unknown tool names, raw arguments, tool results and private reasoning stay out of labels, tooltips and transcript text.
- The assistant message is the authoritative answer. Text events identify presentation boundaries only when their concatenation matches the public answer. The sheet uses the same answer and label policy. A presentation filter also masks common credential forms and withholds private-key blocks, marked reasoning and Secret manifests. This filter cannot detect every possible sensitive value and is separate from the backend's redaction controls.
- Stream updates retain disclosure state for matching cluster, conversation, agent, access mode and message identifiers. The proposal diff is invalidated independently when the underlying message changes.

## Checks and boundaries

The new tests cover multibyte offsets, a real pointer press on the shaped resource link, draft and stale-context guards, table and code rendering, elapsed boundaries, disclosure persistence and reset, and visibility after expanding simulated thinking and activity. The synthetic runtime uses a disconnected demo workspace and an isolated process with network and process creation denied. No agent, model, cluster or external application was used.

Thinking text and raw tool details are deliberately withheld. Status and error wording are conservative, and elapsed updates depend on the existing polling cadence. Unknown resource kinds are inert. Pixel fidelity of live transcripts and untrusted provider output was not evaluated.
