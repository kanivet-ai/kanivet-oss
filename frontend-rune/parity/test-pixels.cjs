const { app, BrowserWindow } = require('electron');
const fs = require('node:fs'),
  path = require('node:path');
const dir = path.resolve(__dirname, '../target/pixel-review');
app.setPath('userData', fs.mkdtempSync(path.join(dir, '..', 'viewer-')));
app.disableHardwareAcceleration();
async function verifyViewer() {
  const get = (id) => document.getElementById(id);
  let checked = 0;
  for (const scene of get('scene').options) {
    scene.selected = true;
    get('scene').onchange();
    for (const img of document.querySelectorAll('img')) {
      await img.decode();
      if (
        !img.src.includes('/' + scene.value + '-') ||
        img.naturalWidth !== (scene.value.endsWith('-compact') ? 1800 : 2880)
      )
        throw Error('Wrong capture ' + img.src);
    }
    for (const btn of document.querySelectorAll('#modes button')) {
      btn.click();
      if (
        !btn.matches('[aria-pressed=true]') ||
        (get('heat').style.visibility === 'visible') !==
          (btn.textContent === 'Diff')
      )
        throw Error('Incorrect layer');
    }
    if (scene.value === 'pods-dark') {
      get('term').value = 'tree-node-count';
      get('term').oninput();
      const rows = get('rows').rows;
      if (rows.length !== 6) throw Error('Missing counts ' + rows.length);
      rows[0].click();
      if (get('region').hidden || !get('detail').textContent.includes('Rune'))
        throw Error('Missing badge comparison');
      get('term').value = '';
    }
    checked++;
  }
  return checked;
}
app
  .whenReady()
  .then(async () => {
    const w = new BrowserWindow({
      show: false,
      webPreferences: {
        backgroundThrottling: false,
        contextIsolation: true,
        nodeIntegration: false,
        sandbox: true,
      },
    });
    const wc = w.webContents;
    wc.session.webRequest.onBeforeRequest((d, cb) =>
      cb({ cancel: !d.url.startsWith('file:') }),
    );
    await wc.loadFile(path.join(dir, 'index.html'));
    const checks = await wc.executeJavaScript(
      '(' + verifyViewer.toString() + ')()',
    );
    if (
      checks !==
      JSON.parse(fs.readFileSync(path.join(dir, 'results.json'), 'utf8'))
        .results.length
    )
      throw Error('Incomplete checks');
    console.log(
      'Verified ' +
        checks +
        ' pixel comparisons, display modes and sidebar lookup',
    );
    app.exit(0);
  })
  .catch((err) => {
    console.error(err);
    app.exit(1);
  });
