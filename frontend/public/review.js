// Fixed, read-only Git operations. All paths are relative to the worktree root.
// Use Core for Git so remote sessions see their own checkout.
const shared = [
  '--no-ext-diff',
  '--no-textconv',
  '--ignore-submodules=all',
  '--no-color',
  '--no-renames',
];
const hash = /^[a-f0-9]{40}(?:[a-f0-9]{24})?$/;

function validPath(file) {
  return (
    typeof file === 'string' &&
    file &&
    !/^(?:[\\/]|[A-Za-z]:)/.test(file) &&
    !file.includes('\0') &&
    !file.split(/[\\/]/).some((s) => !s || s === '..' || s === '.')
  );
}

function parseStatus(out) {
  const [header, ...records] = out.split('\0');
  const files = [];
  for (const row of records) {
    if (!row) continue;
    const index = row[0],
      work = row[1],
      file = row.slice(3);
    if (['DD', 'AU', 'UD', 'UA', 'DU', 'AA', 'UU'].includes(row.slice(0, 2))) {
      files.push({ file, status: 'U', group: 'conflict' });
      continue;
    }
    if (index !== ' ' && index !== '?')
      files.push({ file, status: index, group: 'staged' });
    if (work !== ' ')
      files.push({
        file,
        status: work,
        group: work === '?' ? 'untracked' : 'working',
      });
  }
  return {
    branch: header
      .slice(3)
      .replace(/^(?:No commits yet on |Initial commit on )/, ''),
    files,
  };
}

// -U with the full context gives both sides without reading symlink targets,
// invoking an editor, or exposing a general file-read API to the renderer.
function sides(patch) {
  if (patch.length > 1500000)
    return { notice: 'This diff is too large to preview.' };
  const lines = patch.split('\n');
  const start = lines.findIndex((line) => line.startsWith('@@ '));
  if (start < 0) {
    if (lines.some((l) => l.startsWith('Binary files ')))
      return { notice: 'Binary file' };
    return {
      notice:
        lines
          .filter((l) => /^(old|new|deleted) (file )?mode /.test(l))
          .join(' → ') || 'No text changes',
    };
  }
  const left = [],
    right = [];
  let additions = 0,
    deletions = 0,
    prev;
  for (const line of lines.slice(start + 1)) {
    if (line.startsWith('\\')) {
      if (prev !== '+') left[left.length - 1] = left.at(-1).slice(0, -1);
      if (prev !== '-') right[right.length - 1] = right.at(-1).slice(0, -1);
      continue;
    }
    prev = line[0];
    const value = line.slice(1) + '\n';
    if (prev === '-' || prev === ' ') left.push(value);
    if (prev === '+' || prev === ' ') right.push(value);
    if (prev === '-') deletions++;
    if (prev === '+') additions++;
  }
  return {
    original: left.join(''),
    modified: right.join(''),
    additions,
    deletions,
  };
}

// Only preview ordinary files in the checkout. Never follow a symlink to
// a different file, including through a replaced parent directory.
async function localPreview(root, file) {
  const { promises: fs, constants } = require('node:fs');
  const path = require('node:path');
  const target = path.join(await fs.realpath(root), file);
  const info = await fs.lstat(target);
  if (!info.isFile() || (await fs.realpath(target)) !== target)
    return { notice: 'Only regular files can be previewed.' };
  const handle = await fs.open(
    target,
    constants.O_RDONLY |
      (constants.O_NOFOLLOW || 0) |
      (constants.O_NONBLOCK || 0),
  );
  try {
    const { size, dev, ino } = await handle.stat();
    if (dev !== info.dev || ino !== info.ino)
      throw Error('File changed. Refresh Files.');
    const large = { notice: 'This file is too large to preview.', size };
    if (size > 5 * 1024 * 1024) return large;
    const bytes = Buffer.alloc(size);
    let offset = 0;
    while (offset < size) {
      const { bytesRead } = await handle.read(
        bytes,
        offset,
        size - offset,
        offset,
      );
      if (!bytesRead) throw Error('File changed. Refresh Files.');
      offset += bytesRead;
    }
    const header = bytes.subarray(0, 12).toString('hex');
    const image = header.startsWith('89504e470d0a1a0a')
      ? 'png'
      : header.startsWith('ffd8ff')
        ? 'jpeg'
        : /^47494638(37|39)61/.test(header)
          ? 'gif'
          : /^52494646.{8}57454250/.test(header)
            ? 'webp'
            : '';
    if (image)
      return {
        image: 'data:image/' + image + ';base64,' + bytes.toString('base64'),
        size,
      };
    if (size > 1500000) return large;
    if (bytes.includes(0) || !require('node:buffer').isUtf8(bytes))
      return { notice: 'Binary file or unsupported encoding', size };
    return { text: bytes.toString('utf8'), size };
  } finally {
    await handle.close();
  }
}

