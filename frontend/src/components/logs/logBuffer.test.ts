import { expect, it, vi } from 'vitest';
import { fmtTs, LogBuffer } from './logEngine';

it('formats on demand, retains bounded history and skips frames without subscribers', () => {
  const raf = vi.fn();
  vi.stubGlobal('requestAnimationFrame', raf);
  try {
    const b = new LogBuffer();
    const timestamp = '2026-01-01T10:00:00.123Z';
    b.append([{ data: 'INFO ReAdY', timestamp }]);
    expect(b.lines[0].lower).toBe('info ready');
    expect(b.lines[0].tsStr).toBe(fmtTs(Date.parse(timestamp)));
    for (let i = 0; i < 50_000; i++) b.appendMarker('restart');
    expect(b.lines.length).toBe(45_000);
    expect(b.counts.none).toBe(45_000);
    expect(b.counts.info).toBe(0);
    expect(raf).not.toHaveBeenCalled();
    const unsubscribe = b.subscribe(() => {});
    b.clear();
    expect(raf).toHaveBeenCalledOnce();
    unsubscribe();
  } finally {
    vi.unstubAllGlobals();
  }
});
