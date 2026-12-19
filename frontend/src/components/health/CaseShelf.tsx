import { useState, useCallback } from 'react';
import { caseKey, evidenceWindow, useInvestigations, type Investigation } from './investigation';
import { openInspector, openLogs, canOpenLogs } from './healthActions';
import type { HealthIssue } from '../../types/health';
import { getIncidentTimeline } from '../../services/api/incidents';
import { parseApiVersion } from '../../utils/resourceUtils';
import { getChangeFeed, getResourceHistory } from '../../services/api/changes';
import { useEvidence } from '../../hooks/useEvidence';
import { Recovery } from './Recovery';

function Evidence({ item }: { item: Investigation }) {
  const [first, setFirst] = useState(Date.parse(item.first) > 0);
  const read = useCallback(
    async (signal: AbortSignal) => {
      const { since, until, pivot } = evidenceWindow(item, first);
      const namespaces = item.target.namespace ? [item.target.namespace] : undefined;
      const [events, changes, history] = await Promise.allSettled([
        getIncidentTimeline(
          item.cluster,
          { namespaces, since, until, eventsOnly: true, search: item.target.name, limit: 50 },
          signal,
        ),
        getChangeFeed(item.cluster, { namespaces, since, until, limit: 1000 }, signal),
        getResourceHistory(
          {
            cluster: item.cluster,
            ...parseApiVersion(item.owner.apiVersion || 'v1'),
            kind: item.owner.kind,
            name: item.owner.name,
            namespace: item.owner.namespace,
          },
          signal,
        ),
      ]);
      const rows: { at: number; label: string }[] = [];
      const gaps: string[] = [];
      if (events.status === 'fulfilled') {
        if (events.value.warning) gaps.push(events.value.warning);
        if (events.value.truncated || (events.value.groups || 0) > 50) gaps.push('Events limited');
        for (const e of events.value.entries)
          if (e.name === item.target.name && e.kind === item.target.kind)
            rows.push({ at: Date.parse(e.lastTimestamp), label: e.reason + ' ×' + e.count });
      } else gaps.push('Events unavailable');
      if (changes.status === 'fulfilled') {
        if (changes.value.truncated || changes.value.warnings?.length || since.getTime() < Date.now() - 14 * 86400000)
          gaps.push('Change coverage limited');
        for (const e of changes.value.entries) {
          const at = Date.parse(e.time);
          if (at >= since.getTime() && at <= until.getTime()) rows.push({ at, label: e.source + ' · ' + e.title });
        }
      } else gaps.push('Changes unavailable');
      if (history.status === 'fulfilled') {
        if (history.value.warnings?.length) gaps.push('Owner history limited');
        const revisions = history.value.entries
          .filter((e) => e.revision)
          .sort((a, b) => Date.parse(b.time) - Date.parse(a.time));
        const latest = revisions.findIndex((e) => Date.parse(e.time) <= pivot);
        if (latest < 0 || !revisions[latest + 1]) gaps.push('Previous revision unavailable');
        for (const e of history.value.entries) {
          const at = Date.parse(e.time);
          if (at >= since.getTime() && at <= until.getTime())
            rows.push({ at, label: 'Owner · ' + e.title + (e.revision ? ' · revision ' + e.revision : '') });
        }
        if (latest >= 0 && revisions[latest + 1])
          rows.push({
            at: pivot,
            label:
              'Owner revision at reference time · ' +
              revisions[latest].revision +
              ' · previous ' +
              revisions[latest + 1].revision,
          });
      } else gaps.push('Owner history unavailable');
      return { rows: rows.sort((a, b) => a.at - b.at), since, until, pivot, gaps };
    },
    [item, first],
  );
  const { data, error, loading } = useEvidence<Awaited<ReturnType<typeof read>>>(read, 0);
  return (
    <section>
      <div className="health-evidence-actions">
        <button
          className="ap-btn ap-btn--sm"
          disabled={!(Date.parse(item.first) > 0)}
          aria-pressed={first}
          onClick={() => setFirst(true)}
        >
          First failure
        </button>
        <button className="ap-btn ap-btn--sm" aria-pressed={!first} onClick={() => setFirst(false)}>
          When saved
        </button>
      </div>
      {loading ? 'Reading events and changes…' : error}
      {data && (
        <>
          <p>
            {data.since.toLocaleString()} – {data.until.toLocaleString()} · Target events and nearby namespace changes.
            Timing alone does not establish cause.
          </p>
          {canOpenLogs(item.target) && (
            <button
              className="ap-btn ap-btn--sm"
              onClick={() => {
                useInvestigations.setState({
                  logWindow: {
                    cluster: item.cluster,
                    ...item.target,
                    since: data.since.getTime(),
                    until: data.until.getTime(),
                  },
                });
                void openLogs(item.cluster, item.target, item.container);
              }}
            >
              Filter available logs to this window
            </button>
          )}
          <strong>{data.gaps.join(' · ')}</strong>
          {!data.rows.length && <p>No matching evidence in available history.</p>}
          {data.rows.map((r, i) => (
            <div key={i}>
              {new Date(r.at).toLocaleTimeString()} · {r.at < data.pivot ? 'Before' : 'During or after'} · {r.label}
            </div>
          ))}
        </>
      )}
    </section>
  );
}

