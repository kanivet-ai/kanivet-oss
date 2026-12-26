const test = require('node:test');
const assert = require('node:assert/strict');
const { build, scan } = require('./inventory.cjs');
const { hash, validate, verifyScenes } = require('./audit.cjs');
const review = require('./reviews.json');
const index = build();
const changed = (obj, patch) => {
  const copy = structuredClone(obj);
  patch(copy);
  return copy;
};
test('Every pinned UI file and nested renderer has a source review', () => {
  const files = validate(index, review);
  assert(files.some((f) => f.name === 'utils/resourceColumnValues.ts'));
  assert(files.some((f) => !f.reachable));
  assert(files.some((f) => f.owners.length > 10));
  const viewer = files.find((f) => f.name === 'components/logs/LogViewer.tsx');
  assert(viewer.refs.some((r) => r.file === 'backend/log_review.go'));
  assert(viewer.refs.some((r) => r.file === 'src/native/workspace/log_review.rs'));
});
test('Reject deleted, new, stale and renamed source modules', () => {
  for (const patch of [
    (x) => x.records.pop(),
    (x) => x.records.push({ ...x.records[0], name: 'New.tsx' }),
    (x) => (x.records[0].name = 'Rename.tsx'),
  ]) {
    assert.throws(() => validate(changed(index, patch), review), /UI file list changed/);
  }
  assert.throws(
    () =>
      validate(
        changed(index, (x) => (x.revision = 'other')),
        review,
      ),
    /Electron revision/,
  );
  assert.throws(
    () =>
      validate(
        changed(index, (x) => (x.records[0].oid = 'other')),
        review,
      ),
    /source changed/,
  );
});
test('Reject ambiguous native anchors, stale blobs and unresolved references', () => {
  const mutate = (find) =>
    changed(review, (x) => {
      const f = Object.values(x.files).find((f) => f.anchors.length);
      f.anchors[0][1] = find;
    });
  for (const key of [' ', 'not-a-real-Rune-anchor-98f'])
    assert.throws(() => validate(index, mutate(key)), /Missing or ambiguous/);
  const stale = changed(review, (x) => (x.nativeBlobs[Object.keys(x.nativeBlobs)[0]] = '0'.repeat(40)));
  assert.throws(() => validate(index, stale), /modified native/);
});
test('Do not silently promote a file, drop a nested owner or drop a test', () => {
  const broken = changed(review, (x) => {
    const owners = Object.values(x.files).find((f) => f.owners).owners;
    delete owners[Object.keys(owners)[0]];
  });
  assert.throws(() => validate(index, broken), /named renderers/);
  assert.throws(
    () =>
      validate(
        index,
        changed(review, (x) => (Object.values(x.files)[0].state = 'Passed')),
      ),
    /Unknown status/,
  );
  assert.throws(
    () =>
      validate(
        index,
        changed(review, (x) => (Object.values(x.files)[0].check = '')),
      ),
    /Missing test/,
  );
});
test('Identify nested renderers, JSX fragments, React factories and forwarded controls', () => {
  const src =
    'const Nested=()=> <>one</>; function Main(){return <Tabs.Trigger><button onClick={go}>Open</button></Tabs.Trigger>}';
  const r = scan('Main.tsx', src, new Map(), true);
  assert.deepEqual(
    r.symbols.map((x) => x.name),
    ['Nested', 'Main'],
  );
  assert(r.sites.every((s) => s.control));
  assert.equal((r.patched.match(/data-kanivet-source/g) || []).length, 2);
  assert.equal(scan('Main.tsx', src, new Map(), false).patched, src);
  assert.equal(scan('cells.ts', "React.createElement('a',{href:'foo'})", new Map(), false).sites[0].tag, 'a');
});
test('Scene evidence is bound to the exact inventory, site and scenario set', () => {
  const id = index.records.find((r) => r.sites.length).name + ':0';
  const scene = {
    name: 'one',
    frames: ['a', 'b'],
    mounted: [id],
    clicks: [id],
    rows: [{ id, outcome: 'review', rect: [0, 0, 3, 3], pixels: { area: 9, changed: 5, large: 2 } }],
  };
  const m = { revision: index.revision, inventory: hash(JSON.stringify(index)), scenes: [scene] };
  assert.equal(verifyScenes(index, m, ['one']).length, 1);
  assert.throws(() => verifyScenes(index, m, ['two']), /Missing or duplicated scene/);
  assert.throws(() => verifyScenes(index, { ...m, inventory: 'old' }, ['one']), /Trace and inventory differ/);
  assert.throws(
    () =>
      verifyScenes(
        index,
        changed(m, (x) => (x.scenes[0].rows[0].id = 'other')),
        ['one'],
      ),
    /Unknown control site/,
  );
});
