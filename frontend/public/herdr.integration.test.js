// Run explicitly with node --test public/herdr.integration.test.js.
// Use a private socket, home and server. Never operate on the desktop session.
const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const { execFileSync } = require('node:child_process');
const { Core, executable, recoverySocket } = require('./herdr');
const { setTimeout: delay } = require('node:timers/promises');
for (const longPath of [false, true]) {
  test(
    'real core recovers a shell across client and server restarts with ' +
      (longPath ? 'an oversized runtime path' : 'an explicit socket'),
    { skip: process.platform === 'win32', timeout: 30000 },
    exerciseRecovery,
  );

  async function exerciseRecovery(t) {
    const dir = fs.mkdtempSync('/tmp/kv-hc-');
    const previous = { ...process.env };
    const resources = process.env.KANIVET_TEST_RESOURCES;
    if (resources) process.resourcesPath = resources;
    const vars = {
      HOME: dir,
      ...(resources ? { PATH: '/usr/bin:/bin' } : {}),
      HC_SESSION: 'kvtest' + process.pid,
      HC_SOCKET: dir + '/hc.sock',
      XDG_CONFIG_HOME: dir,
      XDG_STATE_HOME: dir,
    };
    if (longPath) {
      // Core resolves the runtime path before creating a listener.
      vars.XDG_RUNTIME_DIR = dir + '/' + 'x'.repeat(110);
      delete vars.HC_SOCKET;
      delete process.env.HC_SOCKET;
    }
    Object.assign(process.env, vars);
    const binary = executable();
    if (resources) assert.equal(binary, path.join(resources, 'herdr-core', 'herdr-core'));
    const socket = longPath ? recoverySocket(vars) : vars.HC_SOCKET;
    const command = (...args) =>
      execFileSync(binary, args, {
        encoding: 'utf8', timeout: 5000,
        env: { ...process.env, HC_SOCKET: socket },
      });
    let text = '',
      core,
      session;
    const connect = () =>
      new Core((id, type, bytes) => {
        if (type === 'data') {
          text += bytes.toString();
          core.input(id, 'credit', bytes.length);
        }
      });
    t.after(() => {
      if (resources) delete process.resourcesPath;
      core?.close();
      try {
        if (session) command('kill', session.id);
      } finally {
        try {
          command('server', 'stop');
        } finally {
          for (const k of [...Object.keys(vars), 'HC_SOCKET']) {
            if (previous[k] === undefined) delete process.env[k];
            else process.env[k] = previous[k];
          }
          fs.rmSync(dir, { recursive: true, force: true });
          if (longPath) fs.rmSync(path.dirname(socket), { recursive: true, force: true });
        }
      }
    });
    core = connect();
    const lists = await Promise.all([core.request('list'), core.request('list')]);
    assert.ok(lists.every((r) => r.terminals.length === 0));
    assert.ok(fs.statSync(socket).isSocket());
    assert.equal(process.env.HC_SOCKET, vars.HC_SOCKET);
    session = await core.request('run', {
      space: 'demo',
      program: 'shell',
      cwd: dir,
      machine: '',
      name: 'Demo',
    });
    const attach = () =>
      core.request('attach', {
        id: 'demo',
        cols: 96,
        rows: 30,
        terminal: session.id,
      });
    await attach();
    core.input('demo', 'input', "printf 'kanivet-%s\\n' verified\r");
    for (let i = 0; i < 100 && !text.includes('kanivet-verified'); i++)
      await delay(60);
    assert.match(text, /kanivet-verified/);
    const cwd = dir + '/checkout';
    fs.mkdirSync(cwd);
    execFileSync('git', ['init', '-q', cwd]);
    fs.writeFileSync(cwd + '/review.txt', 'local edit\n');
    const { files } = await core.request('review', { cwd, view: 'working' });
    assert.deepEqual(files, [{ file: 'review.txt', group: 'untracked', status: '?' }]);
    const listing = await core.request('review', { cwd, view: 'files' });
    assert.deepEqual(listing.files, ['review.txt']);
    const content = await core.request('review', { cwd, view: 'file', file: 'review.txt' });
    assert.equal(content.text, 'local edit\n');
    const preview = await core.request('review', { cwd, view: 'diff', ...files[0] });
    assert.equal(preview.modified, 'local edit\n');
    core.input('demo', 'detach');

    // Two identically named shells in the same space. A second client should
    // see only the confirmed target go away, even across a Core restart.
    const other = await core.request('run', {
      space: 'demo', program: 'shell', cwd: dir, machine: '', name: 'Demo',
    });
    const close = {
      terminal: other.id, created: other.created, space: other.space,
    };
    const observer = new Core(() => {});
    const ids = async () =>
      (await observer.request('list')).terminals.map((t) => t.id).sort();
    try {
      await assert.rejects(
        core.request('kill', { ...close, created: close.created + 1 }),
        /changed/,
      );
      await assert.rejects(
        core.request('kill', { ...close, space: 'other' }),
        /changed/,
      );
      assert.deepEqual(await ids(), [session.id, other.id].sort());
      const waitIdle = async () => {
        for (let i=0;i<60;i++) {
          if(await core.request('idle', close)) return;
          await delay(80);
        }
        assert.fail('Shell did not return to idle');
      };
      await waitIdle();
      await core.request('attach', {id:'jobs',terminal:other.id,cols:96,rows:30});
      for (const job of ['sleep 1', 'sleep 1 &']) {
        core.input('jobs', 'input', job+'\r');
        await delay(180);
        assert.equal(await core.request('closeIdle', close), false, job);
        assert.deepEqual(await ids(), [session.id, other.id].sort());
        await waitIdle();
      }
      assert.equal(await core.request('closeIdle',close),true);
      assert.deepEqual(await ids(), [session.id]);
    } finally {
      observer.close();
    }

    core.close();
    command('server', 'restart');
    core = connect();
    const live = (await core.request('list')).terminals;
    assert.equal(live.length, 1);
    const [restored] = live;
    assert.equal(restored.id, session.id);
    assert.equal(restored.space, 'demo');
    assert.equal(restored.created, session.created);
    const record = await core.rpc('terminal.get', { terminal: session.id });
    assert.equal(record.labels['herdr.space'], 'demo');
    assert.match(record.labels['herdr.tab'], /^tb[0-9a-f]{32}$/);
    text = '';
    await attach();
    for (let i = 0; i < 100 && !text.includes('kanivet-verified'); i++)
      await delay(60);
    assert.match(text, /kanivet-verified/);
  }
}
