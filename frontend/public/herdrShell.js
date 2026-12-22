// Find and start agents through the user's own shell, on whichever machine
// runs them. Core only captures a non-interactive login environment, so it
// misses PATH entries added in .zshrc or .bashrc (nvm, bun, npm prefixes).
// Adapted from herdrdev/herdr-app, src/remote_shell.rs (Apache-2.0).
const FOUND = 'kanivet-has:';
const COMPLETE = 'kanivet-check-complete';

// Only these fixed scripts become shell source. Commands stay in argv.
function inShell(posix, fish, args) {
  const quote = (s) => "'" + s.replaceAll("'", "'\\''") + "'";
  const script = `shell=\${SHELL:-/bin/sh}
case "\${shell##*/}" in
  fish) exec "$shell" -lic ${quote(fish)} "$shell" "$@" ;;
  sh|bash|zsh|dash|ksh) exec "$shell" -lic ${quote(posix)} "$shell" "$@" ;;
  *) exec sh -c ${quote(posix)} sh "$@" ;;
esac`;
  return ['sh', '-c', script, 'sh', ...args];
}

// Aliases are dropped because "$@" cannot run them.
const check = (commands) =>
  inShell(
    `for c; do unalias -- "$c" 2>/dev/null; command -v "$c" >/dev/null 2>&1 && printf '${FOUND}%s\\n' "$c"; done; printf '\\n${COMPLETE}\\n'`,
    `for c in $argv[2..]; type -q -- $c; and printf '${FOUND}%s\\n' $c; end; printf '\\n${COMPLETE}\\n'`,
    commands,
  );

// Unlike Herdr, replace the shell with the agent so the tab still ends when
// the agent exits. Shell functions cannot be exec'd, so run those in place.
const launch = (argv) =>
  inShell(
    'unalias -- "$1" 2>/dev/null; case $(command -v "$1") in /*) exec "$@" ;; *) "$@" ;; esac',
    'if functions -q -- $argv[2]; $argv[2..]; else; exec $argv[2..]; end',
    argv,
  );

// Profiles may print around the answer, even without a trailing newline.
// Returns null if the shell never reached the end of the check.
function found(stdout) {
  if (!stdout.split(/\r?\n/).includes(COMPLETE)) return null;
  return new Set(
    stdout.split(FOUND).slice(1).map((s) => s.split(/\s/, 1)[0]),
  );
}

module.exports = { check, launch, found };
