// Herdr Core owns the PTYs. Closing this transport only detaches viewers.
// Protocol reference: herdrdev/herdr-core, crates/herdr-core/src/{wire,attach}.rs.
const { spawn } = require('node:child_process');
const { createHash } = require('node:crypto');
const path = require('node:path');
const fs = require('node:fs');
const os = require('node:os');
const { randomUUID } = require('node:crypto');
const catalog = require('./herdrPrograms.json');
const agentShell = require('./herdrShell');
const MAX = 16 * 1024 * 1024;
const DATA = 0,
  CREDIT = 1,
  CLOSE = 2,
  RESIZE = 3,
  FOCUS = 4;
function executable(resources = process.resourcesPath, home = os.homedir(), search = process.env.PATH) {
  const file = process.platform === 'win32' ? 'hc.exe' : 'hc';
  const dirs = [
    path.join(home, '.local', 'bin'),
    '/opt/homebrew/bin',
    '/usr/local/bin',
    ...(search || '').split(path.delimiter),
  ].filter((d) => path.isAbsolute(d));
  const candidates = dirs.map((d) => path.join(d, file));
  if (resources) candidates.push(path.join(resources, 'herdr-core', process.platform === 'win32' ? 'herdr-core.exe' : 'herdr-core'));
  for (const candidate of candidates) {
    try {
      if (!fs.statSync(candidate).isFile()) continue;
      fs.accessSync(candidate, fs.constants.X_OK);
      return candidate;
    } catch { /* Missing or non-executable shim. */ }
  }
  throw Error('Herdr Core unavailable. Reinstall Kanivet or install hc on PATH.');
}
// Let hc resolve config, environment overrides and the platform's holder
// socket limit. A different socket must never mask a normal connection error.
function socketTooLong(stderr) {
  try {
    const { error } = JSON.parse(stderr);
    return error?.kind === 'usage' &&
      /^the socket path for session .* is too long here \(\d+ bytes; this system allows \d+\)$/.test(error.message);
  } catch {
    return false;
  }
}

function recoverySocket(env = process.env) {
  const state = env.XDG_STATE_HOME || path.join(env.HOME || os.homedir(), '.local', 'state');
  const session = env.HC_SESSION?.trim() || 'default';
  // A stable address lets a new viewer find the same Core after app restart.
  // Keep the socket and its longer holder names out of the long profile path.
  const key = createHash('sha256')
    .update(JSON.stringify([path.resolve(state), session]))
    .digest('hex').slice(0, 32);
  const uid = process.getuid();
  const dir = `/tmp/kanivet-hc-${uid}-${key}`;
  try {
    fs.mkdirSync(dir, { mode: 0o700 });
  } catch (e) {
    if (e.code !== 'EEXIST') throw e;
  }
  const stat = fs.lstatSync(dir);
  if (!stat.isDirectory() || stat.uid !== uid || (stat.mode & 0o777) !== 0o700)
    throw Error('Unsafe socket directory');
  return path.join(dir, 'hc.sock');
}

