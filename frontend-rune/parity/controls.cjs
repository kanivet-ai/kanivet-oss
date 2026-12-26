// Read-only inventory of captured controls. No clicks, renderer, or live cluster.
// Run with node parity/controls.cjs after the capture and operation replays.
const fs = require('node:fs');
const path = require('node:path');
const root = path.resolve(__dirname, '../target');
const source = require('./reference.json');
const read = (file) => JSON.parse(fs.readFileSync(path.join(root, file), 'utf8'));
const exists = (file) => fs.existsSync(path.join(root, file));
const tidy = (s) =>
  String(s || '')
    .trim()
    .replace(/\s+/g, ' ');
const normalized = (s) => tidy(s).normalize('NFC').toLowerCase();
const center = ([x, y, w, h]) => [x + w / 2, y + h / 2];
const inside = ([a, b], [x, y, w, h]) => a >= x && b >= y && a < x + w && b < y + h;
const intersects = ([x, y, w, h], [W, H]) => w > 0 && h > 0 && x < W && y < H && x + w > 0 && y + h > 0;
const rounded = (rect) => rect.map((x) => Math.round(x * 10) / 10);
const distance = (a, b) => {
  const [x, y] = center(a.rect),
    [u, v] = center(b.rect);
  return Math.round(Math.hypot(x - u, y - v) * 10) / 10;
};

// Older window captures have no role, visibility, or DOM ancestry. Never mix
// these counts into the controls with real DOM evidence or infer input types.
function legacy(elements) {
  const tags = {
    BUTTON: 'button',
    INPUT: 'input',
    TEXTAREA: 'textbox',
    SELECT: 'combobox',
    SUMMARY: 'button',
  };
  return elements.flatMap((e, index) =>
    tags[e.tag]
      ? [
          {
            index,
            key: tidy(e.key),
            role: tags[e.tag],
            name: tidy(e.label || e.text),
            title: tidy(e.label),
            text: tidy(e.text),
            rect: e.rect,
            source: 'legacy',
          },
        ]
      : [],
  );
}

function nativeControls(tree) {
  const nodes = [],
    outside = [];
  const roles = { 'text-input': 'textbox', 'multiline-text-input': 'textbox' };
  const walk = (e) => {
    const actions = e.actions || [];
    if (
      [
        'button',
        'checkbox',
        'radio',
        'tab',
        'switch',
        'link',
        'combobox',
        'slider',
        'menu-item',
        'text-input',
        'multiline-text-input',
      ].includes(e.role) ||
      actions.includes('click') ||
      actions.includes('set-value')
    ) {
      const row = {
        key: e.key || '',
        name: tidy(e.name),
        placeholder: tidy(e.placeholder),
        role: roles[e.role] || e.role,
        actions,
        states: e.states || [],
        rect: rounded(e.bounds),
      };
      (intersects(row.rect, tree.viewport) ? nodes : outside).push(row);
    }
    e.children?.forEach(walk);
  };
  walk(tree.accessibility);
  // A modal can suppress most controls in Rune's accessibility tree while
  // Electron still exposes its surrounding application. Surface that separately.
  const scopes = (tree.accessibility.children || []).filter(
    (e) => e.role !== 'status' && e.role !== 'tooltip',
  );
  const modal =
    scopes.length === 1 && ['dialog', 'menu'].includes(scopes[0].role) ? scopes[0].bounds : null;
  return { nodes, modal, outside };
}

