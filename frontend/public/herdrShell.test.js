const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const { spawnSync } = require('node:child_process');
const { check, launch, found } = require('./herdrShell');

const fish = ['/usr/bin/fish', '/opt/homebrew/bin/fish', '/usr/local/bin/fish']
  .find((f) => fs.existsSync(f));

for (const shell of ['/bin/bash', '/bin/zsh', fish ?? 'fish'])
  test(
    path.basename(shell) + ' finds and starts agents from the interactive profile',
    { skip: process.platform === 'win32' || !fs.existsSync(shell) },
    (t) => {
      const home = fs.mkdtempSync(path.join(os.tmpdir(), 'kanivet-shell-'));
      t.after(() => fs.rmSync(home, { recursive: true, force: true }));
      const bin = path.join(home, 'agent bin');
      fs.mkdirSync(bin);
      fs.writeFileSync(
        path.join(bin, 'fixture_agent'),
        '#!/bin/sh\nprintf \'<%s>\\n\' "$@"\nexit 7\n',
        { mode: 0o755 },
      );
      const rc = 'export PATH="$HOME/agent bin:$PATH"\nprintf greeting\n' +
        "alias fixture_agent='fixture_agent --aliased'\nfixture_function() { printf '<%s>\\n' fn \"$@\"; }\n";
      fs.writeFileSync(path.join(home, '.zshrc'), rc);
      fs.writeFileSync(path.join(home, '.bashrc'), rc);
      fs.writeFileSync(path.join(home, '.bash_profile'), '. "$HOME/.bashrc"\n');
      const config = path.join(home, '.config', 'fish');
      fs.mkdirSync(config, { recursive: true });
      fs.writeFileSync(
        path.join(config, 'config.fish'),
        "set -gx PATH \"$HOME/agent bin\" $PATH\nprintf greeting\nfunction fixture_function; printf '<%s>\\n' fn $argv; end\n",
      );
      const run = (argv) =>
        spawnSync(argv[0], argv.slice(1), {
          encoding: 'utf8', detached: true, timeout: 20000,
          stdio: ['ignore', 'pipe', 'pipe'],
          env: { HOME: home, ZDOTDIR: home, SHELL: shell, PATH: '/usr/bin:/bin', TERM: 'dumb' },
        });
      const names = ['fixture_agent', 'fixture_function', 'missing', "missing';false"];
      assert.deepEqual(
        [...found(run(check(names)).stdout)],
        ['fixture_agent', 'fixture_function'],
      );
      const args = ["a 'quoted' $(false)\nline", ''];
      const agent = run(launch(['fixture_agent', ...args]));
      assert.ok(agent.stdout.endsWith("<a 'quoted' $(false)\nline>\n<>\n"), agent.stdout);
      assert.equal(agent.status, 7);
      assert.ok(run(launch(['fixture_function', 'x'])).stdout.endsWith('<fn>\n<x>\n'));
    },
  );

test('an unfinished check is not mistaken for missing agents', () => {
  assert.equal(found('kanivet-has:claude\n'), null);
  assert.deepEqual([...found('\nkanivet-check-complete\n')], []);
});
