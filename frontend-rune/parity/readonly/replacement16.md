# Deleted and replaced resource status

Reference dd6e982, TabContent and TabStatusBanner. Previously a deleted object or a same-name replacement cleared the native selection and log subscription without a visible explanation.

Use synthetic stream events only. Remove the selected item, then deliver a new UID under the same name. The old selection, content and log handle must not be reused. Show a scoped status until dismissal or explicit selection. Ignore obsolete watches and partial syncs. On reconnection, explain a lost saved selection only after a complete snapshot. A replacement needs explicit user selection in the native client. Do not silently attach an old action or subscription to the new UID.

The pointer test passed at both sizes. It ignored a stale event, cleared the deleted selection, opened a replacement on request and dismissed a second deletion. Live reconnect timing remains unverified.
