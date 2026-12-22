// An inventory review can be complete while parity is still blocked.
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const crypto = require('node:crypto');
const { execFileSync } = require('node:child_process');
const { build, native, pin } = require('./inventory.cjs');
const states = ['Partial', 'Missing', 'Unverified', 'Support'];
const keys = (obj) => Object.keys(obj).sort();
const hash = (b, alg = 'sha256') => crypto.createHash(alg).update(b).digest('hex');
const oid = (b) => hash(Buffer.concat([Buffer.from('blob ' + b.length + '\0'), b]), 'sha1');
function verdict(state, note, k) {
  assert(states.includes(state), 'Unknown status for ' + k);
  assert(
    typeof note === 'string' && note.trim().length > 12 && !note.includes('@file'),
    'No finding for ' + k,
  );
}
function nativeSources(review, dir) {
  const files = {};
  for (const [file, sha] of Object.entries(review.nativeBlobs)) {
    assert(/^(src|backend)\/[\w./-]+$/.test(file) && !file.includes('..'), 'Invalid path');
    const data = fs.readFileSync(path.join(dir, file));
    assert.equal(oid(data), sha, 'Recheck modified native file ' + file);
    files[file] = data.toString('utf8');
  }
  // Also catch newly added sources in a regular checkout. The separate lab
  // used to stage captures includes historical prototypes outside git.
  if (fs.existsSync(path.resolve(dir, '../.git'))) {
    const pinned = execFileSync('git', ['ls-tree', '-r', review.nativeRevision, '--', 'src', 'backend'], {
      cwd: dir,
      encoding: 'utf8',
    });
    const expected = Object.fromEntries(
      pinned
        .trim()
        .split('\n')
        .map((line) => {
          const [key, file] = line.split('\t');
          return [file, key.split(' ')[2]];
        }),
    );
    assert.deepEqual(review.nativeBlobs, expected, 'Native snapshot does not match the reviewed commit');
    const current = execFileSync(
      'git',
      ['ls-files', '--cached', '--others', '--exclude-standard', '--', 'src', 'backend'],
      { cwd: dir, encoding: 'utf8' },
    );
    assert.deepEqual(current.trim().split('\n').sort(), keys(files), 'Native source set changed');
  }
  return files;
}
function validate(index, review, dir = native) {
  assert.equal(index.revision, review.revision, 'Re-audit the new Electron revision');
  assert.match(review.nativeRevision, /^[a-f0-9]{40}$/);
  assert.deepEqual(index.records.map((r) => r.name).sort(), keys(review.files), 'UI file list changed');
  const src = nativeSources(review, dir);
  return index.records.map((r) => {
    const f = review.files[r.name];
    assert.equal(f.oid, r.oid, 'Electron source changed ' + r.name);
    verdict(f.state, f.finding, r.name);
    assert(typeof f.check === 'string' && f.check.length > 12, 'Missing test for ' + r.name);
    if (!r.reachable) assert.equal(f.state, 'Support', 'Revisit unreachable file ' + r.name);
    if (['Partial', 'Unverified'].includes(f.state))
      assert(f.anchors.length, 'Missing Rune reference ' + r.name);
    const refs = f.anchors.map(([file, find]) => {
      assert(
        src[file] && find && src[file].split(find).length === 2,
        'Missing or ambiguous reference ' + file + ' / ' + find,
      );
      return { file, line: src[file].slice(0, src[file].indexOf(find)).split('\n').length, find };
    });
    const symbols = r.symbols;
    assert.deepEqual(
      keys(f.owners || {}),
      symbols.length > 1 ? symbols.map((x) => x.name).sort() : [],
      'Revisit all named renderers in ' + r.name,
    );
    assert.equal(
      new Set(symbols.map((x) => x.line)).size,
      symbols.length,
      'Ambiguous owner line in ' + r.name,
    );
    const owners = symbols.map((x) => {
      const [state, note] = symbols.length > 1 ? f.owners[x.name] : [f.state, f.finding];
      verdict(state, note, r.name + ' ' + x.name);
      return { ...x, state, note };
    });
    const sites = r.sites.map((s, i) => {
      if (s.owner)
        assert(
          owners.some((o) => o.line === s.owner),
          'Unknown owner of ' + r.name + ':' + s.line,
        );
      return { ...s, id: r.name + ':' + i };
    });
    return {
      name: r.name,
      at: f.at || 0,
      priority: f.priority || '',
      reachable: r.reachable,
      parents: r.parents,
      state: f.state,
      finding: f.finding,
      check: f.check,
      refs,
      owners,
      sites,
    };
  });
}
function verifyScenes(index, measured, expected) {
  assert.equal(measured.revision, index.revision);
  assert.equal(measured.inventory, hash(JSON.stringify(index)), 'Trace and inventory differ');
  assert.deepEqual(measured.scenes.map((s) => s.name).sort(), expected.sort(), 'Missing or duplicated scene');
  const sites = new Set(index.records.flatMap((f) => f.sites.map((_, i) => f.name + ':' + i)));
  for (const s of measured.scenes) {
    assert(/^[a-z0-9_-]+$/i.test(s.name));
    for (const id of s.mounted) assert(sites.has(id), 'Unknown rendered site ' + id);
    for (const id of s.clicks) assert(id === null || sites.has(id), 'Unknown click site ' + id);
    assert(s.rows.length > 0 && s.frames.length === 2);
    for (const r of s.rows) {
      assert(r.id === null || sites.has(r.id), 'Unknown control site ' + r.id);
      assert(['aligned', 'review', 'unmatched'].includes(r.outcome));
      assert(r.rect.length === 4 && r.rect.every(Number.isFinite));
      const { area, changed, large } = r.pixels;
      assert(area > 0 && area >= changed && changed >= large && large >= 0);
    }
  }
  return measured.scenes;
}
function audit(traceDir) {
  const index = build();
  const review = require('./reviews.json');
  const files = validate(index, review);
  const scenarios = { ...require('../paired.json'), ...require('../action-set.json') };
  const scenes = traceDir
    ? verifyScenes(
        index,
        JSON.parse(fs.readFileSync(path.join(traceDir, 'measured.json'), 'utf8')),
        keys(scenarios),
      )
    : [];
  return { pin, nativeRevision: review.nativeRevision, files, scenes };
}
module.exports = { hash, audit, validate, verifyScenes, states };
if (require.main === module) {
  const a = audit(process.env.KANIVET_AUDIT_DIR);
  console.log(
    'Source review validated for',
    a.files.length,
    'files and',
    a.files.reduce((n, f) => n + f.owners.length, 0),
    'named JSX owners. No functional certification.',
  );
}
