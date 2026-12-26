# Spaces review and file navigation

Compared with Electron at `d1089ef`. Before this pass the native session list could open a terminal, prepare a resource prompt, or edit session metadata. There was no entry point for the checkout, changed files, history, file previews, or pending MCP suggestions. Electron uses `public/review.js` for fixed Git reads over Herdr Core and a separate GitHub authentication path for pull requests.

## Implementation and test plan

1. Bind checkout requests to a listed terminal, its current directory and machine. Reject a changed working directory, invalid path, unknown action or invalid commit. Keep Git argument selection in the Go service. Only allow browsing inside the project, without opening local files from the renderer.
2. Open Files and Changes separately from Attach. Check collapsed paths, file filters, source and rendered Markdown, binary notices, status groups, commit selection, diff layouts and navigating changes. Guard late and failed results.
3. Review suggestion routing and scope. Offer only actions supported by the native service with explicit resource identity. Never initiate a provider login, apply settings or start a forward in this review.
4. Use synthetic values in isolated Rust tests. Do not query Herdr, a checkout, agent or cluster in the app. Compile the Go service separately with the existing production flags. Keep the GitHub, provider, terminal and write paths outside this replay.
## Result

Added a scoped review endpoint and a Rune browser, history, status groups, split and unified diff, Markdown and source previews, literal line search and navigation. The review endpoint uses the same Herdr framed interface as sessions and limits responses to a checked path in the current terminal's checkout. Local preview checks file type, parent components and opened file identity beneath the root. The MCP control allowlist adds only GET suggestions, behind the existing native session middleware. Expired and hidden offers are filtered. Opening a supported overview suggestion requires the current cluster and a UID-checked target. Hide is local to the panel.

Six exact tests passed under a macOS sandbox with network and process launches denied. The production Go build compiled offline. Neither the service nor Git was invoked by any UI test. Remaining gaps include GitHub reviews and accounts, image display, drag and drop, complete Markdown formatting, automatic suggestion polling and suggestion actions beyond opening resource details. Real working trees, Core, Git version compatibility and remote hosts remain unverified.
