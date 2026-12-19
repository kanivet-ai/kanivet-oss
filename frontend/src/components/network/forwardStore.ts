import { useMemo, useSyncExternalStore } from 'react';
import {
  createPortForward,
  createServicePortForward,
  listPortForwards,
  managePortForward,
} from '../../services/api/resources';
import type { PortForward } from '../../services/api/types';
import { getErrorMessage } from '../../utils/errorMessage';

export type Destination = Pick<
  PortForward,
  'cluster' | 'namespace' | 'kind' | 'name' | 'port'
>;
export function matchesTarget(a: Destination, b: Destination) {
  return (
    a.cluster === b.cluster &&
    a.namespace === b.namespace &&
    a.kind === b.kind &&
    a.name === b.name &&
    a.port === b.port
  );
}

let snapshot: { rows: PortForward[]; error: string; loaded: boolean } = {
  rows: [],
  error: '',
  loaded: false,
};
const listeners = new Set<() => void>();
let revision = 0;
export async function refreshForwards() {
  const request = ++revision;
  try {
    const rows = await listPortForwards();
    if (request !== revision) return;
    snapshot = { rows, error: '', loaded: true };
  } catch (err) {
    if (request !== revision) return;
    snapshot = {
      ...snapshot,
      error: getErrorMessage(err, 'Could not load port forwards'),
    };
  }
  listeners.forEach((fn) => fn());
}
function subscribe(fn: () => void) {
  listeners.add(fn);
  if (listeners.size === 1) {
    window.addEventListener('forwards:changed', refreshForwards);
    window.addEventListener('focus', refreshForwards);
    void refreshForwards();
  }
  return () => {
    listeners.delete(fn);
    if (!listeners.size) {
      window.removeEventListener('forwards:changed', refreshForwards);
      window.removeEventListener('focus', refreshForwards);
    }
  };
}
const read = () => snapshot;
export function useForwards(cluster: string) {
  const state = useSyncExternalStore(subscribe, read);
  return useMemo(
    () => ({ ...state, rows: state.rows.filter((r) => r.cluster === cluster) }),
    [state, cluster],
  );
}
export async function createForward(target: Destination, localPort = 0) {
  const create =
    target.kind === 'Pod' ? createPortForward : createServicePortForward;
  try {
    return await create(
      target.cluster,
      target.namespace,
      target.name,
      target.port,
      localPort,
    );
  } finally {
    void refreshForwards();
  }
}
export async function changeForward(
  row: PortForward,
  action: 'start' | 'stop' | 'remove',
  localPort?: number,
) {
  try {
    await managePortForward(row, action, localPort);
  } finally {
    void refreshForwards();
  }
}
export const localAddress = (port: number) => '127.0.0.1:' + port;
export function openForward(port: number, secure = false) {
  window.open(
    (secure ? 'https://' : 'http://') + localAddress(port),
    '_blank',
    'noopener,noreferrer',
  );
}
