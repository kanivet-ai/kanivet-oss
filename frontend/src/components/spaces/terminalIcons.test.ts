import { describe, expect, it } from 'vitest';
import { iconBox } from './terminalIcons';

describe('terminal symbols', () => {
  it('uses the following blank without covering the next letter', () => {
    expect(iconBox(3, 1, true, false).width).toBe(1.5);
    expect(iconBox(3, 1, false, false).width).toBeCloseTo(0.9);
  });
  it('centers tall icons and stretches Powerline separators to the cell edges', () => {
    expect(iconBox(1, 2, true, false)).toEqual({
      x: 0.32,
      y: 0.14,
      width: 0.36,
      height: 0.72,
    });
    expect(iconBox(1, 2, true, true)).toEqual({
      x: 0,
      y: 0,
      width: 1,
      height: 1,
    });
  });
});
