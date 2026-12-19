import { describe, expect, it } from 'vitest';
import { WheelSteps } from './terminalScroll';
describe('trackpad scrolling', () => {
  it('accumulates fractions and preserves multi-row swipes', () => {
    const wheel = new WheelSteps();
    expect(
      [0.25, 0.25, 0.25, 0.25, 6, -3].map((n, i) =>
        wheel.take(n, i, 'normal', 50),
      ),
    ).toEqual([0, 0, 0, 1, 6, -3]);
  });
  it('resets on reversal, pause or protocol change and bounds bursts', () => {
    const wheel = new WheelSteps();
    wheel.take(0.9, 0, 'normal', 50);
    expect(wheel.take(-1, 5, 'normal', 50)).toBe(-1);
    wheel.take(0.9, 10, 'normal', 50);
    expect(wheel.take(0.4, 250, 'normal', 50)).toBe(0);
    expect(wheel.take(0.8, 260, 'mouse', 50)).toBe(0);
    expect(wheel.take(1000, 270, 'mouse', 50)).toBe(50);
  });
});
it('conserves fractional movement at 1.5x and on reversal', () => {
  const wheel = new WheelSteps();
  let y = 0;
  for (let i = 1; i <= 200; i++) {
    y += wheel.take((i <= 100 ? 0.125 : -0.125) * 1.5, i, 'normal', 60, true);
    expect(Math.abs(wheel.fraction)).toBeLessThanOrEqual(0.5);
    expect(y + wheel.fraction).toBeCloseTo(Math.min(i, 200 - i) * 0.1875);
  }
});
