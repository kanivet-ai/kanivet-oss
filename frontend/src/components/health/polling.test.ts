import { expect, it, vi } from 'vitest';
import { useIssues } from './healthStore';
import { getHealthIssues } from '../../services/api/health';

const cleanups: (() => void)[] = [];
vi.mock('react', () => ({
  useEffect: (effect: () => () => void) => cleanups.push(effect()),
  useSyncExternalStore: (_: unknown, read: () => unknown) => read(),
}));
vi.mock('../../services/api/health', () => ({ getHealthIssues: vi.fn() }));

it('shares a timer, promotes the badge on open and sleeps when hidden', async () => {
  vi.useFakeTimers();
  const doc = Object.assign(new EventTarget(), { hidden: false });
  vi.stubGlobal('document', doc);
  const api = vi.mocked(getHealthIssues);
  api.mockResolvedValue({ issues: [] } as any);
  try {
    useIssues('sandbox', true);
    await vi.advanceTimersByTimeAsync(59_000);
    expect(api).toHaveBeenCalledTimes(1);
    useIssues('sandbox');
    await vi.advanceTimersByTimeAsync(20_000);
    expect(api).toHaveBeenCalledTimes(3);
    cleanups.pop()!();
    await vi.advanceTimersByTimeAsync(60_000);
    expect(api).toHaveBeenCalledTimes(4);
    doc.hidden = true;
    await vi.advanceTimersByTimeAsync(60_000);
    expect(api).toHaveBeenCalledTimes(4);
    doc.hidden = false;
    doc.dispatchEvent(new Event('visibilitychange'));
    await vi.advanceTimersByTimeAsync(0);
    expect(api).toHaveBeenCalledTimes(5);
    cleanups.pop()!();
    await vi.advanceTimersByTimeAsync(60_000);
    expect(api).toHaveBeenCalledTimes(5);
  } finally {
    cleanups.splice(0).forEach(stop => stop());
    vi.unstubAllGlobals();
    vi.useRealTimers();
  }
});