function splitElectron(tree, viewport, modal) {
  const groups = {
    controls: [],
    inferred: [],
    hidden: [],
    obscured: [],
    surrounding: [],
  };
  // TreeNode.tsx and BulkActionsDropdown.tsx attach click handlers to
  // plain divs. Preserve these source-backed candidates for review only.
  const all = tree.controls ? [...tree.controls] : legacy(tree.elements);
  if (tree.controls) {
    for (const e of tree.elements) {
      if (!['tree-node-label', 'bulk-action-item'].includes(e.key) || !e.text) continue;
      if (all.some((c) => c.name === e.text && inside(center(e.rect), c.rect))) continue;
      all.push({ key: e.key, name: e.text, rect: e.rect, role: 'custom', source: 'class' });
    }
  }
  const explicitScope = modal && all.some((e) => e.scope && e.centerHit && !e.hidden);
  // A popover can be smaller than the corresponding Rune dialog. Use the
  // Electron menu's own frame to avoid pulling in the inspector behind it.
  const menu = tree.elements?.find((e) => /(^| )(header-overflow-menu|ap-menu)( |$)/.test(e.key))?.rect;
  for (const e of all) {
    const row = { ...e, rect: rounded(e.rect) };
    if (!intersects(e.rect, viewport) || e.hidden) groups.hidden.push(row);
    else if (e.centerHit === false && !e.disabled) groups.obscured.push(row);
    else if (modal && (explicitScope ? !e.scope : !inside(center(e.rect), menu || modal)))
      groups.surrounding.push(row);
    else if (e.source === 'cursor' || e.source === 'tabindex') groups.inferred.push(row);
    else groups.controls.push(row);
  }
  return groups;
}

function equivalents(a, b) {
  const labels = (x) => [x.name, x.title, x.text, x.placeholder].map(normalized).filter(Boolean);
  return labels(a).some((t) => labels(b).includes(t));
}

function compare(electron, rune) {
  const candidates = [],
    pairs = [],
    aligned = [],
    review = [];
  const used = new Set(),
    taken = new Set();
  for (const a of electron)
    for (const b of rune) {
      const sameName = !!a.name && normalized(a.name) === normalized(b.name);
      if (!sameName && !equivalents(a, b)) continue;
      const sameRole = a.role === b.role;
      const d = distance(a, b);
      candidates.push({
        a,
        b,
        d,
        sameName,
        sameRole,
        rank: (sameName ? 0 : 2) + (sameRole ? 0 : 1),
      });
    }
  // Prefer same-role exact names. Resolve duplicates by nearest center. A name
  // appearing twice in Electron cannot be covered by one Rune control.
  candidates.sort((a, b) => a.rank - b.rank || a.d - b.d);
  for (const { a, b, d, sameName, sameRole } of candidates) {
    if (used.has(a) || taken.has(b)) continue;
    used.add(a);
    taken.add(b);
    const reasons = [];
    if (!sameName) reasons.push('name differs');
    if (!sameRole) reasons.push('role differs');
    if (d > 24) reasons.push('center offset ' + Math.round(d) + ' px');
    const active = b.actions.includes('click') || b.actions.includes('set-value');
    if (a.disabled && active) reasons.push('disabled in Electron but Rune exposes an action');
    if (!a.disabled && !active) reasons.push('no Rune click or value action');
    if (a.disabled && !active) reasons.push('disabled control');
    if (a.source === 'legacy') reasons.push('legacy DOM');
    if (a.source === 'class') reasons.push('class hint only');
    const pair = { electron: a, rune: b, centerDistance: d, reasons };
    pairs.push(pair);
    (reasons.length ? review : aligned).push(pair);
  }
  // Proximity alone never pairs controls. Supply a nearby visual candidate
  // for a human to distinguish a label change from an absent operation.
  const unmatched = electron
    .filter((a) => !used.has(a))
    .map((a) => {
      const nearest = rune
        .filter((b) => !taken.has(b))
        .map((b) => ({ b, d: distance(a, b) }))
        .filter(
          ({ d, b }) =>
            d <= 24 ||
            // In the native picker an entire row can be clickable where Electron
            // exposes a smaller checkbox. Keep this as a hint, never a pair.
            (Math.max(a.rect[3], b.rect[3]) <= 64 &&
              (inside(center(a.rect), b.rect) || inside(center(b.rect), a.rect))),
        )
        .sort((a, b) => a.d - b.d)[0];
      return { electron: a, nearby: nearest?.b, centerDistance: nearest?.d };
    });
  const nativeOnly = rune.filter((b) => !taken.has(b));
  if (
    pairs.length + unmatched.length !== electron.length ||
    pairs.length + nativeOnly.length !== rune.length
  )
    throw Error('Inconsistent control inventory');
  return { aligned, review, unmatched, nativeOnly };
}

