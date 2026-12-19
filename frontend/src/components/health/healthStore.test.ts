import { it, expect, vi } from 'vitest';
import { refreshIssues, useIssues } from './healthStore';
import { getHealthIssues } from '../../services/api/health';

vi.mock('react', () => ({ useEffect: () => {}, useSyncExternalStore: (_: unknown, read: () => unknown) => read() }));
vi.mock('../../services/api/health', () => ({ getHealthIssues: vi.fn() }));

it('keeps the previous report and timestamp on failure, then clears the error after a retry', async () => {
  const api = vi.mocked(getHealthIssues);
  const empty = {
    issues: [],
    summary: { total: 0, critical: 0, warning: 0, info: 0 },
    generatedAt: new Date().toISOString(),
  };
  api.mockResolvedValueOnce(empty).mockRejectedValueOnce(new Error('offline')).mockResolvedValueOnce(empty);
  await refreshIssues('a');
  const first = useIssues('a');
  await refreshIssues('a');
  expect(useIssues('a')).toMatchObject({
    report: first.report,
    updatedAt: first.updatedAt,
    error: 'offline',
    loading: false,
  });
  expect(useIssues('b').report).toBeNull();
  await refreshIssues('a', true);
  expect(useIssues('a').error).toBeNull();
});

it('queues exactly one forced refresh behind simultaneous readers', async () => {
  const api = vi.mocked(getHealthIssues);
  api.mockClear();
  api.mockRejectedValue(new Error('offline'));
  await Promise.all([refreshIssues('c'), refreshIssues('c'), refreshIssues('c', true), refreshIssues('c', true)]);
  expect(api).toHaveBeenCalledTimes(2);
  expect(api).toHaveBeenLastCalledWith('c', { refresh: true });
});
