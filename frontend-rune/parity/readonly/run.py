"""Run only the synthetic pointer traversal. Never start the live app or a Go child."""
from collections import Counter
import json
import os
from pathlib import Path
import subprocess as sp
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / 'target/readonly'


def build():
    cmd = ['cargo', 'test', '--offline', '--release', '--locked', '--bin',
           'kanivet-workspace', '--no-run', '--message-format=json']
    proc = sp.run(cmd, cwd=ROOT, text=True, stdout=sp.PIPE)
    targets = []
    for line in proc.stdout.splitlines():
        obj = json.loads(line)
        if obj.get('message', {}).get('level') == 'error':
            print(obj['message']['rendered'], file=sys.stderr)
        if obj.get('executable') and obj['profile']['test'] and obj['target']['name'] == 'kanivet-workspace':
            targets.append(obj['executable'])
    proc.check_returncode()
    binary, = targets
    return binary


def main():
    if sys.platform != 'darwin' or not Path('/usr/bin/sandbox-exec').exists():
        raise SystemExit('The isolated native replay currently requires the macOS sandbox.')
    binary = build()
    OUT.mkdir(parents=True, exist_ok=True)
    (OUT / 'native.json').unlink(missing_ok=True)
    with tempfile.TemporaryDirectory(dir=OUT) as tmp:
        lab = Path(tmp).resolve()
        # The test process has no credentials, no service, and no network.
        # Only the temporary fixture directory is writable. Keep relative
        # output paths in the disposable cwd until the test finishes.
        env = dict(HOME=str(lab), TMPDIR=str(lab), KUBECONFIG=str(lab / 'absent'),
                   PATH='/usr/bin:/bin', LANG='en_US.UTF-8')
        profile = f"""(version 1)
            (allow default)
            (deny network*)
            (deny process-fork)
            (deny file-write*)
            (allow file-write* (subpath {json.dumps(str(lab))}))"""
        runner = ['/usr/bin/sandbox-exec', '-p', profile, binary]
        # Run only reviewed synthetic cases. Pin names so a future module
        # rename cannot silently turn a filtered suite into a zero-test pass.
        def execute(args):
            proc = sp.run(runner + args, cwd=lab, env=env, text=True,
                          stdout=sp.PIPE, stderr=sp.STDOUT, timeout=600)
            if proc.returncode:
                print(proc.stdout)
                proc.check_returncode()
            return proc.stdout
        enabled = json.loads((ROOT / 'parity/readonly/tests.json').read_text())
        lines = execute(['--list']).splitlines()
        names = {s.removesuffix(': test') for s in lines if s.endswith(': test')}
        if not enabled or not set(enabled) <= names or len(set(enabled)) != len(enabled):
            raise SystemExit('Missing or duplicated synthetic tests. Check ' + str(set(enabled) - names))
        log = execute(['--test-threads=1', '--exact'] + enabled)
        if f'{len(enabled)} passed' not in log:
            raise SystemExit(log)
        print(log)
        sequence = execute(['--ignored', '--exact', 'readonly::journeys::continuous', '--test-threads=1'])
        if '1 passed' not in sequence:
            raise SystemExit(sequence)
        journeys = json.loads((lab / 'target/readonly/journeys.json').read_text())
        steps = json.loads((ROOT / 'parity/readonly/journeys.json').read_text())
        expected = [(width, row[0], row[1], row[2]) for width in (1440, 900)
                    for group in steps for row in group['steps']]
        if [(r['width'], r['id'], r['key'], r['expected']) for r in journeys] != expected:
            raise SystemExit('The continuous replay no longer matches the reviewed list.')
        log = execute(['--ignored', '--exact', 'readonly::buttons', '--test-threads=1'])
        if '1 passed' not in log:
            raise SystemExit(log)
        print(log)
        results = json.loads((lab / 'target/readonly/native.json').read_text())
        results['tests'] = enabled
        results['journeys'] = journeys
    journey_counts = Counter(r['status'] for r in journeys)
    print('Continuous journeys', len(steps), dict(journey_counts))
    counts = Counter(r['status'] for r in results['results'])
    assert counts and sum(counts.values()) == 2 * sum(
        len(case['checks']) for case in json.loads((ROOT / 'parity/readonly/native.json').read_text()))
    print('Native UI checks', dict(counts))
    (OUT / 'native.json').write_text(json.dumps(results, ensure_ascii=False))
    if not journeys or journey_counts['passed'] != len(journeys):
        for row in journeys:
            if row['status'] != 'passed':
                print(row)
        raise SystemExit(1)
    if counts['failed'] or counts['preexisting'] or counts['blocked']:
        raise SystemExit(1)


if __name__ == '__main__':
    main()
