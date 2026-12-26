"""Negative controls for the read-only sidebar and stale-list evidence."""
import json
import unittest
from pathlib import Path

from badges import expectations, interruptions, verify


class CountAudit(unittest.TestCase):
    def setUp(self):
        self.fixture = json.loads((Path(__file__).parents[1] / "fixture.json").read_text())
        self.ref = [
            dict(id=step, status='passed', visibleRows=visible,
                 sidebar=[dict(name=k, count=n) for k, n in values.items()])
            for step, (values, visible) in expectations(self.fixture)
        ]
        self.rune = [dict(row, width=w) for w in (1440, 900) for row in self.ref]

    def test_sidebar_is_independent_of_filtered_list(self):
        self.assertEqual(len(verify(self.ref, self.rune, self.fixture)), 34)
        row = next(r for r in self.rune if r['id'] == 'namespace.choose')
        row['sidebar'] = [dict(i, count=str(row['visibleRows'])) if i['name'] == 'pods' else i
                          for i in row['sidebar']]
        with self.assertRaisesRegex(ValueError, 'Rune namespace.choose'):
            verify(self.ref, self.rune, self.fixture)

    def test_shared_missing_and_duplicate_counts(self):
        # Even if the renderers agree, both can have lost the inactive counts.
        row = next(r for r in self.ref if r['id'] == 'tree.workloads-open')
        removed = row['sidebar'].pop()
        with self.assertRaisesRegex(ValueError, 'Electron tree.workloads-open'):
            verify(self.ref, self.rune, self.fixture)
        row['sidebar'].extend([removed, removed])
        with self.assertRaisesRegex(ValueError, 'duplicate sidebar'):
            verify(self.ref, self.rune, self.fixture)

    def test_repeat_width_does_not_replace_a_missing_view(self):
        self.rune[-1]['width'] = 1440
        with self.assertRaisesRegex(ValueError, 'repeated width'):
            verify(self.ref, self.rune, self.fixture)

    def test_retry_must_keep_cached_rows(self):
        data = dict(title='', description='', rows=13, header='0 items',
                    freshness='Syncing — showing data from 5m ago until the live list arrives.')
        step = dict(id='stale.retry', status='passed', interruption=data)
        empty = dict(step, width=900, interruption=dict(data, rows=0))
        with self.assertRaisesRegex(ValueError, 'stale.retry expected'):
            interruptions([step], [dict(step, width=1440), empty])
        wrong = dict(step, width=900, interruption=dict(data, header='13 items'))
        with self.assertRaisesRegex(ValueError, 'stale.retry expected'):
            interruptions([step], [dict(step, width=1440), wrong])


if __name__ == '__main__':
    unittest.main()
