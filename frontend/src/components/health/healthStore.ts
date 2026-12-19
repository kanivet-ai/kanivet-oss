import { useEffect, useSyncExternalStore } from 'react';
// The API client is loaded on first use: the sidebar imports this store, and
// the tree's tests run without a window for the client's logger.
const loadApi = () => import('../../services/api/health');
import type { HealthIssuesReport } from '../../types/health';

/** How often a watched cluster's issues are re-read. */
export const ISSUES_POLL_MS = 20_000;

export interface IssuesState {
  report: HealthIssuesReport | null;
  loading: boolean;
  error: string | null;
  updatedAt: number;
}

const EMPTY: IssuesState = { report: null, loading: false, error: null, updatedAt: 0 };

interface Entry {
  state: IssuesState;
  listeners: Set<() => void>;
  watchers: number;
  foreground: number;
  timer: ReturnType<typeof setInterval> | null;
  forceQueued?: boolean;
  expiry?: ReturnType<typeof setTimeout>;
  inflight: Promise<void> | null;
}

const entries = new Map<string, Entry>();

function entry(cluster: string): Entry {
  let e = entries.get(cluster);
  if (!e) {
    e = { state: EMPTY, listeners: new Set(), watchers: 0, foreground: 0, timer: null, inflight: null };
    entries.set(cluster, e);
  }
  return e;
}

function set(cluster: string, patch: Partial<IssuesState>) {
  const e = entry(cluster);
  e.state = { ...e.state, ...patch };
  e.listeners.forEach((l) => l());
}

/** Re-reads the cluster's issues now. One read at a time per cluster. */
export function refreshIssues(cluster: string, force = false): Promise<void> {
  const e = entry(cluster);
  if (e.inflight) {
    if (force) e.forceQueued = true;
    return e.inflight;
  }
  set(cluster, { loading: true });
  const prior = e.state.report;
  e.inflight = loadApi()
    .then((m) => m.getHealthIssues(cluster, { refresh: force }))
    .then((report) => {
      const previous = new Map(prior?.issues.map((i) => [i.id, i.count]));
      const comparable = prior && !prior.unavailable?.length && !report.unavailable?.length;
      const issues = report.issues.map((i) => {
        const count = previous.get(i.id);
        const trend = !comparable
          ? undefined
          : count === undefined
            ? 'New since last check'
            : count === i.count
              ? undefined
              : (i.count > count ? '+' : '') + (i.count - count) + ' affected';
        return { ...i, trend, evaluatedAt: report.generatedAt };
      });
      set(cluster, { report: { ...report, issues }, error: null, loading: false, updatedAt: Date.now() });
    })
    .catch((err: any) =>
      set(cluster, { error: err?.response?.data?.error || err?.message || 'Failed to load issues', loading: false }),
    )
    .finally(() => {
      e.inflight = null;
      if (e.forceQueued) {
        e.forceQueued = false;
        return refreshIssues(cluster, true);
      }
    });
  return e.inflight;
}

const BADGE_POLL_MS = 60_000;

function watch(cluster: string, badgeOnly: boolean) {
  const e = entry(cluster);
  clearTimeout(e.expiry);
  const poll = () => {
    if (!document.hidden) void refreshIssues(cluster);
  };
  const schedule = () => {
    if (e.timer) clearInterval(e.timer);
    e.timer = e.watchers ? setInterval(poll, e.foreground ? ISSUES_POLL_MS : BADGE_POLL_MS) : null;
  };
  const resume = () => {
    if (Date.now() - e.state.updatedAt >= ISSUES_POLL_MS) poll();
  };
  document.addEventListener('visibilitychange', resume);
  e.watchers++;
  if (!badgeOnly) e.foreground++;
  if (e.watchers === 1 || (!badgeOnly && e.foreground === 1)) {
    if (!e.state.report || Date.now() - e.state.updatedAt > ISSUES_POLL_MS / 2) poll();
    schedule();
  }
  return () => {
    document.removeEventListener('visibilitychange', resume);
    e.watchers--;
    if (!badgeOnly) e.foreground--;
    if (!e.watchers || (!badgeOnly && !e.foreground)) schedule();
    if (!e.watchers) {
      e.expiry = setTimeout(() => {
        if (!e.watchers && !e.listeners.size && !e.inflight) entries.delete(cluster);
      }, 300000);
    }
  };
}

/**
 * The cluster's live issues. Every consumer (sidebar badge, Issues page,
 * overview card, inspector) shares one poll per cluster.
 */
export function useIssues(cluster: string | null | undefined, badgeOnly = false): IssuesState {
  const key = cluster || '';
  const state = useSyncExternalStore(
    (l) => {
      if (!key) return () => {};
      const e = entry(key);
      e.listeners.add(l);
      return () => {
        e.listeners.delete(l);
      };
    },
    () => (key ? entry(key).state : EMPTY),
  );
  useEffect(() => (key ? watch(key, badgeOnly) : undefined), [key, badgeOnly]);
  return state;
}