// A plain text run can exist in the right place without a corresponding
// control. This is diagnostic information, never a successful pairing.
function textHint(control, elements) {
  if (!control.name) return;
  const name = normalized(control.name);
  const text = elements.find(
    (e) =>
      !e.inert &&
      e.text &&
      normalized(e.text) === name &&
      (inside(center(e.rect), control.rect) || inside(center(control.rect), e.rect)),
  );
  if (text) return { text: text.text, key: text.key, rect: rounded(text.rect) };
}

function inspect(name, family, ref, native, scenario) {
  const missing = [ref, native].filter((f) => !exists(f));
  if (missing.length) return { name, family, missing };
  const a = read(ref),
    b = read(native);
  if (!b.accessibility || !b.viewport || !a.elements || !b.elements)
    return { name, family, missing: ['incomplete tree'] };
  if (a.viewport && a.viewport.join() !== b.viewport.join())
    return { name, family, missing: ['viewport mismatch'] };
  if (scenario?.required && !b.elements.some((e) => e.key === scenario.required))
    return { name, family, missing: ['Rune tree lacks required control ' + scenario.required] };
  const { nodes, modal, outside } = nativeControls(b);
  const { controls, ...deferred } = splitElectron(a, b.viewport, modal);
  if (!controls.length && !nodes.length) return { name, family, missing: ['no controls identified'] };
  const match = compare(controls, nodes);
  for (const gap of match.unmatched) gap.runeText = textHint(gap.electron, b.elements);
  for (const node of match.nativeOnly) node.electronText = textHint(node, a.elements);
  return {
    name,
    family,
    ref,
    native,
    scenario: scenario && {
      start: scenario.scene,
      required: scenario.required,
      steps: scenario.steps.map(([rune, electron]) => ({ rune, electron })),
    },
    mode: a.controls ? 'DOM' : 'legacy',
    viewport: b.viewport,
    modal,
    counts: {
      electron: controls.length,
      rune: nodes.length,
      aligned: match.aligned.length,
      review: match.review.length,
      unmatched: match.unmatched.length,
      nativeOnly: match.nativeOnly.length,
      inferred: deferred.inferred.length,
      surrounding: deferred.surrounding.length,
      hidden: deferred.hidden.length,
      obscured: deferred.obscured.length,
      outside: outside.length,
      runeText: match.unmatched.filter((x) => x.runeText).length,
      electronText: match.nativeOnly.filter((x) => x.electronText).length,
    },
    ...match,
    deferred: { ...deferred, outside },
  };
}

const scenes = [];
if (exists('parity/report.json')) {
  for (const { name } of read('parity/report.json').results)
    scenes.push(
      inspect(name, 'window', 'parity/reference/' + name + '.json', 'parity/native/' + name + '.json'),
    );
} else scenes.push({ name: 'window captures', missing: ['parity/report.json'] });
for (const [family, manifest, folder] of [
  ['action', require('./action-set.json'), 'actions/native'],
  ['operation', require('./paired.json'), 'operations'],
])
  for (const name of Object.keys(manifest))
    scenes.push(
      inspect(
        name,
        family,
        'actions/reference/' + name + '.json',
        folder + '/' + name + '.json',
        manifest[name],
      ),
    );

const captured = scenes.filter((s) => !s.missing);
const missing = scenes.filter((s) => s.missing);
const sums = (mode) =>
  captured
    .filter((s) => s.mode === mode)
    .reduce(
      (out, s) => {
        for (const [name, n] of Object.entries(s.counts)) out[name] = (out[name] || 0) + n;
        out.scenes++;
        return out;
      },
      { scenes: 0 },
    );
const totals = {
  DOM: sums('DOM'),
  legacy: sums('legacy'),
  missing: missing.length,
};
const clean = (s) => tidy(s).replace(/[|]/g, '∣').replace(/[<]/g, '‹').replace(/[>]/g, '›');
const label = (e) => clean(e.name || '[unnamed ' + (e.key || e.role) + ']');
const describe = (e) => label(e) + ' (' + e.role + ')';
const where = (e) => '@' + e.rect.slice(0, 2).map(Math.round).join(',');
function group(items) {
  const groups = new Map();
  for (const item of items) groups.set(item, (groups.get(item) || 0) + 1);
  return [...groups].map(([label, n]) => label + (n > 1 ? ' ×' + n : '')).join(' · ');
}

