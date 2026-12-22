const test = require('node:test');
const assert = require('node:assert/strict');
const os = require('node:os');
const { Core, summary, frame, registerHerdr, recoverySocket, socketTooLong } = require('./herdr');
const { launch } = require('./herdrShell');

test('desktop agents use the core identity, space and shared labels, not the foreground binary name', () => {
  const t = summary({
    address: 'lab/t2',
    foreground: { name: '2.1.352', cwd: '/work' },
    status: { app: 'claude-code', state: 'blocked' },
    labels: {
      'herdr.space': 'sp1',
      where: 'Lab / 1',
      'herdr.seen': '2',
      'herdr.pinned': '1',
    },
    turn: 3,
  });
  assert.equal(t.program, 'claude');
  assert.equal(t.status, 'blocked');
  assert.equal(t.spaceName, 'Lab');
  assert.equal(t.space, 'sp1');
  assert.equal(t.machine, 'lab');
  assert.equal(t.pinned, true);
  assert.equal(t.seen, 2);
  assert.equal(t.cwd, '/work');
  assert.equal(
    summary({ address: 't4', argv: ['zsh'], state: 'live' }).program,
    'shell',
  );
});
function fake() {
  const sent = [],
    events = [];
  const core = new Core((...args) => events.push(args));
  core.child = { stdin: { write: (v) => sent.push(v) }, kill() {} };
  core.buf = Buffer.alloc(0);
  return { core, sent, events };
}
const hello = Buffer.from('{"result":{"framed":true}}\n');
const reply = (id, channel) =>
  frame(0, 0, Buffer.from(JSON.stringify({ id, result: { channel } })));
test('fragmented handshake and early repaint, concurrent channels, credit and detach', async () => {
  const { core, sent, events } = fake();
  const params = { cols: 80, rows: 30, terminal: 't1', id: 'a' };
  const a = core.request('attach', params);
  const b = core.request('attach', { ...params, id: 'b', terminal: 'lab/t2' });
  const stream = Buffer.concat([
    hello,
    frame(7, 0, Buffer.from('early')),
    reply(2, 8),
    reply(1, 7),
    frame(8, 0, Buffer.from('later')),
  ]);
  for (const byte of stream) core.receive(Buffer.from([byte]));
  await Promise.all([a, b]);
  assert.deepEqual(
    events
      .filter((e) => e[1] === 'data')
      .map(([id, , v]) => [id, v.toString()]),
    [
      ['a', 'early'],
      ['b', 'later'],
    ],
  );
  core.input('a', 'credit', 5);
  assert.deepEqual(sent.at(-1), frame(7, 1, Buffer.from([5, 0, 0, 0])));
  core.input('b', 'resize', { cols: 90, rows: 22 });
  assert.deepEqual(sent.at(-1), frame(8, 3, Buffer.from([90, 0, 22, 0])));
  core.input('a', 'detach');
  core.input('a', 'input', 'should not be sent');
  assert.deepEqual(sent.at(-1), frame(7, 2, Buffer.alloc(0)));
  core.input('b', 'binary', '\x1b[M\x60\xe9\x27');
  assert.deepEqual(sent.at(-1), frame(8, 0, Buffer.from([27, 91, 77, 96, 233, 39])));
  core.input('b', 'input', 'é');
  assert.deepEqual(sent.at(-1), frame(8, 0, Buffer.from('é')));
  core.close();
});
test('unmount before attach response never leaves an attached viewer', async () => {
  const { core, sent, events } = fake();
  const attaching = core.request('attach', {
    id: 'left',
    terminal: 't1',
    cols: 80,
    rows: 30,
  });
  core.input('left', 'detach');
  core.receive(Buffer.concat([hello, reply(1, 99)]));
  await attaching;
  assert.equal(events.length, 0);
  assert.deepEqual(sent.at(-1), frame(99, 2, Buffer.alloc(0)));
  core.close();
});
test('reject invalid operations and frame sources before connecting', async () => {
  const c = new Core(() => {});
  await assert.rejects(
    c.request('run', { program: 'sh -c something' }),
    /Unknown program/,
  );
  await assert.rejects(
    c.request('attach', { terminal: 't1', cols: -1 }),
    /Invalid viewer/,
  );
  await assert.rejects(
    c.request('repo', { view: 'show', file: '../secret' }),
    /Invalid repository view/,
  );
  await assert.rejects(
    c.request('label', { terminal: 't1', key: 'herdr.space', value: 'zap' }),
    /Invalid label/,
  );
  assert.ok(!c.child);
  let request;
  const wc = { mainFrame: { url: 'file:///tmp/other.html' } };
  registerHerdr(
    {
      handle(_, fn) {
        request = fn;
      },
      on() {},
    },
    () => ({ isDestroyed: () => false, webContents: wc }),
    () => 'file:///app/index.html',
  );
  assert.throws(
    () => request({ sender: wc, senderFrame: wc.mainFrame }, 'list'),
    /Untrusted/,
  );
  assert.throws(
    () =>
      request(
        { sender: wc, senderFrame: { url: 'file:///app/index.html' } },
        'list',
      ),
    /Untrusted/,
  );
});
test('launch maps only catalog argv and enables recovery without inheriting parent', async () => {
  const c = new Core(() => {});
  c.rpc = async (method, p) => {
    assert.equal(method, 'terminal.run');
    assert.deepEqual(p.argv, launch(['codex', '--no-daemon']));
    assert.equal(p.keep, true);
    assert.equal(p.no_parent, true);
    assert.equal(p.on, 'dev');
    assert.equal(p.labels['kanivet.space'], 'a');
    assert.equal(p.labels['herdr.space'], 'a');
    assert.match(p.labels['herdr.tab'], /^tb[0-9a-f]{32}$/);
    assert.equal(p.cwd, '/a b');
    return { address: 'dev/t7', labels: p.labels };
  };
  assert.equal(
    (
      await c.request('run', {
        program: 'codex',
        space: 'a',
        name: 'A',
        machine: 'dev',
        cwd: '/a b',
      })
    ).id,
    'dev/t7',
  );
});

