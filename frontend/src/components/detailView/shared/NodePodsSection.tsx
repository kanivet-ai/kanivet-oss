import React, {
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
} from 'react';
import { CubeIcon, ExclamationTriangleIcon } from '@radix-ui/react-icons';
import PropertyGroup from './PropertyGroup';
import SearchInput from '../../common/SearchInput';
import StatusValue from '../../common/StatusValue';
import LiveAge from '../../common/LiveAge';
import api from '../../../services/api';
import { useVisibleInterval } from '../../../hooks/useVisibleInterval';
import { ResourceClickHandler } from '../../../types/detailView';
import {
  filterNodePods,
  formatMemory,
  formatMillicores,
  isPodHealthy,
  NODE_POD_SORTS,
  NodePod,
  NodePodSort,
  NodePodsReport,
  sortNodePods,
} from '../../../utils/nodePods';
import './NodePodsSection.css';

// Served from the backend's pod cache, so polling is cheap; metrics-server
// refreshes usage every 15s by default.
const POLL_MS = 10000;
const SORT_KEY = 'kanivet:node-pods:sort';

const readSort = (): NodePodSort => {
  try {
    const v = window.localStorage.getItem(SORT_KEY) as NodePodSort | null;
    return v && NODE_POD_SORTS.some((s) => s.value === v) ? v : 'name';
  } catch {
    return 'name';
  }
};

const readOpen = (): boolean => {
  try {
    return (
      window.localStorage.getItem('kanivet:property-group:node-pods:open') !==
      'false'
    );
  } catch {
    return true;
  }
};

interface NodePodsSectionProps {
  cluster: string;
  nodeName: string;
  handleResourceClick?: ResourceClickHandler;
}

const usageCell = (
  usage: number | undefined,
  request: number,
  limit: number,
  fmt: (n: number) => string,
) => {
  const parts = [
    `requests ${fmt(request)}`,
    limit ? `limits ${fmt(limit)}` : 'no limit',
  ];
  if (usage !== undefined) parts.unshift(`using ${fmt(usage)}`);
  const over = usage !== undefined && limit > 0 && usage / limit >= 0.9;
  return (
    <span
      className={`node-pod-usage${over ? ' node-pod-usage--hot' : ''}`}
      title={parts.join(' · ')}
    >
      {usage !== undefined ? fmt(usage) : '–'}
      <span className="node-pod-usage-req"> / {fmt(request)}</span>
    </span>
  );
};

const PodRow: React.FC<{ pod: NodePod; onOpen?: ResourceClickHandler }> = ({
  pod,
  onOpen,
}) => (
  <div
    className={`node-pod-row${pod.finished ? ' node-pod-row--finished' : ''}`}
  >
    <div className="node-pod-main">
      <div className="node-pod-title">
        {onOpen ? (
          <button
            className="link-button node-pod-name"
            onClick={(e) => onOpen('Pod', pod.name, pod.namespace, e, 'v1')}
            title={`Open pod ${pod.namespace}/${pod.name}`}
          >
            {pod.name}
          </button>
        ) : (
          <span className="node-pod-name">{pod.name}</span>
        )}
        <StatusValue value={pod.status} showIcon={false} />
      </div>
      <div className="node-pod-meta">
        <span className="node-pod-ns" title="Namespace">
          {pod.namespace}
        </span>
        {pod.ownerKind && pod.ownerName && (
          <>
            <span className="node-pod-sep">·</span>
            {onOpen ? (
              <button
                className="link-button node-pod-owner"
                onClick={(e) =>
                  onOpen(
                    pod.ownerKind!,
                    pod.ownerName!,
                    pod.namespace,
                    e,
                    pod.ownerApiVersion,
                  )
                }
                title={`Open ${pod.ownerKind} ${pod.ownerName}`}
              >
                {pod.ownerKind}/{pod.ownerName}
              </button>
            ) : (
              <span className="node-pod-owner">
                {pod.ownerKind}/{pod.ownerName}
              </span>
            )}
          </>
        )}
      </div>
    </div>
    <div className="node-pod-facts">
      <span
        className={`node-pod-ready${!pod.finished && pod.ready < pod.containers ? ' node-pod-ready--partial' : ''}`}
        title="Ready containers"
      >
        {pod.ready}/{pod.containers}
      </span>
      <span
        className={`node-pod-restarts${pod.restarts > 0 ? ' node-pod-restarts--some' : ''}`}
        title="Restarts"
      >
        ↻ {pod.restarts}
      </span>
      <span
        className="node-pod-age"
        title={`Created ${new Date(pod.createdAt).toLocaleString()}`}
      >
        <LiveAge timestamp={pod.createdAt} />
      </span>
      <span className="node-pod-res">
        <span className="node-pod-res-label">CPU</span>
        {usageCell(
          pod.cpuUsage,
          pod.cpuRequests,
          pod.cpuLimits,
          formatMillicores,
        )}
      </span>
      <span className="node-pod-res">
        <span className="node-pod-res-label">Mem</span>
        {usageCell(
          pod.memoryUsage,
          pod.memoryRequests,
          pod.memoryLimits,
          formatMemory,
        )}
      </span>
    </div>
  </div>
);

