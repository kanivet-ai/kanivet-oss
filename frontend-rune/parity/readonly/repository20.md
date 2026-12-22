# Spaces review audit · Electron dd6e982

## Findings before changes

- Compare Electron `components/spaces/ReviewFiles.tsx` with the Working, History and GitHub views in `spaces_review.rs` and `spaces_github.rs`. The Electron list tracks Viewed by group and path, separates staging states, shows progress, defaults to a matching file and wraps previous/next navigation. Native local review omits Viewed and progress. When filtering excludes the selection, native review can show “Choose a file” even with matches. Keyboard navigation moves a cursor without changing the displayed diff.
- For a synthetic pull request with changes at lines 4 and 80, Rune shows a plain list of up to 1,000 patch lines. It omits original line positions, split and unified modes, hunk navigation, file filtering and review progress. The current local preview code reconstructs full texts from a single whole-file patch, so it cannot be applied directly to sparse GitHub hunks.
- The intended fix is one shared comparison surface over local and cached PR entries, with in-memory Viewed state, source identity checks and native patch-aware rendering. Keep network identity and repository approval unchanged. Switching files in an already-loaded PR must not issue checkout, CLI, or file requests. Changing revisions or accounts must clear comparison state.
- Verification uses in-memory demo responses and the existing no-network/no-fork sandbox only. No app, real Git commands, service, provider, clipboard or external opens.


## Changes

- `src/native/workspace/spaces_comparison.rs` is the comparison surface used by `spaces_review.rs` and `spaces_github.rs`. The file list separates Conflicts, Staged, Unstaged, Untracked and committed or pull-request files. Selection wraps by button or arrow key. The current row scrolls into view and the first visible match takes over when a filter excludes the selected file. Clearing the filter restores the previous explicit choice.
- Viewed is local to this in-memory comparison. Its index identifies one entry in an immutable ordered snapshot, so separate staged and unstaged changes to the same path can be reviewed independently. A progress bar and count cover the entire loaded list even while a filter narrows the rows displayed. Refresh, source changes and the return to history or pull requests clear those marks. There is no GitHub write.
- Users can hide the file list, resize it by dragging the divider or using Left and Right, and double-click to reset the width. The preview starts in unified mode below 710 pixels and side by side otherwise. Explicit layout choices override automatic sizing.
- `spaces_model.rs::Preview::pull_patch` parses sparse hunks directly into the native virtualized diff. It preserves distant line offsets, tracks individual change positions, and sets file paths after parsing to keep path strings separate from the patch structure. GitHub totals are displayed even when a patch is absent. A discrepancy with the supplied text is identified as a partial patch. Renamed files use `previous_filename` from the same existing GET response in `backend/spaces_github.go`.
- `Workspace::space_display_entry` handles PR selection from the approved in-memory response. There is no new file read, checkout or follow-up provider request on PR file selection. The history or pull-list query is saved separately while a file filter is active. The original origin, account, checkout and head checks remain in force.

## Disconnected replay

With a demo workspace on Spaces, assign `actions::spaces_model::review_fixture()` to `s.panel.data`. This test-only fixture returns synthetic values.

1. Hit `space-working-t1`. Observe staged `src/widget.rs`. Hit `review-viewed`, `review-next` and `review-viewed`. The second row is the unstaged change at the same path. `review-progress` reads 2 / 3 viewed.
2. Enter `notes` in `repository-filter`. The selected file becomes `notes.md`. `repository-clear` restores the explicit working row. Use `review-prev` and `review-next` to wrap through the list.
3. Hit `repository-history`, enter `ada` in `repository-filter`, then hit `revision-0`. Mark it Viewed. `repository-back` restores the history filter and clears the marks.
4. Hit `repository-github`, `github-account`, `github-pulls` and `github-pr-7`. `github-file-0` has a rename and two noncontiguous hunks. `change-next` selects the first change and `change-prev` wraps to the second. `review-unified` and `review-split` change the diff layout. `review-hide` toggles the list. `github-file-1` has two hunks and `github-file-2` has no text patch. `github-back` returns to the cached PR list.
5. The fixture reports four changed files and returns three to exercise the partial list message. This check is independent of the live limit of 100 files.

## Remaining differences

GitHub review still uses a preconfigured CLI account, the first 50 open PRs, and up to 100 changed files from one bounded response. Sparse hunks omit context outside that response. Device login, a second application-managed profile, opening an external PR URL, and an expandable terminal-adjacent repository drawer remain outside this pass. The divider above resizes the changed-file list within the existing native panel. Syntax colors, text metrics and exact pixels have not been compared across renderers.

## Tests

All new tests have the prefix `view::panels::spaces::review::comparison::tests::`.

- `staged_and_working_views_track_the_same_path_independently`
- `filtered_selection_follows_matches_and_restores_the_explicit_choice`
- `sparse_pull_diff_keeps_offsets_and_uses_only_cached_patches`
- `sparse_review_keeps_late_changes_and_rejects_malformed_patch_rows`
- `committed_review_returns_to_history_filter_and_clears_marks`
- `review_divider_preserves_selection_and_explicit_diff_layout`

The offline `cargo check --offline --locked --tests --bin kanivet-workspace` succeeded. The isolated release snapshot passed all 15 selected native tests, including the six new checks and nine Spaces regressions. The offline sidecar build succeeded and `TestSpacesGitHubReadBoundary` and `TestSpacesGitHubReadSequence` passed in a separate no-network/no-fork sandbox. Local evidence is in `target/readonly/repository20-check.log`, `repository20-self.log`, `repository20-go.log` and `repository20-go-test.log`. No live checkout, provider, or cluster was used.
