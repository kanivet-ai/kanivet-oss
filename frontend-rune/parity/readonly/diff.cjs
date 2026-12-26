// Offline PNG comparisons only. No renderer windows or network sessions.
const {app, nativeImage} = require('electron');
const fs = require('node:fs');
const path = require('node:path');
const srgb = require('../png-profile.cjs');
const digest = bytes => require('node:crypto').createHash('sha256').update(bytes).digest('hex');
const root = path.resolve(__dirname, '../../target/readonly');
app.setPath('userData', process.cwd());
app.disableHardwareAcceleration();
function bitmap(client, id, hashes, directory = root) {
  const file = path.join(directory, client + '-shots', id + '.png');
  const bytes = fs.readFileSync(file);
  hashes[client] = digest(bytes);
  srgb(bytes, file);
  const image = nativeImage.createFromBuffer(bytes);
  const {width, height} = image.getSize();
  if (width !== 2880 || height !== 1800) throw Error('Unexpected image size in ' + file);
  return image.toBitmap();
}
function measure(a, b, draw) {
  const deltaMap = draw ? Buffer.alloc(a.length) : null;
  let changed = 0, over8 = 0;
  // The full-window percentage can hide a missing control. All 360 tiles
  // have identical area. Resolve ties in reading order for stable links.
  const counts = new Uint32Array(24 * 15);
  for (let i = 0; i < a.length; i += 4) {
    let delta = 0;
    for (let k = 0; k < 4; k++) delta = Math.max(delta, Math.abs(a[i+k] - b[i+k]));
    if (delta) changed++;
    if (delta > 8) {
      over8++;
      const pixel = i / 4;
      counts[Math.floor(pixel / (120 * 2880)) * 24 + Math.floor((pixel % 2880) / 120)]++;
    }
    // BGRA. Use a dark background, blue-gray for 1–8 and coral for larger changes.
    if (deltaMap) deltaMap.writeUInt32LE(delta > 8 ? 0xffff674e : delta ? 0xff4a6279 : 0xff101923, i);
  }
  if (counts.reduce((sum, n) => sum + n, 0) !== over8) throw Error('Unexpected region count');
  const regions = Array.from(counts, (n, index) => ({
    x: (index % 24) * 120, y: Math.floor(index / 24) * 120, over8: n,
  })).sort((a, b) => b.over8 - a.over8).slice(0, 3);
  return {changed, over8, regions, deltaMap};
}
app.whenReady().then(() => {
  const at = process.argv.indexOf('--frames');
  if (at < 0 || !process.argv[at + 1]) throw Error('Missing capture ids');
  const maps = path.join(root, 'delta-shots');
  fs.mkdirSync(maps, {recursive: true});
  const directory = process.env.KANIVET_PREVIOUS_REPORT;
  const previous = new Map();
  if (directory) {
    const read = name => JSON.parse(fs.readFileSync(path.join(directory, name + '.json'), 'utf8'));
    if (read('electron').revision !== require('../reference.json').revision)
      throw Error('The previous report has a different Electron source revision');
    for (const pair of read('pixels')) {
      if (previous.has(pair.id)) throw Error('Duplicate prior frame ' + pair.id);
      previous.set(pair.id, pair);
    }
  }
  const rows = process.argv.slice(at + 1).map(id => {
    if (!/^[\w.-]+$/.test(id)) throw Error('Invalid capture id');
    const hashes = {};
    const a = bitmap('electron', id, hashes), b = bitmap('native', id, hashes);
    const {changed, over8, regions, deltaMap} = measure(a, b, true);
    // Compare both native builds to these exact Electron bytes. Comparing
    // independent historical percentages can mistake capture drift for a fix.
    let baseline;
    const past = previous.get(id);
    if (past) {
      const prior = {};
      const old = bitmap('native', id, prior, directory);
      if (past.hashes?.native !== prior.native) throw Error('Stale prior input ' + id);
      const stats = measure(a, old, false);
      baseline = {native: prior.native, over8: stats.over8, regions: stats.regions};
    }
    const mask = nativeImage.createFromBitmap(deltaMap, {width: 2880, height: 1800});
    const png = mask.toPNG();
    hashes.delta = digest(png);
    fs.writeFileSync(path.join(maps, id + '.png'), png);
    return {id, pixels: a.length / 4, changed, over8, regions, hashes, baseline};
  });
  fs.writeFileSync(path.join(root, 'pixels.json'), JSON.stringify(rows, null, 2));
  app.exit(0);
}).catch(error => { console.error(error); app.exit(1); });
