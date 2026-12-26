// The pinned renderer, with deterministic transport and store data. No app CSS overrides.
import './desktop-fixture';
import React from 'react';
import ReactDOM from 'react-dom/client';
import './src/index.css';
import './src/styles/radix-bridge.css';
import './src/styles/primitives.css';
import App from './src/App';
import './src/components/finops/FinOpsFilters.css';
import './src/components/detailView/shared/DetailViewShared.css';
import './src/components/Terminal.css';
import './src/components/PodShell.css';
import './src/components/common/Terminal.css';
import './src/components/ResourceSelector.css';
import './src/components/CrossplaneTrace.css';
import './src/components/ThemeSettings.css';
import { useStore } from './src/store';
import { createInitialTabState, rebuildTabIndex, predefinedCategories } from './src/store/utils';
import { wsManager } from './src/services/api/websocket';
import { themeService } from './src/services/themeService';
import api from './src/services/api';
import { apiClient } from './src/services/api/client';
import data from './fixture.json';
import cloudService from './src/services/cloudService';
Object.assign(cloudService, {
  getAuthSummary:async()=>data.cloud.auth,
  getImportedClusterIDs:async()=>[],
  listAWSProfiles:async()=>data.cloud.profiles,
  listGCPProjects:async()=>data.cloud.projects,
  listAzureSubscriptions:async()=>data.cloud.subscriptions,
});

