// Run with node_modules/.bin/electron scripts/bench-scroll.cjs
// Isolated Chromium renderer. No shell, Herdr connection, or desktop data.
const { app, BrowserWindow } = require('electron');
const smoke = process.argv.includes('--spaces');
const { build } = require('esbuild');
const fs = require('node:fs');
const path = require('node:path');
const dir = fs.mkdtempSync(
  path.join(require('node:os').tmpdir(), 'ks-scroll-'),
);
app.setPath('userData', dir);
app.on('quit', () => fs.rmSync(dir, { recursive: true, force: true }));
app
  .whenReady()
  .then(async () => {
    await build({
      entryPoints: [
        path.join(
          __dirname,
          smoke ? 'spaces-fixture.tsx' : 'scroll-fixture.ts',
        ),
      ],
      bundle: true,
      jsx: 'automatic',
      format: 'esm',
      define: { 'process.env.NODE_ENV': '"production"' },
      plugins: smoke
        ? [
            {
              name: 'fixture',
              setup(b) {
                b.onResolve({ filter: /store$/ }, (args) =>
                  args.path === '../../store'
                    ? { path: path.join(__dirname, 'spaces-test-store.ts') }
                    : undefined,
                );
              },
            },
          ]
        : [],
      outfile: path.join(dir, 'bench.js'),
      loader: { '.ttf': 'file', '.pcm': 'dataurl' },
    });
    fs.writeFileSync(
      path.join(dir, 'index.html'),
      `<link rel="stylesheet" href="bench.css"><body class="${smoke ? '' : 'ks'}"><script type="module" src="bench.js"></script>`,
    );
    const win = new BrowserWindow({
      width: 1800,
      height: 1100,
      show: false,
      webPreferences: { backgroundThrottling: false },
    });
    win.webContents.on('console-message', (_e, d, msg) => {
      if (typeof d === 'number') d = { message: msg };
      console.log(d.message);
      if (d.message.startsWith('Uncaught')) app.exit(1);
      if (d.message === 'DONE') app.exit(0);
      if (d.message.startsWith('FAIL')) app.exit(1);
    });
    setTimeout(() => app.exit(2), 30000);
    await win.loadFile(path.join(dir, 'index.html'));
  })
  .catch((e) => {
    console.error(e);
    app.exit(1);
  });
