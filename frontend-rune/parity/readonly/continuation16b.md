# Native 0.16 work order

Electron reference `dd6e982` was checked against GitHub main before starting from the 0.15 draft at `c01bac8`. Keep the test boundary in [PLAN.md](PLAN.md). All UI checks use offline data. The live client, kubeconfig, provider clients, terminals, model calls and approval or write controls are outside this run.

| Area | Starting observation | Planned checks |
| --- | --- | --- |
| Compare | The largest full-frame difference is 4.126% above the threshold. Inactive resource tabs keep a close icon. The line numbers, markers and active line differ. Source tests omit Helm and the drift toggle. | Reconcile the toolbar, resource picker, tabs and both diff layouts with ComparePage, including keyboard handling and drift state. Compare region crops and replay both widths. |
| Inspector | More has the largest local error. The trigger, menu border and background differ. The inspector tab strip always shows an extra split control. | Inspect the actual menu and tab rules, test pointer dismissal, compare the affected regions and preserve access to existing operations. |
| History | UTC groups can put an entry in the wrong day. The full Changes feed omits controls present in Electron. | Check local group boundaries, range and filter behavior, pausing, response handling and paging using generated records. |
| Spaces | The generic terminal search behaves differently from SessionPane. Review lacks raster previews. | Verify inline search, navigation, program icons and image recognition with synthetic input only. |
| AI | Review the editable question, displayed patch and cancellation against FixChooser and ProposalCard. | Compare draft editing, validation, cancellation and invalidation on a changed target without invoking a model or authorizing any action. |

Run the reviewed interaction manifest and allowlisted tests against the resulting source. Review any new control keys individually. Compare the signed offline package to Electron and the previous matched frames, repeat captures, inspect regressions and report remaining work. Keep the existing PR in draft.
