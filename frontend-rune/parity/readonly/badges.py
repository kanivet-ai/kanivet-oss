"""Cross-check rendered sidebar counts and scoped lists on deterministic fixtures."""
import json
from pathlib import Path


def expectations(fixture):
    # The reference's six predefined categories are pinned with the navigation suite.
    # This independent list also catches a node omitted from both renderer fixtures.
    groups = {
        'workloads': 'pods deployments statefulsets daemonsets jobs cronjobs',
        'networking': ('services endpoints ingresses ingressclasses gatewayclasses gateways '
                       'httproutes grpcroutes networkpolicies endpointslices'),
        'config': 'configmaps secrets serviceaccounts limitranges resourcequotas horizontalpodautoscalers',
        'storage': 'persistentvolumes persistentvolumeclaims storageclasses volumeattachments',
        'rbac': 'roles rolebindings clusterroles clusterrolebindings',
        'cluster': 'nodes namespaces persistentvolumes storageclasses priorityclasses',
    }
    counts = dict(fixture['counts'], pods=len(fixture['pods']))

    def values(*categories):
        return {key: str(counts.get(key, '-')) for cat in categories for key in groups[cat].split()}

    workloads = values('workloads')
    for cat in groups:
        for action in ['open', 'close']:
            if cat == 'workloads':
                shown = workloads if action == 'open' else {}
            else:
                shown = values('workloads', cat) if action == 'open' else workloads
            yield 'tree.' + cat + '-' + action, (shown, None)
    for action in ['open', 'search', 'choose', 'reopen', 'all']:
        scoped = action in ('choose', 'reopen')
        visible = sum(1 for pod in fixture['pods'] if not scoped or pod[1] == 'shop')
        yield 'namespace.' + action, (workloads, visible)


def badges(row):
    items = row['sidebar']
    result = {e['name']: e['count'] for e in items}
    if len(result) != len(items):
        raise ValueError(f"{row['id']} has duplicate sidebar entries")
    return result, row.get('visibleRows')


def verify(reference, native, fixture):
    expected = dict(expectations(fixture))
    seen = set()
    rows = []
    for left, right in zip(reference * 2, native, strict=True):
        step, width = left['id'], right['width']
        if right['id'] != step:
            raise ValueError(f"Unpaired steps {step} and {right['id']}")
        if step not in expected:
            continue
        if width not in (900, 1440) or (width, step) in seen:
            raise ValueError(f"Unexpected or repeated width {width} for {step}")
        seen.add((width, step))
        for renderer, record in [('Electron', left), ('Rune', right)]:
            if record['status'] != 'passed' or badges(record) != expected[step]:
                raise ValueError(f"{renderer} {step} at {width} expected {expected[step]}, got {badges(record)}")
        counts, visible = expected[step]
        rows.append((step, width, visible, len(counts),
                     ', '.join(f'{name} {n}' for name, n in counts.items())))
    missing = {(w, step) for step in expected for w in (900, 1440)} - seen
    if missing:
        raise ValueError(f"Missing count snapshots {sorted(missing)}")
    return rows


def interruptions(reference, native):
    syncing = "Syncing — showing data from 5m ago until the live list arrives."
    expected = {
        'offline.collapse': ('Backend Offline', 'Unable to connect to Kanivet backend. Displayed data may be stale.', ''),
        'dropped.collapse': ('Connection Lost', 'Real-time updates paused. Reconnecting...', ''),
        'syncing.collapse': ('', '', syncing),
        'stale.collapse': ('', '', 'Not updating — Watch failed. Showing data from 5m ago. Retrying…'),
        'stale.retry': ('', '', syncing),
    }
    rows = []
    seen = set()
    for left, right in zip(reference * 2, native, strict=True):
        step = left['id']
        if step not in expected:
            continue
        key = (step, right['width'])
        if key in seen or key[1] not in (900, 1440):
            raise ValueError(f"Unexpected or repeated interruption {key}")
        seen.add(key)
        target = dict(zip(['title','description','freshness'],expected[step]))
        target['rows'] = 13
        target['header'] = '0 items' if step == 'stale.retry' else '13 items'
        for record in (left, right):
            if record['id'] != step or record['status'] != 'passed' or record.get('interruption') != target:
                raise ValueError(f"{step} expected {target}, got {record.get('interruption')}")
        rows.append((step, right['width'], *target.values()))
    if {(r[0],r[1]) for r in rows} != {(k,w) for k in expected for w in [900,1440]}:
        raise ValueError('Missing interrupted list state')
    return rows

if __name__ == '__main__':
    root = Path(__file__).resolve().parents[2]
    def read(name):
        return json.loads((root / name).read_text())
    matches = verify(read('target/readonly/electron.json')['results'],
                     read('target/readonly/native.json')['journeys'], read('parity/fixture.json'))
    print('Verified', len(matches), 'paired sidebar states including', sum(r[3] for r in matches), 'badges')
