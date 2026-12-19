// electron-builder runs this after staging and before signing. Keep Core
// outside the ASAR. Nothing is downloaded or installed at application startup.
const fs = require('node:fs');
const path = require('node:path');
const os = require('node:os');
const { execFileSync } = require('node:child_process');
const { createHash } = require('node:crypto');
const targets = require('./core-targets.json');
module.exports = async function bundle({
  appOutDir,
  electronPlatformName: platform,
  arch,
  packager,
}) {
  const windows = platform === 'win32';
  const mac = platform === 'darwin';
  // The upstream Windows x64 distribution runs under Windows ARM emulation.
  const key =
    (windows ? 'windows' : mac ? 'macos' : 'linux') +
    '-' +
    (arch === 3 && !windows ? 'aarch64' : 'x86_64');
  if (![1, 3].includes(arch) || !targets[key])
    throw Error('Unsupported Core target ' + platform + '/' + arch);
  const { url, sha256 } = targets[key];
  const temp = fs.mkdtempSync(path.join(os.tmpdir(), 'kanivet-core-'));
  const archive = path.join(temp, path.basename(url));
  const dest = path.join(
    appOutDir,
    mac
      ? packager.appInfo.productFilename + '.app/Contents/Resources'
      : 'resources',
    'herdr-core',
  );
  try {
    execFileSync(windows ? 'curl.exe' : 'curl', [
      '-fsSL',
      '--retry',
      '3',
      '--max-time',
      '120',
      url,
      '-o',
      archive,
    ]);
    if (
      createHash('sha256').update(fs.readFileSync(archive)).digest('hex') !==
      sha256
    )
      throw Error('Core archive checksum mismatch');
    execFileSync(
      windows
        ? path.join(process.env.SystemRoot, 'System32', 'tar.exe')
        : 'tar',
      ['-xf', archive, '-C', temp],
    );
    const src = temp;
    fs.mkdirSync(dest, { recursive: true });
    for (const name of [
      'LICENSE',
      'THIRD-PARTY-NOTICES',
      windows ? 'herdr-core.exe' : 'herdr-core',
    ])
      fs.cpSync(path.join(src, name), path.join(dest, name), {
        recursive: true,
      });
    if (windows)
      fs.cpSync(path.join(src, 'conpty'), path.join(dest, 'conpty'), {
        recursive: true,
      });
    else fs.chmodSync(path.join(dest, 'herdr-core'), 0o755);
  } finally {
    fs.rmSync(temp, { force: true, recursive: true });
  }
};
