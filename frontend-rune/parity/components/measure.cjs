// Join a traced replay to original, uninstrumented evidence conservatively.
// Measurements use the original screen coordinates and images in both clients.
const { app, nativeImage } = require('electron');
const fs = require('node:fs'),
  path = require('node:path');
const assert = require('node:assert/strict');
const target = path.resolve(__dirname, '../../target');
const dir = process.env.KANIVET_AUDIT_DIR;
if (!dir) throw Error('Use capture.sh');
const json = (...parts) => JSON.parse(fs.readFileSync(path.join(...parts), 'utf8'));
const digest = (b) => require('node:crypto').createHash('sha256').update(b).digest('hex');
const pin = require('../reference.json');
function bitmap(filename) {
  const b = fs.readFileSync(filename);
  const img = nativeImage.createFromBuffer(b);
  assert(!img.isEmpty(), filename);
  return { ...img.getSize(), data: img.toBitmap() };
}
function sample(scene, viewport) {
  const read = (k) => bitmap(path.join(target, 'pixel-review', scene + '-' + k + '.png'));
  const a = read('electron'),
    b = read('rune');
  const { width: w, height: h } = a;
  assert.equal(w, b.width);
  assert.equal(h, b.height);
  const sx = w / viewport[0],
    sy = h / viewport[1];
  assert(sx === sy && sx >= 1);
  return ([x, y, width, height]) => {
    const x0 = Math.max(0, Math.round(sx * x)),
      y0 = Math.max(0, Math.round(sy * y));
    const x1 = Math.min(w, Math.round(sx * (x + width))),
      y1 = Math.min(h, Math.round(sy * (y + height)));
    let changed = 0,
      large = 0;
    for (let i = y0; i < y1; i++)
      for (let j = x0; j < x1; j++) {
        const n = (i * w + j) * 4;
        if (a.data.readUInt32LE(n) === b.data.readUInt32LE(n)) continue;
        changed++;
        for (let k = n; k < n + 4; k++)
          if (Math.abs(a.data[k] - b.data[k]) > 8) {
            large++;
            break;
          }
      }
    return { area: (x1 - x0) * (y1 - y0), changed, large };
  };
}
function equal(a, b) {
  return (
    [
      'tag',
      'name',
      'role',
      'title',
      'key',
      'text',
      'placeholder',
      'disabled',
      'scope',
      'source',
      'hidden',
      'centerHit',
    ].every((k) => a[k] === b[k]) && a.rect.every((v, n) => v === b.rect[n])
  );
}
app.disableHardwareAcceleration();
app.setPath('userData', fs.mkdtempSync(path.join(dir, 'probe-')));
app
  .whenReady()
  .then(() => {
    const audit = json(target, 'audit-controls.json');
    assert.equal(audit.reference.revision, pin.revision);
    const index = json(dir, 'inventory.json');
    assert.equal(index.revision, pin.revision);
    const evidence = { revision: pin.revision, inventory: digest(JSON.stringify(index)), scenes: [] };
    const scenarios = { ...require('../paired.json'), ...require('../action-set.json') };
    const found = audit.scenes.filter((s) => s.mode === 'DOM');
    assert.deepEqual(found.map((r) => r.name).sort(), Object.keys(scenarios).sort());
    for (const s of found) {
      const orig = json(target, s.ref),
        traced = json(dir, 'target', s.ref);
      const measure = sample(s.name, s.viewport);
      assert.deepEqual(orig.viewport, traced.viewport);
      const original = new Map(orig.controls.map((c) => [c.index, c]));
      const clicks = traced.trace.clicks.map((c) => c.source);
      const rows = [];
      for (const outcome of ['aligned', 'review', 'unmatched'])
        for (const pair of s[outcome]) {
          const hint = pair.electron.source === 'class';
          const raw = hint ? pair.electron : original.get(pair.electron.index);
          assert(raw && raw.name === pair.electron.name && raw.role === pair.electron.role);
          const candidates = hint
            ? traced.trace.labels.filter(
                (c) =>
                  c.name === raw.name &&
                  c.key === raw.key &&
                  c.rect.every((v, n) => Math.round(v * 10) / 10 === raw.rect[n]),
              )
            : traced.controls.filter((c) => equal(c, raw));
          const id =
            candidates.length === 1
              ? hint
                ? candidates[0].id
                : traced.trace.ids[candidates[0].index]
              : null;
          const pixels = measure(raw.rect);
          assert(pixels.area > 0);
          rows.push({
            id,
            hint,
            outcome,
            dom: raw.index,
            name: raw.name || raw.key,
            role: raw.role,
            rect: raw.rect,
            rune: pair.rune?.key || '',
            native: pair.rune?.name || '',
            distance: pair.centerDistance ?? null,
            reasons: pair.reasons || [],
            pixels,
          });
        }
      assert.equal(rows.length, s.counts.electron);
      const frames = ['electron', 'rune'].map((k) =>
        digest(fs.readFileSync(path.join(target, 'pixel-review', s.name + '-' + k + '.png'))),
      );
      evidence.scenes.push({
        name: s.name,
        viewport: s.viewport,
        frames,
        family: s.family,
        clicks,
        mounted: traced.trace.mounted,
        rows,
      });
    }
    const all = evidence.scenes.flatMap((x) => x.rows);
    console.log(
      all.filter((x) => x.id).length,
      'of',
      all.length,
      'rendered controls mapped across',
      found.length,
      'scenes',
    );
    fs.writeFileSync(path.join(dir, 'measured.json'), JSON.stringify(evidence));
    app.quit();
  })
  .catch((e) => {
    console.error(e);
    app.exit(1);
  });
