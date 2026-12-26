// Read-only Kanivet renderer probe. Run via electron.sh so HOME and OS paths are also isolated.
const { app, BrowserWindow } = require('electron');
const fs = require('node:fs');
const path = require('node:path');
const assert = require('node:assert/strict');
const { fileURLToPath } = require('node:url');
const plan = require('./electron-cases.cjs');
const root = path.resolve(__dirname, '../..');
const base = path.join(root, 'target/reference');
const build = fs.realpathSync(path.join(base, 'build'));
const out = path.join(root, 'target/readonly');
const scratch = fs.realpathSync(process.env.KANIVET_READONLY_TMP);
assert(scratch.startsWith(fs.realpathSync(out) + '/electron-'));
assert.equal(process.env.HOME, scratch);
assert.equal(process.versions.electron, '28.3.3');
const ref = require('../reference.json');
const { execFileSync } = require('node:child_process');
const repo = fs.existsSync(path.join(root, 'target/planning-source/.git'))
  ? path.join(root, 'target/planning-source')
  : path.dirname(root);
const git = (...args) => execFileSync('git', ['-C', repo, ...args]);
assert.equal(git('rev-parse', ref.revision).toString().trim(), ref.revision);
for (const file of ['fixture.json', 'reference.tsx', 'desktop-fixture.tsx'])
  assert(
    fs.readFileSync(path.join(base, file)).equals(fs.readFileSync(path.join(root, 'parity', file))),
    'Rebuild reference ' + file,
  );
