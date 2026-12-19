// Component smoke test using real xterm with a disposable in-memory transport.
// Run via node_modules/.bin/electron scripts/bench-scroll.cjs --spaces
import { createPortal } from 'react-dom';
import { createRoot } from 'react-dom/client';
import '../src/index.css';
import '../src/styles/primitives.css';
import '../src/components/Layout.css';
declare const __FILE_SOURCE__: string;
let owners: string[] = [];
let ownershipChecks = 0;
let sessions = ['codex', 'shell', 'shell', 'claude', 'shell'].map(
  (program, i) => ({
    id: 't' + i,
    created: 100 + i,
    activity: Date.now() - i * 60000,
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
const runningJobs = new Set(['t1']);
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
      if (action === 'herdrSoundOwners') {
        ownershipChecks++;
        return owners;
      }
      if (action === 'list')
        return { terminals: sessions, programs: [], machines: [] };
      if (action === 'idle') return !runningJobs.has(p.terminal);
      if (action === 'kill' || action === 'closeIdle') {
        if (action === 'closeIdle' && runningJobs.has(p.terminal)) return false;
        const t = sessions.find((item) => item.id === p.terminal);
        if (!t || t.created !== p.created || t.space !== p.space)
          throw Error('Wrong session');
        stopped.push(t.id);
        sessions = sessions.filter((item) => item !== t);
        return true;
      }
      if (action === 'attach') {
        attached.set(p.id, p.terminal);
        listeners.get(p.id)(p.id, 'ready');
        return;
      }
      if (action === 'review' || action === 'github') {
        if (p.view === 'files')
          return {
            root: '/tmp/demo',
            files: [
              'src/components/spaces/SessionPane.tsx',
              'src/components/spaces/Repository.tsx',
              'src/components/spaces/Spaces.css',
              'src/components/spaces/Spaces.tsx',
              'src/components/TabBar.tsx',
              'src/utils/theme.ts',
              'src/index.css',
              'src/main.tsx',
              'public/preload.js',
              'package.json',
              'README.md',
              'tsconfig.json',
              'public/pixel.png',
              'public/binary',
              ...Array.from(
                { length: 650 },
                (_, i) => 'tests/case' + i + '.ts',
              ),
            ],
            changes: {
              'src/components/spaces/SessionPane.tsx': 'M',
              'src/components/spaces/Repository.tsx': '?',
            },
          };
        if (p.view === 'file') {
          if (p.file === 'README.md')
            return {
              text: '<h1 align="center">Kanivet</h1>\n\n<img src="invalid"><script>throw 1</script>\n\nBrowse **Spaces** and clusters.\n\n```sh\nnpm test\n```',
            };
          if (p.file === 'public/pixel.png')
            return {
              image:
                'data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII=',
            };
          if (p.file === 'public/binary') return { notice: 'Binary file' };
          return { text: __FILE_SOURCE__, size: __FILE_SOURCE__.length };
        }
        if (p.view === 'origin') return 'example/kanivet';
        if (p.view === 'accounts') return { system: 'reviewer' };
        if (p.view === 'history' || p.view === 'pulls')
          return [
            {
              id: p.view === 'history' ? '1234567' : 8,
              title: 'Use cluster context in the inspector',
              author: 'reviewer',
              date: '2026-12-19',
              base: 'main',
              head: 'inspector',
            },
          ];
        if (p.view === 'diff')
          return {
            original:
              'export function label(cluster: Cluster) {\n  return cluster.name;\n}\n',
            modified:
              'export function label(cluster: Cluster) {\n  const context = cluster.context;\n  return context || cluster.name;\n}\n',
            additions: 2,
            deletions: 1,
          };
        return {
          root: '/tmp/demo',
          branch: 'feat/inspector...origin/feat/inspector',
          files: [
            {
              file: 'src/components/ClusterLabel.tsx',
              group: 'working',
              status: 'M',
            },
            { file: 'src/styles/Inspector.css', group: 'working', status: 'M' },
            { file: 'src/utils/context.ts', group: 'staged', status: 'A' },
            { file: 'docs/inspector.md', group: 'untracked', status: '?' },
          ],
        };
      }
      if (action === 'repo') return [];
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
  // The fake desktop owns t0, so its completion should leave no audio.
  const agent = sessions[0],
    other = sessions[3];
  const work = { ...agent, status: 'working' };
  const done = { ...agent, status: 'idle', turn: 1, seen: 1 };
  const blocked = { ...agent, status: 'blocked' };
  owners = [agent.id];
  await observeAgents([blocked]);
  if (ownershipChecks) throw Error('alerted on startup');
  await observeAgents([work]);
  await observeAgents([done]);
  if (ownershipChecks !== 1) throw Error('missing desktop chime lookup');
  // Both finish in the same poll. The shared input request must not
  // displace the completion sound for the Kanivet-only terminal.
  await observeAgents([work, { ...other, status: 'working' }]);
  await observeAgents([blocked, other]);
  await observeAgents([{ ...agent, status: 'error' }, other]);
  if (Number(ownershipChecks) !== 2) throw Error('duplicate attention alert');
  owners = [];
  const pause = offline.suspend(2);
  const rendered = offline.startRendering();
  await pause;
  await observeAgents([work]);
  await observeAgents([blocked]);
  await observeAgents([]);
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
  console.log('PASS shared and standalone chimes in the same poll');
  const { default: TabBar } = await import('../src/components/TabBar');
  const { default: Spaces } = await import('../src/components/spaces/Spaces');
  const { resourceDraft } = await import('../src/components/spaces/bridge');
  const { default: Settings } = await import(
    '../src/components/spaces/SpaceSettings'
  );
  const host = document.createElement('main');
  host.className = 'layout-body';
  host.style.cssText = 'height:96vh;width:100%';
  const toolbar = document.createElement('header');
  document.body.append(toolbar, host);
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
        {createPortal(
          <TabBar
            spacesOpen
            browsingCluster={browse}
            onClusterTabClick={() => render(text, true)}
            toggleSpaces={() => render(text, false)}
          />,
          toolbar,
        )}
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
  // The hidden test window has no OS focus. Emulate an active desktop
  // while using Chromium's real hit testing against the mounted pane.
  Object.defineProperties(document, {
    hasFocus: { configurable: true, value: () => true },
    hidden: { configurable: true, value: false },
  });
  const startChecks = ownershipChecks;
  owners = [agent.id];
  await observeAgents([work]);
  await observeAgents([done]);
  if (ownershipChecks !== startChecks) throw Error('chimed while watching');
  await observeAgents([blocked]);
  if (ownershipChecks !== startChecks + 1)
    throw Error('muted a visible input request');
  await observeAgents([done]);
  await observeAgents(sessions);
  delete (document as any).hasFocus;
  delete (document as any).hidden;
  owners = [];
  console.log('PASS watched completion quiet, requests for input still alert');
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
  const background = el('.ks-tab:nth-child(2) button')!;
  if (
    background.dispatchEvent(
      new MouseEvent('contextmenu', {
        bubbles: true,
        cancelable: true,
        button: 2,
      }),
    )
  )
    throw Error('native menu opened');
  await until(
    () => el('dialog[open] [title="Rename session"]'),
    'missing context menu',
  );
  await click('dialog [title="Rename session"]');
  if ((el('dialog input') as HTMLInputElement)?.value !== 'zsh')
    throw Error('wrong session targeted');
  window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape' }));
  await check('t0');
  console.log(
    'PASS right click on a background tab preserves the active terminal',
  );
  const viewer = [...attached.keys()][0];
  const sendOutput = (s: string) =>
    listeners.get(viewer)(viewer, 'data', new TextEncoder().encode(s));
  sendOutput('\x1b[?2004h');
  await tick();
  await tick();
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
  const bracket = (s: string) => '\x1b[200~' + s + '\x1b[201~';
  if (
    sent.splice(0).join('') !==
    bracket('/tmp/screenshot.png ') + bracket("'/tmp/my notes.txt' ")
  )
    throw Error('incorrect file paste');
  for (const [kind, text, expected] of [
    ['text/uri-list', 'file:///tmp/one%20two.png', "'/tmp/one two.png' "],
    ['text/plain', 'review\r\nthis\x1b', 'review  this '],
    ['text/uri-list', 'https://example.test/a', 'https://example.test/a'],
  ]) {
    const dataTransfer = new DataTransfer();
    dataTransfer.setData(kind, text);
    target.dispatchEvent(
      new DragEvent('drop', { bubbles: true, cancelable: true, dataTransfer }),
    );
    await until(() => sent.length > 0, 'missing ' + kind);
    if (sent.splice(0).join('') !== bracket(expected))
      throw Error('unsafe drop');
  }
  const rect = target.getBoundingClientRect();
  console.log(
    'DROP ' + Math.round(rect.left + 45) + ' ' + Math.round(rect.bottom - 40),
  );
  await until(
    () => sent.length > 0,
    'native file drop failed ' + el('.ks-connection')?.textContent,
  );
  const native = sent.splice(0).join('');
  if (
    !native.startsWith(bracket('/tmp/screenshot.png ')) ||
    !native.includes("drag test.txt' ") ||
    /[\r\n]/.test(native)
  )
    throw Error('disk file drop failed');
  console.log(
    'PASS disk-backed temporary screenshot and document drop into prompt',
  );
  sendOutput('\x1b[?2004l');
  await tick();
  await tick();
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
  await click('.tabs-container .tab.active');
  if (!el('.main-content'))
    throw Error('active cluster did not open from Spaces');
  await click('.tabs-container .tab:not(.active)');
  if (!el('.main-content') || !el('.tab.active[title="beta"]'))
    throw Error('switching clusters returned to Spaces');
  await click('.tabs-container .tab.active');
  await check('t0');
  if (el('.main-content') || !el('.tab.active[title="beta"]'))
    throw Error('second click did not return to Spaces');
  console.log(
    'PASS cluster tab opens, switches, then returns to Spaces on repeat click',
  );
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
  await click('[aria-label="Files"]');
  await until(() => el('.kf-row'), 'missing file tree');
  for (const path of [
    'src',
    'src/components',
    'src/components/spaces',
    'src/components/spaces/SessionPane.tsx',
  ]) {
    await click('.kf-row[title="' + path + '"]');
  }
  const lines = '.kf-preview .monaco-editor .view-line';
  await until(() => el(lines), 'missing highlighted file');
  if (getComputedStyle(el('.kf-tree')!).visibility !== 'hidden')
    throw Error('narrow file tree');
  await click('[title="Wrap lines"]');
  await until(() => el('[title="Wrap lines"][aria-pressed=true]'), 'wrap file');
  await click('[title="Expand files"]');
  await until(
    () => el('.kf-preview')!.offsetWidth > 700,
    'expand file preview',
  );
  if (getComputedStyle(el('.kf-tree')!).visibility !== 'visible')
    throw Error('missing expanded tree');
  await click('.kr-head [title="Refresh"]');
  if (!el(lines) || !el('.kf-row[aria-selected=true]'))
    throw Error('lost selection on refresh');
  await click('[title="Find in file"]');
  await until(
    () => el('.kf-preview .find-widget.visible textarea'),
    'file find',
  );
  await click('.kf-row[title="README.md"]');
  await until(
    () => el('.kf-read h1')?.textContent === 'Kanivet',
    'Markdown heading',
  );
  if (el('.kf-read img, .kf-read script'))
    throw Error('active Markdown content');
  await click('[title="Show Markdown source"]');
  await until(() => el(lines), 'Markdown source');
  await click('.kf-row[title="public"]');
  await click('.kf-row[title="public/pixel.png"]');
  await until(() => el('.kf-image img')?.naturalWidth === 1, 'image preview');
  await click('.kf-row[title="public/binary"]');
  if (!el('.kf-preview')!.textContent?.includes('Binary file'))
    throw Error('binary preview');
  await click('[title="Restore panel"]');
  await click('[title="Back to files"]');
  await click('.kf-row[title="tests"]');
  const treeScroll = el('.kf-scroll')!;
  treeScroll.scrollTop = 5300;
  await until(
    () => el('.kf-row[title="tests/case175.ts"]'),
    'virtual tree scroll',
  );
  await click('.kf-row[title="tests/case175.ts"]');
  await click('[title="Back to files"]');
  if (treeScroll.scrollTop !== 5300) throw Error('tree lost scroll');
  const searchFile = el('[aria-label="Search files"]') as HTMLInputElement;
  Object.getOwnPropertyDescriptor(
    HTMLInputElement.prototype,
    'value',
  )!.set!.call(searchFile, 'case649');
  searchFile.dispatchEvent(new Event('input', { bubbles: true }));
  await until(
    () => el('.kf-row[title="tests/case649.ts"]'),
    'search beyond 500',
  );
  searchFile.dispatchEvent(
    new KeyboardEvent('keydown', { key: 'Enter', bubbles: true }),
  );
  await until(() => el(lines), 'keyboard file selection');
  await click('[title="Back to files"]');
  if (
    searchFile.value !== 'case649' ||
    !el('.kf-row[title="tests/case649.ts"]')
  )
    throw Error('lost file filter');
  console.log(
    'PASS folder tree, code, wrap, expand, refresh, Markdown, image, binary and keyboard file search',
  );
  await click('[aria-label="Changes"]');
  await until(
    () => el('.kr-code .monaco-diff-editor .view-line'),
    'missing diff',
  );
  const item = new DataTransfer();
  el('.kr-file')!.dispatchEvent(
    new DragEvent('dragstart', { dataTransfer: item, bubbles: true }),
  );
  terminal!.dispatchEvent(
    new DragEvent('drop', {
      dataTransfer: item,
      bubbles: true,
      cancelable: true,
    }),
  );
  await until(() => sent.length > 0, 'review file drop');
  if (sent.splice(0).join('') !== '/tmp/demo/src/utils/context.ts ')
    throw Error('wrong review file');
  const panel = el('.ks-side')!;
  const width = panel.offsetWidth;
  const handle = el('[aria-label="Review width"]')!;
  handle.dispatchEvent(
    new KeyboardEvent('keydown', { key: 'ArrowLeft', bubbles: true }),
  );
  await tick();
  if (panel.offsetWidth <= width) throw Error('review did not grow left');
  await click('.kr-nav input');
  if (el('progress')?.getAttribute('value') !== '1')
    throw Error('review progress');
  await click('[title="Next file"]');
  await until(() => el('.kr-code .view-line'), 'missing second diff');
  await click('[title="Expand review"]');
  await until(
    () => el('[title="Side by side"][aria-pressed=true]'),
    'not split',
  );
  await click('[title="Unified"]');
  await click('[title="Restore panel"]');
  for (const i of [2, 3]) {
    await click('.kr-modes button:nth-child(' + i + ')');
    if (i === 3) {
      await until(() => el('.kr-empty button'), 'GitHub login');
      await click('.kr-empty button');
    }
    await until(() => el('.kr-revisions button'), 'list revisions');
    await click('.kr-revisions button');
    await until(() => el('.kr-code .view-line'), 'revision diff');
    await click('[title="Back to list"]');
  }
  await click('[title="Close panel"]');
  if (!attached.has(viewer) || terminal !== el('.ks-xterm .xterm'))
    throw Error('review detached terminal');
  console.log(
    'PASS resize, expand, viewed, history, GitHub account and PR review, same terminal',
  );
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
  await until(() => stopped.includes('t2'), 'idle tab did not close');
  if (el(confirm)) throw Error('idle shell prompted');
  await check('t0');
  checkShells('t1');
  if (el('[aria-label="Close terminal t2"]') || el('.ks-parked'))
    throw Error('Closed background terminal still listed');
  await click('.ks-tab.on .ks-close');
  await click(confirm);
  await check('t1');
  checkShells('t1');
  await click('[aria-label="Close terminal t1"]');
  if (el(confirm)?.textContent !== 'Close space')
    throw Error('missing running job warning');
  await click(cancel);
  runningJobs.clear();
  await click('[aria-label="Close terminal t1"]');
  if (el(confirm)) throw Error('last idle tab prompted');
  console.log('PASS silent idle tab and last shell close, running job warning');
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