function frame(channel, kind, payload) {
  const h = Buffer.alloc(9);
  h.writeUInt32LE(channel);
  h[4] = kind;
  h.writeUInt32LE(payload.length, 5);
  return Buffer.concat([h, payload]);
}
function size(n) {
  return Number.isInteger(n) && n >= 1 && n <= 1000;
}
function address(t) {
  if (typeof t !== 'string' || !/^(?:[\w.-]+\/)?t[a-z0-9]+$/.test(t))
    throw Error('Invalid terminal address');
  return t;
}
const launchers = Object.entries(catalog.programs).filter(([, v]) => v.run);
function summary(t) {
  const l = t.labels || {};
  const name =
    t.status?.app || t.foreground?.name || path.basename(t.argv?.[0] || '');
  const key = launchers.find(
    ([k, v]) => name === k || name === v.run[0] || v.match?.includes(name),
  )?.[0];
  const agent =
    key ||
    t.status?.app ||
    l['kanivet.program'] ||
    (!catalog.shells.includes(name) && t.status ? name : 'shell');
  const machine = t.address.includes('/') ? t.address.split('/')[0] : '';
  const where = l.where?.split(' / ')[0];
  return {
    id: t.address,
    inSpace: !!(l['herdr.space'] || l['kanivet.space']),
    space: l['herdr.space'] || l['kanivet.space'] || machine || 'local',
    spaceName: l['kanivet.spaceName'] || where || machine || 'Local',
    machine,
    title: l['kanivet.title'] || t.title || t.name || name || t.address,
    program: agent,
    cwd: t.foreground?.cwd || t.cwd,
    status:
      t.status?.state || (typeof t.status === 'string' ? t.status : ''),
    turn: t.turn || 0,
    seen: Number(l['herdr.seen'] || 0),
    pinned: !!l['herdr.pinned'],
    keep: !!t.keep,
    parent: t.parent,
    created: t.created_ms,
    activity: t.status_ms || t.created_ms,
  };
}
class Core {
  constructor(emit) {
    this.emit = emit;
    this.pending = new Map();
    this.views = new Map();
    this.channels = new Map();
    this.early = new Map();
    this.earlyBytes = 0;
    this.seq = 0;
  }
  start(socket) {
    if (this.child) return;
    const child = spawn(executable(), ['connect'], {
      stdio: ['pipe', 'pipe', 'pipe'],
      ...(socket && { env: { ...process.env, HC_SOCKET: socket } }),
      windowsHide: true,
    });
    this.child = child;
    this.buf = Buffer.alloc(0);
    this.partial = null;
    this.ready = false;
    const fail = () => {
      if (this.child === child) this.close('Herdr Core disconnected');
    };
    let diagnostic = '';
    child.stderr.setEncoding('utf8');
    child.stderr.on('data', (text) => {
      if (!this.ready && diagnostic.length < 4096)
        diagnostic += text.slice(0, 4096 - diagnostic.length);
    });
    child.on('error', fail);
    child.stdin.on('error', () => {
      // An early EPIPE can precede the diagnostic. Wait for stdio to drain.
      if (this.ready) fail();
    });
    child.on('close', () => {
      if (this.child !== child) return;
      // Only hello has been sent. Keep the original queue and deadlines.
      // Once framed, a request may already have run and cannot be replayed.
      if (!this.ready && !socket && process.platform !== 'win32' && socketTooLong(diagnostic)) {
        this.child = null;
        try {
          this.start(recoverySocket());
        } catch {
          this.close('Spaces could not create a private socket. Check temporary folder permissions.');
        }
        return;
      }
      fail();
    });
    child.stdout.on('data', (data) => {
      if (this.child !== child) return;
      try {
        this.receive(data);
      } catch (e) {
        this.close(e.message);
      }
    });
    child.stdin.write(
      JSON.stringify({
        jsonrpc: '2.0',
        id: 0,
        method: 'hello',
        params: { framed: true },
      }) + '\n',
    );
  }
  close(message = 'Detached') {
    const child = this.child;
    this.child = null;
    child?.kill();
    for (const p of this.pending.values()) {
      clearTimeout(p.timer);
      p.reject(Error(message));
    }
    this.pending.clear();
    for (const id of this.views.keys()) this.emit(id, 'closed', message);
    this.views.clear();
    this.channels.clear();
    this.early.clear();
    this.earlyBytes = 0;
  }
  receive(data) {
    // A large frame can span many pipe reads. Copy each fragment once.
    if (this.partial) {
      const part = this.partial;
      const take = Math.min(data.length, part.frame.length - part.used);
      data.copy(part.frame, part.used, 0, take);
      part.used += take;
      if (part.used < part.frame.length) return;
      this.partial = null;
      this.buf = part.frame;
      this.drain();
      data = data.subarray(take);
      if (!data.length) return;
    }
    this.buf = this.buf.length ? Buffer.concat([this.buf, data]) : data;
    if (!this.ready) {
      const end = this.buf.indexOf(10);
      if (end < 0) {
        if (this.buf.length > 65536) throw Error('Bad Herdr handshake');
        return;
      }
      if (!JSON.parse(this.buf.subarray(0, end).toString()).result?.framed)
        throw Error('Update Herdr Core for streaming support');
      this.buf = this.buf.subarray(end + 1);
      this.ready = true;
      for (const p of this.pending.values()) this.write(0, DATA, p.body);
    }
    this.drain();
  }
  drain() {
    while (this.buf.length >= 9) {
      const ch = this.buf.readUInt32LE(),
        kind = this.buf[4],
        n = this.buf.readUInt32LE(5);
      if (n > MAX) throw Error('Oversized Herdr frame');
      if (this.buf.length < n + 9) {
        const frame = Buffer.allocUnsafe(n + 9);
        this.buf.copy(frame);
        this.partial = { frame, used: this.buf.length };
        this.buf = Buffer.alloc(0);
        return;
      }
      const bytes = this.buf.subarray(9, n + 9);
      this.buf = this.buf.subarray(n + 9);
      if (!ch) {
        const r = JSON.parse(bytes.toString()),
          p = this.pending.get(r.id);
        if (!p) continue;
        this.pending.delete(r.id);
        if (
          p.view &&
          !r.error &&
          (!Number.isInteger(r.result?.channel) ||
            r.result.channel <= 0 ||
            this.channels.has(r.result.channel))
        ) {
          clearTimeout(p.timer);
          p.reject(Error('Invalid Herdr channel'));
          throw Error('Invalid Herdr channel');
        }
        clearTimeout(p.timer);
        if (r.error) p.reject(Error(r.error.message || 'Herdr request failed'));
        else {
          if (p.view) {
            const channel = r.result.channel;
            if (!this.views.has(p.view))
              this.write(channel, CLOSE, Buffer.alloc(0));
            else {
              this.channels.set(channel, p.view);
              this.views.set(p.view, channel);
              this.emit(p.view, 'ready', '');
            }
            // A repaint may precede the attach reply. Only release it to the
            // viewer assigned that channel, never to the most recent tab.
            for (const [type, chunk] of this.early.get(channel) || []) {
              this.earlyBytes -= chunk.length;
              this.stream(channel, type, chunk);
            }
            this.early.delete(channel);
          }
          p.resolve(r.result);
        }
      } else {
        if (
          !this.channels.has(ch) &&
          Array.from(this.pending.values()).some((p) => p.view)
        ) {
          this.earlyBytes += bytes.length;
          if (this.earlyBytes > 4 * 1024 * 1024)
            throw Error('Herdr attach buffer exceeded');
          if (!this.early.has(ch)) this.early.set(ch, []);
          this.early.get(ch).push([kind, Buffer.from(bytes)]);
        } else if (
          kind === DATA &&
          this.buf.length >= 9 &&
          this.channels.has(ch)
        ) {
          // Coalesce only contiguous output already available in this read.
          // Input echo never waits for a timer, another read or a frame tick.
          let chunks;
          let total = bytes.length;
          while (
            this.buf.length >= 9 &&
            this.buf.readUInt32LE() === ch &&
            this.buf[4] === DATA
          ) {
            const size = this.buf.readUInt32LE(5);
            if (total + size > 65536 || this.buf.length < size + 9) break;
            (chunks ??= [bytes]).push(this.buf.subarray(9, size + 9));
            total += size;
            this.buf = this.buf.subarray(size + 9);
          }
          this.stream(ch, kind, chunks ? Buffer.concat(chunks, total) : bytes);
        } else this.stream(ch, kind, bytes);
      }
    }
  }
  stream(ch, kind, bytes) {
    const id = this.channels.get(ch);
    if (!id) return;
    if (kind === DATA) this.emit(id, 'data', bytes);
    if (kind === CLOSE) {
      this.channels.delete(ch);
      this.views.delete(id);
      this.emit(id, 'closed', 'Session ended or disconnected');
    }
  }
  write(channel, kind, bytes) {
    if (!this.child) return;
    if (this.child.stdin.writableLength > 4 * 1024 * 1024) {
      this.close('Herdr input stalled');
      return;
    }
    this.child.stdin.write(frame(channel, kind, bytes));
  }
  rpc(method, params = {}, view) {
    this.start();
    const id = ++this.seq,
      body = Buffer.from(
        JSON.stringify({ jsonrpc: '2.0', method, params, id }),
      );
    return new Promise((resolve, reject) => {
      const timer = setTimeout(
        () => this.close('Herdr timed out. Reconnect to check session state.'),
        15000,
      );
      this.pending.set(id, { body, timer, resolve, reject, view });
      if (this.ready) this.write(0, DATA, body);
    });
  }
  // Core samples the foreground periodically. Verify the live process group
  // and children at close time too, including stopped and background jobs.
  async idleShell(t) {
    const { pid, argv, foreground } = t;
    const shell = path.posix.basename(argv?.[0] || '').replace(/^-/, '');
    if (!Number.isSafeInteger(pid) || pid <= 0 || !catalog.shells.includes(shell) ||
        argv.slice(1).some(arg => !/^(-[li]+|--login|--interactive)$/.test(arg)) ||
        t.status || t.full_screen || summary(t).program !== 'shell' ||
        (foreground && (foreground.pid !== pid || foreground.name !== shell)))
      return false;
    try {
      const r = await this.rpc('machine.exec', {
        on: summary(t).machine || null, timeout: 2,
        argv: ['ps', '-A', '-o', 'pid=,ppid=,pgid=,tpgid=,stat=,comm='],
      });
      if (r.code !== 0 || r.timed_out || r.truncated) return false;
      let idle = false;
      for (const line of Buffer.from(r.stdout, 'base64').toString().trim().split('\n')) {
        const [id, parent, group, front, state, name] = line.trim().split(/\s+/);
        if (Number(parent) === pid && !state?.startsWith('Z')) return false;
        if (Number(id) === pid)
          idle = Number(group) === pid && Number(front) === pid &&
            state?.startsWith('S') && path.posix.basename(name).replace(/^-/, '') === shell;
      }
      return idle;
    } catch {
      return false;
    }
  }
  async request(action, p = {}) {
    if (action === 'stageScreenshot') {
      const { bytes } = p;
      if (!(bytes instanceof Uint8Array) || bytes.length > 32 * 1024 * 1024)
        throw Error('Invalid screenshot size');
      const signature = Buffer.from(bytes.subarray(0, 8)).toString('hex');
      const ext = signature === '89504e470d0a1a0a' ? 'png' : signature.startsWith('ffd8ff') ? 'jpg' : null;
      if (!ext) throw Error('Drop a PNG or JPEG screenshot');
      const dir = await fs.promises.mkdtemp(path.join(os.tmpdir(), 'kanivet-drop-'));
      const file = path.join(dir, 'screenshot.' + ext);
      await fs.promises.writeFile(file, bytes, { flag: 'wx', mode: 0o600 });
      return file;
    }
    if (action === 'herdrSoundOwners')
      return require('./herdrSounds').herdrSoundOwners();
    if (action === 'list') {
      const r = await this.rpc('terminal.list');
      return {
        terminals: r.terminals.map(summary),
        machines: r.machines.map(({ name, state }) => ({ name, state })),
        programs: launchers.map(([id, v]) => ({ id, name: v.name })),
      };
    }
    if (action === 'installed') {
      const commands = launchers.map(([, v]) => v.run[0]);
      const probe = async (argv, timeout) => {
        const r = await this.rpc('machine.exec', {
          on: p.machine || null, timeout, argv,
        });
        return r.timed_out || r.code !== 0
          ? null
          : Buffer.from(r.stdout, 'base64').toString();
      };
      // Stay below the 15 s RPC deadline, which drops the whole connection.
      let available = agentShell.found(
        (await probe(agentShell.check(commands), 12)) || '',
      );
      if (!available) {
        // A slow or broken profile must not hide agents on Core's own PATH.
        const out = await probe(
          [
            'sh',
            '-c',
            'for cmd do if command -v "$cmd" >/dev/null; then echo "$cmd"; fi; done',
            'kanivet',
            ...commands,
          ],
          5,
        );
        if (out === null) throw Error('Could not check installed agents');
        available = new Set(out.trim().split(/\r?\n/));
      }
      return launchers
        .filter(([, v]) => available.has(v.run[0]))
        .map(([key]) => key);
    }
    if (action === 'templates') {
      const r = await this.rpc('templates.list');
      return r.templates
        .filter((t) => !t.error)
        .map(({ name, description }) => ({ name, description }));
    }
    if (action === 'run') {
      const run = launchers.find(([k]) => k === p.program);
      const template =
        p.template === true &&
        !p.machine &&
        (await this.request('templates')).some((t) => t.name === p.program);
      if (!template && !run && p.program !== 'shell')
        throw Error('Unknown program');
      if (
        !p.space ||
        typeof p.space !== 'string' ||
        typeof p.name !== 'string' ||
        typeof p.cwd !== 'string' ||
        typeof p.machine !== 'string'
      )
        throw Error('Invalid space');
      const params = {
        argv: template ? [p.program] : run ? run[1].run : [],
        // Core falls back to its own folder, which is / when a desktop app
        // started it. Only the remote machine knows its own home.
        cwd: p.cwd || (p.machine ? null : os.homedir()),
        on: p.machine || null,
        keep: p.keep !== false,
        no_parent: true,
        wait: false,
        labels: {
          // Herdr adopts labelled terminals into its layout and turns
          // recovery on for them. Respect an explicit opt-out from recovery.
          ...(p.keep !== false && {
            'herdr.space': p.space,
            'herdr.tab': 'tb' + randomUUID().replaceAll('-', ''),
          }),
          'kanivet.space': p.space,
          'kanivet.spaceName': p.name,
          'kanivet.program': p.program,
          'herdr.seen': '0',
          where: p.name + ' / ' + p.program,
        },
      };
      if (template || !run || (process.platform === 'win32' && !p.machine))
        return summary(await this.rpc('terminal.run', params));
      try {
        return summary(
          await this.rpc('terminal.run', {
            ...params, argv: agentShell.launch(params.argv),
          }),
        );
      } catch (e) {
        // Nothing started. A Windows machine may have no sh.
        if (!/cannot start "?sh\b/.test(e.message)) throw e;
        return summary(await this.rpc('terminal.run', params));
      }
    }
    if (action === 'review') return require('./review').review(this, p);
    if (action === 'github') return require('./reviewGithub').github(this, p);
    if (action === 'repo') {
      const opts = { cwd: p.cwd || null, on: p.machine || null, timeout: 8 };
      if (!['trees', 'addTree'].includes(p.view))
        throw Error('Invalid repository view');
      const git = async (args) => {
        const r = await this.rpc('machine.exec', {
          ...opts,
          argv: [
            'git',
            '--no-pager',
            '--no-optional-locks',
            '-c',
            'core.fsmonitor=false',
            ...args,
          ],
        });
        const decode = (s) => Buffer.from(s, 'base64').toString('utf8');
        if (r.timed_out || r.code !== 0)
          throw Error(
            decode(r.stderr).slice(0, 512) || 'Could not read repository',
          );
        const out = decode(r.stdout);
        if (p.view === 'trees')
          return out
            .split('\0')
            .filter((l) => l.startsWith('worktree '))
            .map((l) => l.slice(9));
      };
      if (p.view === 'trees')
        return git(['worktree', 'list', '--porcelain', '-z']);
      if (p.view === 'addTree') {
        if (
          typeof p.branch !== 'string' ||
          !/^[a-zA-Z0-9_][a-zA-Z0-9._/-]{0,150}$/.test(p.branch) ||
          p.branch.includes('..') ||
          typeof p.path !== 'string' ||
          !/^(?:\/|[A-Za-z]:[\\/])/.test(p.path) ||
          /[\x00-\x1f]/.test(p.path)
        )
          throw Error('Enter a branch and absolute folder path');
        await git(['worktree', 'add', '-b', p.branch, '--', p.path, 'HEAD']);
        return p.path;
      }
    }

    const terminal = address(p.terminal);
    if (action === 'peek') {
      const r = await this.rpc('terminal.read', { terminal, lines: 0 });
      return r.text.slice(-24000);
    }
    if (action === 'attach') {
      if (
        !size(p.cols) ||
        !size(p.rows) ||
        typeof p.id !== 'string' ||
        !/^[-a-z0-9]{1,60}$/.test(p.id) ||
        this.views.has(p.id) ||
        this.views.size >= 8
      )
        throw Error('Invalid viewer');
      this.views.set(p.id, 0);
      try {
        await this.rpc(
          'terminal.attach',
          { terminal, cols: p.cols, rows: p.rows, history: 3000, display: {} },
          p.id,
        );
      } catch (e) {
        this.views.delete(p.id);
        throw e;
      }
      return;
    }
    if (action === 'label') {
      if (
        !['herdr.pinned', 'herdr.seen', 'kanivet.title'].includes(p.key) ||
        typeof p.value !== 'string' ||
        p.value.length > 200
      )
        throw Error('Invalid label');
      await this.rpc('terminal.label', {
        terminal,
        labels: { [p.key]: p.value },
      });
      return;
    }
    if (action === 'keep') {
      await this.rpc('terminal.keep', { terminal, keep: !!p.keep });
      return;
    }
    if (action === 'kill' || action === 'idle' || action === 'closeIdle') {
      // A confirmation can outlive a session or a move to another space.
      if (!Number.isSafeInteger(p.created) || !p.space)
        throw Error('Missing session identity');
      const current = await this.rpc('terminal.get', { terminal });
      if (current.address !== terminal || current.created_ms !== p.created ||
          summary(current).space !== p.space || current.state !== 'live')
        throw Error('Session changed. Check the tab and try again.');
      if (action !== 'kill') {
        const idle = await this.idleShell(current);
        if (!idle || action === 'idle') return idle;
      }
      const result = await this.rpc('terminal.kill', { terminal });
      if (result.state !== 'finished') throw Error('The session is still running.');
      return true;
    }
    throw Error('Unsupported Herdr operation');
  }
  input(id, action, v) {
    const ch = this.views.get(id);
    if (action === 'detach') {
      this.views.delete(id);
      if (ch) {
        this.channels.delete(ch);
        this.write(ch, CLOSE, Buffer.alloc(0));
      }
      return;
    }
    if (!ch) return;
    if (action === 'input' && typeof v === 'string' && v.length <= 1024 * 1024)
      this.write(ch, DATA, Buffer.from(v));
    // Legacy xterm mouse reports carry raw bytes, including values above 127.
    if (action === 'binary' && typeof v === 'string' && v.length <= 1024 * 1024)
      this.write(ch, DATA, Buffer.from(v, 'latin1'));
    if (action === 'credit' && Number.isInteger(v) && v > 0 && v <= MAX) {
      const b = Buffer.alloc(4);
      b.writeUInt32LE(v);
      this.write(ch, CREDIT, b);
    }
    if (action === 'focus') this.write(ch, FOCUS, Buffer.from([v ? 1 : 0]));
    if (action === 'resize' && size(v?.cols) && size(v?.rows)) {
      const b = Buffer.alloc(4);
      b.writeUInt16LE(v.cols);
      b.writeUInt16LE(v.rows, 2);
      this.write(ch, RESIZE, b);
    }
  }
}
function registerHerdr(ipcMain, getWindow, url) {
  let core, owner;
  function allowed(e) {
    const win = getWindow();
    if (
      !win ||
      win.isDestroyed() ||
      e.sender !== win.webContents ||
      !e.senderFrame ||
      e.senderFrame !== e.sender.mainFrame
    )
      return false;
    const actual = new URL(e.senderFrame.url),
      expected = new URL(url());
    return (
      actual.protocol === expected.protocol &&
      actual.host === expected.host &&
      actual.pathname === expected.pathname
    );
  }
  ipcMain.handle('herdr:request', (e, action, p) => {
    if (!allowed(e)) throw Error('Untrusted Herdr request');
    if (owner !== e.sender) {
      owner = e.sender;
      const wc = owner;
      core = new Core((...args) => {
        if (!wc.isDestroyed()) wc.send('herdr:stream', ...args);
      });
      const connection = core;
      wc.on('did-start-loading', () => connection.close());
      wc.once('destroyed', () => connection.close());
    }
    return core.request(action, p);
  });
  ipcMain.on('herdr:input', (e, ...args) => {
    if (allowed(e) && owner === e.sender) core?.input(...args);
  });
}
module.exports = { executable, Core, frame, summary, registerHerdr, recoverySocket, socketTooLong };