test('a terminal without a folder opens in the local home only', async () => {
  const c = new Core(() => {});
  const seen = [];
  c.rpc = async (_, p) => {
    seen.push(p.cwd);
    return { address: 't7', labels: p.labels };
  };
  const p = { program: 'shell', space: 'a', name: 'A', cwd: '' };
  await c.request('run', { ...p, machine: '' });
  await c.request('run', { ...p, machine: 'dev' });
  assert.deepEqual(seen, [os.homedir(), null]);
});

test('an agent starts directly on a machine without sh, but other failures are not retried', async () => {
  const c = new Core(() => {});
  const seen = [];
  let error = 'cannot start "sh": program not found';
  c.rpc = async (_, p) => {
    seen.push(p.argv);
    if (p.argv[0] === 'sh') throw Error(error);
    return { address: 'win/t7', labels: p.labels };
  };
  const p = { program: 'claude', space: 'a', name: 'A', machine: 'win', cwd: '' };
  await c.request('run', p);
  assert.deepEqual(seen, [launch(['claude']), ['claude']]);
  error = 'the holder did not answer';
  await assert.rejects(c.request('run', p), /holder/);
  assert.equal(seen.length, 3);
});

test('agent checks fall back to the Core PATH when the profile fails', async () => {
  const c = new Core(() => {});
  const replies = [];
  c.rpc = async () => replies.shift();
  const reply = (text, extra) => ({
    code: 0, stdout: Buffer.from(text).toString('base64'), ...extra,
  });
  replies.push(reply('hi kanivet-has:claude\n\nkanivet-check-complete\n'));
  assert.deepEqual(await c.request('installed'), ['claude']);
  replies.push(reply('', { timed_out: true }), reply('codex\n'));
  assert.deepEqual(await c.request('installed'), ['codex']);
  replies.push(reply('', { code: 1 }), reply('', { code: 1 }));
  await assert.rejects(c.request('installed'), /Could not check/);
});

test('a session with recovery disabled is not auto-adopted by Herdr', async () => {
  const c = new Core(() => {});
  c.rpc = async (_, p) => {
    assert.equal(p.keep, false);
    assert.equal(p.labels['herdr.space'], undefined);
    assert.equal(p.labels['herdr.tab'], undefined);
    return { address: 't7', labels: p.labels };
  };
  const t = await c.request('run', {
    program: 'shell', space: 'a', name: 'A', machine: '', cwd: '', keep: false,
  });
  assert.equal(t.space, 'a');
});

