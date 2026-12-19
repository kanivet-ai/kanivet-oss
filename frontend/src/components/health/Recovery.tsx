import { useCallback, useState } from 'react';
import { fetchLatestResource } from '../../services/api/resources';
import { useEvidence } from '../../hooks/useEvidence';
import type { HealthRef, HealthIssue } from '../../types/health';

export function recoveryState(obj: any, baseline?: { uid: string; restarts: number }) {
  const status = obj?.status;
  if (!status) return 'Verification incomplete · no status';
  if (baseline?.uid && baseline.uid !== obj.metadata?.uid) return 'Object replaced · establish a new baseline';
  if (obj.kind === 'Pod') {
    const ready = status.conditions?.find((c: any) => c.type === 'Ready')?.status;
    const restarts = [...(status.initContainerStatuses || []), ...(status.containerStatuses || [])].reduce(
      (n, c) => n + c.restartCount,
      0,
    );
    const delta = baseline?.uid && status.containerStatuses?.length ? restarts - baseline.restarts : null;
    return (
      'Ready ' +
      (ready || 'unknown') +
      ' · ' +
      (delta == null
        ? 'No restart baseline'
        : delta < 0
          ? 'Restart counter reset'
          : delta + ' additional restarts since saved')
    );
  }
  if (status.observedGeneration == null || obj.metadata?.generation == null)
    return 'Verification incomplete · no observed generation';
  if (status.observedGeneration < obj.metadata.generation) return 'Waiting for controller reconciliation';
  const desired = obj.spec?.replicas ?? status.desiredNumberScheduled;
  const ready = status.readyReplicas ?? status.numberReady;
  return (
    'Controller observed generation ' +
    status.observedGeneration +
    (desired != null ? ' · ' + (ready ?? 'unknown') + '/' + desired + ' ready' : ' · readiness unknown')
  );
}

function Watch({ cluster, target, baseline, reviewedUid }: Props) {
  const [started] = useState(Date.now);
  const [reference, setReference] = useState<{ uid: string; restarts: number }>();
  const { kind, apiVersion, namespace, name } = target;
  const read = useCallback(
    async (signal: AbortSignal) => {
      const obj = await fetchLatestResource(cluster, { kind, apiVersion, namespace, name }, signal);
      if (reviewedUid && reviewedUid !== obj?.metadata?.uid) return 'Object replaced · establish a new baseline';
      const uid = obj?.metadata?.uid;
      if (
        !baseline &&
        !reference &&
        kind === 'Pod' &&
        uid &&
        obj?.status?.containerStatuses?.length &&
        !signal.aborted
      ) {
        const containers = [...(obj.status.initContainerStatuses || []), ...obj.status.containerStatuses];
        setReference({ uid, restarts: containers.reduce((n, c) => n + c.restartCount, 0) });
      }
      const state = recoveryState(obj, baseline || reference);
      let warnings = 'Warning history unavailable';
      try {
        const { getIncidentTimeline } = await import('../../services/api/incidents');
        const page = await getIncidentTimeline(
          cluster,
          {
            namespaces: namespace ? [namespace] : undefined,
            kinds: [kind],
            search: name,
            since: new Date(started),
            eventsOnly: true,
            severities: ['warning', 'critical'],
            limit: 500,
          },
          signal,
        );
        const exact = page.entries.filter((e) => e.name === name && (e.namespace || '') === (namespace || ''));
        warnings =
          exact.length +
          ' warning or critical groups since watch began' +
          (page.truncated || page.warning || (page.groups || 0) > page.entries.length ? ' · incomplete coverage' : '');
      } catch {
        /* Resource state remains useful on its own. */
      }
      return (
        state.replace('since saved', baseline ? 'since saved' : 'since watch began') +
        ' · ' +
        warnings +
        ' · checked ' +
        new Date().toLocaleTimeString()
      );
    },
    [cluster, kind, apiVersion, namespace, name, baseline, reviewedUid, reference, started],
  );
  const { data, error } = useEvidence<string>(read, 20000);
  return (
    <div role="status">
      {error ? 'Verification incomplete · ' + error : data || 'Checking…'} · Check the original symptom before closing.
    </div>
  );
}
type Props = {
  reviewedUid?: string;
  cluster: string;
  target: HealthRef;
  baseline?: NonNullable<HealthIssue['members']>[number];
};
export function Recovery(props: Props) {
  const [watch, setWatch] = useState(false);
  return (
    <div>
      <button className="ap-btn ap-btn--sm" aria-pressed={watch} onClick={() => setWatch(!watch)}>
        {watch ? 'Stop verification' : 'Watch recovery every 20s'}
      </button>
      {watch && <Watch {...props} />}
    </div>
  );
}
