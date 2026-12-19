const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const { spawnSync, execFileSync } = require('node:child_process');
const { Core } = require('./herdr');
const { pullReview } = require('./reviewGithub');

test('review compares the index, checkout, untracked files and commits without modifying them', async (t) => {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), 'kanivet-review-'));
  t.after(() => fs.rmSync(root, { recursive: true, force: true }));
  const git = (...args) =>
    execFileSync('git', args, { cwd: root, encoding: 'utf8' });
  const write = (name, body) => fs.writeFileSync(path.join(root, name), body);
  git('init', '-q', '-b', 'main');
  git('remote', 'add', 'origin', 'git@github.com:demo/project.git');
  fs.mkdirSync(path.join(root, 'src'));
  const file = 'src/with [space].ts';
  write(file, 'old\nline');
  write('deleted', 'gone\n');
  git('add', '.');
  git(
    '-c',
    'user.name=Test',
    '-c',
    'user.email=test@example.invalid',
    '-c',
    'commit.gpgsign=false',
    '-c',
    'core.hooksPath=/dev/null',
    'commit',
    '-qm',
    'Initial files',
  );
  write(file, 'staged\nline');
  git('add', file);
  write(file, 'work\nline\n');
  fs.unlinkSync(path.join(root, 'deleted'));
  write('notes.md', 'untracked\n');
  write('bin', Buffer.from([1, 0, 2]));
  const before = git('status', '--porcelain');
  const core = new Core(() => {});
  core.rpc = async (method, { argv, cwd, on }) => {
    assert.equal(method, 'machine.exec');
    assert.ok(on === null || on === 'test-machine');
    const r = spawnSync(argv[0], argv.slice(1), { cwd });
    return {
      code: r.status,
      stdout: r.stdout.toString('base64'),
      stderr: r.stderr.toString('base64'),
    };
  };
  const read = (view, fields = {}) =>
    core.request('review', {
      cwd: path.join(root, 'src'),
      machine: 'test-machine',
      view,
      ...fields,
    });
  assert.equal(await read('origin'), 'demo/project');
  const { branch, files } = await read('working');
  assert.equal(branch, 'main');
  assert.deepEqual(
    files.filter((f) => f.file === file).map((f) => f.group),
    ['staged', 'working'],
  );
  const diff = (group, f = file) => read('diff', { file: f, group });
  assert.deepEqual(await diff('staged'), {
    original: 'old\nline',
    modified: 'staged\nline',
    deletions: 1,
    additions: 1,
  });
  assert.deepEqual(await diff('working'), {
    original: 'staged\nline',
    modified: 'work\nline\n',
    deletions: 2,
    additions: 2,
  });
  assert.equal((await diff('working', 'deleted')).original, 'gone\n');
  assert.equal((await diff('untracked', 'notes.md')).modified, 'untracked\n');
  assert.equal((await diff('untracked', 'bin')).notice, 'Binary file');
  const [{ id: commit, title }] = await read('history');
  assert.equal(title, 'Initial files');
  assert.equal((await read('commit', { commit })).files.length, 2);
  assert.equal(
    (await read('diff', { file, commit, group: 'commit' })).modified,
    'old\nline',
  );
  await assert.rejects(read('commit', { commit: '--all' }), /Invalid commit/);
  for (const name of [
    '../foo',
    '/etc/passwd',
    'src/../../.git/config',
    'C:\\test',
    '.git/config',
    file,
  ]) {
    await assert.rejects(diff('untracked', name));
  }
  assert.equal(git('status', '--porcelain'), before);
  write('.gitignore', 'private.txt\n');
  write('private.txt', 'hidden');
  fs.symlinkSync('private.txt', path.join(root, 'link'));
  write('pixel.png', Buffer.from('89504e470d0a1a0a', 'hex'));
  write('large', Buffer.alloc(1500001, 65));
  write('empty', '');
  const list = await read('files');
  assert.ok(list.files.includes(file) && list.files.includes('notes.md'));
  assert.ok(
    !list.files.includes('deleted') && !list.files.includes('private.txt'),
  );
  assert.equal(list.changes[file], 'M');
  assert.equal(list.changes['notes.md'], '?');
  for (const machine of ['', 'test-machine']) {
    const preview = (file) => read('file', { file, machine });
    assert.equal((await preview(file)).text, 'work\nline\n');
    assert.equal((await preview('notes.md')).text, 'untracked\n');
    assert.equal((await preview('empty')).text, '');
    assert.match((await preview('bin')).notice, /Binary file/);
    for (const name of [
      'private.txt',
      '../secret',
      '.git/config',
      'src',
      '*',
      '/tmp/foo',
    ])
      await assert.rejects(preview(name));
  }
  const local = (file) => read('file', { file, machine: '' });
  assert.match((await local('link')).notice, /regular files/);
  assert.match((await local('pixel.png')).image, /^data:image\/png;base64,/);
  assert.match((await local('large')).notice, /too large/);
});