const params = new URLSearchParams(location.search);
const mode = params.get('theme') || 'dark';
const scene = params.get('scene') || 'logs';
const cluster = data.clusters[0];
const nil = async () => {};
const empty = async () => [];
const now = Date.parse(data.now);
const OriginalDate = Date;
window.Date = class extends OriginalDate {
  constructor(...a) {
    if (a.length) super(...a);
    else super(now);
  }
  static now() {
    return now;
  }
} as any;
localStorage.clear();
localStorage.setItem('kanivet.starProjectPrompt.dismissed', 'true');
localStorage.setItem('kanivet.featureTours.seen', '["rightsizing-v1"]');
localStorage.setItem('kanivet-theme-cache', mode);
document.documentElement.dataset.theme = mode;
Object.assign(themeService, {
  listThemes: empty,
  getSettings: async () => ({ currentMode: mode }),
});
const stress = params.get("stress")==="1";
const samples=stress ? [...data.pods,...Array.from({length:9987},(_,i)=>[
  "worker-"+String(13+i).padStart(5,"0"),"shop",0,5100
])] : data.pods;
const pods = samples.map(([name, namespace, restarts, seconds], i) => {
  const creationTimestamp = new Date(now - seconds * 1000).toISOString();
  const containers = [
    { name: 'api', image: 'shop/checkout:2.8.0' },
    { name: 'proxy', image: 'shop/proxy:1.6.1' },
  ];
  const containerStatuses = containers.map(({ name, image }, j) => ({
    name,
    image,
    restartCount: j ? 0 : restarts,
    ready: i !== 2 || j === 1,
    state:
      i === 2 && !j
        ? {
            waiting: {
              reason: 'CrashLoopBackOff',
              message: 'Back-off restarting failed container',
            },
          }
        : { running: { startedAt: creationTimestamp } },
  }));
  const nodeName = 'worker-0' + (1 + (i % 4));
  return {
    name,
    namespace,
    creationTimestamp,
    restarts,
    containers,
    containerStatuses,
    kind: 'Pod',
    apiVersion: 'v1',
    phase: 'Running',
    nodeName,
    uid: name,
    metadata: {
      name,
      namespace,
      creationTimestamp,
      resourceVersion: '10',
      uid: name,
      labels: { app: 'checkout-api', version: '2.8.0' },
    },
    spec: { containers, nodeName, serviceAccountName: 'checkout' },
    status: { phase: 'Running', containerStatuses, podIP: '10.42.2.21' },
  };
});
const selected = pods[2];
// Render the real focus graph, not the network-error state from a blocked request.
const client = apiClient.getAxios();
const realGet = client.get.bind(client);
const navigation: unknown[] = [];
client.get = (async (path, config) => {
  if (path === '/search') {
    // Serve only the fixture's Pod index. Honor repeated cluster parameters.
    const params = config.params as URLSearchParams;
    const query = params.get('q')?.trim().toLowerCase();
    const scope = params.getAll('clusters');
    const included = !scope.length || scope.includes(cluster);
    const results = pods.filter(p => included && query && p.metadata.name.toLowerCase().includes(query))
      .map(({metadata}) => ({
        resource: {
          id: metadata.uid, cluster, name: metadata.name, namespace: metadata.namespace,
          group: '', version: 'v1', kind: 'Pod', resource: 'pods', apiVersion: 'v1',
          category: 'Workloads', createdAt: metadata.creationTimestamp, updatedAt: data.now,
        },
        matches: [], score: 1, indexedAt: now,
      }));
    return { data: { results } };
  }
  if (path === '/changes/resource') {
    // Match the native Pod fixture. Never fall through to a real history request.
    const subject = config?.params;
    if (subject?.cluster !== cluster || subject?.kind !== 'Pod' ||
        subject?.namespace !== selected.metadata.namespace || subject?.name !== selected.metadata.name) {
      throw new Error('No matching resource in the history fixture');
    }
    const base = { subject, time: data.now, hasSnapshot: false };
    return { data: { subject, sources: ['managedfields', 'event', 'creation'], entries: [
      { ...base, id: 'edit', source: 'managedfields', title: 'Updated by controller', actor: 'controller', categories: ['edit'], fields: ['metadata.labels'] },
      { ...base, id: 'event', source: 'event', title: 'Reconciled', categories: ['event'] },
      { ...base, id: 'created', source: 'creation', title: 'Created', categories: ['created'] },
    ] } };
  }
  if (['/network/targets','/network/coverage','/network/flows','/network/policy'].includes(path)) {
    const key = path.slice('/network/'.length);
    const result = structuredClone(data.network[key]);
    const ns = config?.params?.namespace ?? '';
    if (key === 'coverage') {
      result.namespace = ns;
      if (ns === 'platform') Object.assign(result, { workloads: [], policies: [], pods: 0, ingressIsolated: 0 });
    }
    if (key === 'flows') {
      result.window = (config?.params?.windowMinutes || 5) + 'm';
      if (ns === 'platform') result.flows = [];
    }
    return { data: { data: result } };
  }
  if (path === '/cluster/portforwards') return { data: { portForwards: [] } };
  if (!path.startsWith('/cluster/topology/neighbors/')) return realGet(path, config);
  const focus = path.split('/').slice(-3).map(decodeURIComponent).join('/');
  const edges = data.topology.edges.filter(e => e.target === focus || e.source === focus);
  const ids = new Set([focus,...edges.flatMap(e => [e.target,e.source])]);
  const nodes = data.topology.nodes.filter(n => ids.has(n.id));
  return { data: { focus, nodes, edges } };
}) as typeof client.get;
// Use the same offline identity projection as the native comparison sample.
// Live comparison runs through the upstream Go service in integration.sh.
const realPost = client.post.bind(client);
client.post = (async (path, body, config) => {
  if (path === '/network/path') {
    const pair = data.network.targets.targets;
    const matches = (ref, index) => ['kind','namespace','name'].every((k) => ref?.[k] === pair[index].ref[k]);
    if (!matches(body.source, 0) || !matches(body.destination, 1) || body.protocol !== 'TCP' || ![0,80].includes(body.port))
      throw new Error('No matching path in the network fixture');
    return { data: { data: data.network.path } };
  }
  if (path !== '/compare') return realPost(path, body, config);
  const { a, b } = body;
  const side = (ref) => ({
    ref,
    label: ref.namespace + '/' + ref.name,
    yaml: ['kind: ' + ref.kind, 'metadata:', '  name: ' + ref.name, '  namespace: ' + ref.namespace].join('\n'),
  });
  const changes = ['name', 'namespace', 'kind'].filter(key => a[key] !== b[key]).map(key => ({
    path: key === 'kind' ? key : 'metadata.' + key, type: 'changed', a: a[key], b: b[key]
  }));
  return { data: {
    a: side(a), b: side(b), changes, summary: [], identical: !changes.length,
    stats: { changed: changes.length, added: 0, removed: 0 },
    notes: ['Offline sample compares identifying fields only.']
  } };
}) as typeof client.post;
const events = [
  {
    type: 'Warning',
    reason: 'BackOff',
    count: 7,
    message: 'Back-off restarting failed container api',
    lastTimestamp: data.now,
  },
];
const members = scene === 'members' ? data.members : null;
const statuses = members?.statuses ?? Object.fromEntries(
  data.clusters.map((name) => [
    name,
    { healthy: true, status: 'connected', name },
  ]),
);
Object.assign(api, {
  waitForBackend: nil,
  // Keep the history of this isolated renderer in RAM. No desktop API is called.
  addNavigationEntry: async (_tab, _cluster, entry) => { navigation.push(entry); },
  getNamespaces: async () => data.namespaces,
  getResourceDetails: async () => selected,
  getResourceEvents: async () => events,
  getClusters: async () => data.clusters.map((name) => members ? {
    name, disabled: members.disabled.includes(name), kubeconfig: members.kubeconfigs[name] ?? '',
  } : { name }),
  getClusterStatus: async (name) => statuses[name ?? cluster],
  getClusterAliases: async () => members?.aliases ?? {},
  getClustersByGroup: async () => members ? Object.fromEntries(
    members.groups.map(({name, id}) => [name, Object.keys(members.assignments)
      .filter(ctx => members.assignments[ctx] === id)])
  ) : {},
  getClusterGroups: async () => members?.groups ?? [],
  getClusterAssignments: async () => members?.assignments ?? {},
  getResources: async (_, cat) => asRows(cat).map(row=>({...row.data,count:row.count})),
  getRecentClusters: empty,
});
wsManager.sendWS = (msg) => {
  const p = msg.payload;
  if (msg.type !== 'logs' || p.action !== 'start') return;
  const send = (v) =>
    wsManager
      .getHandlers()
      .get('logs')
      ?.forEach((fn) => fn({ payload: { ...v, key: p.key } }));
  setTimeout(() => {
    send({ type: 'connected' });
    send({
      type: 'batch',
      sequence: 1,
      lines: (stress ? Array.from({length:50000},(_,i)=>data.lines[i%8]) : data.lines).map((s, i) => ({
        data: s,
        timestamp: '2026-12-19T13:31:' + (10 + (i%8)) + '.000Z',
        podName: selected.name,
        container: 'api',
      })),
    });
  }, 40);
};
const page = (id, label, type, section) => ({
  id,
  label,
  type,
  section,
  data: { cluster },
});
const asRows = (category) => predefinedCategories[category].map(res => ({
  id: [category,res.group || 'core',res.version,res.name].join('-'),
  type:'resource', label:res.name, data:{...res,cluster},
  count:res.name==='pods' ? pods.length : data.counts[res.name],
}));
const resources = asRows('workloads');
const treeData = [
  page('cluster-overview', 'Overview', 'overview', 'top'),
  page('cluster-issues', 'Issues', 'issues', 'top'),
  {
    id: 'workloads',
    label: 'Workloads',
    type: 'category',
    expanded: true,
    children: resources,
    data: { categoryId: 'workloads' },
  },
  ...[
    ['networking', 'Networking'],
    ['config', 'Config'],
    ['storage', 'Storage'],
    ['rbac', 'Access Control'],
    ['cluster', 'Cluster'],
    ['custom', 'Custom Resources'],
  ].map(([id, label]) => ({
    id,
    label,
    type: 'category',
    data: { categoryId: id },
  })),
  {
    id: 'cluster-events',
    label: 'Events',
    type: 'resource',
    hideCount: true,
    data: {
      name: 'events',
      group: '',
      version: 'v1',
      kind: 'Event',
      namespaced: true,
      cluster,
    },
  },
  page('changes-feed', 'Changes', 'changes', 'insights'),
  page(
    'incident-timeline',
    'Incident Timeline',
    'incident-timeline',
    'insights',
  ),
  page('topology', 'Topology', 'topology', 'insights'),
  page('network-page', 'Network', 'network', 'insights'),
  page('cluster-audit', 'Audit', 'audit', 'assurance'),
  page('access-explorer', 'Access', 'access', 'assurance'),
  page('certificates-dashboard', 'Certificates', 'certificates', 'assurance'),
  page(
    'upgrade-readiness',
    'Upgrade readiness',
    'upgrade-readiness',
    'assurance',
  ),
  page('finops-dashboard', 'FinOps', 'finops', 'cost'),
  page('rightsizing-dashboard', 'Rightsizing', 'rightsizing', 'cost'),
  page('helm-releases', 'Helm Releases', 'helm', 'integrations'),
  page('cluster-settings', 'Cluster settings', 'cluster-settings', 'bottom'),
];
// Exercise actual list and overlay components with an in-memory interruption.
const interruption = ['offline', 'dropped', 'syncing', 'stale'].includes(scene);
const list = {
  id: 'pods',
  title: 'Pods',
  resource: resources[0].data,
  items: pods,
  selectedItem: interruption || ['pods', 'split', 'stack'].includes(scene) ? null : selected,
  cluster,
  selectedNamespaces: [],
  sortBy: 'name',
  sortOrder: 'asc',
  isPinned: false,
  paneId: 'root',
};
const tab = {
  id: cluster,
  name: cluster,
  state: {
    ...createInitialTabState(),
    treeData,
    expandedNodes: new Set(['workloads']),
    selectedNode: resources[0],
    listItems: pods,
    selectedItem: list.selectedItem,
    sortBy: 'name',
    sortOrder: 'asc',
    namespaces: data.namespaces,
    resourceListTabs: [list],
    activeResourceListTab: list.id,
    activeResourceListTabByPane: { root: list.id },
    ...(['split', 'stack'].includes(scene) ? {
      centerPaneLayout: {
        id: 'pane-2',
        type: 'split',
        direction: scene === 'stack' ? 'horizontal' : 'vertical',
        children: ['root', 'pane-1'].map(id => ({
          id, type: 'resourceList', tabId: cluster, size: 50,
        })),
      },
      focusedCenterPaneId: 'pane-1',
    } : {}),
    hasReceivedInitialListData: scene !== 'syncing',
    ...(scene === 'stale' ? { loadError: 'Watch failed.' } : {}),
  },
};
const activeTabs = members || scene === 'picker' || scene === 'empty' ? [] : [tab];
useStore.setState({
  activeTabs,
  currentTab: activeTabs.length ? cluster : null,
  tabIndexMap: rebuildTabIndex(activeTabs),
  clusters: data.clusters,
  backendState: scene === 'offline' ? 'disconnected' : 'connected',
  websocketState: scene === 'dropped' ? 'disconnected' : 'connected',
  ...(interruption ? {
    // The real store action clears the list on Retry. The transport stays offline.
    startRealtime: nil,
    releaseRealtimeTopics: () => {},
    topicHealth: { ['items:' + cluster + '::v1:pods:']: { live: false, lastSyncAt: now - 305000 } },
  } : {}),
  clusterStatuses: statuses,
  hydrateFromStorage: () => {},
  loadClusterAliases: nil,
  loadClusters: nil,
  loadNamespaces: nil,
  loadListItems: nil,
  loadTreeData: nil,
  loadClusterStatus: nil,
  restoreWorkspaceContent: () => {},
  loadDetails: async () => selected,
  refreshDetails: nil,
});
if (list.selectedItem && activeTabs.length) {
  useStore
    .getState()
    .openDetailTab(resources[0].data, selected, cluster, false);
  if (scene === 'logs')
    useStore.getState().openBottomTab('logs', selected, cluster);
}
ReactDOM.createRoot(document.getElementById('root')!).render(<App />);
