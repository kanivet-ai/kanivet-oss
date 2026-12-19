import { vclusterGate } from './vclusterRestore';
import { StateCreator } from 'zustand';
import api from '../services/api';
import { notifyDrainComplete, notifyRolloutComplete } from '../services/islandNotifications';
import { fetchResourceDetails, fetchResourceEvents } from './loadDetailsApi';
import { ResourceSlice, StoreState, Tab, TreeNode, PinnedDetail, RolloutStatusData } from './types';
import { rebuildTabIndex, updateTreeNode, findNodeById, predefinedCategories } from './utils';
import { applyDetailsToTabs, applyEventsToTabs, applyLoadedDetails, markDetailsDeleted, refOf, type ObjectRef } from './applyLoadedDetails';
import { keepKnownCounts } from './keepKnownCounts';
import { anyCountPending, countsSettled, refetchCountsLater } from './countRefetch';
import { liveItemsFor } from './realtimeSlice';

const makeArgoOverviewNode = (cluster: string): TreeNode => ({ id: 'argo-overview', label: 'Apps Overview', type: 'argo-overview', data: { cluster } });
// Page nodes that lead a category's resource list (Argo apps, GitOps, Postgres).
const makeGitOpsNode = (cluster: string, categoryId: string): TreeNode => ({ id: categoryId === 'flux' ? 'gitops-overview' : `gitops-overview-${categoryId}`, label: 'GitOps', type: 'gitops', data: { cluster } });
const makeCNPGOverviewNode = (cluster: string): TreeNode => ({ id: 'cnpg-overview', label: 'PostgreSQL clusters', type: 'cnpg-overview', data: { cluster } });
const INTEGRATION_CATEGORIES = ['argocd', 'flux', 'crossplane', 'cnpg'];

const categoryPageNodes = (cluster: string, categoryId: string): TreeNode[] => {
  if (categoryId === 'argocd') return [makeArgoOverviewNode(cluster), makeGitOpsNode(cluster, categoryId)];
  if (categoryId === 'flux') return [makeGitOpsNode(cluster, categoryId)];
  if (categoryId === 'cnpg') return [makeCNPGOverviewNode(cluster)];
  return [];
};

// Concurrent loads of one cluster's tree share a single run: on startup the
// hydrate step, the sidebar and the restore effect all ask for it at once.
// A call that passes the tree itself is applied as is.
const treeLoads = new Map<string, Promise<void>>();
const sharedTreeLoad =
  (load: (cluster: string, data?: TreeNode[]) => Promise<void>) =>
  (cluster: string, data?: TreeNode[]): Promise<void> => {
    if (data) return load(cluster, data);
    const pending = treeLoads.get(cluster);
    if (pending) return pending;
    const run = load(cluster).finally(() => {
      if (treeLoads.get(cluster) === run) treeLoads.delete(cluster);
    });
    treeLoads.set(cluster, run);
    return run;
  };

/** Makes the cluster's next loadTreeData start a load of its own instead of
 * joining one in flight, and its categories request a fresh round trip: once
 * the backend has rebuilt the cluster's client (a retry), a load started
 * before can only answer with what the old client got. */
export const forgetTreeLoad = (cluster: string) => {
  treeLoads.delete(cluster);
  api.invalidateCache(`/resources/categories:${JSON.stringify({ cluster })}`);
};

type Set = (partial: Partial<StoreState> | ((state: StoreState) => Partial<StoreState>)) => void;

// Applies a change to the cluster tabs only when it changes something.
const updateTabs = (get: () => StoreState, set: Set, change: (tabs: Tab[]) => Tab[]) => {
  const before = get().activeTabs;
  const after = change(before);
  if (after !== before) set({ activeTabs: after });
};

// Puts an object's events on the detail panel and the detail tabs showing it.
const applyResourceEvents = (get: () => StoreState, set: Set, cluster: string, details: any, events: any[]) =>
  updateTabs(get, set, (tabs) => applyEventsToTabs(tabs, cluster, details, events));

const isNotFound = (error: any) => error?.response?.status === 404;

// Asks for the events of the object `ref` names only, not of another kind
// with the same name or of an object this one replaced.
const requestEvents = (cluster: string, resource: any, ref: ObjectRef, signal?: AbortSignal) =>
  fetchResourceEvents(cluster, resource.group, resource.version, resource.kind, ref.namespace, ref.name, signal, {
    uid: ref.uid || undefined,
    kind: ref.kind || undefined,
    apiVersion: ref.apiVersion || undefined,
  });


/**
 * After a category's counts were asked for: repeat while any is pending, as
 * long as the tab is open and the category still expanded.
 */
const settleOrRefetchCounts = (
  get: () => StoreState,
  cluster: string,
  nodeId: string,
  metadata: any,
  pending: boolean,
) => {
  const key = `${cluster}\u0000${nodeId}`;
  if (!pending) {
    countsSettled(key);
    return;
  }
  refetchCountsLater(key, () => {
    const tab = get().activeTabs.find((t) => t.id === cluster);
    if (!tab || !tab.state.expandedNodes.has(nodeId)) {
      countsSettled(key);
      return;
    }
    // A category whose resource list cannot be read at all asks again too.
    get().expandNode(cluster, nodeId, 'category', metadata)
      .catch(() => settleOrRefetchCounts(get, cluster, nodeId, metadata, true));
  });
};

