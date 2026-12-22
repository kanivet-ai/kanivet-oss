# Spaces in Kanivet Desktop

Open **Spaces** next to the Kanivet mark or in the cluster picker. You can work without a Kubernetes cluster. The first visit lists live [Herdr Core](https://github.com/herdrdev/herdr-core) terminals, grouped by their Space labels. Select an agent to attach, or hover over its row and use the eye to preview its current screen without taking focus.

![Spaces with a Codex session, two shell tabs and a list of agents](assets/spaces.png)

*Example session rendered with synthetic data.*

## Setup

Desktop packages include Herdr Core 0.1.23. Kanivet first looks for an executable `hc` in `~/.local/bin`, Homebrew, `/usr/local/bin` and PATH to share an existing installation. Otherwise it runs the packaged Core without changing PATH. Running the source tree directly requires a local `hc`. The packaging hook checks each upstream archive against a pinned SHA-256 digest and includes the upstream licenses. Install the agent CLIs on the machine where they will run. On macOS and Linux, Kanivet finds and starts them through your login shell with its interactive profile, so PATH entries from `.zshrc`, `.bashrc` or `config.fish` apply. Shell aliases do not. To use a remote host, configure it with `hc machine` first.

## Daily workflow

1. Use **+** beside Spaces to choose a project folder, a machine, and optionally an open cluster. Without a folder, local terminals open in your home directory. Editing a Space changes defaults for future launches. Switching to a linked Space selects its open cluster tab. It leaves shell credentials, Kubernetes permissions and kubeconfig untouched.
2. Use **+** on the tab strip or beside Agents to launch an installed program or local Herdr template, or **+** beside Terminals for the machine's shell. Press 1–9 in the menu to launch an installed agent. The menu also opens Git worktrees and creates new branches in separate folders. New tabs follow the active directory. The bell enables background notifications. The sidebar gear opens Spaces & terminals in the existing settings sheet. Chimes are enabled independently. Scroll speed defaults to 1.5×. Pin and seen state are shared with other Herdr clients.
3. Drag tabs or Spaces to reorder them. Right-click a tab for session actions without switching tabs. Split a session with an existing or new terminal. Rotate the split and drag its divider, or focus the divider and use arrow keys. Use **Session actions → Park tab** to hide a tab in Kanivet and keep its program running. Select the sidebar entry to resume it.
4. Click a cluster tab to browse Kubernetes. Click the active cluster tab again to return to the same session, or select a different tab to switch clusters. The cluster name in the terminal footer also toggles this view. In a resource inspector, **Ask in Spaces** prepares its cluster, kind, namespace and name. In logs, select up to 50 lines and 6,000 characters and use **Review in Spaces**. Redaction is best effort. Review the text and target before pasting. Choose the destination agent directly in the review dialog or use **Browse sessions** to keep the draft in memory. An active or blocked agent cannot accept the draft. **Review draft** reopens it. The paste replaces control characters with spaces and adds no Enter key.
5. **Files** and **Changes** toggle a side panel without detaching the shell. **Files** shows the working tree, including new files that Git doesn’t ignore. Search by name or path and press Enter to preview a file. Expand the panel to keep the folder tree beside the preview. Switch between rendered Markdown and source, find text in code, or wrap long lines. Local PNG, JPEG, GIF, and WebP files open as images. Drag a local file from either panel into the terminal to insert its path. **Changes** opens a read-only review of the selected session’s Git repository. Drag the left edge to resize it or use **Expand review**. Select a file to compare staged, unstaged or untracked changes. Choose **History** to inspect recent commits. Use the arrows to move between files and changes, and **Viewed** to track progress until you refresh or leave the review.

Drop files, screenshots, links or text into a prompt to insert them without pressing Enter. You can also drag a working tree file from **Changes** to a local terminal. File drops require a local session.

For pull requests, open **Changes → GitHub** in a repository with a github.com origin. Choose the active [GitHub CLI](https://cli.github.com/) account or sign in through the browser. Kanivet uses a separate CLI configuration for browser sign-ins. Select a pull request to compare its head with the merge base. Open the PR number on GitHub to comment or approve. Staging and committing stay in the terminal.

| In the session view | macOS | Other desktops |
| --- | --- | --- |
| Find agent or Space | ⌘K | Ctrl+Shift+K |
| New shell in the current folder | ⌘T | Ctrl+Shift+T |
| Split | ⌘D | Ctrl+Shift+D |
| Close active tab | ⌘W | Ctrl+Shift+W |
| Select visible tab | ⌘1–9 | Ctrl+Shift+1–9 |
| Search terminal | ⌘F | Ctrl+Shift+F |

## Closing tabs and Spaces

Click **×**, middle-click a tab or use the close shortcut. Idle shells close immediately. Kanivet asks before ending an agent, a foreground or background job, or a session whose activity it cannot verify. Closing the last visible tab closes the Space, including parked tabs. The same check applies to each of those sessions. Ending a program stops it in every client connected to the same Herdr Core. To end only the active program while keeping parked sessions, use **Session actions → End program**.

![Close Space confirmation listing an agent and a parked shell](assets/spaces-close.png)

The Terminals list shows open shells in tab order. Expand **Parked** to restore a hidden shell. Hover over a terminal in the current Space and click **×** to end just that shell. If all tabs are parked, select **Resume** to reopen a session or **Close space** to review and end them. New tabs with recovery enabled carry Herdr's Space and tab labels so Herdr can display them too.

## Agent sounds

Kanivet chimes when a top-level agent finishes outside your view or needs input. Both panes of a visible split count as being in view. Switching between blocked and error states, marking a turn seen, and subagent updates are silent.

When Herdr Desktop is running with sounds enabled, it handles chimes for its own tabs using its own window focus. Kanivet handles the remaining tabs. If you want Kanivet alone to decide when to chime, turn off sounds in Herdr and leave them enabled in **Settings → Spaces & terminals**.

## Recovery and privacy

Kanivet stores Space names, paths, machine and cluster links, selection, tab order and split layout in local browser storage. The renderer detaches when a pane closes. Core owns the terminal history, processes, and recovery state. Kanivet uses `hc connect` with framed JSON-RPC, acknowledges output after xterm renders it, and requests up to 3,000 lines of history on attach.

On macOS and Linux, Kanivet uses Herdr’s configured socket first. If Core rejects the path as too long, Kanivet retries once with a short socket in a private directory under `/tmp`. The path is stable for the same user, state directory and session. Kanivet leaves the Core state and shell configuration in place. To share that session with another client, configure both clients with the same short `HC_SOCKET` before starting Core.

If the connection drops, Spaces retries automatically. Choose **Retry now** to refresh the session list or **Reconnect** to retry a terminal immediately.

Closing Kanivet leaves sessions running. To keep jobs running during a laptop shutdown, choose a remote machine that stays online. On local host restart, recovery can resume supported agents or reopen a shell. It cannot preserve a running local process across power loss. An explicit exit or kill ends a session.

Terminal access grants the privileges of the session user, independently of Kanivet's Kubernetes controls. A linked cluster is a navigation aid. Before pasting, check the program, working directory, host and actual shell context. Agent tools may read additional data under their own permissions.

## Scope and testing

The shared runtime and [program catalog](https://github.com/herdrdev/herdr-app/blob/11ca88ff7f968cf7bb6503b9707893ebb7b53bef/defaults/programs.json) come from Herdr. The React interface maintains its own layout. It supports a two-terminal split. It does not import Herdr Desktop mods, arbitrary pane trees, worktree automation or its full keyboard configuration. New Kanivet tabs belong to Core and may need to be opened separately in Herdr Desktop.

Run these from `frontend`.

```sh
npm run typecheck
npm test
npm run build
# Optional on macOS and Linux with hc installed
node --test public/herdr.integration.test.js
```

The optional test runs in isolation with both an explicit socket and an oversized runtime path. It verifies shell input, output, detachment, a Core restart, and scrollback after reattachment.

### Terminal scroll benchmark

From `frontend`, run `node_modules/.bin/electron scripts/bench-scroll.cjs` on a GPU-capable desktop. The isolated renderer loads 4,000 styled lines, scrolls 130 times, and checks a six-row wheel event in SGR mouse mode. It compares stock DOM, direct scrolling, and WebGL. The reported intervals measure animation frame scheduling in a hidden Electron window. They exclude the PTY, remote app, physical trackpad and display latency.

### Read-only handoff

In **External MCP**, select **Read-only** and add Codex. In a new Codex session, open a resource in Kanivet and choose **Ask in Spaces**. Review the cluster and resource, select the idle Codex session and paste. The draft asks the agent to check the cluster identity using `list_clusters` and look up the object using `get_resource`. Press Enter only after checking the destination and request. The MCP client configuration determines permissions independently of the prompt.

### Desktop checks

Run `node_modules/.bin/electron scripts/bench-scroll.cjs --spaces` in `frontend` to exercise the real React and xterm components against disposable sessions, including an offline audio render. Set `KANIVET_TEST_RESOURCES` to the absolute path of the packaged app's Resources folder when running the Core integration test on macOS to require the bundled runtime.
