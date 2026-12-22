# Certificates and upgrade readiness replay

Electron d1089ef has independent status, expiry, source, issuer and search controls. The generic Rune row shows only a few certificate fields. It omits expiry bins, chain and renewal status, manager failures and other consumers. Upgrade readiness has four tabs but misses resource-level matches, summary and target scan recovery. The offline upgrade example is empty. The inspector lacks the deprecation catalog and resource-scoped certificate report. The settings page lacks version and readiness information.

## Planned checks

1. Reproduce the 15 expiry groups, including no dates, previously expired, today, 90 days and later. Combine status, issuer, source, stable sort and SAN search. Review issues and chain metadata without fetching any Secret values.
2. Exercise an upgrade with partial checks, many targets, a deprecated API from Helm and a last-applied manifest. Filter by namespaced resource, release name, replacement, severity and tab. A failed refresh must preserve the previous results and identify their target.
3. Restrict resource certificates to the exact resource kind, namespace, cluster, name and UID. Discard out-of-order results. Only accept typed, preexisting read-only endpoints. The deprecation catalog is static. Do not retain or print last-applied manifests.
4. Use synthetic responses. No saved preferences, cloud providers, agents, file transfers or connected environments.

## Results

All five selected Rust tests passed in a local release binary with synthetic data, an isolated home, absent kubeconfig, blocked network and blocked subprocesses.

- `expiry_groups_and_stable_order` and `certificate_filters_and_details` cover the date boundaries, search, issuer, source, sorting, empty results and drilldown.
- `catalog_and_resource_scope` checks live and last-applied versions, TLS Secret scoping, UID replacement and the demo guard.
- `upgrade_search_and_recovery` exercises target selection, filters, an API match, preserved results on error and retry.
- `scoped_history_and_inline_cards` checks workload matching and the settings shortcut. No test issued a request.

Inspector links are limited to supported native resource kinds. The catalog is read from the existing static Go handler. Linked certificate details use a separate query scoped to the inspected cluster and resource. Upgrade and certificate help open the existing draft flow. The replay never sent a message or opened a real resource. Migration assistance targets the first affected resource. Detailed renewal history, unsupported resource navigation, clipboard actions, visual measurements and lab reads remain unverified. The tabbed upgrade layout still differs from Electron.
