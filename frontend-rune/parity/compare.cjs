// Compare decoded RGBA values at the monitor's original resolution, with no masks.
const { app, nativeImage } = require('electron');
const fs = require('node:fs'),
  path = require('node:path'),
  { execFileSync } = require('node:child_process');
const root = path.resolve(__dirname, '..'),
  base = path.join(root, 'target/parity');
const output = path.join(base, 'native'),
  diff = path.join(base, 'diff');
for (const folder of [output, diff]) fs.mkdirSync(folder, { recursive: true });
app.setPath('userData', fs.mkdtempSync(path.join(base, 'comparison-')));
app.commandLine.appendSwitch('force-color-profile', 'srgb');
app.disableHardwareAcceleration();
const load = (dir, name) => {
  const bytes = fs.readFileSync(path.join(base, dir, name + '.png'));
  require('./png-profile.cjs')(bytes, dir + '/' + name);
  return nativeImage.createFromBuffer(bytes);
};
const tree = (dir, name) =>
  JSON.parse(fs.readFileSync(path.join(base, dir, name + '.json'))).elements;
const regions = {
  'tab-bar': 'titlebar',
  'tree-sidebar': 'sidebar',
  'cluster-selector-modal': 'picker',
  'resource-list': 'resource-list',
  'detail-view': 'inspector',
  'bottom-dock': 'dock',
};
function diffPixels(a, b, out) {
  let changed = 0,
    large = 0,
    sum = 0;
  const histogram = new Map();
  for (let i = 0; i < a.length; i += 4) {
    const d = Math.max(
      Math.abs(a[i] - b[i]),
      Math.abs(a[i + 1] - b[i + 1]),
      Math.abs(a[i + 2] - b[i + 2]),
      Math.abs(a[i + 3] - b[i + 3]),
    );
    if (d) {
      changed++;
      sum += d;
      if (d > 8) large++;
      if (i % 32 === 0) {
        const id =
          a.readUInt32LE(i).toString(16) +
          ' → ' +
          b.readUInt32LE(i).toString(16);
        histogram.set(id, (histogram.get(id) || 0) + 1);
      }
    }
    out[i] = d ? 48 : 19;
    out[i + 1] = d ? Math.min(202, 48 + 4 * d) : 16;
    out[i + 2] = d ? Math.min(255, 111 + 4 * d) : 13;
    out[i + 3] = 255;
  }

  return { changed, large, sum, histogram };
}
function selfTest() {
  const a = Buffer.from([16, 32, 64, 255, 1, 1, 1, 255]),
    b = Buffer.from(a),
    out = Buffer.alloc(8);
  if (diffPixels(a, b, out).changed !== 0) throw Error('Incorrect self match');
  for (let i = 4; i < 8; i++) {
    b[i] ^= 1;
    const { changed, large, sum } = diffPixels(a, b, out);
    if (changed !== 1 || sum !== 1 || large !== 0 || out[0] === out[4])
      throw Error('Failed to detect one changed pixel');
    b[i] ^= 1;
  }
}
function compare(name) {
  const [scene, theme, compact] = name.split('-'),
    w = compact ? 900 : 1440,
    h = compact ? 560 : 900;
  const ref = load('reference', name);
  const { width, height } = ref.getSize(),
    scale = width / w;
  if (!Number.isInteger(scale) || height !== h * scale)
    throw Error('Invalid size ' + name);
  const file = path.join(output, name);
  const render = (file) =>
    execFileSync(
      path.join(root, 'target/release/kanivet-workspace'),
      [
        '--scene',
        scene + '-' + theme,
        '--snap',
        file + '.png',
        '--tree',
        file + '.json',
        '--size',
        w + 'x' + h,
        '--scale',
        String(scale),
        '--settle',
      ],
      {
        env: { ...process.env, RUNE_CPU_FIRST: 'only' },
        stdio: ['ignore', 'ignore', 'pipe'],
      },
    );
  render(file);
  const rune = load('native', name);
  if (rune.getSize().width !== width || rune.getSize().height !== height)
    throw Error('Unequal resolution ' + name);
  const a = ref.toBitmap(),
    b = rune.toBitmap(),
    out = Buffer.alloc(a.length);
  if (a.length !== width * height * 4 || b.length !== a.length)
    throw Error('Unequal bitmap ' + name);
  render(file + '-repeat');
  const changesBetweenRuns = (dir, first) => {
    const more = load(dir, name + '-repeat').toBitmap();
    if (more.length !== first.length)
      throw Error('Unstable dimensions ' + name);
    let count = 0;
    for (let i = 0; i < more.length; i += 4)
      if (first.readUInt32LE(i) !== more.readUInt32LE(i)) count++;
    return count;
  };
  const repeated = {
    electronChanged: changesBetweenRuns('reference', a),
    runeChanged: changesBetweenRuns('native', b),
  };
  const stable = !repeated.electronChanged && !repeated.runeChanged;
  if (!stable)
    console.warn('Unstable ' + name + ' ' + JSON.stringify(repeated));
  const pixels = width * height;
  const { changed, large, sum, histogram } = diffPixels(a, b, out);
  const source = tree('reference', name),
    target = tree('native', name);
  const layout = {};
  const targets = { ...regions };
  if (scene === 'split' || scene === 'stack')
    targets['center-pane-split-leaf focused'] = 'list-1-empty';
  for (const [css, key] of Object.entries(targets)) {
    const r = source.find((e) => e.key === css || e.key.split(' ')[0] === css)?.rect;
    const n = target.find((e) => e.key === key)?.rect;
    if (!r && !n) continue;
    if (!r || !n) throw Error('Missing ' + key + ' in ' + name);
    let count = 0;
    const [x, y, ww, hh] = r.map((v) => Math.round(v * scale));
    for (let j = y; j < y + hh; j++)
      for (let k = x; k < x + ww; k++) count += out[(j * width + k) * 4] === 48;
    layout[key] = {
      electron: r,
      rune: n,
      aligned: r.every((v, i) => n[i] === v),
      changed: count,
      pixels: ww * hh,
    };
  }
  if (
    Object.keys(layout).length !==
    { picker: 3, pods: 3, detail: 4, logs: 5, split: 4, stack: 4 }[scene]
  )
    throw Error('Missing regions ' + name);
  const aligned = Object.values(layout).every((r) => r.aligned);
  const changes = [...histogram]
    .sort((a, b) => b[1] - a[1])
    .slice(0, 4)
    .map((v) => v[0]);
  fs.writeFileSync(file + '-preview.png', rune.resize({ width: w }).toPNG());
  fs.writeFileSync(
    path.join(diff, name + '.png'),
    nativeImage.createFromBitmap(out, { width, height }).toPNG(),
  );
  console.log(
    name,
    aligned ? 'aligned' : 'moved',
    ((100 * changed) / pixels).toFixed(2) + '%',
    '>8',
    ((100 * large) / pixels).toFixed(2) + '%',
    changes.join(', '),
  );
  return {
    name,
    scale,
    width,
    height,
    changed,
    pixels,
    large,
    meanMaxChannelError: sum / pixels,
    aligned,
    layout,
    repeated,
    stable,
    pass: stable && changed === 0 && aligned,
  };
}
app
  .whenReady()
  .then(() => {
    selfTest();
    const results = [];
    for (const suffix of ['', '-compact'])
      for (const theme of ['dark', 'light'])
        for (const state of ['logs', 'detail', 'pods', 'picker', 'split', 'stack'])
          results.push(compare(state + '-' + theme + suffix));
    const data = {
      revision: require('./reference.json').revision,
      electron: process.versions.electron,
      platform: process.platform,
      arch: process.arch,
      renderer: 'Rune 295c17c CPU',
      colorSpace: 'sRGB',
      os: require('node:os').release(),
      locale: app.getLocale(),
      singlePixelTest: true,
      results,
    };
    fs.writeFileSync(
      path.join(base, 'report.json'),
      JSON.stringify(data, null, 2) + '\n',
    );
    fs.writeFileSync(
      path.join(base, 'index.html'),
      fs
        .readFileSync(path.join(__dirname, 'report.html'), 'utf8')
        .replace('/*REVISION*/', data.revision.slice(0,7))
        .replace('/*REPORT*/', JSON.stringify(data)),
    );
    app.exit(
      process.argv.includes('--strict') && results.some((r) => !r.pass) ? 1 : 0,
    );
  })
  .catch((e) => {
    console.error(e);
    app.exit(1);
  });
