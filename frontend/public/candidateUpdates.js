const { GitHubProvider } = require('electron-updater/out/providers/GitHubProvider');

// Settings key: the stable version a release candidate updated itself to.
const FOLLOW_KEY = 'candidateUpdateVersion';

const isCandidate = (version) => /-rc\./.test(version);
const baseVersion = (version) => version.split('-')[0];

// A candidate that updates to a stable release keeps following candidates.
// Installing any other stable version by hand leaves them.
function followsCandidates(version, store) {
  return isCandidate(version) || store.get(FOLLOW_KEY) === version;
}

// electron-updater only offers a candidate other candidates, so without this
// a stable release that has none leaves those installs behind.
class CandidateProvider extends GitHubProvider {
  async getLatestVersion() {
    this.options = await this.updater.configOnDisk.value;
    const latest = (channel, allowPrerelease) => {
      const provider = new GitHubProvider(
        this.options,
        { channel, allowPrerelease, currentVersion: this.updater.currentVersion },
        this.runtimeOptions,
      );
      provider.setRequestHeaders(this.requestHeaders);
      return provider.getLatestVersion();
    };
    const [stable, candidate] = await Promise.all([
      latest('latest', false),
      latest('rc', true).catch((error) => {
        // The feed lists recent releases only, and may hold no candidate.
        if (error.code === 'ERR_UPDATER_NO_PUBLISHED_VERSIONS') return null;
        throw error;
      }),
    ]);
    if (!candidate) return stable;
    // For the same version, stable comes after its candidates.
    const newer = baseVersion(candidate.version).localeCompare(
      baseVersion(stable.version), 'en', { numeric: true },
    );
    return newer > 0 ? candidate : stable;
  }
}

function followCandidates(updater, store) {
  updater.setFeedURL({ provider: 'custom', updateProvider: CandidateProvider });
  updater.on('update-downloaded', ({ version }) => store.set(FOLLOW_KEY, version));
}

module.exports = { followsCandidates, followCandidates };
