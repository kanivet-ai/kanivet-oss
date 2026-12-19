// Herdr Desktop, not the long-lived Core daemon, plays attention sounds.
// Ask the running window only when a chime is due. A stale socket or an
// installed app without a window must not silence standalone Kanivet.
const net = require('node:net');
const fs = require('node:fs/promises');
const os = require('node:os');
const path = require('node:path');

function desktopTerminals(socketPath) {
  return new Promise((resolve) => {
    const socket = net.createConnection(socketPath);
    const timer = setTimeout(() => finish([]), 500);
    function finish(ids) {
      clearTimeout(timer);
      socket.destroy();
      resolve(ids);
    }
    let line = '';
    socket.setEncoding('utf8');
    socket.once('error', () => finish([]));
    socket.once('end', () => finish([]));
    socket.once('connect', () => socket.write('{"ls":true}\n'));
    socket.on('data', (data) => {
      line += data;
      if (line.length > 2 * 1024 * 1024) return finish([]);
      const end = line.indexOf('\n');
      if (end < 0) return;
      try {
        const { spaces } = JSON.parse(line.slice(0, end));
        // Only top-level terminals in actual panes. Never return names,
        // paths, or any of the rest of the user's desktop layout.
        const ids = spaces.flatMap((space) =>
          space.tabs.flatMap((tab) => tab.terminals.map((t) => t.terminal)),
        );
        finish(ids.filter((id) => typeof id === 'string'));
      } catch {
        finish([]);
      }
    });
  });
}

async function herdrSoundOwners(
  home = process.env.HERDR_APP_HOME ||
    path.join(
      process.env.XDG_CONFIG_HOME || path.join(os.homedir(), '.config'),
      'herdr-app',
    ),
) {
  const ids = await desktopTerminals(path.join(home, 'herdr-app.sock'));
  if (!ids.length) return [];
  try {
    const settings = JSON.parse(
      await fs.readFile(path.join(home, 'settings.json'), 'utf8'),
    );
    if (settings.sounds?.enabled === false) return [];
  } catch (err) {
    // Herdr's built-in default when there is no settings file is enabled.
    if (err.code !== 'ENOENT') return [];
  }
  return ids;
}

module.exports = { herdrSoundOwners };
