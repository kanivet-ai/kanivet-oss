// The pods bound to one node, as GET /cluster/nodes/:name/pods returns them.
// CPU is in millicores and memory in bytes.
export interface NodePod {
  namespace: string;
  name: string;
  // Reads like kubectl's STATUS column (CrashLoopBackOff, Init:0/2,
  // Terminating), falling back to the phase.
  status: string;
  phase: string;
  terminating?: boolean;
  ready: number;
  containers: number;
  restarts: number;
  createdAt: string;
  ownerKind?: string;
  ownerName?: string;
  ownerApiVersion?: string;
  // Succeeded or Failed: listed, but no longer holding requests on the node.
  finished?: boolean;
  cpuRequests: number;
  memoryRequests: number;
  cpuLimits: number;
  memoryLimits: number;
  cpuUsage?: number;
  memoryUsage?: number;
}

export interface NodePodsReport {
  node: string;
  pods: NodePod[];
  // Why usage is missing, typically no metrics-server in the cluster.
  usageError?: string;
  // The pod watch cannot reach the cluster: pods are as of lastSyncAt.
  stale?: boolean;
  lastSyncAt?: string;
}

export type NodePodSort =
  | 'name'
  | 'status'
  | 'cpu'
  | 'memory'
  | 'restarts'
  | 'age';

export const NODE_POD_SORTS: { value: NodePodSort; label: string }[] = [
  { value: 'name', label: 'Name' },
  { value: 'status', label: 'Status' },
  { value: 'cpu', label: 'CPU' },
  { value: 'memory', label: 'Memory' },
  { value: 'restarts', label: 'Restarts' },
  { value: 'age', label: 'Newest' },
];

const HEALTHY = new Set(['Running', 'Succeeded', 'Completed']);

// Problems first: anything that is not plainly running or done.
export const isPodHealthy = (p: NodePod): boolean =>
  HEALTHY.has(p.status) &&
  !p.terminating &&
  (p.finished || p.ready === p.containers);

// Usage when metrics-server has it, otherwise what the pod requests.
const cpuOf = (p: NodePod): number => p.cpuUsage ?? p.cpuRequests;
const memoryOf = (p: NodePod): number => p.memoryUsage ?? p.memoryRequests;

const byName = (a: NodePod, b: NodePod): number =>
  a.namespace.localeCompare(b.namespace) || a.name.localeCompare(b.name);

export const sortNodePods = (pods: NodePod[], sort: NodePodSort): NodePod[] => {
  const out = [...pods];
  switch (sort) {
    case 'status':
      return out.sort(
        (a, b) =>
          Number(isPodHealthy(a)) - Number(isPodHealthy(b)) ||
          a.status.localeCompare(b.status) ||
          byName(a, b),
      );
    case 'cpu':
      return out.sort((a, b) => cpuOf(b) - cpuOf(a) || byName(a, b));
    case 'memory':
      return out.sort((a, b) => memoryOf(b) - memoryOf(a) || byName(a, b));
    case 'restarts':
      return out.sort((a, b) => b.restarts - a.restarts || byName(a, b));
    case 'age':
      return out.sort(
        (a, b) =>
          Date.parse(b.createdAt) - Date.parse(a.createdAt) || byName(a, b),
      );
    default:
      return out.sort(byName);
  }
};

// Matches every whitespace-separated term against the pod's name, namespace,
// owner and status, so "kube-system coredns" narrows to that pod.
export const filterNodePods = (
  pods: NodePod[],
  query: string,
  showFinished: boolean,
): NodePod[] => {
  const terms = query.toLowerCase().split(/\s+/).filter(Boolean);
  return pods.filter((p) => {
    if (!showFinished && p.finished) return false;
    if (terms.length === 0) return true;
    const hay =
      `${p.namespace} ${p.name} ${p.ownerKind ?? ''} ${p.ownerName ?? ''} ${p.status}`.toLowerCase();
    return terms.every((t) => hay.includes(t));
  });
};

export const formatMillicores = (milli: number): string => {
  if (!milli) return '0';
  if (milli < 1000) return `${Math.round(milli)}m`;
  return String(Number((milli / 1000).toFixed(2)));
};

export const formatMemory = (bytes: number): string => {
  if (!bytes) return '0';
  const mi = bytes / 1024 ** 2;
  if (mi < 1024) return `${Number(mi.toFixed(mi < 10 ? 1 : 0))}Mi`;
  return `${Number((mi / 1024).toFixed(1))}Gi`;
};
