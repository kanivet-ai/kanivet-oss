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


# Run the ordered steps already reviewed in journeys.json through the named
# checkpoint. The tuple is a required landmark and an optional forbidden key.
JOURNEY_FRAMES = {
    'members.open': ('open-demo-east', 'editing-alias-demo-east'),
    'members.empty': ('group-placeholder-8', 'open-demo-east'),
    'members.alias': ('editing-alias-demo-east', None),
    'rename.edit': ('editing-group-7', None),
    'categories.list': ('command-filter-Network', None),
    'categories.network': ('command-3', 'command-4'),
    'categories.all': ('command-filter-Network', None),
    'tabmenu.open': ('tab-split-right', None),
    'tabmenu.split': ('list-1-close-pane', 'tab-split-right'),
    'tabmenu.close': ('active-list', 'list-1-close-pane'),
    'indexed.query': ('command-1', 'command-2'),
    'indexed.east': ('command-context-dropdown', None),
    'indexed.hide': ('command-context', 'command-context-dropdown'),
    'offline.collapse': ('connection-overlay', 'retry-list-now'),
    'dropped.collapse': ('connection-overlay', 'retry-list-now'),
    'syncing.collapse': ('list-freshness', 'retry-list-now'),
    'stale.collapse': ('retry-list-now', 'connection-overlay'),
    'stale.retry': ('list-freshness', 'retry-list-now'),
    'quick.one': ('choice-demo-west', 'choice-demo-east'),
    'quick.empty': ('picker-search', 'choice-demo-west'),
    'quick.available': ('open-demo-west', 'open-demo-east'),
    'quick.none': ('group-search', 'open-demo-west'),
    'quick.reset': ('choice-demo-east', 'group-search'),
    'namespace.open': ('choice-platform', None),
    'namespace.search': ('choice-shop', 'choice-platform'),
    'namespace.choose': ('namespace', 'choice-shop'),
    'namespace.reopen': ('ns-choice-all', None),
    'namespace.all': ('namespace', 'ns-choice-all'),
    'palette.query': ('command-filter-Commands', None),
    'palette.commands': ('command-filter-All', None),
    'palette.contexts': ('command-context-dropdown', None),
    'palette.hide': ('command-context', 'command-context-dropdown'),
    'cloud.close': ('new-tab', 'source-config'),
    'sections.Integrations-open': ('Helm Releases', None),
    'tree.cluster-close': ('pods', 'nodes'),
    'network.create': ('pf-query', 'pf-clear'),
    'network.service': ('pf-destination', 'pf-query'),
    'network.reopen': ('pf-target-1', 'pf-destination'),
    'network.pod': ('pf-destination', 'pf-query'),
    'network.path': ('net-source', None),
    'isolation.report': ('net-entry-0', None),
    'isolation.open-only': ('net-empty', 'net-entry-0'),
    'isolation.partial': ('net-entry-0', None),
    'isolation.isolated': ('net-empty', 'net-entry-0'),
    'isolation.source': ('net-clear-from', 'net-verdict'),
    'rates.report': ('net-flow-check-0', None),
    'rates.1h': ('net-flow-check-0', None),
    'rates.check': ('net-verdict', None),
    'net-scope.platform': ('net-policies-empty', 'net-entry-0'),
    'net-scope.traffic': ('net-empty', 'net-flow-check-0'),
    'net-scope.shop': ('net-flow-check-0', None),
    'net-scope.coverage': ('net-entry-0', None),
    'net-scope.reset': ('net-workloads', None),
    'path.from': ('net-picker-source', 'net-picker-destination'),
    'path.to': ('net-picker-destination', 'net-picker-source'),
    'path.cart': ('net-clear-to', 'net-picker-destination'),
    'ports.checkout': ('net-port-chip-1', 'net-picker-destination'),
    'ports.metrics': ('net-port-chip-1', None),
    'ports.options': ('net-port-options', None),
    'ports.http': ('net-port-chip-0', 'net-port-options'),
    'ports.swap': ('net-clear-to', 'net-port-chip-0'),
    'ports.clear-from': ('net-source', 'net-clear-from'),
    'path-draft.explain': ('detach-path', 'network-path-preview'),
    'path-draft.review': ('network-path-preview', None),
    'path-draft.remove': ('question', 'detach-path'),
    'net-pin.pin': ('network-tab', 'net-pin'),
    'net-pin.close': ('empty', 'network-tab'),
    'net-vertical.split': ('network-tab', None),
    'net-horizontal.split': ('network-tab', None),
    'path.cancel': ('net-verdict', 'probe-dialog'),
    'sorting.Age-desc': ('sort-7', None),
    'filter.clear': ('resource-search', 'clear-resource-search'),
    'baseline.choose': ('compare-with', 'draft-explain'),
    'baseline.other': ('compare-empty', 'compare-diff'),
    'compare.inline': ('compare-diff', 'includeUndeclared'),
    'compare.drift-A': ('includeUndeclared', None),
    'compare.drift-B': ('includeUndeclared', None),
    'compare.source-B-Live': ('compare-1-live', 'includeUndeclared'),
    'inspector.hide': ('more', 'draft-explain'),
    'draft-fix.cancel': ('question', 'detach-cluster'),
    'chat.close': ('ask', 'review-context'),
    'topology.close': ('node-0', 'graph-dismiss-filter'),
    'pane-vertical.close': ('active-list', 'list-1-close-pane'),
    'pane-horizontal.close': ('active-list', 'list-1-close-pane'),
    'pane-vertical.original': ('list-2-empty', 'active-list'),
    'pane-horizontal.original': ('list-2-empty', 'active-list'),
    'logs.only': ('match-position', None),
    'logs.clear': ('log-container', 'match-position'),
}
INPUTS = {'picker-search=demo-west', 'picker-search=404', 'picker-search=shop',
          'group-search=demo-west', 'group-search=404', 'command-input=checkout', 'command-input=>', 'command-input=>compare', 'pf-query=cart', 'net-query=checkout', 'net-query=auth', 'net-query=cart', 'resource-search=checkout', 'log-search=connection'}


