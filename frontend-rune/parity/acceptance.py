"""Trace reviewed criteria separately from reproducible test runs.

Run inside frontend-rune. With no arguments the inventory is checked offline.
Use --run all to build, test and record results. Use --strict as a release gate.
"""
import argparse
from collections import Counter
import datetime
import hashlib
import json
import os
from pathlib import Path
import platform
import re
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / 'target/acceptance'
PIN = json.loads((ROOT/'parity/reference.json').read_text())
APP = 'target/Kanivet Workspace.app/Contents/MacOS/kanivet-workspace'
SUITES = {
    'pin': ['node', 'parity/check-main.cjs'],
    'unit': ['cargo', 'test', '--release', '--locked', '--lib', '--bin', 'kanivet-workspace'],
    'package': ['./package-workspace.sh'],
    'cluster': ['./parity/integration.sh'],
    'providers': ['./parity/providers.sh'],
    'restore': [sys.executable, 'tests/control_plane.py', '--app', APP],
    'burst': ['./parity/benchmark.sh'],
    'stream': [sys.executable, 'tests/control_plane.py', '--app', APP, '--stream-load'],
    'visual': ['./parity/run.sh'],
}
# A passing suite is useful supporting evidence for multiple workflows. Never
# silently change the state of a workflow when a suite passes.
STATES = ('Open', 'Partial', 'Failed', 'Verified')
GROUPS = dict(zip("ABCDEFGHI", (5, 5, 10, 5, 7, 4, 19, 5, 6)))


def require(condition, reason):
    if not condition:
        raise ValueError(reason)


def validate(rows, pages, sources):
    ids = {f'{letter}{i:02}' for letter, n in GROUPS.items() for i in range(1, n+1)}
    require(len(rows) == len(ids) and {r['id'] for r in rows} == ids,
            'Acceptance criteria are missing or duplicated. Review the inventory.')
    declared = [r['page'] for r in rows if 'page' in r]
    require(set(declared) == pages and len(declared) == len(pages),
            'Unmapped or duplicated Electron pages '+str(set(declared) ^ pages))
    for r in rows:
        key = r['id']
        require(r['state'] in STATES and r['scenario'].strip() and r['review'].strip(), key+' needs review')
        require(r['anchor'] in sources, key+' has a missing upstream file')
        require(set(r['checks']) <= SUITES.keys(), key+' uses an unknown test suite')
        require(r['state'] == 'Open' or r['checks'], key+' needs a check')
        if r['state'] == 'Verified':
            require(r.get('evidence') and r.get('reviewedAt') == PIN['revision'],
                    key+' needs a reviewed result at the pinned revision')


def inventory():
    source = Path(os.environ.get('KANIVET_SOURCE', 'target/planning-source'))
    if not source.exists():
        source = Path('..')
    def git(*args):
        return subprocess.check_output(['git', '-C', source, *args], text=True)
    revision = PIN['revision']
    files = set(git('ls-tree', '-r', '--name-only', revision).splitlines())
    kinds = git('show', revision+':frontend/src/store/pageKinds.ts')
    match = re.search(r'PAGE_KINDS\s*=\s*new Set\(\[(.*?)\]\)', kinds, re.S)
    require(match, 'Review the upstream page registry format')
    pages = set(re.findall(r"""['"](\w+)['"]""", match.group(1)))
    rows = json.loads(Path('parity/coverage.json').read_text())
    validate(rows, pages, files)
    return rows, pages


def fingerprint(name):
    if name == 'pin':
        files = [Path('parity/reference.json'), Path('parity/check-main.cjs')]
    else:
        files = [Path(p) for p in ('Cargo.lock', 'Cargo.toml', 'package-workspace.sh', 'build-backend.sh',
                                   'parity/reference.json', 'parity/acceptance.py')]
        for pattern in ['src/**/*.rs', 'backend/*.go', 'tests/**/*.go', 'tests/**/*.py',
                        'tests/**/*.json', 'parity/*.sh', 'parity/*.py', 'parity/*.cjs',
                        'parity/*.tsx', 'parity/*.json', 'parity/*.html', 'parity/*.mjs']:
            files.extend(Path().glob(pattern))
    digest = hashlib.sha256()
    for path in sorted(set(files)):
        digest.update(str(path).encode()+b'\0'+hashlib.sha256(path.read_bytes()).digest())
    return digest.hexdigest()