async function review(core, p) {
  if (!p || typeof p.cwd !== 'string' || !p.cwd)
    throw Error('Select a project folder');
  let cwd = p.cwd;
  async function git(args, allowDifferent = false) {
    const r = await core.rpc('machine.exec', {
      cwd,
      on: p.machine || null,
      timeout: 8,
      argv: [
        'git',
        '--no-pager',
        '--no-optional-locks',
        '--literal-pathspecs',
        '-c',
        'core.fsmonitor=false',
        ...args,
      ],
    });
    if (r.timed_out) throw Error('Git timed out. Refresh to try again.');
    if (r.truncated) throw Error('Git output is too large to preview.');
    if (r.code !== 0 && !(allowDifferent && r.code === 1))
      throw Error(
        Buffer.from(r.stderr, 'base64').toString('utf8').trim().slice(0, 350) ||
          'Git could not read this checkout',
      );
    return Buffer.from(r.stdout, 'base64').toString('utf8');
  }
  cwd = (await git(['rev-parse', '--show-toplevel'])).replace(/\r?\n$/, '');
  async function fromDisk() {
    return sides(
      await git(
        [
          'diff',
          '--no-index',
          '--no-color',
          '--no-ext-diff',
          '--no-textconv',
          '-U1000000',
          '--',
          '/dev/null',
          p.file,
        ],
        true,
      ),
    );
  }
  if (p.view === 'file') {
    if (!validPath(p.file)) throw Error('Invalid review path');
    const paths = await git([
      'ls-files',
      '--cached',
      '--others',
      '--exclude-standard',
      '-z',
      '--',
      p.file,
    ]);
    if (!paths.split('\0').includes(p.file))
      throw Error('File unavailable. Refresh Files.');
    if (!p.machine) return localPreview(cwd, p.file);
    // Keep remote reads on the selected machine, with the same literal path
    // and no text conversion or external diff helpers as untracked changes.
    const { modified, notice } = await fromDisk();
    if (modified !== undefined) return { text: modified };
    return notice?.startsWith('new file mode 100') ? { text: '' } : { notice };
  }
  if (p.view === 'working' || p.view === 'files') {
    const status = parseStatus(
      await git([
        'status',
        '--porcelain=v1',
        '-bz',
        '--no-renames',
        '--untracked-files=all',
        '--ignore-submodules=all',
      ]),
    );
    if (p.view === 'files') {
      const paths = new Set(
        (await git(['ls-files', '--cached', '-z'])).split('\0').filter(Boolean),
      );
      const changes = new Map();
      for (const { file, status: code } of status.files) {
        if (code === 'D') paths.delete(file);
        else paths.add(file);
        changes.set(file, code);
      }
      return {
        root: cwd,
        files: [...paths],
        changes: Object.fromEntries(changes),
      };
    }
    return { ...status, root: cwd };
  }
  if (p.view === 'origin') {
    const url = (await git(['remote', 'get-url', 'origin'])).trim();
    const match =
      /^(?:https:\/\/github\.com\/|(?:ssh:\/\/)?git@github\.com[:/])([\w.-]+\/[\w.-]+?)(?:\.git)?\/?$/i.exec(
        url,
      );
    if (!match || !validPath(match[1]))
      throw Error('The origin remote must point to a github.com repository.');
    return match[1];
  }
  if (p.view === 'history') {
    const out = await git([
      'log',
      '-n',
      '50',
      '-z',
      '--format=%H%x00%s%x00%an%x00%as',
      '--',
    ]);
    const rows = out.split('\0'),
      commits = [];
    for (let i = 0; i + 3 < rows.length; i += 4)
      commits.push({
        id: rows[i],
        title: rows[i + 1],
        author: rows[i + 2],
        date: rows[i + 3],
      });
    return commits;
  }
  if (
    (p.view === 'commit' || p.group === 'commit') &&
    (typeof p.commit !== 'string' || !hash.test(p.commit))
  )
    throw Error('Invalid commit');
  const revision = [
    'show',
    '--format=',
    '--diff-merges=first-parent',
    ...shared,
    p.commit,
  ];
  if (p.view === 'commit') {
    const rows = (await git([...revision, '--name-status', '-z', '--'])).split(
      '\0',
    );
    const files = [];
    for (let i = 0; i + 1 < rows.length; i += 2)
      files.push({ file: rows[i + 1], status: rows[i], group: 'commit' });
    return { files };
  }
  if (p.view !== 'diff' || !validPath(p.file))
    throw Error('Invalid review path');
  const args = ['-U1000000', '--', p.file];
  if (p.group === 'commit') return sides(await git([...revision, ...args]));
  if (p.group === 'untracked') {
    const found = await git([
      'ls-files',
      '--others',
      '--exclude-standard',
      '-z',
      '--',
      p.file,
    ]);
    if (found !== p.file + '\0')
      throw Error('The file has changed. Refresh Changes.');
    return fromDisk();
  }
  if (p.group === 'conflict')
    return sides(await git(['diff', ...shared, '--ours', ...args]));
  if (!['staged', 'working'].includes(p.group))
    throw Error('Invalid comparison');
  return sides(
    await git([
      'diff',
      ...shared,
      ...(p.group === 'staged' ? ['--cached'] : []),
      ...args,
    ]),
  );
}

module.exports = { review, validPath };
