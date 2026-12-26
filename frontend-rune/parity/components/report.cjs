// Produce an offline review bundle. No server, React runtime or backend required.
const { hash, audit, states } = require('./audit.cjs');
const { native } = require('./inventory.cjs');
const path = require('node:path');
const fs = require('node:fs');
const assert = require('node:assert/strict');
const target = path.join(native, 'target');
const output = path.resolve(
  process.env.KANIVET_REPORT_DIR ||
    path.join(target, 'component-audit', process.env.KANIVET_AUDIT_DIR ? 'replay' : 'source'),
);
const data = audit(process.env.KANIVET_AUDIT_DIR);
const { files, scenes, pin, nativeRevision } = data;
const root = 'https://github.com/' + pin.repository + '/blob/';
const ref = (f, line) => root + pin.revision + '/frontend/src/' + f.name + '#L' + (line || 1);
const links = (f) =>
  f.refs.map((r) => root + nativeRevision + '/frontend-rune/' + r.file + '#L' + r.line).join('\n');
fs.mkdirSync(output, { recursive: true });
function save(name, bytes) {
  fs.writeFileSync(path.join(output, name), bytes);
}
function csv(name, rows) {
  const quote = (v) => {
    let text = String(v ?? '');
    if (typeof v === 'string' && /^\s*[+=@-]/.test(text)) text = "'" + text;
    return '"' + text.replaceAll('"', '""') + '"';
  };
  save(name, rows.map((r) => r.map(quote).join(',')).join('\r\n') + '\r\n');
}
const sites = new Map();
const owners = files.flatMap((f) =>
  f.owners.map((o) => ({ f, o, sites: f.sites.filter((s) => o.line === s.owner) })),
);
const controls = [];
for (const f of files)
  for (const s of f.sites) {
    sites.set(s.id, {
      s,
      f,
      o: f.owners.find((o) => o.line === s.owner),
      mounted: [],
      clicked: [],
      observed: [],
    });
    if (s.control) controls.push(sites.get(s.id));
  }
