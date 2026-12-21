const { execFileSync } = require('node:child_process');
const pin = require('./reference.json');
if (process.env.KANIVET_PARITY_OFFLINE === '1') {
  console.warn('Offline run. Upstream freshness was not checked. Using', pin.revision);
  process.exit(0);
}
const api = (path, jq) => execFileSync('gh', ['api', 'repos/' + pin.repository + '/' + path, '--jq', jq], { encoding: 'utf8' }).trim();
const head = api('commits/main', '.sha');
if (head !== pin.revision) {
  console.error('Reference changed. Pinned %s, upstream %s', pin.revision, head);
  console.error(api('compare/' + pin.revision + '...' + head, '.commits[] | .sha[0:7] + " " + (.commit.message | split("\\n")[0])'));
  process.exit(1);
}
console.log('Verified GitHub main', head, 'v' + pin.version);
