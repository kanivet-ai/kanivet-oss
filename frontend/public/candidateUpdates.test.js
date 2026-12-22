const test = require('node:test');
const assert = require('node:assert/strict');
const { EventEmitter } = require('node:events');
const { followsCandidates, followCandidates } = require('./candidateUpdates');

const RELEASES = '/kanivet-ai/kanivet-oss/releases';

function makeStore() {
  const values = new Map();
  return { get: (key) => values.get(key), set: (key, value) => values.set(key, value) };
}

// Answers as GitHub does; `tags` lists every release, newest first.
function makeProvider({ tags, latest }) {
  const executor = {
    async request({ path }) {
      if (path === `${RELEASES}.atom`) {
        const entries = tags.map((tag) =>
          `<entry><title>${tag}</title><link href="https://github.com${RELEASES}/tag/${tag}"/><content>Notes</content></entry>`);
        return `<?xml version="1.0"?><feed>${entries.join('')}</feed>`;
      }
      if (path === `${RELEASES}/latest`) return JSON.stringify({ tag_name: latest });
      const [, tag, channel] = path.match(/\/download\/([^/]+)\/(latest|rc)-mac\.yml/) ?? [];
      if (!tag || (channel === 'rc') !== tag.includes('-rc.')) throw new Error(`404 ${path}`);
      const version = tag.slice(1);
      return `version: ${version}\nfiles:\n  - url: Kanivet-${version}-arm64-mac.zip\n    sha512: abc\n    size: 1\n`;
    },
  };
  const updater = new EventEmitter();
  updater.configOnDisk = {
    value: Promise.resolve({ provider: 'github', owner: 'kanivet-ai', repo: 'kanivet-oss', channel: 'rc' }),
  };
  let provider;
  updater.setFeedURL = ({ provider: kind, updateProvider: Provider, ...options }) => {
    assert.equal(kind, 'custom');
    provider = new Provider(options, updater, { executor, platform: 'darwin' });
  };
  const store = makeStore();
  followCandidates(updater, store);
  return { provider, store, updater };
}

test('a candidate is offered a stable release that has no candidate', async () => {
  const { provider } = makeProvider({ tags: ['v0.9.1', 'v0.9.0', 'v0.9.0-rc.75.1'], latest: 'v0.9.1' });
  const info = await provider.getLatestVersion();
  assert.equal(info.version, '0.9.1');
  assert.equal(
    provider.resolveFiles(info)[0].url.href,
    `https://github.com${RELEASES}/download/v0.9.1/Kanivet-0.9.1-arm64-mac.zip`,
  );
});

test('a newer candidate wins over stable, and stable over its own candidates', async () => {
  const newer = makeProvider({ tags: ['v0.10.0-rc.80.1', 'v0.9.1'], latest: 'v0.9.1' });
  assert.equal((await newer.provider.getLatestVersion()).version, '0.10.0-rc.80.1');

  const same = makeProvider({ tags: ['v0.9.1', 'v0.9.1-rc.77.1'], latest: 'v0.9.1' });
  assert.equal((await same.provider.getLatestVersion()).version, '0.9.1');
});

test('stable is offered when the feed holds no candidate', async () => {
  const { provider } = makeProvider({ tags: ['v0.9.1', 'v0.9.0'], latest: 'v0.9.1' });
  assert.equal((await provider.getLatestVersion()).version, '0.9.1');
});

test('a stable version reached from a candidate keeps following candidates', () => {
  const { store, updater } = makeProvider({ tags: ['v0.9.1'], latest: 'v0.9.1' });
  assert.ok(followsCandidates('0.9.0-rc.75.1', store));
  assert.ok(!followsCandidates('0.9.1', store));

  updater.emit('update-downloaded', { version: '0.9.1' });
  assert.ok(followsCandidates('0.9.1', store));
  assert.ok(!followsCandidates('0.9.2', store), 'installed by hand');
});
