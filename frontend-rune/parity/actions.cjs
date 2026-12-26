const { app, BrowserWindow, nativeTheme } = require('electron');
const fs = require('node:fs'),
  path = require('node:path');
const dir = path.resolve(__dirname, '../target/actions');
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
  // Static evidence for controls.cjs. Keep separate from the geometry export.
  // Read only. Do not focus controls, dispatch events, or record input values.
  const controls = [];
  const selector =
    'button,input:not([type=hidden]),textarea,select,summary,a[href],[contenteditable=true]';
  const actionRole =
    /^(button|link|checkbox|radio|switch|tab|textbox|searchbox|combobox|menuitem|menuitemcheckbox|menuitemradio|option|spinbutton|slider|treeitem)$/;
  const compact = (value) => (value || '').trim().replace(/\s+/g, ' ').slice(0, 160);
  const scope =
    '[role=dialog],[role=alertdialog],[aria-modal=true],.ai-chat-panel,.cluster-selector-modal,.command-palette-overlay';
  const roles = {
    BUTTON: 'button',
    SELECT: 'combobox',
    TEXTAREA: 'textbox',
    A: 'link',
    SUMMARY: 'button',
  };
  const inputRoles = {
    checkbox: 'checkbox',
    radio: 'radio',
    search: 'searchbox',
    range: 'slider',
    number: 'spinbutton',
    button: 'button',
    submit: 'button',
    reset: 'button',
  };
  nodes.forEach((n, index) => {
    if (!(n instanceof HTMLElement)) return;
    const role = n.getAttribute('role');
    let source = n.matches(selector) ? 'html' : actionRole.test(role) ? 'role' : '';
    if (!source && n.tabIndex >= 0) source = 'tabindex';
    if (
      !source &&
      !n.parentElement?.closest(selector) &&
      getComputedStyle(n).cursor === 'pointer' &&
      getComputedStyle(n.parentElement).cursor !== 'pointer'
    )
      source = 'cursor';
    if (!source) return;
    const { x, y, width, height } = n.getBoundingClientRect();
    if (
      width <= 0 ||
      height <= 0 ||
      x >= innerWidth ||
      y >= innerHeight ||
      x + width <= 0 ||
      y + height <= 0
    )
      return;
    if (!n.checkVisibility({ checkOpacity: true, checkVisibilityCSS: true })) return;
    const labelled = (n.getAttribute('aria-labelledby') || '')
      .split(/\s+/)
      .map((id) => document.getElementById(id)?.innerText)
      .join(' ')
      .trim();
    const label = Array.from(n.labels || [], (e) => e.innerText)
      .join(' ')
      .trim();
    const isField = n.matches('input,textarea,select,[contenteditable=true]');
    const text = isField ? '' : compact(n.innerText);
    const name = compact(
      labelled ||
        n.getAttribute('aria-label') ||
        label ||
        text ||
        n.title ||
        n.getAttribute('placeholder'),
    );
    const root = n.closest(scope);
    const hit = document.elementFromPoint(
      (Math.max(0, x) + Math.min(innerWidth, x + width)) / 2,
      (Math.max(0, y) + Math.min(innerHeight, y + height)) / 2,
    );
    controls.push({
      index,
      tag: n.tagName,
      key: compact(n.className),
      source,
      role: actionRole.test(role)
        ? role
        : roles[n.tagName] ||
          (n.tagName === 'INPUT' ? inputRoles[n.type] || 'textbox' : role || 'unknown'),
      name,
      text,
      title: compact(n.title),
      placeholder: compact(n.getAttribute('placeholder')),
      rect: [x, y, width, height],
      scope: root ? compact(root.className || root.tagName) : '',
      disabled: n.matches(':disabled,[aria-disabled=true]'),
      hidden: !!n.closest('[inert],[aria-hidden=true]'),
      centerHit: !!hit && n.contains(hit),
    });
  });
  return {
    controls,
    viewport: [innerWidth, innerHeight],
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
            if (n.childNodes.length !== 1 || n.firstChild.nodeType !== 3)
              return null;
            const range = document.createRange();
            range.selectNodeContents(n);
            return range.getClientRects().length === 1
              ? range.getBoundingClientRect().width
              : null;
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
    app.on('window-all-closed', () => {});
    function windowFor(width, height) {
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
      windows.set(w.id, w);
      return wc;
    }
    const operations = process.argv.includes('--operations');
    const steps = require(operations ? './paired.json' : './action-set.json');
    for (const [name, test] of Object.entries(steps)) {
      if (
        !operations &&
        !process.argv.includes('--all') &&
        !process.argv.includes(name)
      )
        continue;
      if (
        operations &&
        process.argv.includes('--only') &&
        !process.argv.includes(name)
      )
        continue;
      const scene = test.scene,
        theme = 'dark',
        width = 1440,
        height = 900;
      const wc = windowFor(width, height);
      nativeTheme.themeSource = theme;
      await wc.loadFile(
        path.resolve(__dirname, '../target/reference/build/index.html'),
        { query: { scene, theme } },
      );
      await sleep(1150);
      await wc.executeJavaScript('document.fonts.ready.then(()=>true)');
      // Trigger normal renderer callbacks. Keep the system clipboard untouched.
      await wc.executeJavaScript(
        `Object.defineProperty(navigator,'clipboard',{value:{writeText:async text=>{window.copied=text;}}});true`,
      );
      if (test.scene === 'pods' && operations)
        await wc.executeJavaScript(
          "document.querySelectorAll('.tree-node-label').forEach(e=>e.dataset.parity=e.textContent);true",
        );
      for (const [, selector, value] of test.steps) {
        if (selector.includes('data-inspect')) {
          await wc.executeJavaScript(
            "document.querySelectorAll('button.property-group-trigger').forEach(e=>e.dataset.inspect=e.querySelector('.property-group-title')?.textContent);true",
          );
        }
        const pos = await wc.executeJavaScript(
          `(()=>{const e=document.querySelector(${JSON.stringify(selector)});if(!e)return null;const r=e.getBoundingClientRect();return {x:Math.floor(r.x+r.width/2),y:Math.floor(r.y+r.height/2)}})()`,
        );
        if (!pos) throw Error('Missing ' + name + ' ' + selector);
        if (selector.startsWith('.tree-sidebar-pin')) {
          // The hidden Electron window has no OS hover. Activate the actual
          // button through its DOM event, then check the resulting pin state.
          await wc.executeJavaScript(`document.querySelector(${JSON.stringify(selector)}).click();true`);
        } else {
          for (const type of ['mouseDown', 'mouseUp'])
            wc.sendInputEvent({ type, ...pos, button: 'left', clickCount: 1 });
        }
        await sleep(175);
        if (value && test.scene === 'pods') {
          await wc.executeJavaScript(
            `(()=>{const e=document.querySelector(${JSON.stringify(selector)});Object.getOwnPropertyDescriptor(HTMLInputElement.prototype,'value').set.call(e,${JSON.stringify(value)});e.dispatchEvent(new Event('input',{bubbles:true}));return true})()`,
          );
          await sleep(580);
        } else if (value) {
          await wc.insertText(value);
          await sleep(520);
        }
      }
      if (name === 'pin-workloads' && !(await wc.executeJavaScript(
        "!!document.querySelector('.tree-sidebar-pin[title=\"Unpin Workloads\"]')",
      ))) throw Error('Pin click missed the Workloads button');
      await wc.executeJavaScript('document.activeElement?.blur();true');
      await sleep(390);
      const tree = await wc.executeJavaScript('(' + inspect.toString() + ')()');
      if (
        name === 'topology' &&
        (tree.text.includes('Could not load the topology') ||
          tree.elements.filter((e) => e.key === 'topo-node-name').length !== 3)
      )
        throw Error('Missing focus graph');
      if (tree.text.includes('This view ran into an error') ||
        (name === 'compare' && !tree.text.includes('2 changed')))
        throw Error('Failed to render ' + name);
      const image = await wc.capturePage();
      const file = path.join(output, name);
      tree.inputs = await wc.executeJavaScript(
        'Array.from(document.querySelectorAll("input"),e=>e.value).filter(s=>s&&s!=="on")',
      );
      tree.logLines = await wc.executeJavaScript(
        'Array.from(document.querySelectorAll(".lv-text"),l=>l.textContent)',
      );
      if (scene === 'logs' && name !== 'search' && name !== 'controls') {
        tree.copied = await wc.executeJavaScript(
          `(async()=>{document.querySelector('[title="Copy visible logs"]').click();await Promise.resolve();return window.copied})()`,
        );
      }
      if (tree.copied !== undefined) {
        tree.download = await wc.executeJavaScript(`(async()=>{
          let data,filename;
          URL.createObjectURL = (blob)=>{data=blob;return 'blob:test'};
          HTMLAnchorElement.prototype.click=function(){filename=this.download};
          document.querySelector('[title="Download logs"]').click();
          return {filename, text:await data.text()};
        })()`);
      }
      console.log(
        name,
        tree.text.match(
          /.{0,7} items?|.{0,9} lines|.{0,7} hits|.{0,20}matching/g,
        ),
        tree.logLines.length,
        tree.copied?.split('\n')?.length,
      );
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
      BrowserWindow.fromWebContents(wc).destroy();
      if (!tree.elements.length) throw Error('Empty renderer');
    }
    app.exit();
  })
  .catch((e) => {
    console.error(e);
    app.exit(1);
  });
