# Connecting local MCP clients

Reference d1089ef, AISettingsDialog and ClientInstallList. Starting at 509b9dd, the native AI & MCP panel shows endpoint details and manual copy buttons. It has no list of installed clients, change previews or removal review.

Reproduce with in-memory statuses only. Open AI & MCP, locate Connect an agent, select Read-only or Full, inspect the proposed target and file or redacted command, cancel. Repeat for outdated, blocked, disconnected and unavailable clients. Check that results do not outlive the settings panel or a changed endpoint. Do not invoke real detection, configuration, downloads, clipboard, token rotation, login or any client executable.

The native service has separate credentials and no Claude Desktop stdio entrypoint. Leave that integration unavailable. Never supply credentials through automatic URL handlers. Require explicit review before changing any existing client configuration, including clients installed by another Kanivet edition.

## Results

The native panel now lists clients on explicit request. A confirmed change must match a short-lived review ticket and the current adapter status, endpoint and plan. The upstream adapters manage configured entries. They can replace the existing kanivet entry, including one managed by Electron. The two Rust cases exercise access modes, blocked clients, removal review, cancellation and stale responses. Two Go cases use synthetic data for plan filtering, output redaction, expiry and single use. No real configuration, status discovery or commands ran.