def journey_pairs(native):
    verified = {r['id']: r for r in native['journeys'] if r['width'] == 1440 and r['status'] == 'passed'}
    pairs = {}
    manifest = json.loads((ROOT/'parity/readonly/journeys.json').read_text())
    for spec in manifest:
        if not any(k.startswith(spec['name'] + '.') for k in JOURNEY_FRAMES):
            continue
        steps = []
        for id, key, _, *extra in spec['steps']:
            record = verified.get(id)
            if not record or record['scene'] != spec['scene'] or record['actions'] != [key, *extra]:
                raise SystemExit(f'Unverified journey step {id}')
            steps.extend([key, *extra])
            if id in JOURNEY_FRAMES:
                pairs[id] = spec['scene'], ' '.join(steps), JOURNEY_FRAMES[id][0]
    if pairs.keys() != JOURNEY_FRAMES.keys() or pairs.keys() & PAIRS.keys():
        raise SystemExit('Missing or duplicated visual checkpoint.')
    return pairs


def main():
    binary = Path(os.environ.get('KANIVET_NATIVE_BIN', ROOT/'target/release/kanivet-workspace')).resolve()
    reference = json.loads((OUT/'electron.json').read_text())
    native = json.loads((OUT/'native.json').read_text())
    seen = {x['key'] for x in native['results'] if x['status'] == 'passed' and x['width'] == 1440}
    baseline = {x['id']: x for x in reference['results'] if x['status'] == 'passed'}
    frames = {**PAIRS, **journey_pairs(native)}
    captured = {key for key, row in baseline.items() if row.get('frame')}
    if captured != frames.keys():
        raise SystemExit(f'Unpaired screenshot IDs: {sorted(captured ^ frames.keys())}')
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
        for name, (scene, clicks, landmark) in frames.items():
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
            elif name not in JOURNEY_FRAMES and not set(steps) <= seen:
                raise SystemExit(f'Unverified controls in {name}: {set(steps) - seen}')
            actions = []
            for i, key in enumerate(steps):
                t = round(.25 + .35*i, 2)
                # The native script deliberately refuses clicks beyond the clip.
                # Wheel over the list, then target only the reviewed key.
                if i == 8 and name == 'sections.Integrations-open':
                    actions.append(dict(t=round(t-.18, 2), type='wheel', x=140, y=700, dy=-82))
                if i == 8 and name == 'inspector.hide':
                    actions.append(dict(t=round(t-.18, 2), type='wheel', x=1220, y=705, dy=-500))
                if '=' in key:
                    if key not in INPUTS or name not in JOURNEY_FRAMES:
                        raise SystemExit(f'Unexpected search input in {name}')
                    field, text = key.split('=', 1)
                    actions.extend([dict(t=t, type='click', key=field),
                                    dict(t=round(t+.12, 2), type='type', text=text, every=.012)])
                elif key == 'secondary+active-list' and name.startswith('tabmenu.'):
                    actions.append(dict(t=t, type='click', key='active-list', button='secondary'))
                elif key.startswith('shift+'):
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
            forbidden = JOURNEY_FRAMES.get(name, (None, None))[1]
            if forbidden is not None and forbidden in keys:
                raise RuntimeError(f'{name} still shows {forbidden}')
            if landmark not in keys:
                raise RuntimeError(f'{name} missing {landmark} in {list(keys)[:30]}')
            (lab/f'{name}.png').replace(dest/f'{name}.png')
        exe = Path(os.environ.get('ELECTRON_BIN', ROOT.parent/'frontend/node_modules/.bin/electron')).absolute()
        if previous := os.environ.get('KANIVET_PREVIOUS_REPORT'):
            env['KANIVET_PREVIOUS_REPORT'] = str(Path(previous).resolve(strict=True))
        sp.run([exe, '--force-color-profile=srgb', ROOT/'parity/readonly/diff.cjs', '--frames', *frames],
               cwd=lab, env={**env, 'PATH': os.environ['PATH']}, check=True, timeout=120)


if __name__ == '__main__':
    main()