def validate_pixels(report):
    require(report['revision'] == PIN['revision'], 'Pixel report is stale')
    results = report['results']
    expected = {f'{scene}-{theme}{size}' for scene in ('logs','picker','pods','detail','split','stack')
                for theme in ('light','dark') for size in ('','-compact')}
    baselines = expected.copy()
    for name in ['paired', 'action-set']:
        expected.update(json.loads(Path('parity/'+name+'.json').read_text()))
    require(len(results) == len(expected) and {r['name'] for r in results} == expected,
            'Expected pairs are missing or duplicated')
    return audit_frames(results, report['summary'], baselines)


def audit_frames(results, summary, baselines):
    # Rebuild the totals from the per-frame evidence. Missing repeats or
    # a stale summary must not make an incomplete run look deterministic.
    observed = dict(screens=len(results), exact=0, regions=0, counts=0, countMatches=0,
                    totals=0, changed=0)
    unstable = 0
    for frame in results:
        name = frame['name']
        area = frame['w'] * frame['h']
        require(frame['w'] > 0 and frame['h'] > 0 and 0 <= frame['large'] <= frame['changed'] <= area,
                name+' has invalid pixel counts')
        if name in baselines:
            repeat = frame.get('repeat') or {}
            for key in ('electronChanged', 'runeChanged'):
                require(type(repeat.get(key)) is int and 0 <= repeat[key] <= area,
                        name+' is missing valid repeat evidence for '+key)
            unstable += bool(repeat['electronChanged'] or repeat['runeChanged'])
        observed['totals'] += area
        observed['changed'] += frame['changed']
        observed['exact'] += frame['changed'] == 0
        observed['regions'] += len(frame['components'])
        for control in frame['components']:
            if control['key'] == 'tree-node-count':
                require(type(control.get('match')) is bool, name+' is missing count evidence')
                observed['counts'] += 1
                observed['countMatches'] += control['match']
    for key,value in observed.items():
        require(value == summary.get(key), 'Inconsistent visual total for '+key)
    return dict(observed, unstable=unstable)


def run(name, env):
    print('Running', name, flush=True)
    stamp = fingerprint(name)
    status = OUT/(name+'.json')
    status.write_text('{"outcome":"interrupted"}\n')
    record = dict(revision=PIN['revision'], digest=stamp, platform=platform.platform(),
                  started=datetime.datetime.now(datetime.timezone.utc).isoformat())
    with (OUT/(name+'.log')).open('w') as log:
        try:
            if name == 'pin':
                require(env.get('KANIVET_PARITY_OFFLINE') != '1', 'A fresh upstream check requires GitHub')
            if name == 'unit':
                subprocess.run([sys.executable, 'parity/test_acceptance.py'], check=True, stdout=log,
                               stderr=subprocess.STDOUT, env=env)
            subprocess.run(SUITES[name], check=True, stdout=log, stderr=subprocess.STDOUT, env=env)
            if name == 'visual':
                record['pixels'] = validate_pixels(json.loads(Path('target/pixel-review/results.json').read_text()))
                subprocess.run(['node', 'parity/controls.cjs'], check=True, stdout=log, stderr=subprocess.STDOUT, env=env)
            require(stamp == fingerprint(name), 'Inputs changed during this run. Re-run the affected suite.')
            record['outcome'] = 'passed'
        except (ValueError, KeyError, OSError, subprocess.SubprocessError) as error:
            print(error, file=log)
            record['outcome'] = 'failed'
    status.write_text(json.dumps(record, indent=2)+'\n')
    print(name, record['outcome'], 'in', 'target/acceptance/'+name+'.log', flush=True)
    return record['outcome'] == 'passed'