const rows = [];
for (const scene of scenes) {
  fs.mkdirSync(path.join(output, 'frames'), { recursive: true });
  for (const [i, client] of ['electron', 'rune'].entries()) {
    const name = scene.name + '-' + client + '.png';
    const b = fs.readFileSync(path.join(target, 'pixel-review', name));
    assert.equal(hash(b), scene.frames[i], 'Frame changed ' + name);
    save('frames/' + name, b);
  }
  for (const id of scene.mounted) sites.get(id).mounted.push(scene.name);
  for (const id of scene.clicks) if (id) sites.get(id).clicked.push(scene.name);
  for (const r of scene.rows) {
    const [x, y, w, h] = r.rect;
    const [vw, vh] = scene.viewport;
    r.clipped = x < 0 || y < 0 || x + w > vw || y + h > vh;
    const t = sites.get(r.id);
    if (t) t.observed.push(scene.name);
    rows.push({ scene: scene.name, r, t });
  }
}
function coverage(ss) {
  const items = ss.map((s) => sites.get(s.id));
  const count = (x) => new Set(items.flatMap((q) => q[x])).size;
  return [
    ss.filter((s) => s.control).length,
    count('mounted'),
    count('clicked'),
    items.reduce((n, q) => n + q.observed.length, 0),
  ];
}
const headers = [
  'Interaction candidates',
  'Scenes with host node',
  'Scenes with Electron click',
  'Visible control occurrences',
];
csv('files.csv', [
  [
    'Electron source',
    'Review',
    'Priority',
    'Finding',
    'Next check',
    'Imported from entry',
    'Named renderers',
    ...headers,
    'Electron link',
    'Related native links',
  ],
  ...files.map((f) => [
    f.name,
    f.state,
    f.priority,
    f.finding,
    f.check,
    f.reachable,
    f.owners.length,
    ...coverage(f.sites),
    ref(f, f.at || f.owners[0]?.line),
    links(f),
  ]),
]);
csv('components.csv', [
  [
    'JSX owner',
    'Electron source',
    'Review',
    'Finding',
    'File check',
    'Priority',
    ...headers,
    'Electron link',
    'Related native links',
  ],
  ...owners.map(({ o, f, sites: ss }) => [
    o.name,
    f.name,
    o.state,
    o.note,
    f.check,
    f.priority,
    ...coverage(ss),
    ref(f, o.line),
    links(f),
  ]),
]);
csv('controls.csv', [
  [
    'Electron source',
    'Owner',
    'Line',
    'Column',
    'Element',
    'Label or expression',
    'Handlers',
    'Host scenes',
    'Click scenes',
    'Observed occurrences',
    'Electron link',
  ],
  ...controls.map(({ s, f, o, mounted, clicked, observed }) => [
    f.name,
    o?.name,
    s.line,
    s.column,
    s.tag,
    s.label,
    s.handlers.join(' '),
    mounted.join(' '),
    clicked.join(' '),
    observed.length,
    ref(f, s.line),
  ]),
]);
csv('observations.csv', [
  [
    'Scene',
    'Electron name',
    'Role',
    'Source site',
    'Owner',
    'Class hint',
    'Match signal',
    'Rune action',
    'Rune name',
    'Center distance',
    'Reasons',
    'Logical x y w h',
    'Clipped at viewport',
    'Sampled pixels',
    'Changed pixels',
    'Channel delta over 8',
    'Electron link',
  ],
  ...rows.map(({ scene, r, t }) => [
    scene,
    r.name,
    r.role,
    r.id,
    t?.o?.name,
    r.hint,
    r.outcome,
    r.rune,
    r.native,
    r.distance,
    r.reasons.join(' '),
    r.rect.join(' '),
    r.clipped,
    r.pixels.area,
    r.pixels.changed,
    r.pixels.large,
    t ? ref(t.f, t.s.line) : '',
  ]),
]);
const counts = (values) =>
  Object.fromEntries(states.map((st) => [st, values.filter((x) => x.state === st).length]));
const observed = (type) => [...sites.values()].filter((t) => t[type].length);
const evidence = Object.fromEntries(
  ['mounted', 'clicked', 'observed'].map((type) => {
    const ts = observed(type);
    return [
      type,
      {
        files: new Set(ts.map((t) => t.f)).size,
        owners: new Set(ts.map((t) => t.o).filter(Boolean)).size,
        sites: ts.length,
        interactionCandidates: ts.filter((t) => t.s.control).length,
      },
    ];
  }),
);
const summary = {
  reference: pin.revision,
  native: nativeRevision,
  files: counts(files),
  owners: counts(owners.map((t) => t.o)),
  candidates: controls.length,
  scenes: scenes.length,
  observations: rows.length,
  mapped: rows.filter((x) => x.t).length,
  classHints: rows.filter((x) => x.r.hint).length,
  clipped: rows.filter((x) => x.r.clipped).length,
  identicalFullRects: rows.filter((x) => !x.r.clipped && !x.r.pixels.changed).length,
  identicalClippedRects: rows.filter((x) => x.r.clipped && !x.r.pixels.changed).length,
  signals: Object.fromEntries(
    ['aligned', 'review', 'unmatched'].map((k) => [k, rows.filter((x) => x.r.outcome === k).length]),
  ),
  clicks: scenes.flatMap((x) => x.clicks).length,
  mappedClicks: scenes.flatMap((x) => x.clicks).filter(Boolean).length,
  evidence,
};
save('summary.json', JSON.stringify(summary, null, 2) + '\n');
const template = fs.readFileSync(path.join(__dirname, 'viewer.html'), 'utf8');
const encoded = JSON.stringify({ ...data, summary }).replaceAll('<', '\\u003c');
assert.equal(template.split('@@PAYLOAD@@').length, 2);
save(
  'index.html',
  template.replace('@@PAYLOAD@@', () => encoded),
);
console.log(JSON.stringify(summary, null, 2), '\nReport written to', output);
