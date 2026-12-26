const { app, BrowserWindow } = require('electron');
const fs = require('node:fs'),
  path = require('node:path');
const dir = path.resolve(__dirname, '../target/parity');
app.setPath('userData', fs.mkdtempSync(path.join(dir, 'viewer-')));
app.disableHardwareAcceleration();
async function verifyViewer() {
  let checked = 0;
  for (const scene of document.querySelector('#scene').options)
    for (const theme of document.querySelector('#theme').options)
      for (const size of document.querySelector('#size').options) {
        for (const option of [scene, theme, size]) option.selected = true;
        document.querySelector('#size').dispatchEvent(new Event('change'));
        for (const btn of document.querySelectorAll('button')) {
          btn.click();
          if (!btn.matches('[aria-pressed=true]')) throw Error('Disabled view');
          for (const img of document.querySelectorAll('img')) {
            if (
              !img.src.endsWith(
                '/' + scene.value + '-' + theme.value + size.value + '.png',
              )
            )
              throw Error('Wrong image ' + img.src);
            await img.decode();
            if (!img.naturalWidth) throw Error('Missing capture');
          }
          if (!document.querySelector('tbody').rows.length)
            throw Error('No layout evidence');
          checked++;
        }
      }
  const slider = document.querySelector('input');
  slider.value = 25;
  slider.dispatchEvent(new Event('input'));
  if (document.querySelector('#frame').style.getPropertyValue('--at') !== '25%')
    throw Error('Divider failed');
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
    if (checks !== 96) throw Error('Incomplete checks');
    console.log('Verified ' + checks + ' viewer combinations and slider');
    app.exit(0);
  })
  .catch((err) => {
    console.error(err);
    app.exit(1);
  });
