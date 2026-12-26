// Load a generated source or replay report offline. Check navigation against
// the underlying evidence so new reviews can change counts without test edits.
const { app, BrowserWindow } = require('electron');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const dir = path.resolve(
  process.env.KANIVET_REPORT_DIR ||
    path.join(__dirname, '../../target/component-audit', process.env.KANIVET_AUDIT_DIR ? 'replay' : 'source'),
);
const stats = JSON.parse(fs.readFileSync(path.join(dir, 'summary.json'), 'utf8'));
const scratch = fs.mkdtempSync(path.join(os.tmpdir(), 'kanivet-report-'));
app.disableHardwareAcceleration();
app.setPath('userData', scratch);
app.on('quit', () => fs.rmSync(scratch, { recursive: true, force: true }));
app
  .whenReady()
  .then(async () => {
    const win = new BrowserWindow({
      show: false,
      width: 1440,
      height: 1000,
      useContentSize: true,
      webPreferences: {
        backgroundThrottling: false,
        contextIsolation: true,
        nodeIntegration: false,
        sandbox: true,
      },
    });
    const wc = win.webContents;
    const js = (s) => wc.executeJavaScript(s);
    const errors = [];
    wc.session.webRequest.onBeforeRequest((d, cb) => cb({ cancel: !/^(file|data):/.test(d.url) }));
    wc.on('console-message', (_, level, msg) => {
      if (level >= 2) errors.push(msg);
    });
    await win.loadFile(path.join(dir, 'index.html'));
    const ready = async (check) => {
      for (let n = 0; n < 100; n++) {
        if (await js(check)) return;
        await new Promise((resolve) => setTimeout(resolve, 50));
      }
      throw new Error('Report failed to render ' + check);
    };
    assert.deepEqual(await js('tot'), stats);
    assert(await js('groups.owners.length + groups.files.length + groups.controls.length === byId.size'));
    assert(
      await js(
        'active.title === "LogViewer" && !!document.querySelector(\'a[href*="/backend/log_review.go#L"]\')',
      ),
    );
    if (stats.scenes) {
      await ready('$("rune")?.width > 10 && $("electron")?.width > 10');
      assert(await js('$("pick").selectedOptions[0].textContent.includes("Review selection with AI")'));
      for (const [filter, key] of [
        ['click', 'clicked'],
        ['observed', 'observed'],
        ['seen', 'mounted'],
      ]) {
        await js('document.querySelector(\'[data-mode="controls"]\').click()');
        assert.equal(
          await js(`$('trace').value = '${filter}'; $('trace').onchange(); $('results').children.length`),
          stats.evidence[key].interactionCandidates,
        );
      }
      assert.equal(await js('groups.files.flatMap(x => x.rows).length'), stats.mapped);
      assert.equal(
        await js('groups.files.flatMap(x => x.rows).filter(x => !x.clipped && !x.pixels.changed).length'),
        stats.identicalFullRects,
      );
    } else {
      assert(await js('!$("pick") && $("obs").hidden && $("trace").hidden'));
    }
    for (const type of ['owners', 'files']) {
      await js(`document.querySelector('[data-mode="${type}"]').click()`);
      for (const [status, count] of Object.entries(stats[type])) {
        assert.equal(
          await js(`$('state').value = '${status}'; $('state').onchange(); $('results').children.length`),
          count,
        );
      }
    }
    assert(
      await js(
        `$('state').value = ''; $('query').value = 'DrainDialog'; $('query').oninput(); active.f.name.endsWith('DrainDialog.tsx')`,
      ),
    );
    assert(await js(`$('how').click(); $('method').open`));
    await js(`$('close').click(); location.hash = 'components/CloudDiscovery.tsx@CloudDiscovery'; true`);
    await ready('active.title === "CloudDiscovery"');
    for (const width of [1440, 1000, 780, 390]) {
      win.setContentSize(width, 840);
      await ready('innerWidth === ' + width);
      assert(await js('document.body.scrollWidth <= innerWidth'));
    }
    assert.deepEqual(errors, []);
    console.log('Report passed offline checks with', stats.scenes, 'replays.');
    app.quit();
  })
  .catch((error) => {
    console.error(error);
    app.exit(1);
  });
