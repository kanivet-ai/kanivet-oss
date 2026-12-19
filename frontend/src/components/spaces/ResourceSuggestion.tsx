import { useEffect, useRef, useState } from 'react';
import {
  ArrowRightIcon,
  BarChartIcon,
  ChevronRightIcon,
  Cross2Icon,
  CubeIcon,
  ReaderIcon,
} from '@radix-ui/react-icons';
import { apiClient } from '../../services/api/client';
import {
  createForward,
  openForward,
  localAddress,
} from '../network/forwardStore';
import { notifyApp } from '../../services/appNotifications';
import { getErrorMessage } from '../../utils/errorMessage';
import { fetchLatestResource } from '../../services/api/resources';
import {
  clearMetricsProviderAvailabilityCache,
  emitMetricsSettingsChanged,
  getClusterMetricsSettings,
  setClusterMetricsSettings,
} from '../../services/api/metrics';
import {
  getResourceCategory,
  parseApiVersion,
} from '../../utils/resourceUtils';
import { useStore } from '../../store';
import { revealChart } from '../metrics/chartIntent';
import './ResourceSuggestion.css';

type Target = {
  id: string;
  expires: string;
  client: string;
  cluster: string;
  storeCluster?: string;
  tenant?: string;
  previousTenant?: string;
  kind: string;
  apiVersion: string;
  resource: string;
  namespace?: string;
  name: string;
  uid: string;
  view:
    | 'overview'
    | 'logs'
    | 'previous_logs'
    | 'metrics'
    | 'tenant'
    | 'forward';
  port?: number;
  localPort?: number;
  browser?: 'http' | 'https';
  container?: string;
  provider?: 'prometheus' | 'mimir';
  source?: string;
  samples?: number;
  metric?: 'cpu' | 'memory';
  range?: string;
};
const actions = {
  forward: 'Start forwarding',
  tenant: 'Save tenant',
  overview: 'Open resource',
  logs: 'Open logs',
  previous_logs: 'Open previous logs',
  metrics: 'Apply & view chart',
};

class SuggestionError extends Error {}

export async function follow(t: Target, browse: () => void) {
  const { cluster, kind, namespace, name, apiVersion } = t;
  if (t.view === 'tenant') {
    const current = await getClusterMetricsSettings(cluster);
    if (
      Date.parse(t.expires) <= Date.now() ||
      current.clusterName !== t.storeCluster ||
      current.mimirTenant !== (t.previousTenant ?? '')
    )
      throw new SuggestionError(
        'Settings changed or this suggestion expired. Ask for a new suggestion.',
      );
    const saved = await setClusterMetricsSettings(cluster, {
      mimirTenant: t.tenant ?? '',
    });
    if (saved.mimirTenant !== (t.tenant ?? ''))
      throw new SuggestionError(
        'Could not confirm the saved tenant. Check Metrics settings.',
      );
    if (t.storeCluster && t.storeCluster !== cluster) {
      clearMetricsProviderAvailabilityCache(t.storeCluster);
      emitMetricsSettingsChanged(t.storeCluster);
    }
    return;
  }
  const obj = await fetchLatestResource(cluster, t);
  if (!t.uid || obj?.metadata?.uid !== t.uid)
    throw new SuggestionError(
      'This resource was replaced. Ask for a new suggestion.',
    );
  if (Date.parse(t.expires) <= Date.now())
    throw new SuggestionError('This suggestion expired.');
  if (t.view === 'forward') {
    if (!namespace || !t.port || (kind !== 'Pod' && kind !== 'Service'))
      throw new SuggestionError('Invalid forward target.');
    const row = await createForward(
      { cluster, namespace, kind, name, port: t.port },
      t.localPort,
    );
    if (t.browser) openForward(row.localPort, t.browser === 'https');
    notifyApp(
      'forward-started',
      {
        type: 'success',
        message:
          localAddress(row.localPort) +
          ' → ' +
          namespace +
          '/' +
          name +
          ':' +
          t.port +
          ' · Manage in Network → Port forwards',
      },
      { ignoreGlobalGap: true, cooldownMs: 0 },
    );
    return;
  }
  const { group, version } = parseApiVersion(apiVersion);
  const resource = {
    group,
    version,
    kind,
    name: t.resource,
    namespaced: !!namespace,
  };
  const item = {
    kind,
    apiVersion,
    name,
    namespace,
    metadata: { name, namespace, uid: t.uid },
  };
  const path = [
    getResourceCategory(group, t.resource),
    group || 'core',
    version,
    t.resource,
  ].join('-');
  await useStore.getState().restoreNavigationState({
    clusterId: cluster,
    type: 'resource',
    resource,
    item,
    path,
  });
  const state = useStore.getState();
  const selected = state.getCurrentTabState()?.selectedItem;
  if (state.currentTab !== cluster || selected?.metadata?.uid !== t.uid)
    throw new SuggestionError('The active selection changed. Try again.');
  if (t.view === 'metrics' && t.provider && namespace && t.range && t.metric) {
    state.setClusterMonitoringSettings(cluster, {
      preferredProvider: t.provider,
      showMetricsPanel: true,
    });
    clearMetricsProviderAvailabilityCache(cluster);
    emitMetricsSettingsChanged(cluster);
    revealChart({ cluster, namespace, name, metric: t.metric, range: t.range });
  }
  if (t.view === 'logs' || t.view === 'previous_logs') {
    state.openBottomTab(
      'logs',
      {
        ...item,
        spec: {
          containers: obj.spec?.containers?.map(
            ({ name }: { name: string }) => ({ name }),
          ),
          initContainers: obj.spec?.initContainers?.map(
            ({ name }: { name: string }) => ({ name }),
          ),
        },
        initialContainer: t.container,
        initialPrevious: t.view === 'previous_logs',
        suggestionId: t.id,
      },
      cluster,
    );
  }
  browse();
  void state.recordNavigation('resource', path, resource, item).catch(() => {});
}

