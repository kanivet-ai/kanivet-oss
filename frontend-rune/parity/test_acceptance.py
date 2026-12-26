"""Fault-injection tests for the acceptance inventory and release gate."""
import copy
import os
import unittest
import acceptance as gate


class Acceptance(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        os.chdir(gate.ROOT)
        cls.rows, cls.pages = gate.inventory()
        cls.files = {r['anchor'] for r in cls.rows}

    def test_upstream_added_page(self):
        with self.assertRaisesRegex(ValueError, 'Unmapped'):
            gate.validate(self.rows, self.pages | {'NewPage'}, self.files)

    def test_missing_criterion_or_source(self):
        with self.assertRaisesRegex(ValueError, 'criteria'):
            gate.validate(self.rows[1:], self.pages, self.files)
        with self.assertRaisesRegex(ValueError, 'upstream file'):
            gate.validate(self.rows, self.pages, self.files - {self.rows[0]['anchor']})

    def test_evidence_from_older_revision(self):
        rows = copy.deepcopy(self.rows)
        rows[0].update(state='Verified', evidence='review', reviewedAt='old')
        with self.assertRaisesRegex(ValueError, 'pinned revision'):
            gate.validate(rows, self.pages, self.files)

    def test_missing_repeat_and_stale_summary(self):
        frame = dict(name='pods', w=10, h=10, changed=0, large=0,
                     components=[{'key':'tree-node-count','match':True}])
        totals = dict(screens=1, exact=1, regions=1, counts=1, countMatches=1, totals=100, changed=0)
        with self.assertRaisesRegex(ValueError, 'repeat evidence'):
            gate.audit_frames([frame], totals, {'pods'})
        frame['repeat'] = dict(electronChanged=0, runeChanged=1)
        self.assertEqual(gate.audit_frames([frame], totals, {'pods'})['unstable'], 1)
        for key in totals:
            with self.assertRaisesRegex(ValueError, 'Inconsistent visual total'):
                gate.audit_frames([frame], dict(totals, **{key:totals[key]+1}), {'pods'})
        frame['components'][0]['match'] = 'true'
        with self.assertRaisesRegex(ValueError, 'count evidence'):
            gate.audit_frames([frame], totals, {'pods'})

    def test_green_commands_cannot_override_gaps(self):
        records = {k: {'outcome':'passed'} for k in gate.SUITES}
        pixels = dict(changed=0, unstable=0, counts=5, countMatches=5)
        records['visual']['pixels'] = pixels
        self.assertTrue(gate.blocked([dict(state='Partial')], records))
        complete = [dict(state='Verified')]
        self.assertFalse(gate.blocked(complete, records))
        for key in ['changed','unstable','countMatches']:
            original = pixels[key]
            pixels[key] = 1
            self.assertTrue(gate.blocked(complete, records))
            pixels[key] = original
        records['cluster']['outcome'] = 'stale'
        self.assertTrue(gate.blocked(complete, records))


if __name__ == '__main__':
    unittest.main()
