import { Terminal } from 'xterm';
import { installTerminalRenderer } from '../src/components/spaces/terminalRenderer';
import 'xterm/css/xterm.css';
import '../src/components/spaces/Spaces.css';
import { bindScroll } from '../src/components/spaces/terminalScroll';
import { fitTerminalIcons } from '../src/components/spaces/terminalIcons';
const frame = () =>
  new Promise<number>((resolve) => requestAnimationFrame(resolve));
async function run(kind: string) {
  const host = document.createElement('div');
  host.className = 'ks-xterm';
  document.body.append(host);
  const t = new Terminal({
    cols: 198,
    rows: 60,
    fontFamily: '"Kanivet Mono", "Kanivet Symbols", monospace',
    fontSize: 14,
    fontWeight: 500,
    scrollback: 10000,
  });
  t.open(host);
  const write = (s: string) =>
    new Promise<void>((resolve) => t.write(s, resolve));
  const dispose = kind === 'gpu' ? installTerminalRenderer(t, host) : undefined;
  if (dispose && host.querySelector('.xterm-rows'))
    throw Error('GPU unavailable');
  const icons = fitTerminalIcons(host, () => t.cols);
  let reports = '',
    calls = 0;
  const record = (s: string) => {
    reports += s;
    calls++;
  };
  const off =
    kind === 'baseline' ? undefined : bindScroll(t, (_, s) => record(s));
  if (!off) t.onData(record);
  await write(
    Array.from(
      { length: 4000 },
      (_, i) =>
        '\x1b[34m\uf07b src/' +
        i +
        '\x1b[0m ' +
        '  \x1b[32mPASS\x1b[0m spaces/SessionPane.tsx'.repeat(5),
    ).join('\r\n'),
  );
  await frame();
  await frame();
  const el = host.querySelector<HTMLElement>('.xterm-screen')!;
  const rect = el.getBoundingClientRect();
  function swipe(rows = -6) {
    el.dispatchEvent(
      new WheelEvent('wheel', {
        bubbles: true,
        cancelable: true,
        clientX: rect.left + 50,
        clientY: rect.top + 50,
        deltaY: (rows * rect.height) / t.rows,
      }),
    );
  }
  let prev = await frame(),
    times: number[] = [],
    paints = 0;
  const start = t.buffer.active.viewportY;
  const render = t.onRender(() => paints++);
  for (let i = 0; i < 130; i++) {
    swipe();
    const now = await frame();
    if (i >= 10) times.push(now - prev);
    prev = now;
  }
  await frame();
  await frame();
  render.dispose();
  const moved = start - t.buffer.active.viewportY;
  if (off) {
    const from = t.buffer.active.viewportY;
    for (let i = 0; i < 120; i++) {
      swipe(i < 60 ? 0.25 : -0.25);
      await frame();
    }
    if (t.buffer.active.viewportY !== from || el.style.translate)
      throw Error('fractional scroll drift');
  }
  times.sort((a, b) => a - b);
  await write('\x1b[?1049h\x1b[?1000h\x1b[?1006h');
  reports = '';
  calls = 0;
  swipe();
  const steps = reports.split('\x1b[<64;').length - 1;
  console.log(
    JSON.stringify({
      kind,
      moved,
      paints,
      p50: times[60],
      p95: times[114],
      over20: times.filter((x) => x > 20).length,
      steps,
      calls,
    }),
  );
  if (off && (moved !== 780 || steps !== 6 || calls !== 1))
    throw Error('scroll distance or mouse reports');
  await frame();
  await frame();
  off?.();
  icons?.disconnect();
  dispose?.();
  t.dispose();
  host.remove();
}
(async () => {
  await Promise.all([
    document.fonts.load('500 14px "Kanivet Mono"'),
    document.fonts.load('14px "Kanivet Symbols"', '\uf07b'),
  ]);
  for (const k of ['baseline', 'direct', 'gpu']) await run(k);
  await frame();
  await frame();
  console.log('DONE');
})().catch((e) => console.log('FAIL ' + e.stack));
