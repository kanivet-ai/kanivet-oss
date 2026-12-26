# Code locations and changed files

## Before implementation

- Open AI & MCP settings. Electron renders saved code locations, remote or folder details, chart labels and add or remove controls. The native settings currently skip from agent information to activity.
- Open Fix with AI for a resource, then select Prepare code change. The native chooser disables its action, offers no location list or matching, and never opens a review. Electron ranks source matches and shows a repo status, pending work and the branch choice.
- Open an existing checkout in Spaces and select Changes. This is the only native path that lists working files and previews them, with no route from AI. Electron `CodeReview` shows a selectable list, a diff, binary notices, preexisting badges and explicit file actions.

## Scope of the repair

Reuse the existing terminal-bound Spaces review and the shared `CodeLocation` and suggestion types. Add explicit selection and confirmation for recording a current local folder or forgetting a saved mapping. Keep native metadata separate from Electron. No new shell, arbitrary-path reader, CLI agent permissions, editor launching, file mutation, commit or discard endpoints. Native Ask is explicitly isolated with `ModeAsk` and `NoMCP`. A working-tree comparison cannot establish that an agent authored a file. Show its scope, preserve any known preexisting markers, and do not assign unknown ownership.

Test the native controls with generated response records in a sandbox. Never launch a terminal, call a provider, operate on a real checkout or submit a file-changing action during replay.

## Native behavior

The code location manager is reachable from AI & MCP, Fix with AI and Spaces. Add folder shows current local Spaces and deduplicates working directories. Saving rechecks the exact address and folder against the terminal list. Removing a mapping forgets its metadata only. Both changes require a separate confirmation. The service uses the shared `investigate.CodeLocation` and `investigate.Suggest` contracts and keeps a bounded local metadata file in the native AI settings directory. The remote URL and chart fields are optional and supplied explicitly. Matching uses limited source hints already present in the inspector.

Review changes rechecks the selected local Space and requires its working directory to be the checkout root. It shows current staged, working, conflicting and untracked entries with status, split and unified previews, binary notices and refresh. Keeping files displays a note and leaves them untouched. The optional Mark current files control remembers paths in memory, distinguishes later changes and clears on a branch switch or closing review. A file that was dirty in a matching chat's starting metadata also gets the preexisting badge.

The code question is an unsent Ask draft. It includes the chosen project name and excludes the checkout path and file contents. Native Ask still has no repository editing or agent-owned diff baseline. Automatic scanning, arbitrary folders outside an active local Space, direct editor launch, agent execution in the checkout, creation of a branch, committing, discarding changes and precise visual matching remain outside this coverage.

## Verification

The offline production Go build and `cargo check --offline --locked --tests --bin kanivet-workspace` succeeded. All eight exact Rust tests passed in the sandbox. Tests used local in-memory channels and generated strings to check ranking, location confirmations and cancellation, unsent question creation, review and binary switching, marker refresh, stale-response rejection, and returning to Spaces. No test saved a mapping, changed a checkout, started a provider or terminal, or opened a real user folder. Live and pixel-level behavior remain unverified.
