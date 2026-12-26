// Compare unmasked, original-resolution RGBA pixels, both for the complete
// window and the bounding rectangle of every visible Electron control or label.
const { app, nativeImage } = require('electron');
const fs = require('node:fs'),
  path = require('node:path');
const root = path.resolve(__dirname, '..', 'target');
const folder = path.join(root, 'pixel-review');
fs.mkdirSync(folder, { recursive: true });
app.setPath('userData', fs.mkdtempSync(path.join(root, 'pixels-')));
app.commandLine.appendSwitch('force-color-profile', 'srgb');
app.disableHardwareAcceleration();
const read = (file) => JSON.parse(fs.readFileSync(file, 'utf8'));
const scenes = read(path.join(root, 'parity/report.json')).results;
const actions = read(path.join(root, 'actions/results.json'));
const extra = Object.keys(require('./paired.json'));
const rects = new Set([
  'tree-sidebar',
  'tree-node-count',
  'tree-node-label',
  'cluster-selector-modal',
  'resource-list',
  'detail-view',
  'tab-bar',
  'bottom-dock',
  'cloud-discovery',
  'cloud-left-panel',
  'cloud-right-panel',
  'assigned-clusters-section',
  'unassigned-clusters-section',
  'lv-toolbar',
  'resource-controls',
  'tree-node',
  'lv-line',
  'lv-status',
  'resource-table',
  'command-palette',
  'cluster-selector-modal-header',
  'cluster-selector-modal-body',
]);
function bitmap(file, name) {
  const bytes = fs.readFileSync(file);
  require('./png-profile.cjs')(bytes, file);
  const image = nativeImage.createFromBuffer(bytes);
  if (image.isEmpty()) throw Error('Missing capture ' + file);
  fs.writeFileSync(path.join(folder, name + '.png'), bytes);
  return { ...image.getSize(), data: image.toBitmap() };
}
function diff(name, ref, native, action, repeat) {
  const a = bitmap(ref + '.png', name + '-electron'),
    b = bitmap(native + '.png', name + '-rune');
  const { width: w, height: h } = a;
  if (
    w !== b.width ||
    h !== b.height ||
    w * h * 4 !== b.data.length ||
    w !== (name.endsWith('-compact') ? 1800 : 2880)
  )
    throw Error('Scale mismatch ' + name);
  const diff = Buffer.alloc(a.data.length),
    delta = new Uint8Array(w * h);
  let large = 0,
    changed = 0,
    total = 0;
  for (let n = 0, i = 0; n < w * h; n++, i += 4) {
    let d = 0;
    for (let k = 0; k < 4; k++)
      d = Math.max(d, Math.abs(a.data[i + k] - b.data[i + k]));
    delta[n] = d;
    total += d;
    if (d) changed++;
    if (d > 8) large++;
    diff[i] = d ? (d > 8 ? 100 : 43) : 33;
    diff[i + 1] = d ? (d > 8 ? 66 : 170) : 25;
    diff[i + 2] = d ? (d > 8 ? 245 : 246) : 17;
    diff[i + 3] = 255;
  }
  fs.writeFileSync(
    path.join(folder, name + '-diff.png'),
    nativeImage.createFromBitmap(diff, { width: w, height: h }).toPNG(),
  );
  const reference = read(ref + '.json');
  const src = reference.elements,
    target = read(native + '.json').elements;
  const components = [];
  if (/^(aws|gcp|azure)(-|$)/.test(name)) {
    const choices = src.filter((e) => e.key.startsWith('cloud-profile-item '));
    const nativeChoices = target.filter((e) =>
      /^source-(aws|azure|gcp)-/.test(e.key),
    );
    const selected = choices.map((e) => e.key.endsWith(' selected'));
    const checked = nativeChoices.map((e) => e.fill.endsWith('2e'));
    const discover = target.find((e) => e.key === 'discover');
    // A folded group has no rows. Compare the actual command state even
    // when the checked inputs have been unmounted by both renderers.
    const expected = reference.controls.find(
      (e) => e.role === 'button' && e.name === 'Discover Clusters',
    );
    if (
      JSON.stringify(selected) !== JSON.stringify(checked) ||
      !discover || !expected || discover.fill.endsWith('ff') !== !expected.disabled
    ) {
      throw Error(
        'Source selection mismatch ' +
          name +
          ' ' +
          JSON.stringify({ selected, checked }),
      );
    }
  }
  const labels = src.filter((e) => e.key === 'tree-node-label');
  const badges = target.filter((e) => e.key?.startsWith('sidebar-count-'));
  for (const e of src) {
    const type = e.key.split(' ')[0];
    if (
      !rects.has(type) &&
      !['BUTTON', 'INPUT', 'SELECT', 'TEXTAREA'].includes(e.tag) &&
      !e.text &&
      !e.label &&
      !e.svg
    )
      continue;
    let [x, y, width, height] = e.rect;
    const rx = Math.min(w, Math.round((x + width) * 2)),
      by = Math.min(h, Math.round((y + height) * 2));
    x = Math.max(0, Math.round(x * 2));
    y = Math.max(0, Math.round(y * 2));
    if (rx <= x || by <= y) continue;
    const area = (rx - x) * (by - y);
    let count = 0,
      strong = 0;
    for (let row = y; row < by; row++)
      for (let col = x; col < rx; col++) {
        const d = delta[row * w + col];
        if (d) count++;
        if (d > 8) strong++;
      }
    const row = {
      key: type || e.tag,
      label: (e.text || e.label || '').slice(0, 96),
      x,
      y,
      w: rx - x,
      h: by - y,
      area,
      count,
      strong,
    };
    if (type === 'tree-node-count') {
      const label = labels.find(
        (l) => Math.abs(l.rect[1] - e.rect[1]) < 2,
      )?.text;
      const badge = badges.find(
        (t) =>
          t.key === 'sidebar-count-' + label ||
          t.key === 'sidebar-count-cluster-' + label,
      );
      row.label = label + ' · ' + e.text;
      row.native = badge?.text ?? 'missing';
      row.match = badge?.text === e.text;
      row.offset = badge
        ? Math.max(...e.rect.map((v, i) => Math.abs(v - badge.rect[i])))
        : null;
    }
    components.push(row);
  }
  const counts = components.filter((v) => v.key === 'tree-node-count');
  console.log(
    name,
    changed,
    'changed',
    large,
    '>8',
    components.length,
    'regions',
    counts.length,
    'counts',
    counts.filter((v) => !v.match).length,
    'mismatch',
  );
  return {
    name,
    w,
    h,
    changed,
    large,
    mean: total / (w * h),
    action,
    repeat,
    components,
  };
}
app
  .whenReady()
  .then(() => {
    const results = [];
    for (const scene of scenes) {
      const r = diff(
        scene.name,
        path.join(root, 'parity/reference', scene.name),
        path.join(root, 'parity/native', scene.name),
        null,
        scene.repeated,
      );
      if (r.changed !== scene.changed)
        throw Error('Inconsistent whole-window results ' + scene.name);
      results.push(r);
    }
    for (const v of [
      ...actions,
      ...extra.map((name) => ({ case: name, extra: true })),
    ]) {
      results.push(
        diff(
          v.case,
          path.join(root, 'actions/reference', v.case),
          path.join(root, v.extra ? 'operations' : 'actions/native', v.case),
          v.passed ?? null,
          null,
        ),
      );
    }
    const counts = results.flatMap((r) =>
      r.components.filter((v) => v.key === 'tree-node-count'),
    );
    const report = {
      revision: require('./reference.json').revision,
      results,
      summary: {
        screens: results.length,
        exact: results.filter((r) => !r.changed).length,
        regions: results.reduce((a, r) => a + r.components.length, 0),
        counts: counts.length,
        countMatches: counts.filter((v) => v.match).length,
        totals: results.reduce((a, r) => a + r.w * r.h, 0),
        changed: results.reduce((a, r) => a + r.changed, 0),
      },
    };
    const json = JSON.stringify(report);
    fs.writeFileSync(path.join(folder, 'results.json'), json);
    fs.writeFileSync(
      path.join(folder, 'index.html'),
      fs
        .readFileSync(path.join(__dirname, 'pixels.html'), 'utf8')
        .replace('/*REPORT*/', () => json.replaceAll('<', '\\u003c')),
    );
    console.log(report.summary);
    if (!counts.length || counts.some((v) => !v.match))
      throw Error('Sidebar values differ');
    app.exit(
      process.argv.includes('--strict') && report.summary.changed ? 1 : 0,
    );
  })
  .catch((e) => {
    console.error(e);
    app.exit(1);
  });