export const createResourceSlice: StateCreator<StoreState, [], [], ResourceSlice> = (set, get) => ({
  rolloutPollingInterval: null,

  loadTreeData: sharedTreeLoad(async (cluster: string, data?: TreeNode[]) => {
    // A vcluster restored after a restart reconnects first.
    const ready = vclusterGate(cluster);
    if (ready && !(await ready)) return;
    if (data) {
      set((state) => {
        const tabIndex = state.tabIndexMap.get(cluster) ?? -1;
        if (tabIndex === -1) return state;
        const updatedTabs = [...state.activeTabs];
        updatedTabs[tabIndex] = { ...updatedTabs[tabIndex], state: { ...updatedTabs[tabIndex].state, treeData: data } };
        return { activeTabs: updatedTabs, tabIndexMap: rebuildTabIndex(updatedTabs) };
      });
    } else {
      const initialState = get();
      const initialTabIndex = initialState.tabIndexMap.get(cluster) ?? -1;
      if (initialTabIndex === -1) return;
      const initialExpandedNodes = initialState.activeTabs[initialTabIndex]?.state.expandedNodes || new Set<string>();
      const isVCluster = cluster.startsWith('vcluster:');
      const rawCategories = await api.getCategories(cluster);
      const hasCount = (resources: any[]) => resources.some((res: any) => (res.count ?? 0) > 0);
      const disabledActionables: Record<string, boolean> = { crossplane: false, argocd: false, vclusters: isVCluster };
      const setNodeDisabled = (nodeId: string, disabled: boolean) => {
        set((state) => {
          const tabIndex = state.tabIndexMap.get(cluster) ?? -1;
          if (tabIndex === -1) return state;
          const currentState = state.activeTabs[tabIndex].state;
          let changed = false;
          const treeData = currentState.treeData.map((node) => {
            if (node.id !== nodeId || !!node.disabled === disabled) return node;
            changed = true;
            return { ...node, disabled };
          });
          if (!changed) return state;
          const updatedTabs = [...state.activeTabs];
          updatedTabs[tabIndex] = { ...updatedTabs[tabIndex], state: { ...currentState, treeData } };
          return { activeTabs: updatedTabs, tabIndexMap: rebuildTabIndex(updatedTabs) };
        });
      };
      api.getResources(cluster, 'crossplane', false).catch(() => [])
        .then((resources) => setNodeDisabled('crossplane', !hasCount(resources)));
      api.getResources(cluster, 'argocd', false).catch(() => [])
        .then((resources) => setNodeDisabled('argocd', !hasCount(resources)));
      if (!isVCluster) {
        api.listVClusters(cluster).catch(() => [])
          .then((vcs) => setNodeDisabled('virtual-clusters', vcs.length === 0));
      }
      const categoryMap = new Map<string, any>(rawCategories.map((cat: any) => [cat.id, cat]));
      [{ id: 'crossplane', name: 'Crossplane' }, { id: 'argocd', name: 'Argo CD' }].forEach((cat) => {
        if (!categoryMap.has(cat.id)) categoryMap.set(cat.id, cat);
      });
      const categoryOrder = ['workloads', 'networking', 'config', 'storage', 'rbac', 'cluster', 'custom', 'argocd', 'flux', 'crossplane', 'cnpg'];
      const categories: any[] = [
        ...categoryOrder.filter((id) => categoryMap.has(id)).map((id) => categoryMap.get(id)),
        ...rawCategories.filter((cat: any) => !categoryOrder.includes(cat.id)),
      ];
      const page = (id: string, label: string, type: string, section: string): TreeNode => ({ id, label, type, section, data: { cluster } });
      const overviewNode = page('cluster-overview', 'Overview', 'overview', 'top');
      const issuesNode = page('cluster-issues', 'Issues', 'issues', 'top');
      const auditNode = page('cluster-audit', 'Audit', 'audit', 'assurance');
      const eventsNode: TreeNode = { id: 'cluster-events', label: 'Events', type: 'resource', section: 'resources', hideCount: true, data: { name: 'events', group: '', version: 'v1', kind: 'Event', namespaced: true, cluster } };
      const insightNodes = [
        page('changes-feed', 'Changes', 'changes', 'insights'),
        page('incident-timeline', 'Incident Timeline', 'incident-timeline', 'insights'),
        page('topology', 'Topology', 'topology', 'insights'),
        page('network-page', 'Network', 'network', 'insights'),
        page('access-explorer', 'Access', 'access', 'assurance'),
        page('certificates-dashboard', 'Certificates', 'certificates', 'assurance'),
        page('upgrade-readiness', 'Upgrade readiness', 'upgrade-readiness', 'assurance'),
      ];
      const costNodes = [
        page('finops-dashboard', 'FinOps', 'finops', 'cost'),
        page('rightsizing-dashboard', 'Rightsizing', 'rightsizing', 'cost'),
      ];
      const helmNode = page('helm-releases', 'Helm Releases', 'helm', 'integrations');
      const settingsNode = page('cluster-settings', 'Cluster settings', 'cluster-settings', 'bottom');
      let vclustersNode: TreeNode = { id: 'virtual-clusters', label: 'Virtual Clusters', type: 'vclusters', section: 'integrations', data: { cluster }, disabled: disabledActionables.vclusters };
      if (initialExpandedNodes.has(vclustersNode.id)) {
        const existing = findNodeById(initialState.activeTabs[initialTabIndex]?.state.treeData || [], vclustersNode.id);
        vclustersNode = { ...vclustersNode, expanded: true, children: existing?.children };
      }

      set((state) => {
        const tabIndex = state.tabIndexMap.get(cluster) ?? -1;
        if (tabIndex === -1) return state;
        const currentState = state.activeTabs[tabIndex].state;
        const expandedNodes = currentState.expandedNodes;
        const formattedCategories = categories.map((cat: any) => {
          const disabled = !!disabledActionables[cat.id];
          const node: TreeNode = { id: cat.id, label: cat.name, type: 'category', data: { categoryId: cat.id }, disabled };
          if (!disabled && expandedNodes.has(cat.id)) {
            node.expanded = true;
            const existingNode = findNodeById(currentState.treeData, cat.id);
            if (existingNode?.children) node.children = existingNode.children;
          }
          return node;
        });
        const byId = new Map(formattedCategories.map((cat) => [cat.id, cat]));
        const integration = (id: string) => {
          const cat = byId.get(id);
          return cat ? [{ ...cat, section: 'integrations' }] : [];
        };
        const integrationIds = new Set(INTEGRATION_CATEGORIES);
        const resourceCategories = formattedCategories
          .filter((cat) => !integrationIds.has(cat.id))
          .map((cat) => ({ ...cat, section: 'resources' }));
        // Sections in order: health, resources, insights, cost, integrations,
        // settings. The sidebar draws the headers from `section`.
        const treeDataWithOverview: TreeNode[] = [
          overviewNode, issuesNode, auditNode,
          ...resourceCategories, eventsNode,
          ...insightNodes,
          ...costNodes,
          helmNode, ...integration('argocd'), ...integration('flux'), ...integration('crossplane'), vclustersNode, ...integration('cnpg'),
          settingsNode,
        ];
        const updatedTabs = [...state.activeTabs];
        updatedTabs[tabIndex] = { ...updatedTabs[tabIndex], state: { ...updatedTabs[tabIndex].state, treeData: treeDataWithOverview } };
        return { activeTabs: updatedTabs, tabIndexMap: rebuildTabIndex(updatedTabs) };
      });

      const nodesToExpand = Array.from(initialExpandedNodes);
      for (const nodeId of nodesToExpand) {
        const freshState = get();
        const freshTabIndex = freshState.tabIndexMap.get(cluster) ?? -1;
        if (freshTabIndex === -1) return;
        const treeData = freshState.activeTabs[freshTabIndex].state.treeData;
        const node = findNodeById(treeData, nodeId);
        if (!node || node.disabled) continue;
        if (!node.children) {
          await get().expandNode(cluster, nodeId, node.type, node.data);
        } else if (node.type === 'category') {
          // Re-fetch counts in background for already-expanded categories
          get().expandNode(cluster, nodeId, node.type, node.data).catch(() => {});
        }
      }
    }
  }),

  expandNode: async (cluster: string, nodeId: string, nodeType: string, metadata: any) => {
    if (nodeType === 'vclusters') {
      let vcs: Awaited<ReturnType<typeof api.listVClusters>> = [];
      try {
        vcs = await api.listVClusters(cluster);
      } catch (err: any) {
        const message = err?.response?.data?.error || err?.message || 'Failed to list virtual clusters';
        window.dispatchEvent(new CustomEvent('toast:error', { detail: { message } }));
      }
      const children = vcs.map((vc) => ({
        id: `vcluster-${vc.namespace}-${vc.name}`,
        label: vc.name,
        type: 'vcluster' as const,
        data: { host: cluster, namespace: vc.namespace, name: vc.name, ready: vc.ready, phase: vc.phase },
      }));
      const { activeTabs, tabIndexMap } = get();
      const tabIndex = tabIndexMap.get(cluster) ?? -1;
      if (tabIndex === -1) return;
      const updatedTabs = [...activeTabs];
      const updatedExpandedNodes = new Set(updatedTabs[tabIndex].state.expandedNodes);
      updatedExpandedNodes.add(nodeId);
      updatedTabs[tabIndex] = {
        ...updatedTabs[tabIndex],
        state: { ...updatedTabs[tabIndex].state, treeData: updateTreeNode(updatedTabs[tabIndex].state.treeData, nodeId, children, updatedExpandedNodes), expandedNodes: updatedExpandedNodes },
      };
      set({ activeTabs: updatedTabs, tabIndexMap: rebuildTabIndex(updatedTabs) });
      return;
    }
    if (nodeType === 'category') {
      const predefinedResources = predefinedCategories[metadata.categoryId as keyof typeof predefinedCategories];
      if (predefinedResources) {
        const formattedResources = predefinedResources.map((res: any) => ({
          id: `${metadata.categoryId}-${res.group || 'core'}-${res.version}-${res.name}`,
          label: res.name, type: 'resource', data: res, count: undefined,
        }));
        const { activeTabs, tabIndexMap } = get();
        const tabIndex = tabIndexMap.get(cluster) ?? -1;
        if (tabIndex !== -1) {
          const updatedTabs = [...activeTabs];
          const updatedExpandedNodes = new Set(updatedTabs[tabIndex].state.expandedNodes);
          updatedExpandedNodes.add(nodeId);
          const currentTree = updatedTabs[tabIndex].state.treeData;
          const placeholders = keepKnownCounts(findNodeById(currentTree, nodeId)?.children, formattedResources);
          updatedTabs[tabIndex] = {
            ...updatedTabs[tabIndex],
            state: { ...updatedTabs[tabIndex].state, treeData: updateTreeNode(currentTree, nodeId, placeholders, updatedExpandedNodes), expandedNodes: updatedExpandedNodes },
          };
          set({ activeTabs: updatedTabs, tabIndexMap: rebuildTabIndex(updatedTabs) });
        }
        api.getResources(cluster, metadata.categoryId, false)
          .then((resourcesWithCounts) => {
            const backendResourceMap = new Map(resourcesWithCounts.map((res: any) => [res.name, res]));
            const mergedResources = [...predefinedResources];
            resourcesWithCounts.forEach((backendRes: any) => {
              const exists = predefinedResources.some((predefined: any) => predefined.name === backendRes.name);
              if (!exists) mergedResources.push(backendRes);
            });
            const formattedResourcesWithCounts = mergedResources.map((res: any) => {
              const backendData = backendResourceMap.get(res.name);
              return {
                id: `${metadata.categoryId}-${(backendData as any)?.group || res.group || 'core'}-${(backendData as any)?.version || res.version}-${res.name}`,
                label: res.name, type: 'resource', data: backendData || res, count: (backendData as any)?.count ?? undefined,
              };
            });
            const { activeTabs, tabIndexMap } = get();
            const tabIdx = tabIndexMap.get(cluster) ?? -1;
            if (tabIdx !== -1) {
              const updatedTabs2 = [...activeTabs];
              updatedTabs2[tabIdx] = {
                ...updatedTabs2[tabIdx],
                // A count the backend could not read keeps the number on screen.
                state: { ...updatedTabs2[tabIdx].state, treeData: updateTreeNode(updatedTabs2[tabIdx].state.treeData, nodeId, keepKnownCounts(findNodeById(updatedTabs2[tabIdx].state.treeData, nodeId)?.children, formattedResourcesWithCounts), updatedTabs2[tabIdx].state.expandedNodes) },
              };
              set({ activeTabs: updatedTabs2, tabIndexMap: rebuildTabIndex(updatedTabs2) });
            }
            settleOrRefetchCounts(get, cluster, nodeId, metadata, anyCountPending(resourcesWithCounts));
          }).catch(() => settleOrRefetchCounts(get, cluster, nodeId, metadata, true));
        return;
      }

      const resources = await api.getResources(cluster, metadata.categoryId, true);
      let formattedResources: TreeNode[];
      if (['argocd', 'flux', 'cnpg'].includes(metadata.categoryId)) {
        formattedResources = [...categoryPageNodes(cluster, metadata.categoryId), ...resources.map((res: any) => ({
          id: `${metadata.categoryId}-${res.group || 'core'}-${res.version}-${res.name}`,
          label: res.kind || res.name, type: 'resource', data: res, count: undefined,
        }))];
      } else if (metadata.categoryId === 'crossplane' || metadata.categoryId === 'custom') {
        const groupedResources = new Map<string, any[]>();
        resources.forEach((res: any) => {
          const apiVersion = `${res.group}/${res.version}`;
          if (!groupedResources.has(apiVersion)) groupedResources.set(apiVersion, []);
          groupedResources.get(apiVersion)!.push(res);
        });
        const { activeTabs: currentActiveTabs } = get();
        const currentTabData = currentActiveTabs.find((t) => t.id === cluster);
        const currentExpandedNodes = currentTabData?.state.expandedNodes || new Set();
        formattedResources = Array.from(groupedResources.entries()).map(([apiVersion, versionResources]) => {
          const apiVersionNodeId = `${metadata.categoryId}-${apiVersion.replace('/', '-')}`;
          return {
            id: apiVersionNodeId, label: apiVersion, type: 'apiVersion', data: { apiVersion, categoryId: metadata.categoryId },
            count: undefined, expanded: currentExpandedNodes.has(apiVersionNodeId),
            children: versionResources.map((res: any) => ({
              id: `${metadata.categoryId}-${res.group || 'core'}-${res.version}-${res.name}`,
              label: res.kind || res.name, type: 'resource', data: res, count: undefined,
            })),
          };
        });
      } else {
        formattedResources = resources.map((res: any) => ({
          id: `${metadata.categoryId}-${res.group || 'core'}-${res.version}-${res.name}`,
          label: res.name, type: 'resource', data: res, count: undefined,
        }));
      }

      const { activeTabs, tabIndexMap } = get();
      const tabIndex = tabIndexMap.get(cluster) ?? -1;
      if (tabIndex === -1) return;
      const updatedTabs = [...activeTabs];
      const updatedExpandedNodes = new Set(updatedTabs[tabIndex].state.expandedNodes);
      updatedExpandedNodes.add(nodeId);
      const currentTree = updatedTabs[tabIndex].state.treeData;
      const placeholders = keepKnownCounts(findNodeById(currentTree, nodeId)?.children, formattedResources);
      updatedTabs[tabIndex] = {
        ...updatedTabs[tabIndex],
        state: { ...updatedTabs[tabIndex].state, treeData: updateTreeNode(currentTree, nodeId, placeholders, updatedExpandedNodes), expandedNodes: updatedExpandedNodes },
      };
      set({ activeTabs: updatedTabs, tabIndexMap: rebuildTabIndex(updatedTabs) });

      if (metadata.categoryId !== 'custom') {
        api.getResources(cluster, metadata.categoryId, false)
          .then((resourcesWithCounts) => {
            const filteredResourcesWithCounts = resourcesWithCounts.filter((res: any) => res.name !== 'replicasets');
            let formattedResourcesWithCounts: TreeNode[];
            if (['argocd', 'flux', 'cnpg'].includes(metadata.categoryId)) {
              formattedResourcesWithCounts = [...categoryPageNodes(cluster, metadata.categoryId), ...filteredResourcesWithCounts.map((res: any) => ({
                id: `${metadata.categoryId}-${res.group || 'core'}-${res.version}-${res.name}`,
                label: res.kind || res.name, type: 'resource', data: res, count: res.count,
              }))];
            } else if (metadata.categoryId === 'crossplane') {
              const groupedResources = new Map<string, any[]>();
              filteredResourcesWithCounts.forEach((res: any) => {
                const apiVersion = `${res.group}/${res.version}`;
                if (!groupedResources.has(apiVersion)) groupedResources.set(apiVersion, []);
                groupedResources.get(apiVersion)!.push(res);
              });
              const { activeTabs: currentTabs } = get();
              const currentTab = currentTabs.find((t) => t.id === cluster);
              const currentExpandedNodes = currentTab?.state.expandedNodes || new Set();
              formattedResourcesWithCounts = Array.from(groupedResources.entries()).map(([apiVersion, versionResources]) => {
                const allKnown = versionResources.every((res: any) => typeof res.count === 'number');
              const totalCount = allKnown ? versionResources.reduce((sum: number, res: any) => sum + res.count, 0) : undefined;
                const apiVersionNodeId = `${metadata.categoryId}-${apiVersion.replace('/', '-')}`;
                return {
                  id: apiVersionNodeId, label: apiVersion, type: 'apiVersion', data: { apiVersion, categoryId: metadata.categoryId },
                  count: totalCount, expanded: currentExpandedNodes.has(apiVersionNodeId),
                  children: versionResources.map((res: any) => ({
                    id: `${metadata.categoryId}-${res.group || 'core'}-${res.version}-${res.name}`,
                    label: res.kind || res.name, type: 'resource', data: res, count: res.count,
                  })),
                };
              });
            } else {
              formattedResourcesWithCounts = filteredResourcesWithCounts.map((res: any) => ({
                id: `${metadata.categoryId}-${res.group || 'core'}-${res.version}-${res.name}`,
                label: res.name, type: 'resource', data: res, count: res.count,
              }));
            }
            const { activeTabs, tabIndexMap } = get();
            const tabIdx = tabIndexMap.get(cluster) ?? -1;
            if (tabIdx === -1) return;
            const updatedTabs2 = [...activeTabs];
            updatedTabs2[tabIdx] = {
              ...updatedTabs2[tabIdx],
              // A count the backend could not read keeps the number on screen.
              state: { ...updatedTabs2[tabIdx].state, treeData: updateTreeNode(updatedTabs2[tabIdx].state.treeData, nodeId, keepKnownCounts(findNodeById(updatedTabs2[tabIdx].state.treeData, nodeId)?.children, formattedResourcesWithCounts), updatedTabs2[tabIdx].state.expandedNodes) },
            };
            set({ activeTabs: updatedTabs2, tabIndexMap: rebuildTabIndex(updatedTabs2) });
            settleOrRefetchCounts(get, cluster, nodeId, metadata, anyCountPending(filteredResourcesWithCounts));
          }).catch(() => settleOrRefetchCounts(get, cluster, nodeId, metadata, true));
      }
    }
  },

  selectNode: (node: TreeNode) => {
    get().updateCurrentTabState({ selectedNode: node });
    const { currentTab } = get();
    try {
      if (currentTab && node?.type === 'resource' && node.data) {
        localStorage.setItem(`kanivet.lastResource.${currentTab}`, JSON.stringify(node.data));
      }
    } catch {}
  },

  loadListItems: async (cluster: string, resource: any) => {
    const ready = vclusterGate(cluster);
    if (ready && !(await ready)) return false;
    const topic = `items:${cluster}:${resource.group || ''}:${resource.version}:${resource.name}:`;
    const cacheMap: Map<string, any[]> =
      (window as any).__kanivetItemsCache || new Map();
    (window as any).__kanivetItemsCache = cacheMap;
    const topicCache = cacheMap.get(topic);
    const cachedItems = topicCache ? Array.from(topicCache.values()) : [];
    const nsPatch = resource.namespaced ? {} : { namespaces: [] };
    // A subscription that is still open already has the current list.
    const live = liveItemsFor(topic);
    if (live) {
      get().updateCurrentTabState({ listItems: live, isLoadingListItems: false, hasReceivedInitialListData: true, loadError: undefined, ...nsPatch });
    } else if (cachedItems.length > 0) {
      get().updateCurrentTabState({ listItems: cachedItems, hasReceivedInitialListData: false, ...nsPatch });
    } else {
      get().updateCurrentTabState({ listItems: [], selectedItem: null, hasReceivedInitialListData: false, ...nsPatch });
    }
    if (resource.namespaced) {
      api.getNamespaces(cluster).then((namespaces) => {
        if (get().currentTab === cluster) get().updateCurrentTabState({ namespaces });
      }).catch(() => {});
    }
    return true;
  },

  reloadListItems: async () => {
    const { currentTab, activeTabs } = get();
    const tabState = get().getCurrentTabState();
    if (!currentTab || !tabState?.selectedNode || tabState.selectedNode.type !== 'resource') return;
    const resource = tabState.selectedNode.data;
    const topic = `items:${currentTab}:${resource.group || ''}:${resource.version}:${resource.name}:`;
    const cacheMap: Map<string, any[]> =
      (window as any).__kanivetItemsCache || new Map();
    if (cacheMap.has(topic)) cacheMap.delete(topic);
    // Close the subscription so a new one brings a fresh snapshot from the server.
    get().releaseRealtimeTopics((t) => t === topic);
    get().updateCurrentTabState({ loadError: undefined, isLoadingListItems: true, hasReceivedInitialListData: false, listItems: [], selectedItem: null });
    // The list tab's rows are the ones being reloaded: they must not stay on
    // screen as if they were current. The new snapshot fills them again.
    const tab = activeTabs.find((t) => t.id === currentTab);
    const activeListTabId = tab?.state.activeResourceListTab;
    if (activeListTabId && tab.state.resourceListTabs.some((rt) => rt.id === activeListTabId)) {
      get().updateResourceListTab(activeListTabId, { items: [] });
    }
    await get().loadListItems(currentTab, resource);
    get().startRealtime(true);
  },

  selectItem: (item: any) => {
    get().updateCurrentTabState({ selectedItem: item });
    const { currentTab } = get();
    try {
      if (currentTab && item) {
        localStorage.setItem(`kanivet.lastItem.${currentTab}`, JSON.stringify({ name: item.name, namespace: item.namespace || '' }));
      }
    } catch {}
  },

  loadDetails: async (cluster: string, resource: any, item: any, signal?: AbortSignal) => {
    const isHelmRelease = item?.kind === 'HelmRelease' || resource?.kind === 'HelmRelease';
    if (isHelmRelease) {
      const tabState = get().getCurrentTabState();
      if (tabState?.activeDetailTab) {
        set((state) => ({
          activeTabs: state.activeTabs.map((t) =>
            t.id === cluster ? { ...t, state: { ...t.state, detailData: item, isDetailsPanelCollapsed: false } } : t
          ),
        }));
      } else {
        get().updateCurrentTabState({ detailData: item, isDetailsPanelCollapsed: false });
      }
      return item;
    }
    const ref = refOf(item, resource);
    // Events need only the identity the caller already has, so they load
    // alongside the details instead of after them.
    const eventsRequest = ref.name ? requestEvents(cluster, resource, ref, signal) : Promise.resolve([]);
    eventsRequest.catch(() => {});
    let details;
    try {
      details = await fetchResourceDetails(cluster, resource.group, resource.version, resource.kind, ref.namespace, ref.name, signal);
    } catch (error: any) {
      // Gone: the tabs showing it say so instead of keeping a placeholder.
      if (isNotFound(error)) {
        if (!signal?.aborted) updateTabs(get, set, (tabs) => markDetailsDeleted(tabs, cluster, ref));
        return;
      }
      throw error;
    }
    if (signal?.aborted) return;
    // Target the cluster the request was made for: the user may have switched
    // cluster tabs while it was in flight.
    const before = get().activeTabs;
    const after = applyLoadedDetails(before, cluster, details);
    if (after === before) return details;
    set({ activeTabs: after });
    // A row from before the object was recreated asked for its predecessor's events.
    const loadedRef = refOf(details, resource);
    const events = ref.uid && loadedRef.uid && ref.uid !== loadedRef.uid
      ? requestEvents(cluster, resource, loadedRef, signal)
      : eventsRequest;
    events.then(
      (list) => {
        if (!signal?.aborted) applyResourceEvents(get, set, cluster, details, list);
      },
      () => {},
    );
    return details;
  },

  loadResourceEvents: async (cluster: string, resource: any, details: any, signal?: AbortSignal) => {
    const ref = refOf(details, resource);
    if (!ref.name) return;
    let events: any[] = [];
    try {
      events = await requestEvents(cluster, resource, ref, signal);
    } catch {
      return;
    }
    if (signal?.aborted) return;
    applyResourceEvents(get, set, cluster, details, events);
  },

  refreshDetails: async (cluster: string, resource: any, item: any, signal?: AbortSignal) => {
    const ref = refOf(item, resource);
    if (!ref.name || !resource?.version) return;
    let details: any;
    try {
      details = await fetchResourceDetails(cluster, resource.group || '', resource.version, resource.kind, ref.namespace, ref.name, signal, { fresh: true });
    } catch (error: any) {
      if (isNotFound(error) && !signal?.aborted) updateTabs(get, set, (tabs) => markDetailsDeleted(tabs, cluster, ref));
      if (!isNotFound(error)) throw error;
      return;
    }
    if (signal?.aborted || !details) return;
    updateTabs(get, set, (tabs) => applyDetailsToTabs(tabs, cluster, details));
    // The events of the object as it is now: a recreated one has a new uid.
    let events: any[];
    try {
      events = await requestEvents(cluster, resource, refOf(details, resource), signal);
    } catch {
      return;
    }
    if (!signal?.aborted) applyResourceEvents(get, set, cluster, details, events);
  },

  updateDetailData: (data: any, cluster?: string) => {
    const target = cluster || get().currentTab;
    if (!target || !data) return;
    updateTabs(get, set, (tabs) => applyDetailsToTabs(tabs, target, data));
  },
  setSearchQuery: (query: string) => { get().updateCurrentTabState({ searchQuery: query }); },
  performSearch: (query: string) => { get().updateCurrentTabState({ searchQuery: query }); },

  toggleNodeExpansion: (nodeId: string) => {
    const { activeTabs, currentTab, tabIndexMap } = get();
    const tabIndex = tabIndexMap.get(currentTab || '') ?? -1;
    if (tabIndex === -1) return;
    const currentState = activeTabs[tabIndex].state;
    const expandedNodes = new Set(currentState.expandedNodes);
    if (expandedNodes.has(nodeId)) expandedNodes.delete(nodeId);
    else expandedNodes.add(nodeId);
    const toggleExpanded = (nodes: TreeNode[]): TreeNode[] => nodes.map((node) => {
      if (node.id === nodeId) return { ...node, expanded: !node.expanded };
      if (node.children) return { ...node, children: toggleExpanded(node.children) };
      return node;
    });
    const updatedTabs = [...activeTabs];
    updatedTabs[tabIndex] = { ...updatedTabs[tabIndex], state: { ...currentState, treeData: toggleExpanded(currentState.treeData), expandedNodes } };
    set({ activeTabs: updatedTabs, tabIndexMap: rebuildTabIndex(updatedTabs) });
    // The expanded nodes are saved with the rest of the workspace snapshot by
    // the persistence subscriber.
  },

  pinDetail: (detail: any) => {
    const { currentTab } = get();
    const tabState = get().getCurrentTabState();
    if (!tabState || !currentTab || !detail) return;
    const pinnedDetail: PinnedDetail = {
      id: `${detail.metadata?.namespace || 'default'}-${detail.metadata?.name}-${Date.now()}`,
      name: detail.metadata?.name || 'Unknown', namespace: detail.metadata?.namespace, kind: detail.kind || 'Unknown', data: detail, cluster: currentTab,
    };
    const existingPin = tabState.pinnedDetails.find((p) => p.name === pinnedDetail.name && p.namespace === pinnedDetail.namespace && p.kind === pinnedDetail.kind);
    if (!existingPin) get().updateCurrentTabState({ pinnedDetails: [...tabState.pinnedDetails, pinnedDetail] });
  },

  unpinDetail: (detailId: string) => {
    const tabState = get().getCurrentTabState();
    if (!tabState) return;
    get().updateCurrentTabState({ pinnedDetails: tabState.pinnedDetails.filter((p) => p.id !== detailId) });
  },

  selectPinnedDetail: (detail: PinnedDetail) => { get().updateCurrentTabState({ detailData: detail.data, isDetailsPanelCollapsed: false }); },

  deleteResources: async (cluster: string, resource: any, items: any[]) => {
    const result = await api.deleteResources(cluster, resource.group, resource.version, resource.kind, items);
    api.invalidateCache(`items:${cluster}:${resource.group}:${resource.version}:${resource.name}`);
    return result;
  },

  removeFinalizers: async (cluster: string, resource: any, items: any[]) => {
    const result = await api.removeFinalizers(cluster, resource.group, resource.version, resource.kind, items);
    api.invalidateCache(`items:${cluster}:${resource.group}:${resource.version}:${resource.name}`);
    return result;
  },

  forceRefreshResources: async (cluster: string, resource: any, items: any[]) => {
    await api.forceRefreshResources(cluster, resource.group, resource.version, resource.kind, items);
    api.invalidateCache(`items:${cluster}:${resource.group}:${resource.version}:${resource.name}`);
  },

  restartResource: async (cluster: string, resource: any, item: any) => {
    await api.restartResource(cluster, resource.group, resource.version, resource.kind, item.namespace, item.name);
    api.invalidateCache(`items:${cluster}:${resource.group}:${resource.version}:${resource.name}`);
    const kind = resource.kind?.toLowerCase();
    if (kind?.includes('deployment') || kind?.includes('statefulset') || kind?.includes('daemonset') || kind?.includes('replicaset')) {
      const key = `${resource.group || '_'}/${resource.version}/${resource.name}/${item.namespace || '_'}/${item.name}`;
      get().addRolloutTracking(key, resource.group || '', resource.version, resource.name, item.namespace || '', item.name);
    }
  },

  triggerCronJob: async (cluster: string, item: any) => {
    const result = await api.triggerCronJob(cluster, item.namespace, item.name);
    api.invalidateCache(`items:${cluster}:batch:v1:jobs`);
    return result;
  },

  bulkRestartResources: async (cluster: string, resource: any, items: any[]) => {
    const resources = items.map((item) => ({ group: resource.group, version: resource.version, kind: resource.kind, namespace: item.namespace, name: item.name }));
    await api.bulkRestartResources(cluster, resources);
    api.invalidateCache(`items:${cluster}:${resource.group}:${resource.version}:${resource.name}`);
    const kind = resource.kind?.toLowerCase();
    if (kind?.includes('deployment') || kind?.includes('statefulset') || kind?.includes('daemonset') || kind?.includes('replicaset')) {
      items.forEach((item) => {
        const key = `${resource.group || '_'}/${resource.version}/${resource.name}/${item.namespace || '_'}/${item.name}`;
        get().addRolloutTracking(key, resource.group || '', resource.version, resource.name, item.namespace || '', item.name);
      });
    }
  },

  scaleResource: async (cluster: string, resource: any, item: any, replicas: number) => {
    await api.scaleResource(cluster, resource.group, resource.version, resource.kind, item.namespace, item.name, replicas);
    api.invalidateCache(`items:${cluster}:${resource.group}:${resource.version}:${resource.name}`);
  },

  taintNode: async (cluster: string, nodeName: string, key: string, value: string, effect: string) => {
    await api.taintNode(cluster, nodeName, key, value, effect);
    api.invalidateCache(`items:${cluster}:_:v1:nodes`);
  },

  removeTaint: async (cluster: string, nodeName: string, key: string) => {
    await api.removeTaint(cluster, nodeName, key);
    api.invalidateCache(`items:${cluster}:_:v1:nodes`);
  },

  drainNode: async (cluster: string, nodeName: string, options?: any) => {
    try {
      const result = await api.drainNode(cluster, nodeName, options);
      api.invalidateCache(`items:${cluster}:_:v1:nodes`);
      notifyDrainComplete(nodeName, true);
      return result;
    } catch (e) {
      notifyDrainComplete(nodeName, false);
      throw e;
    }
  },

  cordonNode: async (cluster: string, nodeName: string, unschedulable: boolean) => {
    await api.cordonNode(cluster, nodeName, unschedulable);
    api.invalidateCache(`items:${cluster}:_:v1:nodes`);
  },

  startRolloutPolling: () => {
    const state = get();
    if (state.rolloutPollingInterval) return;
    const pollRollouts = async () => {
      const { activeTabs, currentTab } = get();
      const tab = activeTabs.find((t) => t.id === currentTab);
      if (!tab || !currentTab || !tab.state.rolloutRequests || tab.state.rolloutRequests.size === 0) return;
      const requests = Array.from(tab.state.rolloutRequests.values());
      try {
        const response = await api.getBatchRolloutStatus(currentTab, requests);
        const rolloutStatuses = new Map<string, RolloutStatusData>();
        response.results.forEach((result: any) => {
          if (result.status && !result.error) {
            rolloutStatuses.set(result.key, result.status);
            if (result.status.status === 'Complete') {
              const req = tab.state.rolloutRequests?.get(result.key);
              if (req?.name) notifyRolloutComplete(req.name);
              setTimeout(() => get().removeRolloutTracking(result.key), 5000);
            }
          } else if (result.error) {
            setTimeout(() => get().removeRolloutTracking(result.key), 2000);
          }
        });
        get().updateCurrentTabState({ rolloutStatuses });
      } catch (error) { console.error('Failed to fetch rollout statuses:', error); }
    };
    pollRollouts();
    const interval = setInterval(pollRollouts, 2000);
    set({ rolloutPollingInterval: interval });
  },

  stopRolloutPolling: () => {
    const state = get();
    if (state.rolloutPollingInterval) {
      clearInterval(state.rolloutPollingInterval);
      set({ rolloutPollingInterval: null });
    }
  },

  addRolloutTracking: (key: string, group: string, version: string, kind: string, namespace: string, name: string) => {
    const { activeTabs, currentTab } = get();
    const tab = activeTabs.find((t) => t.id === currentTab);
    if (!tab) return;
    const rolloutRequests = new Map(tab.state.rolloutRequests || []);
    rolloutRequests.set(key, { group, version, kind, namespace, name });
    get().updateCurrentTabState({ rolloutRequests });
    if (!get().rolloutPollingInterval) get().startRolloutPolling();
  },

  removeRolloutTracking: (key: string) => {
    const { activeTabs, currentTab } = get();
    const tab = activeTabs.find((t) => t.id === currentTab);
    if (!tab) return;
    const rolloutRequests = new Map(tab.state.rolloutRequests || []);
    const rolloutStatuses = new Map(tab.state.rolloutStatuses || []);
    rolloutRequests.delete(key);
    rolloutStatuses.delete(key);
    get().updateCurrentTabState({ rolloutRequests, rolloutStatuses });
    if (rolloutRequests.size === 0) get().stopRolloutPolling();
  },
});
