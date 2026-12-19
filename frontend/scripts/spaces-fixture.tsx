// Component smoke test using real xterm with a disposable in-memory transport.
// Run via node_modules/.bin/electron scripts/bench-scroll.cjs --spaces
import { createRoot } from 'react-dom/client';
import '../src/index.css';
import '../src/components/Layout.css';
let sessions = ['codex', 'shell', 'shell', 'claude', 'shell'].map(
  (program, i) => ({
    id: 't' + i,
    created: 100 + i,
    space: i < 3 ? 'a' : 'b',
    spaceName: i < 3 ? 'Alpha' : 'Beta',
    title: program === 'shell' ? 'zsh' : 'Review ' + i,
    program,
    status: 'idle',
    turn: 0,
    seen: 0,
    machine: '',
    cwd: '/tmp/demo',
    pinned: false,
    keep: true,
  }),
);
const listeners = new Map(),
  attached = new Map(),
  stopped: string[] = [],
  sent: string[] = [];
(window as any).electronAPI = {
  herdr: {
    listen: (cb: any, id: string) => {
      listeners.set(id, cb);
      return () => listeners.delete(id);
    },
    input: (id: string, action: string, value: string) => {
      if (action === 'detach') attached.delete(id);
      if (action === 'input') sent.push(value);
    },
    request: async (action: string, p: any) => {
      if (action === 'stageScreenshot' && p.bytes[0] === 137)
        return '/tmp/screenshot.png';
      if (action === 'list')
        return { terminals: sessions, programs: [], machines: [] };
      if (action === 'kill') {
        const t = sessions.find((item) => item.id === p.terminal);
        if (!t || t.created !== p.created || t.space !== p.space)
          throw Error('Wrong session');
        stopped.push(t.id);
        sessions = sessions.filter((item) => item !== t);
        return;
      }
      if (action === 'attach') {
        attached.set(p.id, p.terminal);
        listeners.get(p.id)(p.id, 'ready');
        return;
      }
      if (action === 'repo') return p.view === 'files' ? ['demo.ts'] : 'clean';
      throw Error('Unexpected request ' + action);
    },
  },
};
async function smoke() {
  const offline = new OfflineAudioContext(2, 44100 * 4, 44100);
  offline.resume = async () => {};
  Object.defineProperty(window, 'AudioContext', {
    value: class {
      constructor() {
        return offline;
      }
    },
  });
  const { observeAgents } = await import(
    '../src/components/spaces/agentAlerts'
  );
  observeAgents([{ ...sessions[0], status: 'working' }]);
  await observeAgents([{ ...sessions[0], status: 'idle', turn: 1, seen: 1 }]);
  const pause = offline.suspend(2);
  const rendered = offline.startRendering();
  await pause;
  await observeAgents([
    { ...sessions[0], status: 'blocked', turn: 1, seen: 1 },
  ]);
  await OfflineAudioContext.prototype.resume.call(offline);
  const samples = (await rendered).getChannelData(0);
  for (const [index, name] of ['ready', 'attention'].entries()) {
    const peak = samples
      .slice(index * 88200, (index + 1) * 88200)
      .reduce((a, b) => Math.max(a, Math.abs(b)), 0);
    if (peak < 0.2 || peak > 0.5)
      throw Error('Unexpected ' + name + ' level ' + peak);
    console.log('PASS ' + name + ' chime peak ' + peak);
  }
  const { default: Spaces } = await import('../src/components/spaces/Spaces');
  const { resourceDraft } = await import('../src/components/spaces/bridge');
  const { default: Settings } = await import(
    '../src/components/spaces/SpaceSettings'
  );
  const host = document.createElement('main');
  host.className = 'layout-body';
  host.style.cssText = 'height:96vh;width:100%';
  document.body.append(host);
  const root = createRoot(host);
  const { useSpacesShortcut } = await import(
    '../src/components/spaces/useSpacesShortcut'
  );
  let toggles = 0;
  function Shortcut() {
    useSpacesShortcut(() => {
      toggles++;
    });
    return null;
  }
  const render = (text = '', browse = false) =>
    root.render(
      <>
        <Shortcut />
        <Spaces
          evidence={text}
          clearEvidence={() => {}}
          setBrowse={(next) => {
            if (next !== browse) render(text, next);
          }}
          browse={browse}
          inspector={null}
        />
        {browse && <div className="main-content" />}
      </>,
    );
  const tick = () => new Promise((r) => requestAnimationFrame(r));
  async function until(fn: () => unknown, message: string) {
    for (let i = 0; i < 200; i++) {
      if (fn()) return;
      await tick();
    }
    throw Error(message);
  }
  const el = (selector: string) =>
    document.querySelector<HTMLElement>(selector);
  async function click(selector: string) {
    const target = el(selector);
    if (!target) throw Error(selector);
    target.click();
    await tick();
    await tick();
  }
  async function check(id: string) {
    await until(
      () =>
        attached.size === 1 &&
        [...attached.values()][0] === id &&
        document.querySelectorAll('.ks-tab.on').length === 1 &&
        document.querySelectorAll('.ks-session .chosen').length === 1,
      'wrong selection ' + id,
    );
    await tick();
    await tick();
    if (document.querySelectorAll('.ks-xterm .xterm').length !== 1)
      throw Error('wrong terminal count');
  }
  render();
  await check('t0');
  for (const height of [540, 940, 1450]) {
    host.style.height = height + 'px';
    await tick();
    const rail = el('.ks-sidebar')!.getBoundingClientRect();
    const agents = el('.ks-spaces + .ks-label')!.getBoundingClientRect();
    const terminals = el('.ks-shells')!.getBoundingClientRect();
    const ratio = (agents.top - rail.top) / rail.height;
    if (
      ratio < 0.44 ||
      ratio > 0.54 ||
      terminals.bottom > rail.bottom ||
      terminals.height < 29
    )
      throw Error('sidebar layout at ' + height + ' ratio ' + ratio);
    console.log(
      'PASS sidebar ' + height + ' agents at ' + Math.round(ratio * 100) + '%',
    );
  }
  const shortcut = (target: Element, options: KeyboardEventInit = {}) =>
    target.dispatchEvent(
      new KeyboardEvent('keydown', {
        bubbles: true,
        cancelable: true,
        key: 's',
        metaKey: true,
        ...options,
      }),
    );
  const textarea = el('.xterm textarea')!;
  const editor = document.createElement('div');
  editor.className = 'yaml-editor-container';
  host.append(editor);
  if (shortcut(textarea) || toggles !== 1 || sent.length)
    throw Error('Spaces shortcut in terminal');
  shortcut(textarea, { repeat: true });
  if (
    !shortcut(editor) ||
    !shortcut(document.body, { shiftKey: true }) ||
    toggles !== 1
  )
    throw Error('Spaces shortcut conflict');
  editor.remove();
  if (shortcut(document.body) || Number(toggles) !== 2)
    throw Error('Spaces shortcut outside terminal');
  console.log(
    'PASS Cmd+S in and outside terminal, repeat, YAML and Shift exclusions',
  );
  // Cover a full cell of remainders between available height and row height.
  for (let i = 0; i < 24; i++) {
    host.style.height = 720 + i + 'px';
    host.style.width = 1230 + i + 'px';
    await tick();
    await tick();
    const screen = el('.ks-xterm .xterm-screen')!.getBoundingClientRect();
    const viewport = el('.ks-xterm .xterm')!.getBoundingClientRect();
    if (
      !screen.height ||
      screen.bottom > viewport.bottom + 0.5 ||
      screen.right > viewport.right + 0.5
    )
      throw Error(
        'Clipped terminal at ' +
          i +
          ' bottom ' +
          (screen.bottom - viewport.bottom) +
          ' right ' +
          (screen.right - viewport.right),
      );
  }
  host.style.height = '96vh';
  host.style.width = '100%';
  await tick();
  await tick();
  console.log('PASS all rows and columns visible across 24 window sizes');
  for (let i = 0; i < 3; i++) {
    await click('.ks-shells .ks-session:nth-child(2) .ks-entry');
    await check('t2');
    await click('.ks-agents [title^="claude"]');
    await check('t3');
    await click('.ks-shells .ks-entry');
    await check('t4');
    await click('.ks-spaces button:first-child');
    await check('t2');
    await click('.ks-tab:first-child button');
    await check('t0');
    await click('.ks-spaces button:nth-child(2)');
    await check('t4');
    await click('.ks-agents [title^="codex"]');
    await check('t0');
  }
  const transfer = new DataTransfer();
  transfer.items.add(
    new File([new Uint8Array([137, 80, 78, 71])], 'Screenshot.png', {
      type: 'image/png',
    }),
  );
  const file = new File(['hello'], 'notes.txt');
  Object.defineProperty(file, 'path', { value: '/tmp/my notes.txt' });
  transfer.items.add(file);
  const target = el('.ks-xterm .xterm')!;
  for (const type of ['dragover', 'drop']) {
    if (
      target.dispatchEvent(
        new DragEvent(type, {
          bubbles: true,
          cancelable: true,
          dataTransfer: transfer,
        }),
      )
    )
      throw Error('unhandled ' + type);
    if (type === 'dragover') {
      await tick();
      if (el('.ks-drop')) throw Error('unexpected drop overlay');
    }
  }
  await until(() => sent.length > 0, 'missing file drop');
  if (sent.splice(0).join('') !== "/tmp/screenshot.png '/tmp/my notes.txt' ")
    throw Error('incorrect file paste');
  if (el('.ks-strip')?.textContent?.includes(' · t'))
    throw Error('tab ID visible');
  console.log('PASS screenshot and file drop to Codex without submission');
  const clipboard = new DataTransfer();
  clipboard.items.add(
    new File([new Uint8Array([137, 80, 78, 71])], 'image.png', {
      type: 'image/png',
    }),
  );
  const paste = () =>
    el('.xterm textarea')!.dispatchEvent(
      new ClipboardEvent('paste', {
        bubbles: true,
        cancelable: true,
        clipboardData: clipboard,
      }),
    );
  paste();
  if (sent.splice(0).join('') !== '\x16')
    throw Error('missing image paste key');
  clipboard.setData('text/plain', 'plain text');
  paste();
  if (sent.splice(0).join('') !== 'plain text')
    throw Error('text paste intercepted');
  console.log('PASS image-only and plain text clipboard routing');
  const viewer = [...attached.keys()][0];
  const sendOutput = (s: string) =>
    listeners.get(viewer)(viewer, 'data', new TextEncoder().encode(s));
  const png =
    'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII=';
  const transmit =
    '\x1b_Ga=T,t=d,f=100,c=6,r=3,q=2,i=49408,m=1,C=1;' +
    png.slice(0, 40) +
    '\x1b\\\x1b_Gm=0,q=2;' +
    png.slice(40) +
    '\x1b\\';
  const remove = '\x1b_Ga=d,d=I,i=49408,q=2\x1b\\';
  sendOutput('\x1b7\x1b[9;3H');
  for (const part of [
    transmit.slice(0, 1),
    transmit.slice(1, 2),
    transmit.slice(2, 30),
    transmit.slice(30),
  ])
    sendOutput(part);
  sendOutput('\x1b8');
  const preview = '.xterm-decoration img';
  await until(() => el(preview), 'no preview');
  const img = el(preview) as HTMLImageElement;
  await img.decode();
  if (img.offsetWidth < 30 || img.offsetHeight < 30)
    throw Error('preview too small');
  console.log(
    'PASS inline PNG ' +
      img.naturalWidth +
      'x' +
      img.naturalHeight +
      ' displayed ' +
      img.offsetWidth +
      'x' +
      img.offsetHeight,
  );
  sendOutput(remove);
  await until(() => !el(preview), 'stale preview');
  console.log('PASS preview removed');
  // A default Codex session uses the alternate buffer. xterm suppresses
  // decorations there, so assert the painted size, not just DOM presence.
  sendOutput('\x1b[?1049h\x1b[9;3H' + transmit);
  const altPreview = '.xterm-screen > img';
  await until(() => el(altPreview), 'missing alternate screen preview');
  const alt = el(altPreview) as HTMLImageElement;
  await alt.decode();
  if (alt.offsetWidth < 30 || alt.offsetHeight < 30)
    throw Error('hidden alternate preview');
  sendOutput(remove);
  await until(() => !el(altPreview), 'stale alternate preview');
  sendOutput(transmit);
  await until(() => el(altPreview), 'missing repeated preview');
  sendOutput('\x1b[?1049l');
  await until(() => !el(altPreview), 'preview leaked to normal buffer');
  console.log('PASS alternate screen preview, deletion and buffer exit');
  const terminal = el('.ks-xterm .xterm');
  const viewport = el('.ks-xterm .xterm-viewport')!;
  listeners.get(viewer)(viewer, 'data', 'scroll test\r\n'.repeat(240));
  await until(() => viewport.scrollTop > 800, 'scrollback not ready');
  viewport.scrollTop = 320;
  await tick();
  await tick();
  const scrollPosition = viewport.scrollTop;
  if (!scrollPosition) throw Error('missing scroll position');
  const footer = el('.ks-footer')!;
  const before = footer.getBoundingClientRect();
  await click('.ks-cluster');
  const after = footer.getBoundingClientRect();
  const cluster = el('.main-content')!.getBoundingClientRect();
  if (
    !after.width ||
    after.bottom !== before.bottom ||
    after.left !== before.left ||
    cluster.bottom !== after.top ||
    cluster.left !== after.left ||
    !cluster.height ||
    el('.ks-work')?.offsetWidth ||
    !el('.ks-cluster input:checked') ||
    !el('.ks-bottom button')?.textContent?.includes('Back to Review 0')
  )
    throw Error('missing cluster return');
  await click('.ks-cluster');
  await check('t0');
  if (viewport.scrollTop !== scrollPosition)
    throw Error(
      'scroll position changed from ' +
        scrollPosition +
        ' to ' +
        viewport.scrollTop,
    );
  console.log('PASS preserved scroll position ' + scrollPosition);
  if (
    !attached.has(viewer) ||
    terminal !== el('.ks-xterm .xterm') ||
    !el('.ks-center')?.offsetWidth ||
    document.activeElement !== el('.xterm textarea')
  )
    throw Error('lost viewer or keyboard focus');
  console.log(
    'PASS cluster round trip preserves terminal, attachment and keyboard focus',
  );
  for (const view of ['Files', 'Changes', 'Changes']) {
    await click('[aria-label="' + view + '"]');
    if (!attached.has(viewer)) throw Error('panel detached');
  }
  const draft = resourceDraft('sandbox', {
    kind: 'Namespace',
    name: 'default',
  });
  render(draft);
  await until(() => el('[aria-label="Destination agent"]'), 'draft');
  const select = el('[aria-label="Destination agent"]') as HTMLSelectElement;
  select.value = 't3:103';
  select.dispatchEvent(new Event('change', { bubbles: true }));
  await check('t3');
  await until(
    () => el('dialog[open] .ks-primary:enabled'),
    'destination not ready',
  );
  await click('dialog .ks-primary');
  await until(() => sent.length === 1, 'missing paste');
  if (sent[0] !== draft.replaceAll('\n', ' ')) throw Error('incorrect draft');
  const confirm = 'dialog[open] .ks-close-actions .ks-danger';
  const cancel = 'dialog[open] .ks-close-actions button:first-child';
  function checkShells(...ids: string[]) {
    const rows = [
      ...document.querySelectorAll('.ks-shells > .ks-session .ks-id'),
    ];
    if (rows.map((row) => row.textContent).join() !== ids.join())
      throw Error('Wrong open terminal rows: ' + el('.ks-shells')?.textContent);
  }
  async function park() {
    await click('[title="Session actions"]');
    await click('dialog [title^="Park tab"]');
  }
  await park();
  await check('t4');
  checkShells('t4');
  await park();
  checkShells();
  if (!el('.ks-parked [aria-expanded="false"]') || el('.ks-parked .ks-session'))
    throw Error('Parked terminal still visible');
  await click('.ks-parked .ks-group');
  await click('.ks-parked .ks-entry');
  await check('t4');
  checkShells('t4');
  await park();
  await until(
    () => el('.ks-empty .ks-primary'),
    'no way to resume parked tabs',
  );
  await click('.ks-empty .ks-primary');
  await check('t3');
  shortcut(el('.xterm textarea')!, { key: 'w' });
  await until(() => el(confirm), 'Cmd+W did not prompt');
  if (
    el(confirm)?.textContent !== 'Close space' ||
    !el('.ks-close-list')?.textContent?.includes('Parked') ||
    document.querySelectorAll('.ks-close-list .ks-line').length !== 2
  )
    throw Error('missing parked terminal warning');
  await click(cancel);
  await check('t3');
  await click('.ks-tab.on .ks-close');
  const prior = sessions;
  sessions = [...sessions, { ...sessions[3], id: 't5', created: 105 }];
  await click(confirm);
  await until(() => el('dialog [role="alert"]'), 'stale confirmation accepted');
  if (stopped.length)
    throw Error('park, cancel or stale prompt ended a session');
  sessions = prior;
  await click(cancel);
  await until(() => !el('.ks-tab [title*="t5"]'), 'new session not removed');
  await click('.ks-tab.on .ks-close');
  await click(confirm);
  await check('t0');
  if (
    stopped.join() !== 't3,t4' ||
    document.querySelectorAll('.ks-spaces button').length !== 1
  )
    throw Error('wrong space closed');
  checkShells('t1', 't2');
  await click('[aria-label="Close terminal t1"]');
  await click(cancel);
  checkShells('t1', 't2');
  el('.ks-tab:last-child button')!.dispatchEvent(
    new MouseEvent('auxclick', { button: 1, bubbles: true }),
  );
  await until(() => el(confirm), 'middle click did not prompt');
  if (el(confirm)?.textContent !== 'Close tab') throw Error('wrong prompt');
  await click(confirm);
  await check('t0');
  checkShells('t1');
  if (el('[aria-label="Close terminal t2"]') || el('.ks-parked'))
    throw Error('Closed background terminal still listed');
  await click('.ks-tab.on .ks-close');
  await click(confirm);
  await check('t1');
  checkShells('t1');
  await click('[aria-label="Close terminal t1"]');
  await click(confirm);
  await until(
    () => el('.ks-empty h2')?.textContent === 'Start a workspace',
    'space survived',
  );
  const saved = JSON.parse(localStorage.getItem('kanivet.spaces.v1')!);
  checkShells();
  console.log(
    'PASS terminal sidebar close, duplicate shell names, parked disclosure and restore',
  );
  if (stopped.join() !== 't3,t4,t2,t0,t1' || saved.spaces.length || saved.id)
    throw Error('session or saved space leaked');
  console.log(
    'PASS park, resume, cancel, stale confirmation, middle click, Cmd+W, final space removal',
  );
  root.render(<Settings />);
  await tick();
  await tick();
  if (document.querySelectorAll('.space-settings input').length !== 11)
    throw Error('settings');
  console.log(
    'PASS 21 switches, 3 panel transitions, cross-space draft without submission, 11 settings',
  );
  console.log('DONE');
}
smoke().catch((e) => console.log('FAIL ' + e.stack));