test('closing a tab checks for a concurrent move in Herdr before killing it', async () => {
  const c = new Core(() => {});
  c.rpc = async (method) => {
    assert.equal(method, 'terminal.get');
    return {
      state: 'live', address: 't1', created_ms: 123,
      labels: { 'kanivet.space': 'a', 'herdr.space': 'b' },
    };
  };
  await assert.rejects(c.request('kill', { terminal: 't1', space: 'a', created: 123 }), /changed/);
});

test('bursts preserve byte order and never coalesce across viewers or close', () => {
  const { core, events } = fake();
  core.receive(hello);
  core.channels.set(1, 'left');
  core.channels.set(2, 'right');
  const data = (id, text) => frame(id, 0, Buffer.from(text));
  core.receive(
    Buffer.concat([
      data(1, 'a'),
      data(1, 'b'),
      data(2, 'c'),
      data(1, 'd'),
      frame(1, 2, Buffer.alloc(0)),
    ]),
  );
  assert.deepEqual(
    events.map(([id, event, payload]) => [
      id,
      event === 'closed' ? event : payload.toString(),
    ]),
    [
      ['left', 'ab'],
      ['right', 'c'],
      ['left', 'd'],
      ['left', 'closed'],
    ],
  );
});

test('fragmented payload completed alongside a second frame is delivered exactly once', () => {
  const { core, events } = fake();
  core.receive(hello);
  core.channels.set(1, 'left');
  const payload = Buffer.alloc(102400, 7);
  const packet = frame(1, 0, payload);
  core.receive(packet.subarray(0, 100));
  core.receive(packet.subarray(100, 300));
  core.receive(
    Buffer.concat([packet.subarray(300), frame(1, 0, Buffer.from('tail'))]),
  );
  assert.deepEqual(
    events.map((e) => e[2]),
    [payload, Buffer.from('tail')],
  );
});

test('temporary screenshots are privately staged with a generated name', async () => {
  const fs = require('node:fs/promises');
  const path = require('node:path');
  const core = new Core(() => {});
  await assert.rejects(core.request('stageScreenshot', { bytes: Buffer.from('text') }), /PNG/);
  const bytes = Buffer.from('89504e470d0a1a0a0000000d', 'hex');
  const saved = await core.request('stageScreenshot', { bytes });
  try {
    assert.equal(path.basename(saved), 'screenshot.png');
    assert.deepEqual(await fs.readFile(saved), bytes);
    if (process.platform !== 'win32') assert.equal((await fs.stat(saved)).mode & 0o077, 0);
  } finally {
    await fs.unlink(saved);
    await fs.rmdir(path.dirname(saved));
  }
});

test('only the Core socket-length diagnostic qualifies for recovery', () => {
  const message = 'the socket path for session "default" is too long here (124 bytes; this system allows 103)';
  const diagnostic = (kind, message) => JSON.stringify({ error: { kind, message } });
  assert.equal(socketTooLong(diagnostic('usage', message) + '\n'), true);
  assert.equal(socketTooLong(diagnostic('unavailable', message)), false);
  assert.equal(socketTooLong(diagnostic('usage', 'unknown config key')), false);
  assert.equal(socketTooLong(message), false);
  assert.equal(socketTooLong(''), false);
});

test('recovery sockets are private, stable and scoped to Core state and session', {
  skip: process.platform === 'win32',
}, (t) => {
  const fs = require('node:fs');
  const path = require('node:path');
  const root = fs.mkdtempSync('/tmp/kv-test-');
  const dirs = new Set([root]);
  t.after(() => {
    for (const dir of dirs) fs.rmdirSync(dir);
  });
  const locate = (state, session) => {
    const socket = recoverySocket({ XDG_STATE_HOME: state, HC_SESSION: session });
    dirs.add(path.dirname(socket));
    return socket;
  };
  const state = root + '/長'.repeat(80);
  const socket = locate(state);
  const dir = path.dirname(socket);
  assert.equal(socket, locate(state, ' default '));
  assert.notEqual(socket, locate(state, 'work'));
  assert.notEqual(socket, locate(root));
  assert.ok(Buffer.byteLength(socket.replace(/\.sock$/, '.holder.12345678.sock')) <= 103);
  assert.equal(fs.statSync(dir).mode & 0o777, 0o700);
  fs.chmodSync(dir, 0o755);
  assert.throws(() => locate(state), /Unsafe/);
  fs.rmdirSync(dir);
  dirs.delete(dir);
  fs.symlinkSync(root, dir);
  try {
    assert.throws(() => locate(state), /Unsafe/);
  } finally {
    fs.unlinkSync(dir);
  }
});

