// Read the actual pinned git blobs. Do not execute Electron source to build the inventory.
const fs = require('node:fs');
const path = require('node:path');
const { execFileSync } = require('node:child_process');
const native = path.resolve(__dirname, '../..');
const pin = require('../reference.json');
const root = path.resolve(
  process.env.KANIVET_SOURCE ||
    (fs.existsSync(path.join(native, 'target/planning-source/.git'))
      ? path.join(native, 'target/planning-source')
      : path.dirname(native)),
);
const out = path.resolve(process.env.KANIVET_AUDIT_DIR || path.join(native, 'target/component-audit'));
const ts = require(
  require.resolve('typescript', {
    paths: [
      path.join(native, 'target/reference'),
      path.join(root, 'frontend'),
      path.resolve(native, '../frontend'),
    ],
  }),
);
const ui = /\.(tsx|jsx)$/;
const exclude = /(^|\/)(__tests__|__mocks__|test|tests|fixtures|stories)\/|\.(test|spec|stories|d)\.[jt]sx?$/;
const tagAttribute = 'data-kanivet-source';
const write = (file, data) => {
  fs.mkdirSync(path.dirname(file), { recursive: true });
  fs.writeFileSync(file, data);
};
function git(args, input) {
  return execFileSync('git', ['-C', root, ...args], { input, maxBuffer: 128 * 1024 * 1024 });
}
function blobs() {
  const files = git(['ls-tree', '-r', '-z', pin.revision, '--', 'frontend/src'])
    .toString()
    .split('\0')
    .map((row) => row.match(/^100\d+ blob ([\da-f]+)\tfrontend\/src\/(.+\.[jt]sx?)$/))
    .filter((row) => row && !exclude.test(row[2]));
  const bytes = git(['cat-file', '--batch'], files.map((r) => r[1] + '\n').join(''));
  let offset = 0;
  return new Map(
    files.map(([, oid, name]) => {
      const i = bytes.indexOf(10, offset);
      const [sha, kind, len] = bytes.toString('utf8', offset, i).split(' ');
      if (sha !== oid || kind !== 'blob') throw Error('Missing source ' + name);
      offset = i + 2 + Number(len);
      return [name, { oid, src: bytes.toString('utf8', i + 1, offset - 1) }];
    }),
  );
}
function resolveFile(graph, from, spec) {
  const base = spec.startsWith('.')
    ? path.posix.join(path.posix.dirname(from), spec)
    : spec.replace(/^@\//, '');
  for (const key of [base, base + '/index'])
    for (const extension of ['', '.tsx', '.ts', '.jsx', '.js'])
      if (graph.has(key + extension)) return key + extension;
}
function scan(name, src, graph, mark) {
  const file = ts.createSourceFile(name, src, ts.ScriptTarget.Latest, true);
  if (file.parseDiagnostics.length) throw Error('Parse error in ' + name);
  const position = (n) => {
    const p = file.getLineAndCharacterOfPosition(n.getStart(file));
    return { line: p.line + 1, column: p.character + 1 };
  };
  const symbols = [],
    sites = [],
    links = new Set(),
    edits = [];
  const compact = (s) => s.replace(/\s+/g, ' ').trim().slice(0, 104);
  function link(n) {
    if (!n || !ts.isStringLiteralLike(n)) return;
    const dest = resolveFile(graph, name, n.text);
    if (dest) links.add(dest);
  }
  function visit(n, owner) {
    if (
      (ts.isImportDeclaration(n) && !n.importClause?.isTypeOnly) ||
      (ts.isExportDeclaration(n) && !n.isTypeOnly)
    )
      link(n.moduleSpecifier);
    if (
      ts.isCallExpression(n) &&
      (n.expression.kind === ts.SyntaxKind.ImportKeyword || n.expression.getText(file) === 'require')
    )
      link(n.arguments[0]);
    if (ts.isFunctionDeclaration(n) || ts.isClassDeclaration(n) || ts.isVariableDeclaration(n)) {
      const id = n.name?.getText(file);
      if (id && /^[A-Z][A-Za-z0-9_$]*$/.test(id)) {
        const impl = ts.isVariableDeclaration(n) ? n.initializer : n;
        if (impl && (ts.isFunctionLike(impl) || ts.isClassDeclaration(impl) || ts.isCallExpression(impl))) {
          owner = { name: id, ...position(n), count: 0 };
          symbols.push(owner);
        }
      }
    }
    // Fragment-only renderers (for example LiveAge) do not create a host node.
    if (owner && ts.isJsxFragment(n)) owner.count++;
    const jsx = ts.isJsxOpeningElement(n) || ts.isJsxSelfClosingElement(n);
    const factory =
      ts.isCallExpression(n) && ['React.createElement', 'createElement'].includes(n.expression.getText(file));
    if (jsx || factory) {
      const tag = jsx
        ? n.tagName.getText(file)
        : n.arguments[0]?.getText(file)?.replace(/^['"]|['"]$/g, '') || 'element';
      const attrs = jsx
        ? n.attributes.properties
        : ts.isObjectLiteralExpression(n.arguments[1] || {})
          ? n.arguments[1].properties
          : [];
      const props = new Map(
        attrs
          .filter((a) => a.name)
          .map((a) => [a.name.getText(file).replace(/^['"]|['"]$/g, ''), a.initializer]),
      );
      const handlers = [...props.keys()].filter((k) => /^on[A-Z]/.test(k));
      const labels = ['aria-label', 'title', 'placeholder', 'label', 'role', 'data-testid']
        .map((k) => props.get(k))
        .filter(Boolean);
      let label = labels.length ? compact(labels[0].getText(file).replace(/^['"]|['"]$/g, '')) : '';
      if (!label && jsx && ts.isJsxElement(n.parent))
        label = compact(
          n.parent.children
            .filter(ts.isJsxText)
            .map((x) => x.text)
            .join(' '),
        );
      // These library primitives forward data attributes to the host button or item.
      const primitive =
        /^(?:(?:Tabs|Select|DropdownMenu|Collapsible)\.Trigger|Select\.Item|DropdownMenu\.(CheckboxItem|Item)|RDialog\.Close|Checkbox\.Root)$/.test(
          tag,
        );
      const control =
        primitive ||
        !!handlers.length ||
        /^(button|input|textarea|select|summary|option|a)$/.test(tag) ||
        ['role', 'tabIndex', 'href', 'contentEditable'].some((k) => props.has(k));
      if (owner) owner.count++;
      const site = { ...position(n), owner: owner?.line || 0, tag, control, handlers, label };
      const index = sites.push(site) - 1;
      if (mark && jsx && ((primitive && !props.has('asChild')) || /^[a-z][\w-]*$/.test(tag))) {
        edits.push([n.tagName.end, ' ' + tagAttribute + '="' + name + ':' + index + '"']);
      }
    }
    ts.forEachChild(n, (c) => visit(c, owner));
  }
  visit(file, null);
  let patched = src;
  for (const [index, insert] of edits.reverse())
    patched = patched.slice(0, index) + insert + patched.slice(index);
  return { patched, sites, symbols: symbols.filter((x) => x.count), links: [...links] };
}
function build(stage) {
  const input = blobs(),
    records = [],
    edges = new Map();
  for (const [name, { oid, src }] of input) {
    const { patched, sites, symbols, links } = scan(name, src, input, !!stage);
    edges.set(name, links);
    if (!ui.test(name) && !sites.length) continue;
    records.push({ name, oid, symbols, sites });
    if (stage && patched !== src) {
      const target = path.join(stage, 'src', name);
      if (fs.readFileSync(target, 'utf8') !== src) throw Error('Stale staging source ' + name);
      write(target, patched);
    }
  }
  const reachable = new Set(['index.tsx']);
  for (const path of reachable) for (const child of edges.get(path) || []) reachable.add(child);
  for (const r of records) {
    r.reachable = reachable.has(r.name);
    r.parents = [...edges].filter(([, links]) => links.includes(r.name)).map(([key]) => key);
  }
  return { revision: pin.revision, typescript: ts.version, entry: 'index.tsx', records };
}
module.exports = { build, scan, root, out, native, pin };
if (require.main === module) {
  const stage = process.argv.includes('--instrument') ? path.join(out, 'target/reference') : null;
  const index = build(stage);
  write(path.join(out, 'inventory.json'), JSON.stringify(index));
  const rows = index.records;
  console.log(
    rows.length +
      ' UI source files, ' +
      rows.reduce((n, r) => n + r.symbols.length, 0) +
      ' named JSX owners, ' +
      rows.reduce((n, r) => n + r.sites.filter((x) => x.control).length, 0) +
      ' interaction candidates.',
  );
}