function CaseView({ item, current, complete }: { item: Investigation; current?: HealthIssue; complete: boolean }) {
  const { save, remove, select } = useInvestigations();
  const [note, setNote] = useState(item.note);
  const [history, setHistory] = useState(false);
  const [preview, setPreview] = useState(false);
  const [copy, setCopy] = useState('Copy summary');
  const summary = [
    item.title,
    'Cluster · ' + item.cluster,
    'First observed · ' + (Date.parse(item.first) > 0 ? item.first : 'unknown'),
    'Outcome · ' +
      (item.outcome ? item.outcome.state + ' at ' + new Date(item.outcome.at).toISOString() : 'Unverified'),
    item.target.kind +
      ' · ' +
      item.target.namespace +
      '/' +
      item.target.name +
      (item.container ? ' · ' + item.container : ''),
    'Saved ' + new Date(item.opened).toISOString() + ' · ' + item.count + ' affected',
    !complete
      ? 'Coverage incomplete'
      : current
        ? current.count + ' affected now'
        : 'Rule no longer detected. Verify recovery separately.',
  ].join('\n');
  return (
    <div className="case-view">
      <strong>
        {item.title} · {item.target.name}
      </strong>
      <p>
        {item.virtualOwner || item.owner.kind + ' ' + item.owner.name} · Saved {new Date(item.opened).toLocaleString()}{' '}
        · {item.count} affected then ·{' '}
        {!complete ? 'Current coverage incomplete' : current ? current.count + ' affected now' : 'No longer detected'}
      </p>
      <div className="health-evidence-actions">
        <button
          className="ap-btn"
          onClick={() => {
            useInvestigations.setState({ inspection: item });
            void openInspector(item.cluster, item.target);
          }}
        >
          Inspect
        </button>
        {canOpenLogs(item.target) && (
          <button
            className="ap-btn"
            onClick={() => {
              useInvestigations.setState({ logWindow: undefined });
              void openLogs(item.cluster, item.target, item.container);
            }}
          >
            Live logs {item.container}
          </button>
        )}
        <button className="ap-btn" aria-expanded={history} onClick={() => setHistory(!history)}>
          Compare events and changes
        </button>
        <button className="ap-btn" onClick={() => setPreview(!preview)}>
          Review handoff
        </button>
        <button className="ap-btn" onClick={() => select(item.cluster, '')}>
          Collapse
        </button>
      </div>
      {history && <Evidence item={item} />}
      <div className="health-evidence-actions">
        <label>
          Operator assessment{' '}
          <select
            className="ap-select"
            value={item.outcome?.state || ''}
            onChange={(e) => {
              const state = e.target.value as NonNullable<Investigation['outcome']>['state'];
              save({ ...item, outcome: state ? { state, at: Date.now() } : undefined });
            }}
          >
            <option value="">Unverified</option>
            <option>Monitoring</option>
            <option>Verified by operator</option>
            <option>Regressed</option>
            <option>Inconclusive</option>
          </select>
        </label>
        {item.outcome && <span>{new Date(item.outcome.at).toLocaleString()}</span>}
      </div>
      <Recovery cluster={item.cluster} target={item.target} baseline={item.member} />
      <label>
        Local note{' '}
        <input
          className="ap-input"
          value={note}
          maxLength={1200}
          onChange={(e) => setNote(e.target.value)}
          placeholder="Next check · avoid confidential data"
        />
      </label>
      <button className="ap-btn" onClick={() => save({ ...item, note })} disabled={item.note === note}>
        Save note
      </button>
      <button
        className="ap-btn"
        onClick={() => {
          if (window.confirm('Remove this saved investigation and its note?')) remove(item);
        }}
      >
        Remove
      </button>
      {preview && (
        <div>
          <pre>{summary}</pre>
          <p>Includes cluster and resource names. Notes, logs and raw messages excluded.</p>
          <button
            className="ap-btn"
            onClick={() =>
              navigator.clipboard.writeText(summary).then(
                () => setCopy('Copied'),
                () => setCopy('Clipboard unavailable'),
              )
            }
          >
            {copy}
          </button>
        </div>
      )}
    </div>
  );
}

export default function CaseShelf({
  cluster,
  issues,
  complete,
}: {
  cluster: string;
  issues: HealthIssue[];
  complete: boolean;
}) {
  const { cases, active, select, error } = useInvestigations();
  const list = cases.filter((c) => c.cluster === cluster);
  const item = list.find((c) => caseKey(c) === active[cluster]);
  if (!list.length) return null;
  return (
    <div className="case-shelf">
      <select
        aria-label="Saved investigations"
        className="ap-select"
        value={active[cluster] || ''}
        onChange={(e) => select(cluster, e.target.value)}
      >
        <option value="">Saved investigations ({list.length})</option>
        {list.map((c) => (
          <option key={caseKey(c)} value={caseKey(c)}>
            {c.title} · {c.target.name}
          </option>
        ))}
      </select>
      {error && <span role="alert">{error}</span>}
      {item && (
        <CaseView key={caseKey(item)} item={item} current={issues.find((i) => i.id === item.id)} complete={complete} />
      )}
    </div>
  );
}