const NodePodsSection: React.FC<NodePodsSectionProps> = ({
  cluster,
  nodeName,
  handleResourceClick,
}) => {
  const [report, setReport] = useState<NodePodsReport | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [query, setQuery] = useState('');
  const [sort, setSort] = useState<NodePodSort>(readSort);
  const [showFinished, setShowFinished] = useState(true);
  // Mirrors the section's persisted open state, so a collapsed section stops polling.
  const [open, setOpen] = useState(readOpen);
  const request = useRef(0);
  const target = `${cluster}/${nodeName}`;

  const load = useCallback(async () => {
    const id = ++request.current;
    try {
      const next = await api.getNodePods(cluster, nodeName);
      if (id !== request.current) return;
      setReport(next);
      setError(null);
    } catch (err: any) {
      if (id !== request.current) return;
      // Keep the last list on a failed poll; only an empty view shows the error.
      setError(
        err?.response?.data?.error || err?.message || 'Failed to load pods',
      );
    }
  }, [cluster, nodeName]);

  // Switching nodes must not show the previous node's pods.
  useEffect(() => {
    setReport(null);
    setError(null);
    load();
  }, [target, load]);

  useVisibleInterval(load, POLL_MS, { enabled: open });

  const changeSort = (next: NodePodSort) => {
    setSort(next);
    try {
      window.localStorage.setItem(SORT_KEY, next);
    } catch {
      // In-memory state still applies.
    }
  };

  const pods = report?.node === nodeName ? report.pods : null;
  const visible = useMemo(
    () =>
      pods ? sortNodePods(filterNodePods(pods, query, showFinished), sort) : [],
    [pods, query, showFinished, sort],
  );
  const summary = useMemo(() => {
    if (!pods) return null;
    const active = pods.filter((p) => !p.finished);
    return {
      active: active.length,
      finished: pods.length - active.length,
      unhealthy: active.filter((p) => !isPodHealthy(p)).length,
      terminating: pods.filter((p) => p.terminating).length,
    };
  }, [pods]);

  return (
    <PropertyGroup
      title="Pods"
      icon={<CubeIcon />}
      count={summary?.active}
      defaultOpen
      persistKey="node-pods"
      onOpenChange={setOpen}
    >
      <div className="node-pods">
        {!pods && !error && <div className="node-pods-note">Loading pods…</div>}
        {!pods && error && (
          <div className="node-pods-note node-pods-note--danger">{error}</div>
        )}
        {pods && (
          <>
            {report?.stale && (
              <div className="node-pods-banner">
                <ExclamationTriangleIcon />
                <span>
                  Not live: the cluster's pod watch is failing
                  {report.lastSyncAt
                    ? `; pods as of ${new Date(report.lastSyncAt).toLocaleTimeString()}`
                    : ''}
                  .
                </span>
              </div>
            )}
            <div className="node-pods-summary">
              <span>{summary!.active} running here</span>
              {summary!.unhealthy > 0 && (
                <span className="node-pods-summary--warn">
                  {summary!.unhealthy} not healthy
                </span>
              )}
              {summary!.terminating > 0 && (
                <span className="node-pods-summary--warn">
                  {summary!.terminating} terminating
                </span>
              )}
              {summary!.finished > 0 && (
                <span>{summary!.finished} finished</span>
              )}
              {report?.usageError && (
                <span title={report.usageError}>
                  no usage (metrics-server unavailable)
                </span>
              )}
            </div>
            {pods.length > 0 && (
              <div className="node-pods-toolbar">
                <SearchInput
                  value={query}
                  onChange={setQuery}
                  placeholder="Filter pods, namespaces, owners…"
                  showResultCount
                  resultCount={visible.length}
                  totalCount={pods.length}
                />
                <select
                  className="node-pods-select"
                  value={sort}
                  onChange={(e) => changeSort(e.target.value as NodePodSort)}
                  title="Sort pods"
                >
                  {NODE_POD_SORTS.map((s) => (
                    <option key={s.value} value={s.value}>
                      {s.label}
                    </option>
                  ))}
                </select>
                {summary!.finished > 0 && (
                  <label
                    className="node-pods-toggle"
                    title="Succeeded and failed pods no longer hold their requests"
                  >
                    <input
                      type="checkbox"
                      checked={showFinished}
                      onChange={(e) => setShowFinished(e.target.checked)}
                    />
                    Finished
                  </label>
                )}
              </div>
            )}
            {pods.length === 0 && (
              <div className="node-pods-note">
                No pods are bound to this node.
              </div>
            )}
            {pods.length > 0 && visible.length === 0 && (
              <div className="node-pods-note">No pods match.</div>
            )}
            <div className="node-pods-list">
              {visible.map((p) => (
                <PodRow
                  key={`${p.namespace}/${p.name}`}
                  pod={p}
                  onOpen={handleResourceClick}
                />
              ))}
            </div>
          </>
        )}
      </div>
    </PropertyGroup>
  );
};

export default NodePodsSection;
