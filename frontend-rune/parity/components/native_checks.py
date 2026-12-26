"""Regression checks for native states outside the paired Electron captures."""
import json
import os
from pathlib import Path
import subprocess

ROOT = Path(__file__).resolve().parents[2]
APP = Path(os.environ.get(
    'KANIVET_NATIVE_BIN', ROOT / 'target/Kanivet Workspace.app/Contents/MacOS/kanivet-workspace'
)).resolve()
OUT = ROOT / 'target/component-audit/native'

# Use the packaged client in demo mode. Each case starts in a new process.
QUERY = ['resource-search', ':reason:needle']
CASES = {
    'selection': ('logs', ['review'], ['log-review-status', 'dismiss-log-review']),
    'selection-spaces': ('logs', ['review-spaces'], ['log-review-status', 'dismiss-log-review']),
    'resource-spaces': ('detail', ['ask-spaces'], ['space-review-preview', 'copy-review', 'dismiss-review']),
    'mcp': ('pods', ['mcp'], ['mcp-settings', 'mcp-close', 'mcp-enabled']),
    'alias': ('picker', ['picker-tab-1', 'alias-demo-west'], ['alias', 'save-alias', 'cancel-alias']),
    'empty': ('pods', QUERY, ['search-issues']),
    'issues': ('pods', [*QUERY, 'search-issues'], ['issues-namespace', 'issues-no-matches']),
    'hidden': ('pods', ['tree-search', ':Crossplane'], ['section-undetected', 'crossplane']),
    'cloud': ('picker', ['picker-tab-2'], ['picker-spaces', 'cloud-sources', 'add-portal']),
}


def run(name, width, height, theme):
    scene, steps, expected = CASES[name]
    stem = name + ('-small' if width == 900 else '')
    script = OUT / (stem + '-script.json')
    tree = OUT / (stem + '.json')
    frame = OUT / (stem + '.png')
    actions = []
    if scene == 'logs' and width == 900:
        actions.append(dict(t=0.2, type='wheel', x=390, y=273, dx=-350, dy=0))
    for step in steps:
        action = dict(type='type', text=step[1:]) if step.startswith(':') else dict(type='click', key=step)
        actions.append(dict(t=0.2 + 0.8 * len(actions), **action))
    script.write_text(json.dumps(actions))
    tree.unlink(missing_ok=True)
    frame.unlink(missing_ok=True)
    subprocess.run([
        APP, '--scene', scene + '-' + theme, '--size', f'{width}x{height}', '--scale', '2',
        '--script', script, '--at', str(actions[-1]['t'] + 1.2), '--tree', tree, '--snap', frame,
    ], env={**os.environ, 'RUNE_CPU_FIRST': 'only', 'KANIVET_WORKSPACE_DEMO': '1'},
        timeout=45, check=True, stdout=subprocess.DEVNULL)
    if not frame.is_file() or frame.stat().st_size == 0:
        raise AssertionError(f'{stem} produced no frame')
    items = {e['key']: e for e in json.loads(tree.read_text())['elements'] if e.get('key')}
    for key in expected:
        if key not in items:
            raise AssertionError(f'{stem} missing {key}')
        element = items[key]
        x, y, w, h = element['rect']
        if not (0 <= x < x+w <= width and 0 <= y < y+h <= height and element['opacity'] > 0):
            raise AssertionError(f'{stem} {key} out of bounds {element["rect"]}')
    if scene == 'logs':
        msg = items['log-review-status']
        expected_text = 'Select lines in this log before preparing a draft.'
        if msg['text'] != expected_text or msg.get('textCut'):
            raise AssertionError(f'{stem} missing selection guidance')
    if name == 'alias' and not items['alias']['focused']:
        raise AssertionError(f'{stem} alias input lacks focus')
    if name == 'hidden' and items['crossplane']['help'] != 'Not detected on this cluster':
        raise AssertionError(f'{stem} missing integration hint')
    if name == 'issues' and items['issues-no-matches']['text'] != 'No issue matches the filter':
        raise AssertionError(f'{stem} missing filtered empty state')
    print(stem, 'passed')


if __name__ == '__main__':
    OUT.mkdir(parents=True, exist_ok=True)
    for case in CASES:
        run(case, 1440, 900, 'dark')
        run(case, 900, 560, 'light')
