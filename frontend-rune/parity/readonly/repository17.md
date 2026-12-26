# Spaces repository account audit · dd6e982

## Findings before changes

- Compare Electron `components/spaces/Repository.tsx` SignIn and Pull requests with Rune `spaces_review.rs`. The existing native tabs end at History. There is no checkout-origin preview, current GitHub identity, or account-bound pull request list.
- Keep the existing authenticated Spaces review route and terminal checkout checks. Opening a local GitHub tab may only read the local origin. A separate button explicitly checks the system GitHub CLI account. A second user choice loads open pull requests for that displayed account and repository. No sign-in mutation, arbitrary host, browser opening, clone, fetch, checkout, review submission or PR creation.
- Verify navigation with disconnected synthetic records, including drift of checkout, repository, account and pull revision. Validate origin parsing and read-only routing with pure tests, with no GitHub CLI, git, credentials, terminal or network calls during testing.

## Implementation and limits

- Open Spaces, choose Files or Changes for a local workspace, then GitHub. `spaces_review.rs` omits the GitHub tab on remote terminals. `spaces_model.rs::space_review_refresh` clears connection state and asks for the local origin only. No account lookup occurs on startup or generic refresh.
- `backend/spaces.go` uses the authenticated review route, compares the listed terminal and current folder, and checks its checkout root. `spaces_github.go::githubOrigin` accepts a single canonical github.com SSH or HTTPS origin. The native app receives only the owner and repository.
- Check account issues a fixed `gh api` GET to github.com using the system CLI account. The application does not read tokens, run login or inherit token overrides. If unauthenticated, sign in with GitHub CLI outside the app and then retry. Select Load open pull requests after confirming the displayed repository and account. The account button rechecks the active CLI account. No separate Kanivet-managed profile or device login is available.
- `spaces_github.rs` filters up to 50 open PRs by number, title, author or branch. Selecting a PR reads up to 100 files, with a 4 MiB response cap and previews up to 1,000 lines of each available patch. The backend checks the active login and open PR head before and after the read. The panel rejects a changed root, repository, account, PR number or head. Patch content is inert text, including when a path looks like a link. No checkout or PR write is available.
- The active GitHub CLI, login behavior, real remote API, API pagination beyond these limits and live rendering were not exercised. This is a partial match to Electron’s SignIn.

## Verification

The offline native workspace check passed. The sandboxed release snapshot passed all nine selected Spaces tests, including the three new ones under `view::panels::spaces::review::github::tests`.

- `github_origin_requires_account_then_repository_confirmation`
- `github_review_rejects_origin_account_and_revision_drift`
- `github_never_uses_remote_machine_or_retries_without_action`

Local build and test logs are `target/readonly/repository17-{check,self,go,go-test}.log`. The Go boundary and sequence tests use only synthetic arguments and a disconnected reader. No live CLI commands, GitHub account or cluster data were used.

The offline sidecar build succeeded. `TestSpacesGitHubReadBoundary` and `TestSpacesGitHubReadSequence` both passed under the no-network, no-fork sandbox.