test('GitHub compares the merge base to the PR head, including renames and pagination', async () => {
  const base = '1'.repeat(40),
    head = '2'.repeat(40),
    ancestor = '3'.repeat(40);
  const api = async (route) => {
    if (route === 'pulls/7')
      return { base: { sha: base }, head: { sha: head }, changed_files: 101 };
    if (route === 'pulls/7/files?per_page=100&page=1')
      return [
        { filename: 'a #.ts', previous_filename: 'b.ts', status: 'renamed' },
      ];
    if (route === 'pulls/7/files?per_page=100&page=2')
      return [{ filename: 'removed', status: 'removed' }];
    if (route === 'compare/' + base + '...' + head + '?per_page=1')
      return { merge_base_commit: { sha: ancestor } };
    const values = {
      ['contents/b.ts?ref=' + ancestor]: 'old',
      ['contents/a%20%23.ts?ref=' + head]: 'new',
      ['contents/removed?ref=' + ancestor]: 'gone',
    };
    assert.ok(route in values, route);
    return {
      type: 'file',
      encoding: 'base64',
      content: Buffer.from(values[route]).toString('base64'),
    };
  };
  const r = await pullReview(api, { view: 'pull', number: 7 });
  const read = (f) =>
    pullReview(api, {
      view: 'diff',
      number: 7,
      base: r.base,
      head: r.head,
      ...f,
    });
  assert.deepEqual(await read(r.files[0]), {
    original: 'old',
    modified: 'new',
  });
  assert.deepEqual(await read(r.files[1]), { original: 'gone', modified: '' });
  await assert.rejects(read({ file: '../secret' }));
  await assert.rejects(pullReview(api, { view: 'pull', number: '1/files' }));
});

test(
  'browser login is isolated, cancellable, and exposes only the device code',
  { skip: process.platform === 'win32' },
  async (t) => {
    const Module = require('node:module');
    const root = fs.mkdtempSync(path.join(os.tmpdir(), 'kanivet-gh-'));
    const load = Module._load;
    const previous = process.env.PATH;
    t.after(() => {
      Module._load = load;
      process.env.PATH = previous;
      fs.rmSync(root, { recursive: true, force: true });
    });
    Module._load = function (name, ...args) {
      if (name === 'electron') return { app: { getPath: () => root } };
      return load.call(this, name, ...args);
    };
    fs.writeFileSync(
      path.join(root, 'gh'),
      `#!/bin/sh
if [ "$1 $2" = "auth login" ]; then
  [ "$GH_CONFIG_DIR" = "$PWD_FOR_TEST/github-cli" ] || exit 7
  echo "First copy your one-time code: ABCD-1234" >&2
  echo "other private information" >&2
  exec sleep 4
elif [ "$1 $2" = "auth status" ]; then
  if [ "$GH_CONFIG_DIR" = "$PWD_FOR_TEST/github-cli" ]; then echo demo; else echo other; fi
else
  exit 9
fi
`.replaceAll('$PWD_FOR_TEST', root),
      { mode: 0o700 },
    );
    process.env.PATH = root + path.delimiter + previous;
    const core = new Core(() => {});
    const read = (view, fields = {}) =>
      core.request('github', { view, ...fields });
    assert.deepEqual(await read('accounts'), {
      kanivet: 'demo',
      system: 'other',
    });
    await assert.rejects(
      read('pulls', { profile: 'system', login: 'demo' }),
      /account changed/,
    );
    try {
      assert.deepEqual(await read('login'), { code: 'ABCD-1234' });
      assert.deepEqual(await read('accounts'), {
        code: 'ABCD-1234',
        pending: true,
      });
    } finally {
      await read('cancel');
    }
    await new Promise((resolve) => setTimeout(resolve, 100));
    assert.equal((await read('accounts')).pending, undefined);
  },
);