def evidence():
    records = {}
    for name in SUITES:
        path = OUT/(name+'.json')
        item = json.loads(path.read_text()) if path.exists() else {'outcome':'missing'}
        if item['outcome'] == 'passed' and (item['digest'] != fingerprint(name)
                or item['revision'] != PIN['revision']):
            item['outcome'] = 'stale'
        records[name] = item
    return records


def blocked(rows, records):
    pixels = records['visual'].get('pixels', {})
    return (any(r['state'] != 'Verified' for r in rows)
            or any(r['outcome'] != 'passed' for r in records.values())
            or pixels.get('changed') != 0 or pixels.get('unstable') != 0
            or not pixels.get('counts') or pixels.get('countMatches') != pixels.get('counts'))


def report(rows, pages, records):
    counts = dict(Counter(r['state'] for r in rows))
    decision = 'BLOCKED' if blocked(rows, records) else 'Ready for review'
    data = dict(reference=PIN, decision=decision, states=counts, checks=records, criteria=rows)
    (OUT/'results.json').write_text(json.dumps(data, ensure_ascii=False, indent=2)+'\n')
    base = 'https://github.com/'+PIN['repository']+'/blob/'+PIN['revision']+'/'
    lines = ['# Kanivet native acceptance', '', '**Release '+decision+'**', '',
             f"{len(rows)} criteria · {len(pages)} full-page kinds · Electron {PIN['revision'][:7]}", '',
             ' · '.join(f'{name} {counts.get(name, 0)}' for name in STATES), '',
             'Each status is a review of the entire criterion. A passing run covers only its individual assertions. '
             'The cloud, AI, terminal host and kubelet peers are test doubles. Kubernetes and Helm use disposable resources.', '',
             '## Recorded runs', '', '| Run | Result | Started in UTC |', '|---|---|---|']
    for name, result in records.items():
        lines.append(f"| {name} | {result['outcome']} | {result.get('started','')[:19]} |")
    if records['visual']['outcome'] == 'passed':
        pixels = records['visual']['pixels']
        lines.extend(['',f"{pixels['exact']} exact frames of {pixels['screens']}. "
                      f"{pixels['changed']:,} pixels changed. {pixels['unstable']} unstable repeats."])
    lines += ['', '## Acceptance criteria', '']
    for r in rows:
        lines += [f"### {r['id']} · {r['area']} · {r['state']}", '', r['scenario'], '', r['review'], '',
                  '[Electron source]('+base+r['anchor']+') · ' +
                  (', '.join(k+' ('+records[k]['outcome']+')' for k in r['checks']) or 'No automated check'), '']
    (OUT/'index.md').write_text('\n'.join(lines))
    print('Release', decision, counts, '— target/acceptance/index.md')


def main():
    os.chdir(ROOT)
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--run', nargs='+', choices=['all', *SUITES], default=[])
    parser.add_argument('--strict', action='store_true')
    args = parser.parse_args()
    OUT.mkdir(parents=True, exist_ok=True)
    rows, pages = inventory()
    env = os.environ.copy()
    if Path('target/toolchain/bin/cargo').is_file():
        env.update(PATH=str(ROOT/'target/toolchain/bin')+os.pathsep+env['PATH'],
                   CARGO_HOME=str(ROOT/'target/cargo-home'))
    selected = set(SUITES) if 'all' in args.run else set(args.run)
    if args.strict:
        selected.add('pin')
    if selected & {'restore','stream','cluster'}:
        selected.add('package')
    failed = False
    for name in SUITES:
        if name in selected:
            if name in ('restore','stream','cluster') and evidence()['package']['outcome'] != 'passed':
                failed = True
                continue
            if not run(name, env):
                failed = True
    records = evidence()
    report(rows, pages, records)
    if failed or (args.strict and blocked(rows, records)):
        return 1
    return 0


if __name__ == '__main__':
    sys.exit(main())
