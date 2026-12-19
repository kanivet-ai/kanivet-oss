import { create } from 'zustand';
import type { HealthIssue, HealthRef } from '../../types/health';

export type Investigation = {
  cluster: string;
  id: string;
  title: string;
  target: HealthRef;
  owner: HealthRef;
  virtualOwner?: string;
  opened: number;
  first: string;
  count: number;
  member?: NonNullable<HealthIssue['members']>[number];
  container?: string;
  outcome?:{at:number;state:'Monitoring'|'Verified by operator'|'Regressed'|'Inconclusive'};
  note: string;
};

// Only explicit saves persist, never events, prompts, manifests or log text.
const key = 'kanivet.investigations.v1';
function load(): Investigation[] {
  try {
    const saved = JSON.parse(localStorage.getItem(key) || '[]');
    return Array.isArray(saved)
      ? saved.filter((c) => c?.target?.name && c?.owner?.kind && typeof c.id === 'string')
      : [];
  } catch {
    return [];
  }
}

export const caseKey = (c: Investigation) => JSON.stringify([c.cluster, c.id, c.target.name]);
export const useInvestigations = create<{
  cases: Investigation[];
  logWindow?: { cluster: string; namespace?: string; name: string; kind: string; since: number; until: number };
  inspection?: Pick<Investigation, 'cluster' | 'id' | 'target' | 'container' | 'member'>;
  active: Record<string, string>;
  error: string;
  save: (c: Investigation) => void;
  select: (cluster: string, id: string) => void;
  remove: (c: Investigation) => void;
}>((set, get) => {
  const persist = (cases: Investigation[]) => {
    try {
      localStorage.setItem(key, JSON.stringify(cases));
      set({ cases, error: '' });
    } catch {
      set({ cases, error: 'Storage unavailable. Changes are only in memory.' });
    }
  };
  return {
    cases: load(),
    active: {},
    error: '',
    select: (cluster, id) => set((s) => ({ active: { ...s.active, [cluster]: id } })),
    save: (c) => {
      const id = caseKey(c);
      persist([c, ...get().cases.filter((v) => caseKey(v) !== id)]);
      get().select(c.cluster, id);
    },
    remove: (c) => {
      persist(get().cases.filter((v) => caseKey(v) !== caseKey(c)));
      get().select(c.cluster, '');
    },
  };
});

export function remember(cluster: string, issue: HealthIssue, target: HealthRef, container?: string) {
  const c: Investigation = {
    cluster,
    id: issue.id,
    title: issue.title,
    target,
    container,
    owner: issue.resource,
    virtualOwner: issue.virtualOwner,
    member: issue.members?.find((m) => m.name === target.name),
    count: issue.count,
    opened: Date.now(),
    first: issue.since,
    note: '',
  };
  const store = useInvestigations.getState();
  const existing = store.cases.find((v) => caseKey(v) === caseKey(c));
  store.save(existing ? { ...existing, container } : c);
}

export function evidenceWindow(c: Investigation, aroundFirst: boolean) {
  const first = Date.parse(c.first);
  const pivot = aroundFirst && first > 0 ? first : c.opened;
  return { since: new Date(pivot - 3600000), until: new Date(Math.min(Date.now(), pivot + 900000)), pivot };
}
