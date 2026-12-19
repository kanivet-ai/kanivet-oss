// GitHub CLI owns browser authentication and its credential store. Isolate
// Kanivet sign-ins from the user's default CLI account and Git configuration.
const { execFile, spawn } = require('node:child_process');
const { promisify } = require('node:util');
const path = require('node:path');
const os = require('node:os');
const { review, validPath } = require('./review');

function options(profile) {
  const env = {
    ...process.env,
    GH_PROMPT_DISABLED: '1',
    GH_NO_UPDATE_NOTIFIER: '1',
    GH_HOST: 'github.com',
  };
  delete env.GH_TOKEN;
  delete env.GITHUB_TOKEN;
  if (profile === 'kanivet')
    env.GH_CONFIG_DIR = path.join(
      require('electron').app.getPath('userData'),
      'github-cli',
    );
  env.PATH = [
    env.PATH,
    '/opt/homebrew/bin',
    '/usr/local/bin',
    path.join(os.homedir(), '.local', 'bin'),
  ]
    .filter(Boolean)
    .join(path.delimiter);
  return { env, cwd: os.homedir(), windowsHide: true };
}
async function run(profile, args) {
  try {
    const { stdout } = await promisify(execFile)('gh', args, {
      ...options(profile),
      timeout: 20000,
      maxBuffer: 12 * 1024 * 1024,
    });
    return stdout.trim();
  } catch (e) {
    if (e.code === 'ENOENT')
      throw Error('Install GitHub CLI (gh) to sign in, then refresh.');
    if (e.killed) throw Error('GitHub timed out. Refresh to retry.');
    if (e.code === 'ERR_CHILD_PROCESS_STDIO_MAXBUFFER')
      throw Error('GitHub response is too large to preview.');
    if (args[0] === 'auth') return '';
    throw Error(
      'GitHub could not load this review. Check your account and repository access, then refresh.',
    );
  }
}
function account(profile) {
  return run(profile, [
    'auth',
    'status',
    '--hostname',
    'github.com',
    '--active',
    '--json',
    'hosts',
    '--jq',
    '.hosts["github.com"][] | select(.state=="success") | .login',
  ]);
}
let pending;
function login() {
  if (pending) return { code: pending.code };
  return new Promise((resolve, reject) => {
    const child = spawn(
      'gh',
      [
        'auth',
        'login',
        '--hostname',
        'github.com',
        '--web',
        '--git-protocol',
        'ssh',
        '--skip-ssh-key',
      ],
      {
        ...options('kanivet'),
        stdio: ['ignore', 'pipe', 'pipe'],
        timeout: 600000,
      },
    );
    const job = { child, code: '' };
    pending = job;
    let tail = '';
    function receive(chunk) {
      tail = (tail + chunk).slice(-2000);
      const code = tail.match(/\b[A-Z0-9]{4}-[A-Z0-9]{4}\b/);
      if (code) {
        job.code = code[0];
        resolve({ code: job.code });
      }
    }
    child.stderr.on('data', receive);
    child.stdout.on('data', receive);
    function done(exit) {
      if (pending === job) pending = undefined;
      if (exit === 0) resolve({ code: '' });
      else
        reject(
          Error(
            'GitHub sign-in did not finish. Check GitHub CLI and try again.',
          ),
        );
    }
    child.once('error', () => done(-1));
    child.once('close', done);
  });
}

function apiFor(profile, repo) {
  return async (endpoint) =>
    JSON.parse(
      await run(profile, [
        'api',
        '--hostname',
        'github.com',
        '--method',
        'GET',
        'repos/' + repo + '/' + endpoint,
      ]),
    );
}
async function pullReview(api, p) {
  if (p.view === 'pulls') {
    const rows = await api('pulls?state=open&per_page=50');
    return rows.map((r) => ({
      id: r.number,
      title: r.title,
      author: r.user.login,
      date: r.updated_at.slice(0, 10),
      draft: r.draft,
      head: r.head.ref,
      base: r.base.ref,
    }));
  }
  if (!Number.isSafeInteger(p.number) || p.number < 1)
    throw Error('Invalid pull request');
  const route = 'pulls/' + p.number;
  if (p.view === 'pull') {
    const pr = await api(route);
    const files = [];
    const pageCount = Math.min(30, Math.ceil(pr.changed_files / 100));
    for (let page = 1; page <= pageCount; page++) {
      const rows = await api(route + '/files?per_page=100&page=' + page);
      for (const row of rows)
        files.push({
          file: row.filename,
          previous: row.previous_filename,
          status:
            { added: 'A', removed: 'D', renamed: 'R', modified: 'M' }[
              row.status
            ] || 'M',
          group: 'pull',
          additions: row.additions,
          deletions: row.deletions,
        });
    }
    const compare = await api(
      'compare/' + pr.base.sha + '...' + pr.head.sha + '?per_page=1',
    );
    return {
      files,
      base: compare.merge_base_commit.sha,
      head: pr.head.sha,
      total: pr.changed_files,
    };
  }
  if (
    p.view !== 'diff' ||
    ![p.base, p.head].every(
      (id) => typeof id === 'string' && /^[a-f0-9]{40}$/.test(id),
    ) ||
    !validPath(p.file) ||
    (p.previous !== undefined && !validPath(p.previous))
  )
    throw Error('Invalid GitHub comparison');
  async function content(file, id) {
    const result = await api(
      'contents/' +
        file.split('/').map(encodeURIComponent).join('/') +
        '?ref=' +
        id,
    );
    if (
      result.type !== 'file' ||
      result.encoding !== 'base64' ||
      result.size > 750000
    )
      return null;
    const bytes = Buffer.from(result.content, 'base64');
    return bytes.includes(0) ? null : bytes.toString('utf8');
  }
  const [original, modified] = await Promise.all([
    p.status === 'A' ? '' : content(p.previous || p.file, p.base),
    p.status === 'D' ? '' : content(p.file, p.head),
  ]);
  if (original === null || modified === null)
    return {
      notice:
        'Binary or large file. Open the pull request on GitHub to inspect it.',
    };
  return { original, modified };
}

async function github(core, p) {
  if (p.view === 'login') return login();
  if (p.view === 'cancel') {
    pending?.child.kill();
    return;
  }
  if (p.view === 'accounts') {
    if (pending) return { code: pending.code, pending: true };
    const [kanivet, system] = await Promise.all([
      account('kanivet'),
      account('system'),
    ]);
    return { kanivet, system };
  }
  if (
    !['kanivet', 'system'].includes(p.profile) ||
    !p.login ||
    (await account(p.profile)) !== p.login
  )
    throw Error('GitHub account changed. Select your account again.');
  const repo = await review(core, {
    cwd: p.cwd,
    machine: p.machine,
    view: 'origin',
  });
  if (repo !== p.repo)
    throw Error('Repository changed. Select the repository again.');
  return pullReview(apiFor(p.profile, repo), p);
}
module.exports = { github, pullReview };
