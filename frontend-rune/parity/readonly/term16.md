# Normal terminal splits

## Before implementation

Electron `TerminalContainer` and `TerminalSplitPane` keep a recursive split tree. A split retains the original stream and creates an independent sibling. Horizontal means top and bottom, vertical means left and right. Dividers range from 20 to 80 percent. Each leaf has a focus target, a close affordance when split and a local search overlay.

In Rune the normal terminal panel holds one parser and one input channel. Connecting a second session replaces that instance. Only the current parser receives output, the screen has one static key and no divider or leaf controls. Pod shells and attached Spaces use this same surface and need to stay separate from normal local splits.

## Plan

Preserve the focused console as the only target for input and paste. Add a recursive layout and separate parser and output routing per leaf. Collapse only the chosen branch on close and retain the survivor's identity and history. Verify synthetic buffers, independent updates, search and drag behavior with mock channels. Never start a shell, send terminal input or invoke a real PTY in these checks.

## Implementation

- `terminal_split.rs` tracks the split tree, focus and independent VT buffers. The tree reuses existing workspace geometry and divider limits. The focused console remains the sole keyboard and paste target. Outputs are dispatched by stream identity. Closing drops only the selected leaf's channel and ignores late output.
- `terminal_split_view.rs` renders nested horizontal and vertical dividers, leaf hover controls and a focus ring. Search state stays with each buffer. A narrow pane can display its search controls over the neighboring area.
- `console.rs` preserves the existing launch and reconnect route. Only a normal local terminal offers split controls. Pod shells retain the resource identity check and Spaces retain their attach semantics.

## Validation boundary

All replay buffers and channels are synthetic. Existing search tests supply text only to the local find control. The split-button test places an in-memory receiver at the request boundary with no connected worker, then inspects each local request envelope and the resulting geometry. Input assertions allow only dimensions on the disconnected channels. No command handler, session, PTY, real stdin or network peer was started. Live PTY connection and teardown, process lifetime, native window resizing and pixel-level parity still require separate verification.

## Results

The offline workspace check succeeded. All ten exact sandbox tests passed, including six split tests and four existing search tests. The button replay clicked Split Vertically in the original leaf, then Split Horizontally in its new sibling. It verified the two local-only request envelopes, three independent stream identities, focused pane, two dividers and nested screen geometry.
