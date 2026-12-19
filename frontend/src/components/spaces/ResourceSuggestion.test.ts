import { beforeEach, expect, it, vi } from 'vitest';
import { follow } from './ResourceSuggestion';
import {
  getClusterMetricsSettings,
  setClusterMetricsSettings,
} from '../../services/api/metrics';
import { takeChart } from '../metrics/chartIntent';

const state = vi.hoisted(() => ({
  currentTab: 'demo',
  createServicePortForward: vi.fn(async () => ({ localPort: 31234 })),
  restoreNavigationState: vi.fn(),
  getCurrentTabState: () => ({
    selectedItem: { metadata: { uid: 'original' } },
  }),
  setClusterMonitoringSettings: vi.fn(),
  openBottomTab: vi.fn(),
  recordNavigation: vi.fn(async () => {}),
}));
vi.mock('../../store', () => ({ useStore: { getState: () => state } }));
vi.mock('../../services/api/resources', () => ({
  createServicePortForward: state.createServicePortForward,
  listPortForwards: async () => [],
  fetchLatestResource: async () => ({
    metadata: { uid: 'original' },
    spec: { containers: [{ name: 'api' }] },
  }),
}));
vi.mock('../../services/appNotifications', () => ({ notifyApp: vi.fn() }));
vi.mock('../../services/api/client', () => ({ apiClient: {} }));
vi.mock('../../services/api/metrics', () => ({
  clearMetricsProviderAvailabilityCache: vi.fn(),
  emitMetricsSettingsChanged: vi.fn(),
  getClusterMetricsSettings: vi.fn(),
  setClusterMetricsSettings: vi.fn(),
}));

const pod = {
  id: 'offer',
  expires: new Date(Date.now() + 60000).toISOString(),
  client: 'agent',
  cluster: 'demo',
  kind: 'Pod',
  resource: 'pods',
  apiVersion: 'v1',
  namespace: 'web',
  name: 'app',
  uid: 'original',
  view: 'overview',
} as const;
const browse = vi.fn();
beforeEach(() => vi.clearAllMocks());
it('rejects replaced targets and expired offers before navigating', async () => {
  for (const change of [
    { uid: 'old' },
    { expires: new Date(0).toISOString() },
  ]) {
    await expect(follow({ ...pod, ...change }, browse)).rejects.toThrow();
  }
  expect(state.restoreNavigationState).not.toHaveBeenCalled();
  expect(browse).not.toHaveBeenCalled();
});
it('opens previous logs for the confirmed container', async () => {
  await follow({ ...pod, view: 'previous_logs', container: 'api' }, browse);
  expect(state.openBottomTab).toHaveBeenCalledWith(
    'logs',
    expect.objectContaining({ initialPrevious: true, initialContainer: 'api' }),
    'demo',
  );
  expect(state.setClusterMonitoringSettings).not.toHaveBeenCalled();
  expect(browse).toHaveBeenCalledOnce();
});
it('scopes the provider to the cluster and consumes the chart once for the target pod', async () => {
  vi.stubGlobal('window', { dispatchEvent: vi.fn(), setTimeout: vi.fn() });
  try {
    await follow(
      {
        ...pod,
        view: 'metrics',
        metric: 'memory',
        range: '1h',
        provider: 'mimir',
      },
      browse,
    );
    expect(state.setClusterMonitoringSettings).toHaveBeenCalledWith('demo', {
      preferredProvider: 'mimir',
      showMetricsPanel: true,
    });
    expect(takeChart('other', 'web', 'app')).toBeUndefined();
    expect(takeChart('demo', 'web', 'app')).toMatchObject({
      metric: 'memory',
      range: '1h',
    });
    expect(takeChart('demo', 'web', 'app')).toBeUndefined();
  } finally {
    vi.unstubAllGlobals();
  }
});

it('saves only the proposed tenant and stays in Spaces', async () => {
  const target = {
    ...pod,
    view: 'tenant' as const,
    storeCluster: 'demo',
    tenant: 'team-a',
  };
  vi.mocked(getClusterMetricsSettings).mockResolvedValue({
    clusterName: 'demo',
    mimirTenant: '',
  });
  vi.mocked(setClusterMetricsSettings).mockResolvedValue({
    clusterName: 'demo',
    mimirTenant: 'team-a',
  });
  await follow(target, browse);
  expect(setClusterMetricsSettings).toHaveBeenCalledWith('demo', {
    mimirTenant: 'team-a',
  });
  expect(state.restoreNavigationState).not.toHaveBeenCalled();
  expect(state.setClusterMonitoringSettings).not.toHaveBeenCalled();
  expect(browse).not.toHaveBeenCalled();
  vi.mocked(getClusterMetricsSettings).mockResolvedValue({
    clusterName: 'demo',
    mimirTenant: 'newer',
  });
  await expect(follow(target, browse)).rejects.toThrow('Settings changed');
  expect(setClusterMetricsSettings).toHaveBeenCalledOnce();
});

it('checks the Service before forwarding and opens only the requested local URL', async () => {
  const open = vi.fn();
  vi.stubGlobal('window', { open });
  const offer = {
    ...pod,
    kind: 'Service',
    resource: 'services',
    view: 'forward',
    port: 80,
  } as const;
  try {
    await expect(follow({ ...offer, uid: 'old' }, browse)).rejects.toThrow(
      /replaced/,
    );
    expect(state.createServicePortForward).not.toHaveBeenCalled();
    await follow(offer, browse);
    expect(state.createServicePortForward).toHaveBeenCalledWith(
      'demo',
      'web',
      'app',
      80,
      0,
    );
    expect(open).not.toHaveBeenCalled();
    await follow({ ...offer, browser: 'https' }, browse);
    expect(open).toHaveBeenCalledWith(
      'https://127.0.0.1:31234',
      '_blank',
      'noopener,noreferrer',
    );
    expect(browse).not.toHaveBeenCalled();
  } finally {
    vi.unstubAllGlobals();
  }
});
