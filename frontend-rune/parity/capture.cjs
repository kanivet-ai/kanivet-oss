const { app, BrowserWindow, nativeTheme } = require('electron');
const fs = require('node:fs'),
  path = require('node:path');
const dir = path.resolve(__dirname, '../target/parity');
const output = path.join(dir, 'reference');
fs.mkdirSync(output, { recursive: true });
app.setPath('userData', fs.mkdtempSync(path.join(dir, 'profile-')));
app.commandLine.appendSwitch('force-device-scale-factor', '1');
// Compare both clients in sRGB even when capturing on a wide-gamut Mac display.
app.commandLine.appendSwitch('force-color-profile', 'srgb');
app.disableHardwareAcceleration();
const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
function inspect() {
  const nodes = [...document.querySelectorAll('body *')];
  return {
    text: document.body.innerText,
    theme: document.documentElement.dataset.theme,
    active: document.activeElement?.className,
    elements: nodes
      .filter((n) => !n.ownerSVGElement && n.getBoundingClientRect().width > 0)
      .map((n) => {
        const { x, y, width, height } = n.getBoundingClientRect(),
          s = getComputedStyle(n);
        return {
          tag: n.tagName,
          key: n.className.baseVal ?? n.className,
          label: n.title || n.getAttribute('aria-label') || '',
          text: [...n.childNodes]
            .filter((v) => v.nodeType === 3)
            .map((v) => v.nodeValue)
            .join('')
            .trim(),
          textWidth: (() => {
            if (n.childNodes.length !== 1 || n.firstChild.nodeType !== 3) return null;
            const range = document.createRange();
            range.selectNodeContents(n);
            return range.getClientRects().length===1 ? range.getBoundingClientRect().width : null;
          })(),
          rect: [x, y, width, height],
          font: [s.fontFamily, s.fontSize, s.fontWeight, s.lineHeight],
          fg: s.color,
          bg: s.backgroundColor,
          outline: s.borderBottomColor,
          svg: n.tagName === 'svg' ? n.outerHTML : undefined,
        };
      }),
  };
}
app
  .whenReady()
  .then(async () => {
    if (process.versions.electron !== '28.3.3')
      throw new Error('Use Electron 28.3.3');
    const windows = new Map();
    function windowFor(width, height) {
      if (windows.has(width)) return windows.get(width).webContents;
      const w = new BrowserWindow({
        show: false,
        width,
        height,
        frame: false,
        webPreferences: {
          backgroundThrottling: false,
          contextIsolation: true,
          nodeIntegration: false,
          sandbox: true,
        },
      });
      const wc = w.webContents;
      wc.session.webRequest.onBeforeRequest((d, cb) =>
        cb({
          cancel:
            !d.url.startsWith('file:') &&
            !d.url.startsWith('blob:') &&
            !d.url.startsWith('data:'),
        }),
      );
      wc.on('console-message', (_, level, m) => {
        if (level >= 2 && !m.includes('ERR_BLOCKED'))
          console.log('console', m.slice(0, 200));
      });
      wc.setWindowOpenHandler(() => ({ action: 'deny' }));
      windows.set(width, w);
      return wc;
    }
    const jobs = process.argv
      .slice(2)
      .filter((name) =>
        /^(logs|picker|pods|detail|split|stack)-(dark|light)(-compact)?(-repeat)?$/.test(
          name,
        ),
      );
    for (const name of jobs.length
      ? jobs
      : [
          'logs-dark',
          'picker-dark',
          'pods-dark',
          'detail-dark',
          'logs-light',
          'picker-light',
          'pods-light',
          'detail-light',
        ]) {
      const [scene, theme, size] = name.split('-');
      const [width, height] = size === 'compact' ? [900, 560] : [1440, 900];
      const wc = windowFor(width, height);
      nativeTheme.themeSource = theme;
      await wc.loadFile(
        path.resolve(__dirname, '../target/reference/build/index.html'),
        { query: { scene, theme } },
      );
      await sleep(1150);
      await wc.executeJavaScript('document.fonts.ready.then(()=>true)');
      const tree = await wc.executeJavaScript('(' + inspect.toString() + ')()');
      const image = await wc.capturePage();
      const file = path.join(output, name);
      fs.writeFileSync(file + '.json', JSON.stringify(tree));
      const png = image.toPNG();
      require('./png-profile.cjs')(png, name);
      fs.writeFileSync(file + '.png', png);
      fs.writeFileSync(file + '-preview.png', image.resize({ width }).toPNG());
      console.log(
        name,
        image.getSize(),
        tree.text.slice(0, 85).replaceAll('\n', ' '),
        tree.elements.length,
      );
      if (!tree.elements.length) throw Error('Empty renderer');
    }
    app.exit();
  })
  .catch((e) => {
    console.error(e);
    app.exit(1);
  });
