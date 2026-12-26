"""Negative controls for path and report evidence across both Rune widths."""
from copy import deepcopy
import unittest

from network_reports import expectations, verify


class ReportAudit(unittest.TestCase):
    def setUp(self):
        self.reference, self.native = [], []
        for key, record in expectations().items():
            row = dict(id=key, network=deepcopy(record), status='passed')
            if key in {'net-scope.platform', 'net-scope.shop', 'net-scope.reset'}:
                row.update(activated=True, activation='typeahead', observed=record['ns'])
            self.reference.append(row)
        for width in (1440, 900):
            for row in self.reference:
                actions = (['net-namespace', 'net-namespace-' + row['observed']]
                           if 'observed' in row else [])
                self.native.append(dict(deepcopy(row), width=width, actions=actions))
        self.assertEqual(len(verify(self.reference, self.native)), 50)

    def test_both_clients_wrong(self):
        for row in self.reference + self.native:
            if row['id'] == 'isolation.open-only':
                row['network']['policy'] = ''
        with self.assertRaisesRegex(SystemExit, 'isolation.open-only'):
            verify(self.reference, self.native)

    def test_stale_rate(self):
        next(r for r in self.native if r['id'] == 'net-scope.traffic' and
             r['width'] == 900)['network']['rate'] = '4.5/s'
        with self.assertRaisesRegex(SystemExit, 'net-scope.traffic 900px'):
            verify(self.reference, self.native)

    def test_swap_loses_port(self):
        next(r for r in self.native if r['id'] == 'ports.swap')['network']['port'] = ''
        with self.assertRaisesRegex(SystemExit, 'ports.swap'):
            verify(self.reference, self.native)

    def test_unconfirmed_selection(self):
        next(r for r in self.reference if r['id'] == 'net-scope.shop')['activated'] = False
        with self.assertRaisesRegex(SystemExit, 'Unconfirmed namespace'):
            verify(self.reference, self.native)

    def test_missing_capture(self):
        with self.assertRaisesRegex(SystemExit, 'Missing'):
            verify(self.reference, self.native[:-1])


if __name__ == '__main__':
    unittest.main()
