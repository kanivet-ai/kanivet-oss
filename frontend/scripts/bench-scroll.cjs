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
      define: {
        'process.env.NODE_ENV': '"production"',
        ...(smoke
          ? {
              __FILE_SOURCE__: JSON.stringify(
                fs.readFileSync(
                  path.join(
                    __dirname,
                    '../src/components/spaces/SessionPane.tsx',
                  ),
                  'utf8',
                ),
              ),
            }
          : {}),
      },
      plugins: smoke
        ? [
            {
              name: 'fixture',
              setup(b) {
                // Supply the worker constructors Vite normally builds for Monaco.
                b.onResolve({ filter: /\?worker$/ }, (args) => ({
                  path: require.resolve(args.path.replace(/\?worker$/, '')),
                  namespace: 'test-worker',
                }));
                b.onLoad(
                  { filter: /.*/, namespace: 'test-worker' },
                  async (args) => {
                    const outfile = path.join(dir, path.basename(args.path));
                    await build({
                      entryPoints: [args.path],
                      bundle: true,
                      outfile,
                    });
                    return {
                      contents:
                        "export default class extends Worker {constructor(){super('./" +
                        path.basename(outfile) +
                        "')}}",
                    };
                  },
                );
                // Keep the real cluster tabs, without connecting toolbar services.
                b.onResolve(
                  {
                    filter:
                      /\/(ThemeProvider|KeyboardShortcutsEditor|CloudAccountsMenu|ConnectionStatusIndicator|AIStatusIndicator)$/,
                  },
                  (args) =>
                    args.importer.endsWith('TabBar.tsx')
                      ? { path: args.path, namespace: 'toolbar-stub' }
                      : undefined,
                );
                b.onLoad({ filter: /.*/, namespace: 'toolbar-stub' }, () => ({
                  contents:
                    'export default () => null; export const useTheme = () => ({theme:"dark"});',
                }));
                b.onResolve({ filter: /store$/ }, (args) =>
                  args.path === '../../store' ||
                  (args.path === '../store' &&
                    args.importer.endsWith('TabBar.tsx'))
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
    if (smoke)
      for (const filename of ['codex.svg', 'claude.svg'])
        fs.copyFileSync(
          path.join(__dirname, '../src/components/spaces', filename),
          path.join(dir, filename),
        );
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
    // Exercise Chromium's native drag store with a disk-backed file. The
    // target is the isolated, hidden test window created above.
    async function dropFile(x, y) {
      const file = path.join(dir, 'drag test.txt');
      fs.writeFileSync(file, 'fixture');
      const temp = path.join(dir, '.TemporaryItems', 'NSIRD_fixture');
      fs.mkdirSync(temp, { recursive: true });
      const screenshot = path.join(temp, 'Screen Shot.png');
      fs.writeFileSync(
        screenshot,
        Buffer.from(
          'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII=',
          'base64',
        ),
      );
      const transport = win.webContents.debugger;
      transport.attach();
      try {
        for (const type of ['dragEnter', 'dragOver', 'drop'])
          await transport.sendCommand('Input.dispatchDragEvent', {
            type,
            x,
            y,
            data: {
              items: [],
              files: [screenshot, file],
              dragOperationsMask: 1,
            },
          });
      } finally {
        transport.detach();
      }
    }
    win.webContents.on('console-message', (_e, d, msg) => {
      if (typeof d === 'number') d = { message: msg };
      console.log(d.message);
      if (smoke && d.message.startsWith('DROP ')) {
        const [, x, y] = d.message.split(' ');
        dropFile(Number(x), Number(y)).catch((e) => {
          console.error(e);
          app.exit(1);
        });
      }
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
