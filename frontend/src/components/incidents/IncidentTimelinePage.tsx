import { getNamespaces } from '../../services/api/clusters';
import React, { useCallback, useState } from 'react';
import { getIncidentTimeline } from '../../services/api/incidents';
import { useEvidence } from '../../hooks/useEvidence';
import { IncidentTimelineEntry, IncidentTimelineFilters, IncidentTimelineResponse } from '../../types/incidents';
import IncidentTimelineToolbar from './IncidentTimelineToolbar';
import IncidentTimelineSummary from './IncidentTimelineSummary';
import IncidentTimelineList from './IncidentTimelineList';
import { useStore } from '../../store';
import { kindToResource, parseApiVersion } from '../../utils/resourceUtils';
import './IncidentTimeline.css';

interface Props {
  cluster: string;
}

const DEFAULT_RANGE_MS = 60 * 60 * 1000;

const IncidentTimelinePage: React.FC<Props> = ({ cluster }) => {
  const openDetailTab = useStore((s) => s.openDetailTab);
  const loadDetails = useStore((s) => s.loadDetails);
  const [pages, setPages] = useState<string[]>([]);
  const [rangeMs, setRangeMs] = useState<number>(DEFAULT_RANGE_MS);
  const [filters, setFilters] = useState<IncidentTimelineFilters>({
    severities: ['critical', 'warning'],
    includeRoutine: false,
    limit: 500,
  });

  const applyRange = useCallback((ms: number) => {
    setRangeMs(ms);
    setPages([]);
  }, []);
  const [frozen, setFrozen] = useState<number>();
  const read = useCallback(
    async (signal: AbortSignal, publish: (r: IncidentTimelineResponse) => void) => {
      const end = frozen ?? Date.now();
      const query = {
        ...filters,
        cursor: pages[pages.length - 1],
        since: rangeMs ? new Date(end - rangeMs) : undefined,
        until: new Date(end),
      };
      const events = await getIncidentTimeline(cluster, { ...query, eventsOnly: true }, signal);
      if (!events.entries.length || signal.aborted) return { ...events, windowEnd: end };
      publish({ ...events, windowEnd: end });
      try {
        return { ...(await getIncidentTimeline(cluster, query, signal)), windowEnd: end };
      } catch {
        return { ...events, windowEnd: end, warning: [events.warning, 'Change history unavailable'].filter(Boolean).join(' · ') };
      }
    },
    [cluster, filters, rangeMs, frozen, pages],
  );
  const { data, loading, error, load } = useEvidence<IncidentTimelineResponse>(read, frozen ? 0 : 30000);
  const { data: available } = useEvidence<string[]>(
    useCallback(() => getNamespaces(cluster), [cluster]),
    0,
  );
  const namespaces = Array.from(
    new Set(
      [...(available || []), ...(filters.namespaces || []), ...(data?.entries.map((e) => e.namespace) || [])].filter(
        Boolean,
      ),
    ),
  ).sort();
  const kinds = Array.from(
    new Set([...(filters.kinds || []), ...(data?.entries.map((e) => e.kind) || [])].filter(Boolean)),
  ).sort();

  const handleOpenResource = useCallback(
    async (entry: IncidentTimelineEntry) => {
      const { group, version } = parseApiVersion(entry.apiVersion || 'v1');
      const resource = {
        kind: entry.kind,
        group,
        version,
        name: kindToResource(entry.kind),
        namespaced: !!entry.namespace,
      };
      const item = {
        name: entry.name,
        namespace: entry.namespace,
        metadata: { name: entry.name, namespace: entry.namespace },
        kind: entry.kind,
        apiVersion: entry.apiVersion || 'v1',
      };
      openDetailTab(resource, item, cluster);
      try {
        await loadDetails(cluster, resource, item);
      } catch (e) {
        console.error('Failed to load incident resource details:', e);
      }
    },
    [cluster, openDetailTab, loadDetails],
  );

  return (
    <div className="incident-timeline-page">
      <IncidentTimelineToolbar
        filters={filters}
        namespaces={namespaces}
        kinds={kinds}
        activeRangeMs={rangeMs}
        onChange={(patch) => {
          setPages([]);
          setFilters((f) => ({ ...f, ...patch }));
        }}
        onRangeChange={applyRange}
        onRefresh={() => {
          void load();
        }}
      />
      <div className="incident-summary" role="status">
        <button
          className="ap-btn ap-btn--sm"
          onClick={() => {
            setPages([]);
            setFrozen(frozen ? undefined : Date.now());
          }}
        >
          {frozen ? 'Resume rolling window' : 'Freeze window'}
        </button>
        {frozen && <span>Through {new Date(frozen).toLocaleString()}</span>}
        {data && (
          <span>
            {data.matched} matching records · {data.entries.length} of {data.groups} groups
          </span>
        )}
        {data?.truncated && (
          <strong>Partial · 5,000 records since {data.oldest && new Date(data.oldest).toLocaleString()}</strong>
        )}
        {!!pages.length && (
          <button className="ap-btn ap-btn--sm" onClick={() => setPages((p) => p.slice(0, -1))}>
            Newer records
          </button>
        )}
        {data?.next && (
          <button
            className="ap-btn ap-btn--sm"
            onClick={() => {
              setFrozen((f) => f ?? data.windowEnd ?? Date.now());
              setPages((p) => [...p, data.next!]);
            }}
          >
            Older records
          </button>
        )}
        {data && (data.groups || 0) > data.entries.length && (
          <button className="ap-btn ap-btn--sm" onClick={() => setFilters((f) => ({ ...f, limit: 5000 }))}>
            Show all groups in this page
          </button>
        )}
        {loading && data && <span>Checking preceding changes…</span>}
        {data?.warning}
      </div>
      {data?.summary && <IncidentTimelineSummary summary={data.summary} />}
      {error && <div className="incident-empty">{error}</div>}
      {!error &&
        (loading && !data ? (
          <div className="incident-empty">Loading…</div>
        ) : (
          <IncidentTimelineList
            entries={data?.entries || []}
            onOpenResource={handleOpenResource}
            changes={data?.changes}
            cluster={cluster}
          />
        ))}
    </div>
  );
};

export default IncidentTimelinePage;
