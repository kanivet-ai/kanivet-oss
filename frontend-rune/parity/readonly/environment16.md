# Container environment review

At native revision 1bac3fe a Pod's expanded container showed image, resource and port data, but no environment disclosure. Electron ContainerDropdown at dd6e982 shows up to ten rows, supports filtering by key and displayed value, and can expand the list.

Use synthetic environments on two containers. Verify names, source references, field and resource references, the ten-row limit, middle truncation, search, no match, clear, show all, collapse and selection reset. Do not fetch a Secret or resolve a ConfigMap. Copy handlers must not run in this replay. The native list preserves every envFrom source, including repeated sources where Electron can overwrite the previous row.

The two offline tests passed. Filtering, clearing, expansion and changing the inspected UID ran at both window sizes. Secret and ConfigMap references were checked with synthetic objects.
