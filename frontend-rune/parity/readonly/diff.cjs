// Offline PNG comparisons only. No renderer windows or network sessions.
const {app, nativeImage} = require('electron');
const fs = require('node:fs');
const path = require('node:path');
const srgb = require('../png-profile.cjs');
const root = path.resolve(__dirname, '../../target/readonly');
app.setPath('userData', process.cwd());
app.disableHardwareAcceleration();
function bitmap(client, id) {
  const file = path.join(root, client + '-shots', id + '.png');
  const bytes = fs.readFileSync(file);
  srgb(bytes, file);
  const image = nativeImage.createFromBuffer(bytes);
  const {width, height} = image.getSize();
  if (width !== 2880 || height !== 1800) throw Error('Unexpected image size in ' + file);
  return image.toBitmap();
}
app.whenReady().then(() => {
  const at = process.argv.indexOf('--frames');
  if (at < 0 || !process.argv[at + 1]) throw Error('Missing capture ids');
  const rows = process.argv.slice(at + 1).map(id => {
    if (!/^[\w.-]+$/.test(id)) throw Error('Invalid capture id');
    const a = bitmap('electron', id), b = bitmap('native', id);
    let changed = 0, over8 = 0;
    for (let i = 0; i < a.length; i += 4) {
      let delta = 0;
      for (let k = 0; k < 4; k++) delta = Math.max(delta, Math.abs(a[i+k] - b[i+k]));
      if (delta) changed++;
      if (delta > 8) over8++;
    }
    return {id, pixels: a.length / 4, changed, over8};
  });
  fs.writeFileSync(path.join(root, 'pixels.json'), JSON.stringify(rows, null, 2));
  app.exit(0);
}).catch(error => { console.error(error); app.exit(1); });
