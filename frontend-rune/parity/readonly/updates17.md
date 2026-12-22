# Manual native update review

The native bundle is locally signed. Electron's release channel and installer are incompatible with it. Add a user-initiated check under Appearance, with separate states for no native package, a newer package, current, checking, error and repeated errors. Use the fixed project release index only. The client must ignore Electron packages, drafts and unrelated architectures and must not accept arbitrary download links or execute a binary.

Use fabricated release metadata, disconnected responses and the disabled demo control. Verify dismissal and obsolete replies. Do not query GitHub from the tests or activate the external release link. A signed native distribution feed, authenticated installer and rollback tests remain release work.

Both native tests passed for disabled controls, dismissal, late replies, repeated errors and version comparisons. The Go selection test rejected unrelated packages. Manual checks scan the most recent 30 releases for uploaded assets such as `kanivet-workspace-0.15.0-macos-arm64.dmg` or a ZIP with the same basename. The native release team still needs to confirm its package naming and distribution policy.