// Prioritize recurring named controls without a nearby unmatched counterpart.
// Count each scene once, even if the same trigger appears on many rows.
function recurring() {
  const keys = new Map();
  for (const scene of captured.filter((s) => s.mode === 'DOM')) {
    for (const { electron: e, nearby, runeText } of scene.unmatched) {
      if (nearby || !e.name || e.disabled || e.role === 'unknown' || e.source === 'class') continue;
      const key = e.role + ' ' + normalized(e.name);
      if (!keys.has(key))
        keys.set(key, {
          control: describe(e),
          scenes: [],
          location: where(e),
          runeText: !!runeText,
        });
      const row = keys.get(key);
      if (!row.scenes.includes(scene.name)) row.scenes.push(scene.name);
    }
  }
  return [...keys.values()].sort(
    (a, b) => b.scenes.length - a.scenes.length || a.control.localeCompare(b.control),
  );
}
const priorities = recurring();
const md = [
  '# Kanivet control inventory',
  '',
  'The configured Electron reference is ' +
    source.version +
    ' at \u0060' +
    source.revision +
    '\u0060. This report reads local capture files. It does not verify their revision or freshness.',
  '',
  'Each row describes one final UI state. A paired label does not establish that the control works. Check the corresponding workflow before marking a feature complete.',
  '',
  totals.DOM.scenes +
    ' scenes have DOM control evidence, ' +
    totals.legacy.scenes +
    ' have legacy evidence, and ' +
    totals.missing +
    ' lack a comparable pair.',
  '',
  '## What to inspect first',
  '',
];
if (missing.length)
  md.push(
    '**Missing evidence** — ' +
      missing.map((s) => s.name + ' (' + s.missing.join(', ') + ')').join(' · '),
    '',
  );
if (!totals.DOM.scenes)
  md.push(
    'No captures include semantic DOM controls yet. Regenerate the action and operation references before prioritizing differences.',
    '',
  );
