// Offline PNG comparisons only. No renderer windows or network sessions.
const {app, nativeImage} = require('electron');
const fs = require('node:fs');
const path = require('node:path');
const srgb = require('../png-profile.cjs');
const digest = bytes => require('node:crypto').createHash('sha256').update(bytes).digest('hex');
const root = path.resolve(__dirname, '../../target/readonly');
app.setPath('userData', process.cwd());
app.disableHardwareAcceleration();
function bitmap(client, id, hashes) {
  const file = path.join(root, client + '-shots', id + '.png');
  const bytes = fs.readFileSync(file);
  hashes[client] = digest(bytes);
  srgb(bytes, file);
  const image = nativeImage.createFromBuffer(bytes);
  const {width, height} = image.getSize();
  if (width !== 2880 || height !== 1800) throw Error('Unexpected image size in ' + file);
  return image.toBitmap();
}
app.whenReady().then(() => {
  const at = process.argv.indexOf('--frames');
  if (at < 0 || !process.argv[at + 1]) throw Error('Missing capture ids');
  const maps = path.join(root, 'delta-shots');
  fs.mkdirSync(maps, {recursive: true});
  const rows = process.argv.slice(at + 1).map(id => {
    if (!/^[\w.-]+$/.test(id)) throw Error('Invalid capture id');
    const hashes = {};
    const a = bitmap('electron', id, hashes), b = bitmap('native', id, hashes);
    const deltaMap = Buffer.alloc(a.length);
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
      deltaMap.writeUInt32LE(delta > 8 ? 0xffff674e : delta ? 0xff4a6279 : 0xff101923, i);
    }
    const mask = nativeImage.createFromBitmap(deltaMap, {width: 2880, height: 1800});
    const png = mask.toPNG();
    hashes.delta = digest(png);
    fs.writeFileSync(path.join(maps, id + '.png'), png);
    if (counts.reduce((sum, n) => sum + n, 0) !== over8) throw Error('Unexpected region count');
    const regions = Array.from(counts, (n, index) => ({
      x: (index % 24) * 120, y: Math.floor(index / 24) * 120, over8: n,
    })).sort((a, b) => b.over8 - a.over8).slice(0, 3);
    return {id, pixels: a.length / 4, changed, over8, regions, hashes};
  });
  fs.writeFileSync(path.join(root, 'pixels.json'), JSON.stringify(rows, null, 2));
  app.exit(0);
}).catch(error => { console.error(error); app.exit(1); });