const scopes = new Set(plan.map((r) => r.scope));
assert.equal(scopes.size, plan.length);
for (const source of new Set(plan.flatMap((r) => r.actions.map((a) => a.source)))) {
  const file = 'src/components/' + source;
  assert(
    git('show', ref.revision + ':frontend/' + file).equals(fs.readFileSync(path.join(base, file))),
    'Unpinned component ' + file,
  );
}
const only = process.argv.filter((s) => s.startsWith('--only=')).flatMap((s) => s.slice(7).split(','));
assert(only.every((s) => scopes.has(s)));
const resultFile = path.join(out, only.length ? 'electron-subset.json' : 'electron.json');
const shots = path.join(out, only.length ? 'electron-subset' : 'electron-shots');
fs.mkdirSync(shots, { recursive: true });
app.setPath('userData', scratch);
app.setPath('sessionData', scratch);
app.disableHardwareAcceleration();
app.commandLine.appendSwitch('disable-background-networking');
app.commandLine.appendSwitch('force-color-profile', 'srgb');
app.on('window-all-closed', () => {});
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const isolation = { blockedReads: 0, blockedContextSync: 0, blockedStatusQueries: 0, rejectedEffects: [] };
const results = [];
const inventory = [];
const skipped = [
  {
    scope: 'Integrations',
    reason:
      'The offline reference fixture supplies Helm only. No disabled integrations exist, so the Not detected fold is unavailable in Electron.',
  },
  {
    scope: 'Cluster and cloud',
    reason: 'No kubeconfig refresh, discovery, import, alias change, credential operation, save or login.',
  },
  {
    scope: 'Resource changes',
    reason:
      'No writes, submit, delete, restart, finalizer, sync or other mutation. Compare is handled by the in-memory stub.',
  },
  {
    scope: 'External actions',
    reason:
      'No shell, agent send, API tools, image fetch, port forwarding, downloads, clipboard, browser or OS menu operations.',
  },
  {
    scope: 'Settings',
    reason:
      'No changes to persistent application preferences. UI filters and disclosures use an in-memory test session.',
  },
  {
    scope: 'Coverage',
    reason:
      'Only reviewed controls in the specified sample states are attempted. Other source components and alternate data states remain unverified.',
  },
];
function block(scope, effect) {
  isolation.rejectedEffects.push({ scope, effect });
}
function isolated(scope) {
  const w = new BrowserWindow({
    show: false,
    width: 1440,
    height: 900,
    frame: false,
    webPreferences: {
      sandbox: true,
      contextIsolation: true,
      nodeIntegration: false,
      backgroundThrottling: false,
      partition: 'readonly-' + scope,
    },
  });
  const wc = w.webContents,
    session = wc.session;
  assert(!session.isPersistent());
  session.webRequest.onBeforeRequest((d, cb) => {
    let allow = false;
    if (d.url.startsWith('file:') && d.method === 'GET') {
      try {
        const real = fs.realpathSync(fileURLToPath(d.url));
        allow = real.startsWith(build + path.sep);
      } catch {}
    }
    if (!allow) {
      // The desktop app automatically attempts context sync and a batch health
      // query on startup. Cancel both before transport and account for them.
      const pathName = new URL(d.url).pathname;
      if (d.method === 'POST' && pathName === '/api/v1/mcp/context') isolation.blockedContextSync++;
      else if (d.method === 'POST' && pathName === '/api/v1/clusters/status/batch')
        isolation.blockedStatusQueries++;
      else if (!['GET', 'OPTIONS', 'HEAD'].includes(d.method))
        block(scope, 'blocked ' + d.method + ' ' + d.resourceType + ' ' + pathName);
      else isolation.blockedReads++;
    }
    cb({ cancel: !allow });
  });
  session.setPermissionCheckHandler(() => false);
  session.setPermissionRequestHandler((wc, p, cb) => cb(false));
  session.on('will-download', (e) => {
    e.preventDefault();
    block(scope, 'download');
  });
  wc.setWindowOpenHandler(() => {
    block(scope, 'external window');
    return { action: 'deny' };
  });
  wc.on('will-navigate', (e) => {
    e.preventDefault();
    block(scope, 'navigation');
  });
  wc.on('will-attach-webview', (e) => {
    e.preventDefault();
    block(scope, 'webview');
  });
  return w;
}
// Executed in the fixture, independent of application components.
function renderer() {
  const clean = (s) => (s || '').trim().replace(/\s+/g, ' ');
  const text = (e) => clean(e.querySelector('.property-group-title')?.textContent || e.textContent);
  const label = (e) =>
    clean(
      e.getAttribute('aria-label') || e.title || e.placeholder || text(e) || e.closest('label')?.textContent,
    );
  const query = (sel) => {
    const [css, match] = sel.split('|');
    return [...document.querySelectorAll(css)].filter((e) => !match || text(e) === match);
  };
  let retainedTab;
  const observe = ([selector, prop, value]) => {
    const nodes = query(selector),
      e = nodes[0];
    if (prop === 'preserve-tab') {
      return clicked && nodes.length === 1 && retainedTab?.isConnected === true &&
        e.querySelector('.resource-list-tabs-list [role="tab"]') === retainedTab &&
        e.querySelector('.resource-table') !== null;
    }
    if (prop === 'count') return nodes.length;
    if (!e) return null;
    if (prop === 'contains') return text(e).includes(value) ? value : '';
    if (prop === 'first' || prop === 'text') return text(e);
    if (prop === 'lv-on') return e.classList.contains('lv-on');
    if (prop === 'scope') return e.value;
    if (prop === 'checked') return e.checked;
    if (prop === 'draft') return e instanceof HTMLTextAreaElement ? e.value : null;
    return e.getAttribute(prop);
  };
  let clicked = false,
    pressed = false,
    contextMenu = false,
    armed = null;
  let scopeChanged = false;
  window.addEventListener('change', (event) => {
    if (event.isTrusted && event.target === armed && armed?.matches('.net-header-actions select.net-ns-select'))
      scopeChanged = true;
  }, true);
  const effects = [];
  const deny = () => {
    effects.push('clipboard');
    throw Error('Clipboard disabled');
  };
  Object.defineProperty(navigator, 'clipboard', {
    value: { write: deny, writeText: deny, read: deny, readText: deny },
  });
  for (const name of ['copy', 'cut', 'paste', 'submit', 'drop'])
    window.addEventListener(
      name,
      (e) => {
        effects.push(name);
        e.preventDefault();
        e.stopImmediatePropagation();
      },
      true,
    );
  for (const name of ['pointerdown', 'mousedown', 'mouseup', 'pointerup', 'click', 'contextmenu']) {
    window.addEventListener(
      name,
      (e) => {
        const path = e.composedPath();
        const button = e.target.closest('button,a,[role=button],input,select,[role=menuitem]');
        const hit =
          armed &&
          armed.isConnected &&
          path.includes(armed) &&
          (!button || button === armed || button.contains(armed));
        if (!hit) {
          e.preventDefault();
          e.stopImmediatePropagation();
          return;
        }
        if (name === 'contextmenu' && e.button === 2) contextMenu = true;
        if (name === 'click') clicked = true;
        if (name === 'pointerdown') pressed = true;
      },
      true,
    );
  }
  const ready = () => !!document.querySelector('.cluster-selector-modal,.resource-table');
  const inventory = () =>
    [
      ...document.querySelectorAll('button,[role=button],input[type=checkbox],.bulk-action-item,summary'),
    ].flatMap((e) => {
      const r = e.getBoundingClientRect();
      if (
        r.width <= 0 ||
        r.height <= 0 ||
        r.right <= 0 ||
        r.bottom <= 0 ||
        r.left >= innerWidth ||
        r.top >= innerHeight
      )
        return [];
      return [
        {
          label: label(e).slice(0, 100),
          kind: e.tagName,
          key: clean(e.className).split(' ')[0],
          disabled: e.matches(':disabled,[aria-disabled=true]'),
        },
      ];
    });
  const target = (action, arm) => {
    const nodes = query(action.selector);
    if (!nodes.length) return { blocked: 'no target' };
    if (nodes.length > 1 && action.index == null)
      return { blocked: 'ambiguous target (' + nodes.length + ')' };
    const e = nodes[action.index || 0];
    if (!e || e.matches(':disabled,[aria-disabled=true]') || e.closest('[inert],a,[aria-hidden=true]'))
      return { blocked: 'disabled or unavailable' };
    if (action.emptySelection && window.getSelection().toString()) return { blocked: 'unexpected selection' };
    if (!arm) {
      e.scrollIntoView({ block: 'nearest', inline: 'nearest', behavior: 'instant' });
      const rect = e.getBoundingClientRect();
      return { x: Math.floor(rect.left + rect.width / 2), y: Math.floor(rect.top + rect.height / 2) };
    }
    const r = e.getBoundingClientRect(),
      x = Math.floor(r.left + r.width / 2),
      y = Math.floor(r.top + r.height / 2);
    const actual = document.elementFromPoint(x, y);
    if (
      !actual ||
      !e.contains(actual) ||
      !e.checkVisibility({ checkOpacity: true, checkVisibilityCSS: true })
    )
      return { blocked: 'not hittable', label: label(e) };
    clicked = false;
    pressed = false;
    contextMenu = false;
    scopeChanged = false;
    armed = e;
    if (action.activation === 'typeahead') {
      if (!armed.matches('.net-header-actions select.net-ns-select')) throw Error('Unapproved select');
      armed.focus();
      if (document.activeElement !== armed) throw Error('Namespace selector cannot take focus');
    }
    if (action.check[1] === 'preserve-tab') {
      // Only a second close in the one-pane Pods fixture is safe here.
      const leaves = query('.center-pane-split-leaf');
      const tabs = query('.resource-list-tabs-list [role="tab"]');
      if (!/^pane-(horizontal|vertical)[.]guard$/.test(action.id) ||
          leaves.length !== 1 || tabs.length !== 1 || !leaves[0].contains(e) ||
          !e.matches('.close-pane-button') || !leaves[0].querySelector('.resource-table'))
        return { blocked: 'expected one populated pane' };
      retainedTab = tabs[0];
    }
    return {
      x,
      y,
      label: label(e),
      role: e.getAttribute('role') || e.tagName,
      element: e.tagName,
      before: observe(action.check),
    };
  };
  window.__probe = {
    ready,
    target,
    observe,
    inventory,
    effects,
    clicked: () => clicked,
    pressed: () => pressed,
    contextMenu: () => contextMenu,
    scopeChanged: () => scopeChanged,
    disarm: () => {
      armed = null;
    },
  };
  return document.fonts.ready.then(() => true);
}
async function play(route) {
  const { scene, scope, actions } = route;
  const w = isolated(scope);
  const wc = w.webContents;
  const call = (name, ...args) =>
    wc.executeJavaScript('window.__probe.' + name + '(...' + JSON.stringify(args) + ')');
  const effectsBefore = isolation.rejectedEffects.length;
  const items = new Map();
  let predecessor = null;
  const sample = async () => {
    for (const item of await call('inventory')) items.set(JSON.stringify(item), item);
  };
  try {
    await wc.loadFile(path.join(build, 'index.html'), { query: { scene, theme: 'dark' } });
    await wc.executeJavaScript('(' + renderer.toString() + ')()');
    for (let i = 0; i < 40 && !(await call('ready')); i++) await sleep(50);
    await sleep(350);
    await sample();
    for (const step of actions) {
      const { id, selector, check, nativeKey, source } = step;
      const [query, prop, expected] = check;
      const row = {
        id,
        scene,
        scope,
        source,
        selector,
        label: selector,
        nativeKey: nativeKey ?? null,
        expected,
        query,
        prop,
        observed: null,
        status: 'blocked',
        clicked: false,
      };
      results.push(row);
      if (predecessor) {
        row.reason = 'prerequisite ' + predecessor;
        continue;
      }
      if (isolation.rejectedEffects.length !== effectsBefore) throw Error('rejected operation ' + scope);
      let pos;
      for (let i = 0; i < 18; i++) {
        pos = await call('target', step, false);
        if (!pos.blocked && step.hover) wc.sendInputEvent({ type: 'mouseMove', x: pos.x, y: pos.y });
        await sleep(42);
        if (!pos.blocked) pos = await call('target', step, true);
        if (!pos.blocked) break;
      }
      if (pos.blocked) {
        row.reason = pos.blocked;
        predecessor = id;
        console.log('blocked', id, row.reason);
        continue;
      }
      Object.assign(row, pos);
      if (row.before === expected) {
        row.reason = 'postcondition already true';
        predecessor = id;
        console.log('blocked', id, row.reason);
        continue;
      }
      if (step.type) {
        assert.equal(pos.element, 'INPUT');
        row.input = step.type;
      }
      const { x, y } = pos;
      if (step.shift) {
        assert.match(step.id, /^selection\.(forward|backward)$/);
        row.shift = true;
      }
      const secondary = step.activation === 'contextmenu';
      if (secondary) assert.equal(id, 'tabmenu.open');
      const typeahead = step.activation === 'typeahead';
      if (typeahead) {
        const letter = {'net-scope.platform':'p', 'net-scope.shop':'s', 'net-scope.reset':'a'}[id];
        assert(letter && pos.element === 'SELECT' && prop === 'scope');
        // Chromium carries its select search prefix over a tab switch.
        // Let it expire before entering the next independent name.
        if (id !== 'net-scope.platform') await sleep(1150);
        for (const type of ['keyDown','char','keyUp']) wc.sendInputEvent({type, keyCode:letter});
      } else for (const type of ['mouseDown', 'mouseUp'])
        wc.sendInputEvent({ type, x, y, button: secondary ? 'right' : 'left', clickCount: 1,
          ...(step.shift ? { modifiers: ['shift'] } : {}) });
      await sleep(78);
      row.clicked = await call('clicked');
      row.pressed = await call('pressed');
      row.activation = step.activation || 'click';
      row.activated = typeahead ? await call('scopeChanged') : secondary ? await call('contextMenu') : row.clicked || (step.activation === 'pointerdown' && row.pressed);
      await call('disarm');
      if (row.clicked && step.type) await wc.insertText(step.type);
      for (let i = 0; i < 30; i++) {
        row.observed = await call('observe', check);
        if (row.observed === expected || !row.activated) break;
        await sleep(48);
      }
      await sleep(115);
      row.observed = await call('observe', check);
      if (row.activated && row.observed === expected) {
        row.status = 'passed';
      } else {
        row.status = 'failed';
        row.reason = row.activated ? 'postcondition differed' : 'requested target did not receive the activation';
        predecessor = id;
        console.log('failed', id, row.reason, row.observed, 'expected', expected);
      }
      if ((['isolation','rates','net-scope'].includes(scope) && !id.endsWith('.open')) ||
          (scope === 'ports' && !['ports.open','ports.from','ports.to'].includes(id))) {
        // Read rendered cells independently of the filter button state.
        row.network = await wc.executeJavaScript(`(() => {
          const text = sel => document.querySelector(sel)?.textContent?.trim() ?? '';
          const ns = document.querySelector('select.net-ns-select')?.value ?? '';
          const columns = (section, attr, index) =>
            text(section + ' [role=row]:not(.net-th) [' + attr + '=cell]:nth-child(' + index + ')');
          if (document.querySelector('.net-coverage')) {
            const workloads = '.net-coverage .net-table:not(.net-table--policies)';
            const policies = '.net-table--policies';
            return {
              view: 'coverage', ns, tiles: [...document.querySelectorAll('.net-tile-value')].map(e=>e.textContent.trim()),
              workload: text(workloads + ' .resource-link'), status: columns(workloads,'role',3),
              ingress: text(workloads + ' [role=cell]:nth-child(4) .resource-link'),
              policy: text(policies + ' .resource-link'), rules: columns(policies,'role',5),
              empty: text('.net-coverage .net-empty-text'), noPolicies: text('.net-coverage .net-empty-title')
            };
          }
          if (document.querySelector('.net-traffic')) {
            const cell = n => columns('.net-table--flows','role',n);
            return {
              view: 'traffic', ns, summary: text('.net-traffic .net-section-label'),
              window: text('.net-traffic .net-filter [aria-pressed=true]'),
              protocol: cell(3), rate: cell(4), errors: cell(5), p95: cell(6),
              empty: text('.net-traffic .net-empty-text'),
            };
          }
          const targets = [...document.querySelectorAll('.net-form .net-picker-value .ap-truncate')];
          return {
            view: 'path', targets: targets.map(t => t.textContent.trim()),
            protocol: document.querySelector('.net-proto select')?.value,
            port: document.querySelector('.net-port-input')?.value,
            summary: text('.net-verdict-summary'),
            review: !!document.querySelector('.net-probe-confirm')
          };
        })()`);
      }
      if (['offline', 'dropped', 'syncing', 'stale'].includes(scope)) {
        // React reserves the banner height first. Wait through its 500 ms
        // quiet period and 150 ms fade before sampling the visible state.
        if (id === 'stale.retry' || scope === 'syncing') await sleep(740);
        row.interruption = await wc.executeJavaScript(`(() => {
          const read = sel => document.querySelector(sel)?.textContent?.trim() || '';
          const strip = document.querySelector('.list-freshness-banner');
          if (strip && !strip.checkVisibility({checkOpacity:true,checkVisibilityCSS:true}))
            throw Error('List banner did not finish appearing');
          return {
            header: read('.resource-controls .item-count'),
            title: read('.disconnected-overlay-title'),
            description: read('.disconnected-overlay-message'),
            freshness: read('.list-freshness-text'),
            rows: document.querySelectorAll('tr.resource-row').length
          };
        })()`);
      }
      if (scope === 'tree' || scope === 'namespace') {
        // Read the labels and counts from painted nodes. A selected list's row count
        // is separate from the cluster total shown beside its resource kind.
        row.sidebar = await wc.executeJavaScript(`(() => {
          const badges = [...document.querySelectorAll('.tree-node-count')].filter(e =>
            e.checkVisibility({checkOpacity:true,checkVisibilityCSS:true}));
          return badges.map(e => ({
            name: e.closest('.tree-node-content').querySelector('.tree-node-label').textContent.trim(),
            count: e.textContent.trim(),
          }));
        })()`);
        if (scope === 'namespace')
          row.visibleRows = await wc.executeJavaScript("document.querySelectorAll('tr.resource-row').length");
      }
      const effects = await wc.executeJavaScript('window.__probe.effects');
      if (effects.length || isolation.rejectedEffects.length !== effectsBefore)
        throw Error('blocked side effect in ' + id + ': ' + effects);
      await sample();
      if (
        step === actions.at(-1) ||
        row.status !== 'passed' ||
        [
          'path-draft.explain',
          'path-draft.review',
          'net-pin.pin',
          'path.from',
          'path.to',
          'path.cart',
          'ports.checkout',
          'ports.metrics',
          'ports.options',
          'ports.http',
          'ports.swap',
          'isolation.report',
          'isolation.open-only',
          'isolation.partial',
          'isolation.isolated',
          'rates.report',
          'rates.1h',
          'net-scope.platform',
          'net-scope.traffic',
          'net-scope.shop',
          'net-scope.coverage',
          'stale.collapse',
          'quick.one',
          'quick.empty',
          'quick.available',
          'quick.none',
          'namespace.open',
          'namespace.search',
          'namespace.choose',
          'namespace.reopen',
          'members.open',
          'members.empty',
          'categories.list',
          'categories.network',
          'indexed.query',
          'indexed.east',
          'tabmenu.open',
          'tabmenu.split',
          'palette.query',
          'palette.commands',
          'palette.contexts',
          'compare.open',
          'baseline.choose',
          'compare.inline',
          'compare.drift-A',
          'compare.drift-B',
          'selection.remove',
          'cloud.open',
          'chat.review',
          'logs.only',
          'topology.open',
          'inspector.more',
          'path.check',
          'path.review',
          'draft-fix.prompt',
          'draft-fix.ask',
          'inspector.History',
          'inspector.timeline-Revisions',
          'inspector.timeline-Events',
          'pane-horizontal.open',
          'pane-horizontal.close',
          'pane-vertical.close',
          'pane-vertical.open',
          'shortcuts.open',
          'shortcuts.edit',
          'network.open',
          'network.forwards',
          'network.create',
          'network.service',
          'network.reopen',
          'network.pod',
          'accounts.open',
          'groups.form',
        ].includes(id)
      ) {
        row.frame = path.basename(shots) + '/' + id + '.png';
        // Link each capture to the exact successful step that produced it.
        // Old files in a reused output directory are never valid evidence.
        // A busy renderer can still be fading the overlay after the click
        // assertion. Wait for short transitions, never infinite spinners.
        await wc.executeJavaScript(`(async () => {
          await document.fonts.ready;
          const transitions = document.getAnimations().filter(a =>
            a.playState === 'running' && a.effect?.getComputedTiming().endTime <= 500);
          await Promise.race([
            Promise.allSettled(transitions.map(a => a.finished)),
            new Promise(resolve => setTimeout(resolve, 750)),
          ]);
          await new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(() => resolve(true))));
        })()`);
        const png = (await wc.capturePage()).toPNG();
        row.sha256 = require('node:crypto').createHash('sha256').update(png).digest('hex');
        fs.writeFileSync(path.join(out, row.frame), png);
      }
    }
    inventory.push({ scope, scene, buttons: [...items.values()] });
    console.log(
      scope,
      results.filter((v) => v.scope === scope && v.status === 'passed').length,
      'of',
      actions.length,
    );
  } finally {
    w.destroy();
  }
}
app
  .whenReady()
  .then(async () => {
    for (const route of plan) if (!only.length || only.includes(route.scope)) await play(route);
    const summary = {
      planned: results.length,
      attempted: results.filter((x) => x.activated || x.status === 'failed').length,
      passed: results.filter((x) => x.status === 'passed').length,
      failed: results.filter((x) => x.status === 'failed').length,
      blocked: results.filter((x) => x.status === 'blocked').length,
      confirmedClicks: results.filter((x) => x.clicked).length,
      distinctTargets: new Set(results.filter((x) => x.activated).map((x) => x.selector)).size,
      confirmedPointerDownOnly: results.filter((x) => x.activated && !x.clicked && x.activation === 'pointerdown').length,
      confirmedTypeahead: results.filter((x) => x.activated && x.activation === 'typeahead').length,
      confirmedSecondary: results.filter((x) => x.activated && x.activation === 'contextmenu').length,
      journeys: inventory.length,
    };
    console.log(summary, isolation);
    const report = {
      revision: ref.revision,
      electron: process.versions.electron,
      summary,
      results,
      inventory,
      skipped,
      isolation,
    };
    fs.writeFileSync(resultFile, JSON.stringify(report, null, 2) + '\n');
    app.exit(summary.failed || summary.blocked || isolation.rejectedEffects.length ? 1 : 0);
  })
  .catch((e) => {
    console.error(e, isolation);
    app.exit(1);
  });
