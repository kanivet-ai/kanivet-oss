import { describe, expect, it } from 'vitest';
import {
  filterNodePods,
  formatMemory,
  formatMillicores,
  isPodHealthy,
  NodePod,
  sortNodePods,
} from './nodePods';

const pod = (over: Partial<NodePod>): NodePod => ({
  namespace: 'ns',
  name: 'p',
  status: 'Running',
  phase: 'Running',
  ready: 1,
  containers: 1,
  restarts: 0,
  createdAt: '2026-12-01T00:00:00Z',
  cpuRequests: 0,
  memoryRequests: 0,
  cpuLimits: 0,
  memoryLimits: 0,
  ...over,
});

const pods = [
  pod({
    name: 'web',
    cpuRequests: 500,
    cpuUsage: 20,
    memoryRequests: 256 << 20,
  }),
  pod({
    name: 'crash',
    status: 'CrashLoopBackOff',
    ready: 0,
    restarts: 12,
    cpuRequests: 100,
  }),
  pod({
    namespace: 'kube-system',
    name: 'coredns',
    ownerKind: 'ReplicaSet',
    ownerName: 'coredns-abc',
    cpuUsage: 300,
  }),
  pod({
    name: 'job',
    status: 'Completed',
    phase: 'Succeeded',
    ready: 0,
    finished: true,
    createdAt: '2026-12-02T00:00:00Z',
  }),
];

const names = (ps: NodePod[]) => ps.map((p) => p.name);

describe('node pods', () => {
  it('sorts problems first by status', () => {
    expect(names(sortNodePods(pods, 'status'))[0]).toBe('crash');
  });

  it('sorts CPU by usage, falling back to requests', () => {
    expect(names(sortNodePods(pods, 'cpu'))).toEqual([
      'coredns',
      'crash',
      'web',
      'job',
    ]);
  });

  it('sorts by restarts and newest', () => {
    expect(names(sortNodePods(pods, 'restarts'))[0]).toBe('crash');
    expect(names(sortNodePods(pods, 'age'))[0]).toBe('job');
  });

  it('filters by every term and hides finished pods on request', () => {
    expect(names(filterNodePods(pods, 'kube-system core', true))).toEqual([
      'coredns',
    ]);
    expect(names(filterNodePods(pods, 'replicaset', true))).toEqual([
      'coredns',
    ]);
    expect(names(filterNodePods(pods, '', false))).not.toContain('job');
  });

  it('treats completed pods as healthy and not-ready ones as not', () => {
    expect(isPodHealthy(pods[3])).toBe(true);
    expect(isPodHealthy(pod({ ready: 0, containers: 2 }))).toBe(false);
    expect(isPodHealthy(pod({ terminating: true }))).toBe(false);
  });

  it('formats CPU and memory compactly', () => {
    expect(formatMillicores(150)).toBe('150m');
    expect(formatMillicores(2500)).toBe('2.5');
    expect(formatMemory(96 * 1024 ** 2)).toBe('96Mi');
    expect(formatMemory(3 * 1024 ** 3)).toBe('3Gi');
  });
});
