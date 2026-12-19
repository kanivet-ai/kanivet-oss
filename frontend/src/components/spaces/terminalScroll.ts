import type { Terminal } from 'xterm';

// Keep fractional trackpad motion between events. Drop stale remainders when
// the gesture, buffer or mouse protocol changes.
export class WheelSteps {
  private remainder = 0;
  private last = -Infinity;
  private mode = '';
  reset() {
    this.remainder = 0;
  }
  get fraction() {
    return this.remainder;
  }
  take(
    lines: number,
    time: number,
    mode: string,
    rows: number,
    nearest = false,
  ) {
    if (
      time - this.last > 150 ||
      mode !== this.mode ||
      (!nearest && lines * this.remainder < 0)
    )
      this.remainder = 0;
    this.mode = mode;
    this.last = time;
    const total = lines + this.remainder;
    const steps = nearest ? Math.round(total) : Math.trunc(total);
    this.remainder = total - steps;
    return Math.max(-rows, Math.min(rows, steps)) || 0;
  }
}

export function bindScroll(
  term: Terminal,
  send: (action: string, data: string) => void,
  speed: () => number = () => 1,
) {
  const box = term.element!;
  const screen = box.querySelector<HTMLElement>('.xterm-screen')!;
  const motion = new WheelSteps();
  let repeat = 0;
  let settle: number | undefined;
  const reduced = window.matchMedia('(prefers-reduced-motion: reduce)');
  function reset() {
    clearTimeout(settle);
    screen.style.translate = '';
    motion.reset();
  }
  box.addEventListener('pointerdown', reset);
  box.addEventListener('keydown', reset);
  const bufferChange = term.buffer.onBufferChange(reset);
  const data = term.onData((s) => send('input', repeat ? s.repeat(repeat) : s));
  const binary = term.onBinary((s) =>
    send('binary', repeat ? s.repeat(repeat) : s),
  );
  function wheel(e: WheelEvent) {
    if (
      repeat ||
      !e.deltaY ||
      e.ctrlKey ||
      e.shiftKey ||
      e.metaKey ||
      e.defaultPrevented
    )
      return;
    const mouse = term.modes.mouseTrackingMode;
    const buffer = term.buffer.active.type;
    if (mouse === 'none' && buffer === 'alternate') return; // xterm handles cursor keys
    const unit =
      e.deltaMode === 2
        ? term.rows
        : e.deltaMode === 1
          ? 1
          : term.rows / parseFloat(screen.style.height);
    if (!Number.isFinite(unit)) return;
    const smooth = mouse === 'none' && e.deltaMode === 0 && !reduced.matches;
    const lines = motion.take(
      e.deltaY * unit * (e.altKey ? 5 : speed()),
      e.timeStamp,
      buffer + mouse,
      term.rows,
      smooth,
    );
    e.preventDefault();
    e.stopPropagation();
    if (mouse === 'none') {
      // Bypass the scrollTop -> asynchronous DOM scroll event round trip.
      if (lines) term.scrollLines(lines);
      // A sub-row compositor offset keeps low velocity trackpad motion
      // continuous without delaying a frame or changing the buffer/selection.
      const { viewportY, baseY } = term.buffer.active;
      if (smooth && viewportY > 0 && viewportY < baseY && motion.fraction) {
        screen.style.translate = '0 ' + -motion.fraction / unit + 'px';
        clearTimeout(settle);
        settle = window.setTimeout(reset, 150);
      } else {
        clearTimeout(settle);
        screen.style.translate = '';
        // Keep sub-row input at a boundary until it can move into history.
        if (
          (viewportY === 0 && e.deltaY < 0) ||
          (viewportY === baseY && e.deltaY > 0)
        )
          motion.reset();
      }
      return;
    }
    if (!lines) return;
    // xterm 5 emits just one report per wheel event. Let it encode the
    // coordinates, modifiers and protocol once, then send all steps in one IPC.
    repeat = Math.abs(lines);
    try {
      box.dispatchEvent(
        new WheelEvent('wheel', {
          deltaMode: 1,
          deltaY: Math.sign(lines),
          clientX: e.clientX,
          clientY: e.clientY,
          altKey: e.altKey,
          cancelable: true,
        }),
      );
    } finally {
      repeat = 0;
    }
  }
  box.addEventListener('wheel', wheel, { capture: true, passive: false });
  return () => {
    reset();
    bufferChange.dispose();
    box.removeEventListener('pointerdown', reset);
    box.removeEventListener('keydown', reset);
    box.removeEventListener('wheel', wheel, true);
    data.dispose();
    binary.dispose();
  };
}
