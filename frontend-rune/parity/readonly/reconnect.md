# Reconnect and context preferences

Reference revision `d1089ef32fbb678efb5fe23d6f141866c208a059`. The native workspace uses the shared Kubernetes client and API handlers from this revision. Register the four routes after the native session middleware and only in workspace mode.

| Request under `/api/v1` | Behavior |
| --- | --- |
| `POST /cluster/login?cluster=…` | Explicit reconnect invokes the upstream login gate. Return the refreshed status and retry the cluster's watches if reachable. |
| `PUT /cluster/disabled?cluster=…` | Require a JSON Boolean named `disabled`. Save the preference locally, update the shared client, release watches and event listening on disable, and broadcast refreshed inventory. |
| `POST /clusters/release` | Require a JSON string named `cluster`. Stop watches and event listening for that cluster. |
| `GET /cluster/status?cluster=…` | Query the shared status handler. A forced refresh can check reachability and does not grant consent to a manual sign-in. |

The existing `POST /clusters/status/batch` handler returns a map named `statuses` keyed by context name. With `cachedOnly` enabled, use the shared status manager's last explicit result. Disabled contexts take precedence and carry `errorCode: context_disabled`. Initial manual sign-in candidates without a cached result carry `errorCode: login_required`. To identify them at app runtime the workspace groups names by file from Kanivet's own context index and parses the local configuration once per file per batch. It does not construct REST clients, run credential helpers, issue network requests or return auth material to classify a missing status. An unreadable file or an uncached unattended context yields no inferred status.

The shared API handler constructor loads disabled preferences at startup. `build-backend.sh` retains the native database and search cache under `.kanivet-workspace-actions`, separate from Electron. Preferences are stored in that database and do not rewrite kubeconfig.

## Boundaries and verification

- The workspace leaves Electron's global background poller off. A cached result can stay stale until a reconnect or explicit status refresh. The picker cannot infer actual cluster health or expired credentials from metadata alone.
- `needsReconnect` mirrors the private upstream `manualLogin` predicate for display. Compare these functions when upgrading the backend. The upstream client owns credential execution, failures and disabled-context enforcement.
- Static checks verified equal gate implementations at this revision and a single registration per route. The production-tag build succeeded with cached Go 1.27.1, `GOPROXY=off`, and a temporary copy of `build-backend.sh` with the test step removed. Input was `target/planning-source/backend` and output was `target/readonly/kanivet-service`.
- The Go service had compilation and source checks only. Rune tests supplied cached login and disabled states in memory, checked the rendered controls and confirmed that restoration did not request login. No process launched the service or accessed application profiles, kubeconfigs, credentials or clusters. Login, disabling, persistence, watch release and recovery still require a separately authorized disposable lab test.
