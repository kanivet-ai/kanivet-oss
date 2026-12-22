# Electron to Rune component review

The unit of review is the Electron source. Start with `../reference.json` and `reviews.json`. The former pins the Electron tree. The latter records the reviewed Rune commit, its source blobs, each UI file's finding and next test, and separate findings for files with multiple named JSX renderers. Passing the audit means the review inventory is consistent. It does not certify parity.

## Reproduce the source review

Run these commands from `frontend-rune` with Git and Node installed. TypeScript resolves from the staged reference or the sibling frontend's locked dependencies. The checkout needs the pinned Electron and Rune Git objects. The final viewer test uses Electron 28.3.3. Run `node parity/check-main.cjs` with the GitHub CLI to check upstream freshness.

```sh
node parity/components/inventory.cjs
node parity/components/audit.cjs
node --test parity/components/audit.test.cjs
node parity/components/report.cjs
"${ELECTRON_BIN:-../frontend/node_modules/.bin/electron}" parity/components/test-report.cjs
```

Open `target/component-audit/source/index.html`. The source-only version has no image or click evidence. The inventory reads Git objects directly, so uncommitted changes to the Electron tree are excluded. It scans non-test TypeScript and JavaScript under `frontend/src` for TSX, JSX and explicit createElement calls. Reachability follows direct imports, re-exports, literal dynamic imports and literal require calls from `index.tsx`. An import link alone does not establish that a view runs in production.

A named renderer is a PascalCase declaration that owns JSX, a fragment or a createElement site. The inventory includes icons, helpers and nested renderers. Anonymous callbacks are grouped under the enclosing named renderer when one exists. Files without a named renderer remain in Files. Counts in these two views overlap. A single named renderer inherits its file finding. Files with several renderers need separate verdicts. The next check is shared at the file level.

- **Missing** means no corresponding implementation was found in the reviewed source. Related source links can show where an implementation stops.
- **Partial** records a specific difference.
- **Unverified** identifies an apparent counterpart awaiting proof.
- **Support** identifies plumbing, shared helpers and files outside the entry graph.

Interactive elements, forwarded primitives, event callbacks, focus attributes and role hints are candidates for further testing. A single candidate may render many list rows. Some are containers, wrappers or options. Runtime listeners, commands, keyboard shortcuts, backend-only behaviors, CSS states and third-party internals need independent coverage.

## Attach offline replay evidence

Install the dependencies described in `../../WORKSPACE.md`, set `ELECTRON_BIN` for Electron 28.3.3 if needed and run the matching baseline and replay commands.

```sh
./parity/run.sh
./parity/components/capture.sh
```

The second command regenerates `target/audit-controls.json` and builds a temporary instrumented archive in `target/trace.*`. Only that copy gets JSX markers and trace hooks. The script replays the operation and action fixtures with the offline reference driver. The script also checks the offline viewer's navigation, filters and screenshot crops against the generated summary. The measured report lands in `target/component-audit/replay/index.html`. Rebuild the report from an existing trace with `KANIVET_AUDIT_DIR=target/trace.EXAMPLE node parity/components/report.cjs`. Set `KANIVET_REPORT_DIR` to choose a different output directory.

Keep the generated folder together. It contains the offline viewer, four CSV exports, a JSON summary and both original frames for each measured scene. Source links target pinned GitHub lines. No application session or cluster connection is necessary to read the report.

## Check native dialogs and compare draft actions

Run these checks after packaging the app and building the pinned reference. The native checks use the demo with CPU rendering. The desktop check verifies that the mock bridge was present when the Spaces module loaded. It clicks both review actions in Electron, checks the alert copy against Rune, and compares the resource draft with Electron’s Spaces event. Transport is offline. The log checks write four extra pairs with pixel counts to `target/component-audit/native`. These stay separate from the 87 main pairs.

```sh
python3 parity/components/native_checks.py
"${ELECTRON_BIN:-../frontend/node_modules/.bin/electron}" --force-color-profile=srgb --num-raster-threads=1 parity/components/test-log-review.cjs
```

The compact log fixture scrolls the toolbar before pressing either action. Run the separate Rust tests and disposable integration to cover dismissal, real selection, attachment redaction, failure and cancellation. The demo has no local redaction service.

## Interpret the evidence

- A host trace means a marked DOM element had a layout box and passed CSS visibility checks at the final state. A wrapper can render only children. Host traces do not guarantee viewport visibility or a successful action.
- Clicks are captured during the Electron replay. A scenario can include multiple clicks or a click without a source marker. There is no automatic behavioral pass.
- A control observation joins the reference driver and the original semantic capture on a unique element signature and geometry. Two classes of custom elements rely on text and rectangle hints. The report retains the original Rune candidate and matching signal from `../controls.cjs`. Legacy screenshot-only scenes are excluded.
- Regions use the same coordinates on both original uninstrumented frames. Each pixel counts once per rectangle if any channel differs. The second count uses a channel difference above eight. Viewport clipping is marked. Regions can overlap and include text, backgrounds and adjacent controls. Never add regional counts as a total or use a pixel match as a test of behavior.

## Maintain the review

When the pinned source changes, rebuild the inventory, inspect changed files and update findings against the actual reviewed revisions. Review every added or changed owner. The validator checks the Electron file set, blob IDs, named renderers, native source snapshot and unique reference strings. The report also checks the trace inventory, scenario set, referenced source sites and frame digests. Rerun the baseline and trace after changing fixtures or implementation. Updating hashes alone loses the value of the review.

For each open workflow, compare the entry action, intermediate states, results, errors, persistence, shortcuts and cancellation in both clients using the same fixtures. Add a paired regression with explicit assertions before marking behavior equivalent. Validate rendering separately, including scale and theme. Use synthetic data for log review and exercise failure paths before testing sensitive content.
