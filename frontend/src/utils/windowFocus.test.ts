import { describe, expect, it } from 'vitest';
import { trackWindowFocus } from './windowFocus';

function fakeWindow(initiallyFocused: boolean) {
  let focused = initiallyFocused;
  const attributes = new Set<string>();
  const win = Object.assign(new EventTarget(), {
    document: {
      hasFocus: () => focused,
      documentElement: {
        toggleAttribute: (name: string, on: boolean) =>
          on ? attributes.add(name) : attributes.delete(name),
      },
    },
  });
  return {
    win: win as unknown as Window,
    inactive: () => attributes.has('data-window-inactive'),
    setFocus(next: boolean) {
      focused = next;
      win.dispatchEvent(new Event(next ? 'focus' : 'blur'));
    },
  };
}

describe('trackWindowFocus', () => {
  it('marks the window inactive only while it lacks focus', () => {
    const { win, inactive, setFocus } = fakeWindow(true);
    trackWindowFocus(win);
    expect(inactive()).toBe(false);
    setFocus(false);
    expect(inactive()).toBe(true);
    setFocus(true);
    expect(inactive()).toBe(false);
  });

  it('handles a window that opens in the background', () => {
    const { win, inactive } = fakeWindow(false);
    trackWindowFocus(win);
    expect(inactive()).toBe(true);
  });

  it('stops following focus after cleanup', () => {
    const { win, inactive, setFocus } = fakeWindow(true);
    trackWindowFocus(win)();
    setFocus(false);
    expect(inactive()).toBe(false);
  });
});
