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
