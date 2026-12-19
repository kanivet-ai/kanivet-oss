import { describe, it, expect, vi } from 'vitest';
import { caseKey, evidenceWindow, remember, useInvestigations } from './investigation';
import type { HealthIssue } from '../../types/health';
vi.mock('../../services/api/resources', () => ({ fetchLatestResource: vi.fn() }));
import { recoveryState } from './Recovery';

describe('local investigations', () => {
  it('stores identifiers and counts only, separates clusters and preserves the baseline', () => {
    const target = { name: 'web', namespace: 'store', kind: 'Pod', apiVersion: 'v1' };
    const first = new Date(Date.now() - 7200000).toISOString();
    const issue: HealthIssue = {
      id: '1',
      rule: 'r',
      severity: 'critical',
      title: 'Failure',
      reason: 'BackOff',
      source: 'state',
      resource: target,
      since: first,
      count: 2,
      message: 'private raw event',
    };
    remember('a', issue, target);
    remember('a', { ...issue, count: 4 }, target);
    remember('b', issue, target);
    const list = useInvestigations.getState().cases;
    expect(list.length).toBe(2);
    expect(caseKey(list[0])).not.toBe(caseKey(list[1]));
    expect(list[1].count).toBe(2);
    expect(JSON.stringify(list)).not.toContain('private raw event');
    expect(evidenceWindow(list[0], true).pivot).toBe(Date.parse(first));
  });
  it('requires the same UID and reports restart deltas rather than cumulative counts', () => {
    const pod = { kind: 'Pod', metadata: { uid: 'u' }, status: { containerStatuses: [{ restartCount: 100 }] } };
    expect(recoveryState(pod, { uid: 'other', restarts: 90 })).toContain('replaced');
    expect(recoveryState(pod, { uid: 'u', restarts: 98 })).toContain('2 additional');
    expect(recoveryState({})).toContain('incomplete');
    expect(recoveryState({ metadata: { generation: 7 }, status: { observedGeneration: 6 } })).toContain('Waiting');
  });
});
