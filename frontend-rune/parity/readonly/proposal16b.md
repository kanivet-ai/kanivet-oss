# Ask AI proposal review

**Partial.** The reference is Electron main at `dd6e982`. This comparison covers the Fix question, locally displayed proposal cards and the diagnosis sheet. The original conversation, cluster identity and resource name must remain bound to the review.

## Component comparison

| Electron surface | Rune behavior in this build | Remaining difference |
| --- | --- | --- |
| `FixChooser.tsx` and `aiChatStore.startFix` | Selecting Propose cluster change prepares the same question in the existing editable composer. Reset restores the question once. Removing an attachment leaves it detached. Cancel discards the question or restores the parked diagnosis and its unsent reply. | Electron starts an agent request on the final chooser button. Rune still requires an explicit Send. |
| `ProposalCard.tsx` | Each completed Ask response has independent cards. Reviewed identity expands to show the cluster and UID. A matching stored comparison opens in unified mode. Show patch toggles just that card. A failed dry-run falls back to the patch and an error banner. | Rune withholds raw error strings and Secret bodies. The card cannot run, reject or apply a patch. |
| `YamlDiff`, `AIChat.css`, `AI.css` | The diff is 220 points high with 11.5-point monospace text. Patch blocks use 11-point text and scroll within 180 points. Cards use an accent stripe, compact status badge, applied color and reduced opacity for rejection. | Rune uses its own diff widget. Monaco gutters, folding, syntax colors, wrapping, environment labels and pixel fidelity still need comparison. |
| `DiagnosisSheet.tsx` | Diagnosis and chat reference the same proposal state. Resource links carry the reviewed UID into the existing inspector identity checks. | Recovery after an applied change has no native workflow in this pass. |

## Guardrails and fixture cases

The composer accepts up to 32 KiB of trimmed UTF-8 input, matching the native chat route. Changes to the captured cluster or resource block the draft. The UI also checks UID and version when the corresponding row is already loaded. These comparisons use in-memory data. They cannot establish that an object is current at the API server.

A new chat, changed message ID, proposal content or review identity invalidates old disclosure and diff events. A mismatched cluster, an incomplete successful review or a known replaced object suppresses the comparison. Unrelated polling preserves the view of a matching card. Secret proposals hide their patch, summary and diff. Ordinary patch and diff text use the existing chat display redaction.

The scoped fixtures cover editing, reset, byte limits, attachment removal, cancel in a compact diagnosis window, two simultaneous cards, stale callbacks, identity disclosure, patch toggling, failed reviews, Secret masking and resource replacement. The parent test report records execution results. No fixture starts a provider or requests a backend operation.

## What remains

Electron's dry-run, reject and apply actions invoke a proposal endpoint. The current native chat service exposes none of those actions. The native preview therefore displays stored or synthetic outcomes only. Verifying the request, untrusted response, live identity checks, button interlocks, confirmation, rejection and recovery remains separate work for an isolated disposable lab.
