<p align="center">
  <img src="docs/assets/kanivet-logo.svg" alt="" width="88" height="88">
</p>

<h1 align="center">Kanivet</h1>

<p align="center">
  A Kubernetes desktop app for macOS, Windows, and Linux
</p>

<p align="center">
  <a href="https://github.com/kanivet-ai/kanivet-oss/releases/latest">Download</a> ·
  <a href="docs/QUICKSTART.md">Quickstart</a> ·
  <a href="SETUP.md">Build from source</a> ·
  <a href="CHANGELOG.md">Changelog</a>
</p>

Inspect a failing workload, compare it across clusters, and follow its logs alongside a terminal or coding agent. Kanivet uses your kubeconfig and existing permissions to connect directly to the Kubernetes API. No in-cluster service is required for browsing.

## Get started

1. [Download Kanivet](https://github.com/kanivet-ai/kanivet-oss/releases/latest) for your platform. Choose the DMG for macOS, the EXE installer for Windows, or the AppImage for Linux.
2. Open **Quick Find** and select a kubeconfig context. **Cloud Discovery** also finds EKS, AKS, and GKE clusters using your [cloud credentials](docs/CLOUD_AUTH.md).
3. Select a namespace and open a workload to inspect its pods, events, and logs.

The features below reflect `main`. Check the [release notes](https://github.com/kanivet-ai/kanivet-oss/releases) for your version.

## Cluster operations

| Task | What you can do |
| --- | --- |
| Inspect resources | Search built-in and custom resources, watch live updates, edit YAML, and compare objects across clusters or against a Helm release. |
| Diagnose failures | Correlate incidents with recent changes, trace network paths, read logs from a previous container, open a shell, or forward a port. |
| Manage deployments | Upgrade Helm releases, inspect Argo CD and Flux reconciliation, and trace Crossplane claims to their composed resources. |
| Review cluster health | Check effective RBAC permissions, certificate expiry, deprecated APIs, upgrade readiness, and CIS Benchmark findings. |
| Plan capacity | Compare usage with requests and limits, review rightsizing recommendations, and identify idle costs. |

Kanivet can also open vCluster instances from their host cluster and inspect CloudNativePG databases. Metrics views use Metrics Server, Prometheus, or Mimir when available.

## Spaces and coding agents

Use [Spaces](docs/SPACES.md) to group terminals and coding agents by project, split panes, and review Git changes. Desktop builds bundle Herdr Core and can reuse an existing installation. Sessions keep running when you close Kanivet. To keep a job running while your computer is off, start it on a remote host.

![Kanivet Spaces showing a sample checkout investigation, agent sessions, and terminal tabs](docs/assets/spaces.png)

### Investigate a pod restart

1. In **AI & MCP**, connect Codex or Claude Code to the [built-in MCP server](backend/internal/mcp/README.md) with **Read-only** access.
2. Start the agent in **Spaces**. Open the pod, select **Ask in Spaces**, and review the draft before sending it.
3. Ask the agent to show the logs from before the restart. Choose **Open previous logs** to inspect them, then **Back to Spaces** to resume the conversation.

Built-in chat uses read-only cluster tools. External MCP clients can use a separate endpoint for writes when enabled. Terminal commands run with the session user's permissions.

## Development and community

Follow the [development setup](SETUP.md) to install dependencies and run the Go backend and Electron app. Run `make test` and `make build` before submitting changes.

- [Architecture](ARCHITECTURE.md) · [Security model](docs/SECURITY_MODEL.md) · [Privacy](docs/PRIVACY.md)
- [Contributing and DCO sign-off](CONTRIBUTING.md) · [Issues](https://github.com/kanivet-ai/kanivet-oss/issues) · [Report a vulnerability](SECURITY.md)
- [Release process](docs/RELEASING.md) · [Maintainers](MAINTAINERS.md) · [Governance](GOVERNANCE.md) · [Code of conduct](CODE_OF_CONDUCT.md) · [Adopters](ADOPTERS.md)

## License

Kanivet's original code is licensed under [Apache-2.0](LICENSE) and documentation under [CC BY 4.0](LICENSES/CC-BY-4.0.txt). See [Licensing](LICENSING.md) and [NOTICE](NOTICE) for third-party material.

CIS Benchmarks are © Center for Internet Security. Kanivet references controls by number and provides its own summaries. Results are not a certified CIS assessment.
