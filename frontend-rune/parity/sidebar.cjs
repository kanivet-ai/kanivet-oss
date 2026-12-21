// Keep the native placeholders in the same order as the pinned Electron store.
const fs = require('node:fs');
const src = fs.readFileSync('target/reference/src/store/utils.ts', 'utf8');
const categories = src
  .split('export const predefinedCategories:')[1]
  .split('};')[0];
const out = {};
for (const [, section, body] of categories.matchAll(
  /  (\w+): \[([\s\S]*?)\n  \]/g,
)) {
  out[section] = Array.from(
    body.matchAll(
      /name: '([^']+)', group: '([^']*)', version: '([^']+)', kind: '([^']+)', namespaced: (true|false)/g,
    ),
    ([, name, group, version, kind, ns]) => ({
      name,
      group,
      version,
      kind,
      namespaced: ns === 'true',
    }),
  );
  if (out[section].length !== body.split('name:').length - 1)
    throw Error(section);
}
if (!out.workloads?.length || !out.cluster?.length)
  throw Error('Review predefinedCategories');
const file = 'src/native/workspace/sidebar.json';
const json = JSON.stringify(out, null, 2) + '\n';
if (process.argv.includes('--write')) fs.writeFileSync(file, json);
else if (fs.readFileSync(file, 'utf8') !== json)
  throw Error(
    'Resource definitions changed. Review node parity/sidebar.cjs --write',
  );
