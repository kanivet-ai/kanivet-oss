// Modify a temporary copy of the exact offline replay, keeping the original untouched.
const fs = require('node:fs'),
  path = require('node:path');
const dir = process.env.KANIVET_AUDIT_DIR;
if (!dir) throw Error('Use capture.sh');
let text = fs.readFileSync(path.resolve(__dirname, '../actions.cjs'), 'utf8');
function add(before, value) {
  if (text.split(before).length !== 2) throw Error('Review the updated replay script at ' + before);
  text = text.replace(before, () => value + '\n' + before);
}
function trace() {
  window.__clicks = [];
  document.addEventListener(
    'click',
    (event) => {
      const nodes = event.composedPath().filter((n) => n instanceof Element);
      const target = nodes.find((n) =>
        n.matches('button, a, input, select, [role=button], [role=tab], [role=menuitem], [role=checkbox]'),
      );
      const marked = nodes.filter((n) => n.hasAttribute('data-kanivet-source'));
      window.__clicks.push({
        source: (target || marked[0])?.getAttribute('data-kanivet-source') || null,
        path: marked.map((n) => n.getAttribute('data-kanivet-source')),
      });
    },
    true,
  );
}
function sources() {
  const nodes = [...document.querySelectorAll('body *')];
  return {
    clicks: window.__clicks,
    ids: nodes.map((n) => n.getAttribute('data-kanivet-source')),
    labels: nodes.flatMap((n) => {
      if (!['tree-node-label', 'bulk-action-item'].includes(n.className)) return [];
      const { x, y, width, height } = n.getBoundingClientRect();
      return [
        {
          id: n.getAttribute('data-kanivet-source'),
          key: n.className,
          name: [...n.childNodes]
            .filter((v) => v.nodeType === 3)
            .map((v) => v.nodeValue)
            .join('')
            .trim(),
          rect: [x, y, width, height],
          role: 'custom',
        },
      ];
    }),
    mounted: [
      ...new Set(
        nodes
          .filter(
            (n) =>
              n.getClientRects().length &&
              n.checkVisibility({ checkOpacity: true, checkVisibilityCSS: true }),
          )
          .map((n) => n.getAttribute('data-kanivet-source'))
          .filter(Boolean),
      ),
    ],
  };
}
add(
  '      for (const [, selector, value] of test.steps)',
  '      await wc.executeJavaScript(' + JSON.stringify('(' + trace.toString() + ')();true') + ');',
);
add(
  '      const image = await wc.capturePage();',
  '      tree.trace = await wc.executeJavaScript(' + JSON.stringify('(' + sources.toString() + ')()') + ');',
);
fs.writeFileSync(path.join(dir, 'parity/actions.cjs'), text);