if (priorities.length) {
  md.push(
    'Named Electron controls without a label match or nearby unpaired Rune control appear below. Repeated states can share the same component. Counts identify review opportunities across scenes.',
    '',
    '| Control | Scenes | First place to check | Rune evidence at this location |',
    '| --- | ---: | --- | --- |',
  );
  for (const p of priorities.slice(0, 16))
    md.push(
      '| ' +
        p.control +
        ' | ' +
        p.scenes.length +
        ' | ' +
        p.scenes[0] +
        ' ' +
        p.location +
        ' | ' +
        (p.runeText ? 'Same text, no matching action' : 'No matching label') +
        ' |',
    );
  md.push('');
}
md.push(
  '## Reading the inventory',
  '',
  '- DOM captures use declared controls, visible labels, ARIA labels, title or placeholder fallbacks, and center hit tests. Names approximate browser accessibility output. Cursor and tab-index hints need manual review.',
  '- Two custom Electron elements use click handlers on divs. The tree node and bulk menu labels are included as class hints. They lack independent hit tests and never count as aligned.',
  '- Rune evidence comes from the accessibility tree. A missing name or action can reflect an accessibility gap even when a mouse click works.',
  '- Aligned means the same normalized name and role, a center distance of at most 24 logical pixels, and an exposed Rune click or value action. Matching is one-to-one. Text aliases, role changes, larger distances, and disabled controls go to review.',
  '- Unpaired means no remaining name or alias matched. A nearby Rune candidate is a hint only. These include small controls nested in a clickable row. The JSON preserves every duplicate, coordinate, action, and deferred control.',
  '- When Rune exposes only a dialog or menu, surrounding Electron controls are counted separately. Hidden and obscured controls are deferred. The capture cannot establish keyboard behavior, permissions, backend effects, or interactions after the final frame.',
  '- Legacy captures lack semantic evidence. Their smaller comparison uses HTML tags and direct text only. It can include occluded controls. No legacy pair counts as aligned.',
  '',
  '## Captured scenes',
  '',
  'Select a scene name for the two frames, specific control names and candidate differences. Coordinates identify the upper left corner in logical pixels.',
  '',
  '| Scene | Evidence | Electron | Rune | Aligned | Review | Unpaired Electron | Unpaired Rune | Hints | Surrounding |',
  '| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |',
);
for (const s of captured) {
  const c = s.counts;
  md.push(
    '| [' +
      s.name +
      '](#' +
      s.name +
      ') | ' +
      s.mode +
      ' | ' +
      [
        c.electron,
        c.rune,
        c.aligned,
        c.review,
        c.unmatched,
        c.nativeOnly,
        c.inferred,
        c.surrounding,
      ].join(' | ') +
      ' |',
  );
}
md.push('', '## Review by scene', '');
for (const s of captured) {
  md.push(
    '### ' + s.name,
    '',
    '[Electron tree](' +
      s.ref +
      ') · [Rune tree](' +
      s.native +
      ') · [Electron frame](' +
      s.ref.replace(/\.json$/, '.png') +
      ') · [Rune frame](' +
      s.native.replace(/\.json$/, '.png') +
      ')',
    '',
  );
  if (s.scenario) {
    md.push(
      'Replay from ' +
        s.scenario.start +
        ' using Rune keys ' +
        s.scenario.steps.map((e) => '`' + e.rune + '`').join(' → ') +
        '.',
      '',
    );
  }
  if (s.mode === 'legacy') {
    md.push(
      'Legacy evidence only. ' +
        s.counts.review +
        ' possible name pairs. See the JSON for individual records.',
      '',
    );
  }
  const lines = [
    [
      'Electron controls with matching Rune text but no matching action',
      s.unmatched
        .filter((x) => !x.nearby && x.runeText)
        .map((x) => describe(x.electron) + ' ' + where(x.electron)),
    ],
    [
      'Unpaired Electron controls',
      s.unmatched
        .filter((x) => !x.nearby && !x.runeText && x.electron.name)
        .map((x) => describe(x.electron) + (x.electron.disabled ? ' [disabled]' : '')),
    ],
    [
      'Nearby candidates with different labels',
      s.unmatched
        .filter((x) => x.nearby)
        .map((x) => describe(x.electron) + ' → ' + describe(x.nearby) + ' ' + where(x.electron)),
    ],
    [
      'Unnamed Electron controls',
      s.unmatched
        .filter((x) => !x.nearby && !x.electron.name)
        .map((x) => label(x.electron) + ' ' + where(x.electron)),
    ],
    [
      'Possible pairs to review',
      s.review
        .filter((p) => s.mode === 'DOM')
        .sort((a, b) => Number(a.electron.source === 'class') - Number(b.electron.source === 'class'))
        .map(
          (p) => describe(p.electron) + ' → ' + describe(p.rune) + ' [' + p.reasons.join(', ') + ']',
        ),
    ],
    ['Unpaired Rune controls', s.nativeOnly.filter((x) => !x.electronText).map((x) => label(x))],
    [
      'Rune controls with matching Electron text but no matching declared control',
      s.nativeOnly.filter((x) => x.electronText).map((x) => label(x)),
    ],
    ['Pointer and tab-index hints', s.deferred.inferred.map((x) => label(x))],
  ];
  for (const [title, items] of lines) {
    if (!items.length) continue;
    const limit = s.mode === 'legacy' ? 4 : 12;
    md.push(
      '**' + title + '**  ',
      group(items.slice(0, limit)) +
        (items.length > limit ? ' · ' + (items.length - limit) + ' more in JSON' : ''),
      '',
    );
  }
  if (!s.unmatched.length && !s.nativeOnly.length && !s.review.length)
    md.push(
      'No label discrepancies recorded among the compared controls. Behavior remains unverified.',
      '',
    );
}
const report = { reference: source, totals, priorities, scenes };
fs.mkdirSync(root, {recursive:true});
fs.writeFileSync(path.join(root, 'audit-controls.json'), JSON.stringify(report, null, 2) + '\n');
fs.writeFileSync(path.join(root, 'audit-controls.md'), md.join('\n') + '\n');
console.log('Wrote target/audit-controls.md and target/audit-controls.json', totals);
if (missing.length) process.exitCode = 1;
