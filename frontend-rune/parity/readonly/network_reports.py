"""Compare every observed network report against Electron and the reviewed lab case."""
import json


def expectations():
    row = dict(workload='checkout', status='Partly isolated', ingress='allow-checkout')
    none = dict.fromkeys(row, '')
    coverage = dict(view='coverage', ns='', tiles=['3', '100%', '0%', '1'],
                    policy='allow-checkout', rules='1 in · 0 out', empty='', noPolicies='', **row)
    filtered = dict(coverage, empty='No workloads match.', **none)
    traffic = dict(view='traffic', ns='', summary='1 flows · from Istio', window='5m',
                   protocol='HTTP', rate='4.5/s', errors='0.2%', p95='19 ms', empty='')
    path = dict(view='path', targets=['shop/checkout'], protocol='TCP', port='', summary='', review=False)
    forward = dict(path, targets=['platform/auth', 'shop/checkout'])
    return {
        'isolation.report': coverage,
        'isolation.open-only': filtered,
        'isolation.partial': coverage,
        'isolation.isolated': filtered,
        'isolation.all': coverage,
        'isolation.source': path,
        'rates.report': traffic,
        **{'rates.' + w: dict(traffic, window=w) for w in ('15m', '1h', '5m')},
        'rates.check': dict(path, targets=['shop/checkout', 'shop/cart'], port='80',
                            summary='Checkout can reach cart over TCP port 80.'),
        'net-scope.report': coverage,
        'net-scope.platform': dict(filtered, ns='platform', tiles=['0', '0%', '0%', '0'],
                                   policy='', rules='', noPolicies='No NetworkPolicies'),
        'net-scope.traffic': dict(traffic, ns='platform', summary='0 flows · from Istio',
                                  protocol='', rate='', errors='', p95='', empty='No traffic in this window.'),
        'net-scope.shop': dict(traffic, ns='shop'),
        'net-scope.coverage': dict(coverage, ns='shop'),
        'net-scope.reset': coverage,
        'ports.auth': dict(path, targets=['platform/auth']),
        'ports.checkout': forward,
        'ports.metrics': dict(forward, port='9090'),
        'ports.options': dict(forward, port='9090'),
        'ports.http': dict(forward, port='8080'),
        'ports.swap': dict(path, targets=['shop/checkout', 'platform/auth'], port='8080'),
        'ports.clear-to': path,
        'ports.clear-from': dict(path, targets=[]),
    }


def verify(electron, rune):
    expected = expectations()
    selections = {'net-scope.platform': 'platform', 'net-scope.shop': 'shop', 'net-scope.reset': ''}
    reference = [r for r in electron if 'network' in r]
    native = [r for r in rune if 'network' in r]
    if [r['id'] for r in reference] != list(expected) or [
            (r['width'], r['id']) for r in native] != [(w, key) for w in (1440, 900) for key in expected]:
        raise SystemExit('Missing, duplicate or reordered Network reports')
    rows = []
    for left, right in zip(reference * 2, native, strict=True):
        key = left['id']
        record = left['network']
        if (left['status'] != 'passed' or right['status'] != 'passed' or
                record != expected[key] or right['network'] != record):
            raise SystemExit(f"Network mismatch at {key} {right['width']}px. "
                             f"Electron {record!r}, Rune {right['network']!r}")
        if key in selections:
            ns = selections[key]
            if (left.get('activation') != 'typeahead' or not left.get('activated') or
                    left['observed'] != ns or right['actions'] != ['net-namespace', 'net-namespace-' + ns]):
                raise SystemExit(f'Unconfirmed namespace selection at {key}')
        rows.append((key, right['width'], record['view'], record.get('ns', ''),
                     json.dumps(record, ensure_ascii=False), json.dumps(right['network'], ensure_ascii=False)))
    return rows