test('silent close requires a sleeping interactive shell with no jobs', async () => {
  const c = new Core(() => {});
  const shell = {
    address: 't1', created_ms: 123, state: 'live', pid: 82,
    argv: ['/bin/zsh', '-l'], foreground: {pid: 82, name: 'zsh'},
  };
  const id = {terminal:'t1', created:123, space:'local'};
  let current = shell;
  const prompt = '82 1 82 82 Ss+ /bin/zsh\n';
  let table = prompt;
  let kills = 0;
  c.rpc = async method => {
    if (method === 'terminal.get') return current;
    if (method === 'machine.exec') return {
      code: 0, stdout: Buffer.from(table).toString('base64'),
    };
    assert.equal(method, 'terminal.kill');
    kills++;
    return {state:'finished'};
  };
  for (const change of [
    {argv:['zsh','-c','sleep 10']}, {status:{app:'codex',state:'idle'}},
    {foreground:{pid:101,name:'vim'}}, {full_screen:true}, {pid:null},
  ]) {
    current={...shell,...change};
    assert.equal(await c.request('closeIdle',id),false);
  }
  current=shell;
  for (const processes of [
    '', '82 1 82 99 S zsh', '82 1 82 82 R+ zsh', '82 1 82 82 S+ vim',
    prompt+'103 82 103 82 T sleep', prompt+'104 82 104 82 S sleep',
  ]) {
    table=processes;
    assert.equal(await c.request('closeIdle',id),false);
  }
  table=prompt;
  assert.equal(await c.request('idle',id),true);
  assert.equal(kills,0);
  assert.equal(await c.request('closeIdle',id),true);
  assert.equal(kills,1);
});

test('missing agent reports never become completion states', () => {
  const t = summary({ address: 't4', state: 'live', argv: ['codex'] });
  assert.equal(t.status, '');
  assert.equal(t.inSpace, false);
  for (const label of ['herdr.space', 'kanivet.space']) {
    const linked = summary({address:'t4', labels: { [label]: 'a' }, status: 'working'});
    assert.equal(linked.inSpace, true);
    assert.equal(linked.status, 'working');
  }
});

test('only an audible running Herdr window owns the chimes for its tabs', {
  skip: process.platform === 'win32',
}, async (t) => {
  const { herdrSoundOwners } = require('./herdrSounds');
  const net = require('node:net');
  const fs = require('node:fs/promises');
  const path = require('node:path');
  const dir = await fs.mkdtemp(path.join(require('node:os').tmpdir(), 'kv-chime-'));
  t.after(() => fs.rm(dir, {recursive:true,force:true}));
  const settings = path.join(dir,'settings.json');
  const read = () => herdrSoundOwners(dir);
  assert.deepEqual(await read(), []);
  let response = JSON.stringify({spaces:[{ tabs:[{terminals:[
    {terminal:'t1', sub_agents:['t2']}, {terminal:'remote/t5'}
  ]}]}]});
  const server = net.createServer((socket) => {
    socket.once('data', data => {
      assert.deepEqual(JSON.parse(data),{ls:true});
      socket.write(response.slice(0,5));
      setImmediate(()=>socket.end(response.slice(5)+'\n'));
    });
  });
  await new Promise((resolve,reject) => server.once('error',reject).listen(path.join(dir,'herdr-app.sock'),resolve));
  t.after(()=>server.close());
  assert.deepEqual(await read(), ['t1','remote/t5']);
  await fs.writeFile(settings,'{"sounds":{"enabled":false}}');
  assert.deepEqual(await read(), []);
  await fs.writeFile(settings,'{"sounds":{"enabled":true}}');
  assert.deepEqual(await read(), ['t1','remote/t5']);
  response = 'invalid';
  assert.deepEqual(await read(), []);
});