export default function ResourceSuggestion({ onOpen }: { onOpen: () => void }) {
  const [items, setItems] = useState<Target[]>([]);
  const [chosen, choose] = useState('');
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  const dismissed = useRef(new Set<string>());
  const current = items.find((t) => t.id === chosen) || items[0];
  useEffect(() => {
    let stopped = false;
    const controller = new AbortController();
    let timer: number;
    async function refresh() {
      try {
        if (!document.hidden) {
          const { data } = await apiClient
            .getAxios()
            .get<
              Target[]
            >('/mcp/suggestions', { signal: controller.signal, timeout: 6000 });
          if (!stopped && Array.isArray(data)) {
            const next = data.filter(
              (t) =>
                !dismissed.current.has(t.id) &&
                Date.parse(t.expires) > Date.now(),
            );
            setItems((old) =>
              old.length === next.length &&
              old.every((t, i) => t.id === next[i].id)
                ? old
                : next,
            );
            for (const id of dismissed.current)
              if (!data.some((t) => t.id === id)) dismissed.current.delete(id);
          }
        }
      } catch {
        if (!stopped) setItems([]);
      }
      if (!stopped) timer = window.setTimeout(refresh, 2500);
    }
    void refresh();
    return () => {
      stopped = true;
      controller.abort();
      clearTimeout(timer);
    };
  }, []);
  useEffect(() => setError(''), [current?.id]);
  if (!current) return null;
  const t = current;
  const tenant = t.view === 'tenant';
  function dismiss() {
    dismissed.current.add(t.id);
    setItems((old) => old.filter((v) => v.id !== t.id));
    void apiClient
      .getAxios()
      .delete('/mcp/suggestions/' + encodeURIComponent(t.id))
      .catch(() => {});
  }
  async function accept() {
    setBusy(true);
    setError('');
    try {
      await follow(t, onOpen);
      dismiss();
    } catch (e) {
      setError(
        e instanceof SuggestionError
          ? e.message
          : t.view === 'forward'
            ? getErrorMessage(e, 'Could not start port forwarding.')
            : tenant
              ? 'Could not save the Mimir tenant. Check Metrics settings and retry.'
              : 'Could not verify or open this resource. Check cluster access and retry.',
      );
    } finally {
      setBusy(false);
    }
  }
  const chart = t.view === 'metrics';
  const Icon =
    chart || tenant
      ? BarChartIcon
      : t.view === 'overview'
        ? CubeIcon
        : ReaderIcon;
  return (
    <aside className="resource-offer" aria-label="Kanivet suggestion">
      <div className="ro-head">
        <Icon />
        <strong>
          {t.view === 'forward'
            ? 'Port forward'
            : tenant
              ? 'Mimir tenant'
              : chart
                ? 'Metrics suggestion'
                : 'Open in Kanivet'}
        </strong>
        <span title={t.client}>{t.client}</span>
        {items.length > 1 && (
          <button
            disabled={busy}
            title="Next suggestion"
            onClick={() =>
              choose(items[(items.indexOf(t) + 1) % items.length].id)
            }
          >
            {items.indexOf(t) + 1}/{items.length}
            <ChevronRightIcon />
          </button>
        )}
        <button disabled={busy} title="Dismiss suggestion" onClick={dismiss}>
          <Cross2Icon />
        </button>
      </div>
      <div aria-live="polite">
        <div className="ro-name">
          {tenant ? (
            <>
              {t.previousTenant || 'No tenant'} →{' '}
              <span>{t.tenant || 'No tenant'}</span>
            </>
          ) : (
            <>
              <span>{t.kind}</span> {t.name}
            </>
          )}
        </div>
        <div className="ro-location">
          {t.cluster}
          {t.namespace && ' / ' + t.namespace}
        </div>
        {tenant && (
          <div className="ro-evidence">
            Update X-Scope-OrgID in Kanivet for{' '}
            {t.storeCluster !== t.cluster
              ? 'the shared host ' + t.storeCluster
              : 'this cluster'}
            . The metrics provider stays the same.
          </div>
        )}
        {t.view === 'forward' && (
          <div className="ro-evidence">
            Forward{' '}
            {t.localPort
              ? localAddress(t.localPort)
              : 'a free port on 127.0.0.1'}{' '}
            to {t.kind} port {t.port}
            {t.browser
              ? ' and open ' + t.browser.toUpperCase() + ' in your browser'
              : ''}
            .
          </div>
        )}
        {t.container && (
          <div className="ro-location">Container · {t.container}</div>
        )}
        {chart && (
          <div className="ro-evidence">
            <b>
              {t.metric === 'cpu' ? 'CPU' : 'Memory'} · {t.range} · {t.samples}{' '}
              samples
            </b>
            <div>{t.source}</div>
            Show charts and save{' '}
            {t.provider === 'mimir' ? 'Mimir' : 'Prometheus'} as this cluster’s
            preferred metrics provider.
          </div>
        )}
      </div>
      {error && <div role="alert">{error}</div>}
      <div className="ro-buttons">
        <button onClick={dismiss} disabled={busy}>
          Dismiss
        </button>
        <button className="ro-action" disabled={busy} onClick={accept}>
          {busy
            ? tenant
              ? 'Saving…'
              : 'Opening…'
            : tenant && !t.tenant
              ? 'Clear tenant'
              : t.view === 'forward' && t.browser
                ? 'Forward and open'
                : actions[t.view]}
          {!tenant && <ArrowRightIcon />}
        </button>
      </div>
    </aside>
  );
}
