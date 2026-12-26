# Spaces session finder and file preview

Compared the Rune workspace with Electron main `dd6e982`, specifically `SessionPane.tsx`, `ProgramIcon.tsx`, `LaunchMenu.tsx`, `Spaces.css`, `terminalTheme.ts`, `FilePreview.tsx`, `FileBrowser.tsx`, `FileBrowser.css`, `repositoryFile.ts` and `public/review.js`.

## Findings and changes

| Area | Finding | Native behavior in this pass |
| --- | --- | --- |
| Session header | The existing attached viewer used the generic terminal toolbar. | The 32 px header looks up the attached address, shows its 14 px program icon, program title, shortened home path and remote machine, and opens Session actions or Find. The launch selector and session rows also show the icon. Codex and Claude reuse the Electron SVG assets. Shell uses its original SVG path. |
| Search | The generic terminal finder searched while typing and offered extra modes. Its scanner treated a soft wrap as a new line. | Command+F and Ctrl+Shift+F open and focus the compact field. Enter and Shift+Enter submit a literal case-insensitive query and cycle through matches in either direction. Escape or Close returns focus to the screen. A wrapped match is selected once, including across saved viewport boundaries. Only the active result is marked. Search stays on the local VT100 buffer. |
| Session colors | The shared terminal surface forced the same dark colors in both themes. | The Spaces branch uses the Atom One Dark palette, light app colors and a theme-aware selection. The general terminal and Pod shell retain their previous palettes. |
| File review | All binary files returned a notice. Opening a file always hid the list. | Local file preview recognizes the same PNG, JPEG, GIF and WebP signatures as Electron, up to 5 MiB. Text remains capped at 1,500,000 bytes. A 760 px review container keeps the file tree beside the preview. Narrower containers switch to the file with a Back control. The footer displays the file type, size if provided and Read only. Text wrap follows file type until the user overrides it. Source find supports Shift+Enter and Escape. |

## Verification boundaries

- The Go service retains the terminal listing, working directory, checkout, Git listing, path, symlink, regular-file, identity and byte-count checks before returning inline raster bytes. It does not resolve image URLs. Diff and remote readers keep their existing behavior. The renderer additionally checks the response root, selected file, terminal address, byte count and raster signature. It never follows a preview link or fetches a file by path. SVG stays source text.
- Rune probes dimensions before asynchronous decoding. Limits are 8,192 px per side, 12,582,912 pixels and 64 MiB decoder allocation. Animation streaming starts over 8 MiB. Large compressed images that Electron may open can be rejected here. Closing a preview drops its image handle. No image bytes enter workspace persistence.
- `cargo check --offline --locked --tests --bin kanivet-workspace` passed. The focused test filters are `console::search::spaces::tests`, `view::panels::spaces::session::tests`, `actions::spaces_model::files::tests`, `view::panels::spaces::review::tests::image_preview_is_scoped_read_only_and_responsive` and `view::panels::spaces::review::tests::repository_tree_filter_markdown_search_and_back`. `TestSpacesReviewFileBytes` covers the service classifier with synthetic byte slices. Compilation alone does not establish runtime or pixel parity.
- The fixtures use only in-memory output and review payloads. The session input receiver checks for unintended sends. Tests exercise tab-bound metadata, command routing, focus return, ANSI output, wide characters, streaming updates, a 15,000-match unbroken logical line, responsive geometry, valid raster decode, bad identities, invalid image URLs, MIME mismatches, size limits and source wrap. No real session, account, checkout, service or cluster is needed.

## Outstanding differences

The app still hosts Spaces in a native panel. Session actions exposes Pin, Park tab, page navigation and Copy screen. Rename remains in the session list. A parked session detaches and returns to the list. Electron's split management, closing programs, automatic reconnection, native drag/drop, clipboard images, terminal image protocols, scroll physics, preferences, full Markdown rendering and Monaco behavior remain separate work. The native source finder is line-based. Font rasterization, fallback code glyph, cursor geometry and exact screen pixels need a matched visual review. Live session and repository integration remains unverified.
