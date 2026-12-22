"""Capture known read-only fixture journeys in Rune. No live startup or Go process."""
import json
import hashlib
import os
from pathlib import Path
import subprocess as sp
import tempfile

from run import ROOT, OUT

# Frame id -> starting scene, reviewed clicks, a required final landmark.
PAIRS = {
    'path.review': ('pods', 'Network net-source net-target-0 net-destination net-target-1 net-check net-probe', 'probe-dialog'),
    'network.open': ('pods', 'Network', 'net-source'),
    'network.forwards': ('pods', 'Network net-forwards', 'net-path'),
    'path.check': ('pods', 'Network net-source net-target-0 net-destination net-target-1 net-check', 'net-verdict'),
    'shortcuts.edit': ('pods', 'toggle-controls shortcuts edit-shortcut-tree.search', 'shortcut-capture'),
    'groups.form': ('picker', 'picker-tab-1 new-group', 'group-name'),
    'groups.quick': ('picker', 'picker-tab-1 new-group cancel-group picker-tab-0', 'choice-demo-west'),
    'cloud.open': ('picker', 'picker-tab-2', 'source-aws-demo-east'),
    'accounts.open': ('pods', 'accounts', 'add-portal'),
    'shortcuts.open': ('pods', 'toggle-controls shortcuts', 'shortcut-search'),
    'shortcuts.close': ('pods', 'toggle-controls shortcuts close-shortcuts', 'shortcuts'),
    'accounts.cancel': ('pods', 'accounts add-portal cancel-portal', 'add-portal'),
    'shell.search': ('pods', 'toggle-controls toggle-controls find', 'command-input'),
    'new-tab.dismiss': ('pods', 'new-tab cancel', 'active-list'),
    'pane-horizontal.open': ('pods', 'split-h', 'list-1-close-pane'),
    'pane-vertical.open': ('pods', 'split-v', 'list-1-close-pane'),
    'selection.remove': ('pods', 'select-all select-all check-0 check-0', 'res-platform/auth-685b47d9-dlfch'),
    'selection.backward': ('pods', 'select-all select-all check-0 check-0 shift+check-4 check-6 shift+check-2', 'clear-selection'),
    'compare.open': ('pods', 'check-0 check-1 bulk-actions option-3', 'includeMetadata'),
    'inspector.History': ('detail', 'history', 'history-filter-all'),
    'inspector.timeline-Revisions': ('detail', 'history history-filter-revisions', 'history-filter-revisions'),
    'inspector.timeline-Events': ('detail', 'history history-filter-events', 'history-filter-events'),
    'inspector.more': ('detail', 'more', 'draft-explain'),
    'draft-explain.prompt': ('detail', 'more draft-explain', 'question'),
    'draft-optimize.prompt': ('detail', 'more draft-optimize', 'question'),
    'draft-fix.prompt': ('detail', 'more draft-fix', 'fix-chooser'),
    'draft-fix.ask': ('detail', 'more draft-fix fix-proposal', 'fix-draft'),
    'chat.review': ('detail', 'ask review-context', 'review-context'),
    'topology.open': ('detail', 'topology', 'node-0'),
    'dock.close': ('detail', 'logs close-dock', 'inspector'),
    'review.review-spaces-dismiss': ('logs', 'review dismiss-log-review review-spaces dismiss-log-review', 'log-container'),
}


def main():
    binary = Path(os.environ.get('KANIVET_NATIVE_BIN', ROOT/'target/release/kanivet-workspace')).resolve()
    reference = json.loads((OUT/'electron.json').read_text())
    native = json.loads((OUT/'native.json').read_text())
    seen = {x['key'] for x in native['results'] if x['status'] == 'passed' and x['width'] == 1440}
    baseline = {x['id']: x for x in reference['results'] if x['status'] == 'passed'}
    dest = OUT/'native-shots'
    dest.mkdir(exist_ok=True)
    (OUT/'pixels.json').unlink(missing_ok=True)
    with tempfile.TemporaryDirectory(dir=OUT) as tmp:
        lab = Path(tmp).resolve()
        env = dict(HOME=str(lab), TMPDIR=str(lab), KUBECONFIG=str(lab/'absent'),
                   PATH='/usr/bin:/bin', LANG='en_US.UTF-8', RUNE_CPU_FIRST='only',
                   KANIVET_WORKSPACE_DEMO='1')
        profile = f"""(version 1) (allow default) (deny network*) (deny process-fork)
            (deny file-write*) (allow file-write* (subpath {json.dumps(str(lab))}))"""
        for name, (scene, clicks, landmark) in PAIRS.items():
            expected = f'electron-shots/{name}.png'
            record = baseline.get(name, {})
            if (record.get('frame') != expected or not (OUT / expected).is_file()
                    or hashlib.sha256((OUT / expected).read_bytes()).hexdigest() != record.get('sha256')):
                raise SystemExit(f'Missing or stale reference frame {name}. Run electron.sh again.')
            steps = clicks.split()
            if name == 'selection.backward':
                reviewed = [x['key'] for x in native['journeys'] if x['width'] == 1440
                            and x['id'].startswith('selection.') and x['status'] == 'passed']
                if steps != reviewed:
                    raise SystemExit('Shift-click replay must match the verified selection journey.')
            elif not set(steps) <= seen:
                raise SystemExit(f'Unverified controls in {name}: {set(steps) - seen}')
            actions = []
            for i, key in enumerate(steps):
                t = round(.25 + .35*i, 2)
                if key.startswith('shift+'):
                    if name != 'selection.backward' or key not in ('shift+check-4', 'shift+check-2'):
                        raise SystemExit(f'Unexpected modifier in {name}')
                    actions.extend([dict(t=round(t-.08, 2), hold='shift'),
                                    dict(t=t, type='click', key=key.removeprefix('shift+')),
                                    dict(t=round(t+.12, 2), hold='')])
                else:
                    actions.append(dict(t=t, type='click', key=key))
            (lab/'steps.json').write_text(json.dumps(actions))
            cmd = ['/usr/bin/sandbox-exec', '-p', profile, binary, '--scene', scene+'-dark',
                   '--script', 'steps.json', '--size', '1440x900', '--scale', '2',
                   '--at', str(round(actions[-1]['t'] + 1, 2)),
                   '--tree', name+'.json', '--snap', name+'.png']
            sp.run(cmd, env=env, cwd=lab, check=True, timeout=60)
            elements = json.loads((lab/f'{name}.json').read_text())['elements']
            keys = {el.get('key') for el in elements}
            if name == 'selection.backward' and not any(el.get('text') == '7 selected' for el in elements):
                raise RuntimeError('The packaged build did not show all seven checked rows.')
            if landmark not in keys:
                raise RuntimeError(f'{name} missing {landmark} in {list(keys)[:30]}')
            (lab/f'{name}.png').replace(dest/f'{name}.png')
        exe = Path(os.environ.get('ELECTRON_BIN', ROOT.parent/'frontend/node_modules/.bin/electron')).absolute()
        if previous := os.environ.get('KANIVET_PREVIOUS_REPORT'):
            env['KANIVET_PREVIOUS_REPORT'] = str(Path(previous).resolve(strict=True))
        sp.run([exe, '--force-color-profile=srgb', ROOT/'parity/readonly/diff.cjs', '--frames', *PAIRS],
               cwd=lab, env={**env, 'PATH': os.environ['PATH']}, check=True, timeout=120)


if __name__ == '__main__':
    main()
