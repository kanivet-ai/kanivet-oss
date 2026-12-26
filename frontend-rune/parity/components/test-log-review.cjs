// Compare the log warning from the native demo against the pinned desktop renderer.
// Both inputs are synthetic. Do not mix these extra cases into the baseline totals.
const { app, BrowserWindow, nativeImage, nativeTheme } = require('electron');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const target = path.resolve(__dirname, '../../target');
const folder = path.join(target, 'component-audit/native');
const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
const scratch = fs.mkdtempSync(path.join(target, 'log-review-profile-'));
app.disableHardwareAcceleration();
// The compact run starts after the first window has closed.
app.on('window-all-closed', () => {});
app.setPath('userData', scratch);
app.commandLine.appendSwitch('force-color-profile', 'srgb');
app.on('quit', () => fs.rmSync(scratch, { recursive: true, force: true }));
async function check(width, height, theme) {
  nativeTheme.themeSource = theme;
  const w = new BrowserWindow({
    show: false,
    frame: false,
    width,
    height,
    webPreferences: {
      backgroundThrottling: false,
      contextIsolation: true,
      nodeIntegration: false,
      sandbox: true,
    },
  });
  const wc = w.webContents;
  wc.session.webRequest.onBeforeRequest((d, cb) => cb({ cancel: !/^(file|blob|data):/.test(d.url) }));
  wc.setWindowOpenHandler(() => ({ action: 'deny' }));
  const js = (s) => wc.executeJavaScript(s);
  const ready = async (test) => {
    for (let n = 0; n < 100; n++) {
      if (await js(test)) return;
      await sleep(50);
    }
    throw new Error('Missing reference state ' + test);
  };
  const load = async (scene) => {
    await wc.loadFile(path.join(target, 'reference/build/index.html'), { query: { scene, theme } });
    await js('document.fonts.ready.then(() => true)');
  };
  // A mock installed after App imports would hide the desktop-only shortcut.
  await load('picker');
  await ready(
    `[...document.querySelectorAll('.cluster-selector-modal-header button')].some(b=>b.textContent === 'Spaces')`,
  );
  await load('logs');
  await ready('document.querySelectorAll(".lv-text").length > 0');
  await sleep(500);
  const tests = [];
  for (const [prefix, title] of [
    ['selection', 'Review selection with AI'],
    ['selection-spaces', 'Review in Spaces'],
  ]) {
    const name = prefix + (width === 900 ? '-small' : '');
    const file = path.join(folder, name);
    const tree = JSON.parse(fs.readFileSync(file + '.json', 'utf8')).elements;
    const nativeText = tree.find((x) => x.key === 'log-review-status');
    assert(tree.some((x) => x.key === 'log-review-alert' && x.role === 'alert'));
    assert(tree.some((x) => x.key === 'dismiss-log-review'));
    assert(!nativeText.textCut);
    const alert = 'document.querySelector(".lv-root [role=alert]")';
    assert(await js(`!${alert} && !window.getSelection().toString()`));
    await js(
      `[...document.querySelectorAll('.lv-root button')].find(b=>b.textContent===${JSON.stringify(title)}).click()`,
    );
    await ready(`!!${alert}`);
    const expected = await js(`${alert}.firstChild.textContent.trim()`);
    assert.equal(nativeText.text, expected);
    assert.equal(await js(`${alert}.querySelector("button").textContent`), 'Dismiss');
    await sleep(240);
    const frame = await wc.capturePage();
    const png = frame.toPNG();
    require('../png-profile.cjs')(png, name);
    fs.writeFileSync(file + '-electron.png', png);
    const rune = nativeImage.createFromBuffer(fs.readFileSync(file + '.png'));
    assert.deepEqual(frame.getSize(), rune.getSize());
    const a = frame.toBitmap(),
      b = rune.toBitmap();
    let changed = 0;
    for (let i = 0; i < a.length; i += 4) if (a.readUInt32LE(i) !== b.readUInt32LE(i)) changed++;
    const mismatch = { name, text: expected, changed, pixels: a.length / 4 };
    tests.push(mismatch);
    console.log(name, 'alert matched, different pixels', changed, 'of', a.length / 4);
    await js(`${alert}.querySelector("button").click()`);
    await ready(`!${alert} && document.querySelectorAll(".lv-text").length > 0`);
  }
  // Capture exactly what the desktop inspector hands to its Spaces panel.
  // The reference transport is offline and no terminal receives the prompt.
  const eventText = await js(`(() => {
    let draft;
    window.addEventListener('kanivet:spaces', e => { draft = e.detail; }, {once: true});
    [...document.querySelectorAll('button')].find(b => b.textContent.trim() === 'Ask in Spaces').click();
    return draft;
  })()`);
  const nativeFile = path.join(folder, 'resource-spaces' + (width === 900 ? '-small' : '') + '.json');
  const nativeDraft = JSON.parse(fs.readFileSync(nativeFile, 'utf8')).elements.find(
    (x) => x.key === 'space-review-preview',
  );
  assert.match(eventText, /\nCluster: demo-west\nResource: Pod\/shop\/checkout-api-/);
  assert.equal(nativeDraft.text, eventText);
  console.log('Inspector Spaces draft matched Electron at width', width);
  w.destroy();
  return tests;
}
app
  .whenReady()
  .then(async () => {
    assert.equal(process.versions.electron, '28.3.3');
    const results = [...(await check(1440, 900, 'dark')), ...(await check(900, 560, 'light'))];
    fs.writeFileSync(path.join(folder, 'log-review.json'), JSON.stringify(results, null, 2) + '\n');
    app.quit();
  })
  .catch((e) => {
    console.error(e);
    app.exit(1);
  });
