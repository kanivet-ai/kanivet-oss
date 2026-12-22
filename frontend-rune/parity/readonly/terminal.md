# Terminal search review

## Baseline and reproduction

Electron 8c80f71 exposes a Find popover through TerminalToolbar and Ctrl/Cmd+F. TerminalSearch provides three matching modes, a result counter and cyclic navigation. Terminal.tsx searches the active buffer, highlights matching cells and clears decorations on close. TerminalSearch.css positions the popover 12 px from the right and 8 px from the top.

At native d4068de, inspect src/native/workspace/terminal_view.rs and console.rs. The console renders page scrolling, copy and reconnect controls. It has no search UI, index or highlights. Ctrl+F would fall through to the terminal input handler. No live session was used to discover this difference.

## Planned read-only checks

Use a fresh Rune runtime containing a synthetic VT100 buffer and a disconnected test channel. Never create a PTY or call begin_terminal. Assert that search actions produce no outgoing input. Skip copy, reconnect, launch and all other external controls.

1. Click Search in Terminal and verify input focus, empty status, disabled navigation and the overlay position.
2. Enter a query and check literal matching, count, highlights, case sensitivity, whole words, regex and invalid expressions. Repeated matches in one row count separately.
3. Exercise previous and next with buttons, Enter and Shift+Enter. Include wrapping and offscreen matches. Check wide cells and scrollback.
4. Close with the button, Escape and Ctrl/Cmd+F. Assert decorations disappear, query resets and terminal focus returns.
5. Exercise a narrow viewport and changing output. Recheck that no data is forwarded or persisted.

The comparison concerns terminal search only. Splitting, terminal sessions and remote transports are outside this run.

## Implementation and evidence

The native terminal now searches its own VT100 buffer. `console.rs` protects the input path, `terminal_search.rs` indexes physical lines and maps byte offsets to cells, and `terminal_view.rs` paints matching runs and routes the popover controls. New output invalidates the search and batches the rescan on the next render. Search state disappears when the bar closes.

The earlier 4,000-row cap prevented searching older retained output. The new defaults follow Electron's `src/services/terminalManager.ts`, `src/components/common/Terminal.tsx` and `src/components/spaces/preferences.ts`. Ordinary terminals and pod shells retain 10,000 rows, Spaces retains 20,000. Larger histories can use additional memory.

Run from `frontend-rune` with the offline toolchain and dependency cache available.

```sh
export PATH="$PWD/target/toolchain/bin:$PATH" CARGO_HOME="$PWD/target/cargo-home" CARGO_NET_OFFLINE=true
cargo test --release --locked --offline --bin kanivet-workspace console::search::tests -- --nocapture
```

All four tests passed on three consecutive replays. Three tests deliver pointer and keyboard events to the headless Rune workspace. They inject output bytes into an in-memory parser. Only the initial layout size notification is allowed in the synthetic receiver. All later search actions must leave the receiver empty. The fourth test supplies output to the parser alone.

| Test | Result |
| --- | --- |
| `search_toolbar_modes_navigation_and_focus` | At 1440 × 900 the empty popover measures 396 × 34 at x offset 12 from the right and y offset 8 from the top. Mode buttons measure 22 × 18 and actions 22 × 22. Typing `main` shows 1/4. Case and word toggles change the count to 1/3 and 1/2. Pointer and keyboard navigation both wrap. Close removes the highlights and restores terminal focus. |
| `shortcuts_bad_regex_and_live_results_stay_local` | At 900 × 560 Ctrl+F focuses the field. Literal `exit=[23]` shows No results. Enabling regex produces 1/2, then a synthetic line changes it to 1/3. An invalid expression disables both arrows. Escape closes and Cmd+F reopens with a fresh query and switches. A second Cmd+F closes it. |
| `traverse_history_across_viewports_and_ansi_wide_columns` | Active and inactive cells land on the two expected tokens after a wide character and ANSI styling. Previous wraps to the newest row and Next restores the first match in history. |
| `search_counts_each_retained_line_once_and_ignores_evicted_rows` | All three session types retain the expected number of rows. The oldest evicted line is absent. The search counts each retained row exactly once and preserves the viewport when there is no match. |

The initial opacity check sampled Rune after 15 frames and failed during a transition. One enabled button read 0.9800889. The corrected test samples after 60 simulated frames and checks 0.4 when disabled and 1.0 when enabled. No change to production behavior was needed for this correction.

## Remaining checks

Electron supplied the source and CSS reference. This run did not open a live terminal or perform a raster image comparison. The measured geometry covers the popover and its buttons. Font rasterization, hover and transition details, xterm selection behavior and matching across wrapped lines still need direct comparison. The native matcher uses bounded fancy-regex. JavaScript regex syntax, zero-width matches and Unicode word boundaries can differ. The tests do not establish throughput under continuous output, terminal tab splitting, session management or configurable Spaces preferences.
