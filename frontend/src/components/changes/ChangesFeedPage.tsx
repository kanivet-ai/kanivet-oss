import { getNamespaces } from '../../services/api/clusters';
import { useEvidence } from '../../hooks/useEvidence';
import React, { useCallback, useMemo, useState } from 'react';
import { getChangeFeed } from '../../services/api/changes';
import type { ChangeCategory, ChangeFeed, ChangeSource } from '../../types/changes';
import { CATEGORY_LABELS, SOURCE_LABELS, groupByDay } from '../../utils/changes';
import ChangeEntryRow from './ChangeEntryRow';
import './Changes.css';

interface Props {
  cluster: string;
}

const RANGES = [
  { label: '1h', ms: 3600e3 },
  { label: '6h', ms: 6 * 3600e3 },
  { label: '24h', ms: 24 * 3600e3 },
  { label: '7d', ms: 7 * 24 * 3600e3 },
  { label: '14d', ms: 14 * 24 * 3600e3 },
];
const TYPES: ChangeCategory[] = ['rollout', 'image', 'env', 'config', 'resources', 'restart', 'sync', 'created'];
const SOURCES: ChangeSource[] = ['replicaset', 'controllerrevision', 'helm', 'argocd', 'flux'];

const ChangesFeedPage: React.FC<Props> = ({ cluster }) => {
  const [rangeMs, setRangeMs] = useState(24 * 3600e3);
  const [namespace, setNamespace] = useState('');
  const [kind, setKind] = useState('');
  const [category, setCategory] = useState<ChangeCategory | ''>('');
  const [source, setSource] = useState<ChangeSource | ''>('');
  const [frozen, setFrozen] = useState<number>();
  const read = useCallback(
    (signal: AbortSignal) =>
      getChangeFeed(
        cluster,
        {
          since: new Date((frozen ?? Date.now()) - rangeMs),
          until: frozen ? new Date(frozen) : undefined,
          namespaces: namespace ? [namespace] : undefined,
          kinds: kind ? [kind] : undefined,
          categories: category ? [category] : undefined,
          sources: source ? [source] : undefined,
          limit: 1000,
        },
        signal,
      ),
    [cluster, rangeMs, category, source, namespace, kind, frozen],
  );
  const { data, loading, error, load } = useEvidence<ChangeFeed>(read, frozen ? 0 : 60000);

  const all = data?.entries || [];
  const { data: available } = useEvidence<string[]>(
    useCallback(() => getNamespaces(cluster), [cluster]),
    0,
  );
  const namespaces = useMemo(
    () =>
      Array.from(
        new Set([...(available || []), namespace, ...all.map((e) => e.subject.namespace)].filter(Boolean)),
      ).sort(),
    [available, namespace, all],
  );
  const kinds = Array.from(new Set([kind, ...(data?.kinds || [])].filter(Boolean))).sort();
  const entries = all;

  return (
    <div className="chg-page">
      {data?.truncated && <div role="status">Newest 1,000 changes · narrow the time range for more detail</div>}
      <div className="chg-toolbar">
        <div className="chg-toolbar-title">
          <span className="chg-page-title">Changes</span>
          <span className="chg-page-sub">Rollouts, Helm upgrades and GitOps syncs, read from the cluster</span>
        </div>
        <div className="ap-segmented" role="group" aria-label="Time range">
          {RANGES.map((r) => (
            <button key={r.label} type="button" aria-pressed={rangeMs === r.ms} onClick={() => setRangeMs(r.ms)}>
              {r.label}
            </button>
          ))}
        </div>
        <select
          className="ap-select"
          value={namespace}
          onChange={(e) => setNamespace(e.target.value)}
          aria-label="Namespace"
        >
          <option value="">All namespaces</option>
          {namespaces.map((n) => (
            <option key={n} value={n}>
              {n}
            </option>
          ))}
        </select>
        <select className="ap-select" value={kind} onChange={(e) => setKind(e.target.value)} aria-label="Kind">
          <option value="">All kinds</option>
          {kinds.map((k) => (
            <option key={k} value={k}>
              {k}
            </option>
          ))}
        </select>
        <select
          className="ap-select"
          value={category}
          onChange={(e) => setCategory(e.target.value as ChangeCategory | '')}
          aria-label="Change type"
        >
          <option value="">All change types</option>
          {TYPES.map((t) => (
            <option key={t} value={t}>
              {CATEGORY_LABELS[t]}
            </option>
          ))}
        </select>
        <select
          className="ap-select"
          value={source}
          onChange={(e) => setSource(e.target.value as ChangeSource | '')}
          aria-label="Source"
        >
          <option value="">All sources</option>
          {SOURCES.map((s) => (
            <option key={s} value={s}>
              {SOURCE_LABELS[s]}
            </option>
          ))}
        </select>
        <button type="button" className="ap-btn" onClick={() => setFrozen(frozen ? undefined : Date.now())}>
          {frozen ? 'Resume · through ' + new Date(frozen).toLocaleTimeString() : 'Freeze'}
        </button>
        <button
          type="button"
          className="ap-btn"
          onClick={() => {
            void load();
          }}
          disabled={loading}
        >
          Refresh
        </button>
      </div>
      {data?.warnings && data.warnings.length > 0 && (
        <div className="chg-warning" role="status">
          Some sources could not be read: {data.warnings.join('; ')}
        </div>
      )}
      <div className="chg-page-body">
        {error ? (
          <div className="chg-empty">
            <div>{error}</div>
            <button type="button" className="ap-btn" onClick={() => setFrozen(frozen ? undefined : Date.now())}>
              {frozen ? 'Resume · through ' + new Date(frozen).toLocaleTimeString() : 'Freeze'}
            </button>
            <button
              type="button"
              className="ap-btn"
              onClick={() => {
                void load();
              }}
            >
              Try again
            </button>
          </div>
        ) : !data && loading ? (
          <div className="chg-empty">Reading rollouts and releases…</div>
        ) : entries.length === 0 ? (
          <div className="chg-empty">
            {data?.warnings?.length
              ? 'No matches in available sources. Coverage incomplete.'
              : 'No changes reported for these filters.'}
          </div>
        ) : (
          <div className="chg-timeline chg-timeline--feed">
            {groupByDay(entries).map((g) => (
              <div key={g.label} className="chg-day">
                <div className="ap-group-label chg-day-label">{g.label}</div>
                {g.entries.map((e) => (
                  <ChangeEntryRow
                    key={`${e.subject.namespace}/${e.subject.name}/${e.id}`}
                    entry={e}
                    cluster={cluster}
                    showSubject
                  />
                ))}
              </div>
            ))}
          </div>
        )}
      </div>
      <div className="ap-statusbar">
        {data?.collected && <span>Collected {new Date(data.collected).toLocaleTimeString()} · </span>}
        {entries.length} change{entries.length === 1 ? '' : 's'}
        {loading ? ' · refreshing' : ''}
      </div>
    </div>
  );
};

export default ChangesFeedPage;
