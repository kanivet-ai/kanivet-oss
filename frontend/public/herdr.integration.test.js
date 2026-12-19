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
    core.input('demo', 'detach');
    core.close();
    command('server', 'restart');
    core = connect();
    const [restored] = (await core.request('list')).terminals;
    assert.equal(restored.id, session.id);
    assert.equal(restored.space, 'demo');
    assert.equal(restored.created, session.created);
    text = '';
    await attach();
    for (let i = 0; i < 100 && !text.includes('kanivet-verified'); i++)
      await delay(60);
    assert.match(text, /kanivet-verified/);
  }
}
