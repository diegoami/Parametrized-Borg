"""Tests for tools/shopping-audit.py. Run: python3 -m unittest discover -s tools/tests"""

import importlib.util
import tempfile
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location('shopping_audit', HERE.parent / 'shopping-audit.py')
audit = importlib.util.module_from_spec(spec)
spec.loader.exec_module(audit)


class CapabilityNamesTest(unittest.TestCase):
    def test_names_come_from_the_capability_module(self):
        # #496 review F3: the audit's capability names are borg_town_capability::NAMES.
        self.assertEqual(audit.CAPS[2], 'healing HP')
        self.assertEqual(audit.CAPS[58], 'healing reserve')
        self.assertEqual(len(audit.CAPS), len(set(audit.CAPS)))

    def test_a_count_mismatch_is_refused(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / 'cap.rs'
            path.write_text('pub const NAMES: [&str; 3] = ["a", "b"];\n')
            with self.assertRaises(SystemExit):
                audit.capability_names(str(path))
            path.write_text('pub const NAMES: [&str; 2] = ["a",\n    "b"];\n')
            self.assertEqual(audit.capability_names(str(path)), ['a', 'b'])


class TailPolicyTest(unittest.TestCase):
    """Review of #1474: the audit prices a surplus ware with the tail percents
    the record carries, not as a requirement that ends at its target."""

    def record(self, policy):
        unit = audit.UNIT
        curves = [[i, 0, unit, 0, 0] for i in range(len(audit.CAPS))]
        book = audit.CAPS.index('book 0')
        curves[book] = [book, 100 * unit, -unit, unit, 0]  # one held, one wanted
        if policy:
            curves[audit.TAIL_POLICY] = [audit.TAIL_POLICY, 0, unit, 0, policy]
        params = [0] * 24
        return {'paction': 7, 'gold': 1000, 'level': 5, 'params': params, 'limits': [0, 10],
                'capability_curves': curves, 'capability_supplies': [[0, 1, book, unit]],
                'shops': [[0, [[1, 0, 0, 0, 25]]]], 'wares': []}

    def reason(self, record):
        import json
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / 'town.jsonl'
            path.write_text(json.dumps(record) + '\n')
            return audit.leave_steps(str(path))[0]['reason']

    def test_a_spare_book_is_worth_buying_with_the_recorded_tail(self):
        self.assertEqual(self.reason(self.record(0)), 'demand met')
        self.assertEqual(self.reason(self.record(25)), 'gold kept')

    def test_the_tails_come_from_the_policy_row_and_default_to_zero(self):
        unit = audit.UNIT
        curves = self.record(25)['capability_curves']
        self.assertEqual(audit.tails_of(curves), (0, 0, 25))
        self.assertEqual(audit.tails_of(curves[:audit.TAIL_POLICY]), (0, 0, 0), 'an older record has no row')
        row = [audit.CAPS.index('book 0'), 100 * unit, -unit, 0, 0]
        self.assertEqual(audit.coverage(row, 2 * unit), 100 * unit, 'no tail: nothing past the requirement')
        self.assertEqual(audit.coverage(row, 2 * unit, (0, 0, 25)), 100 * unit + 100 * unit * 25 // 100 // 2)
        ccw = audit.PREP_CCW
        self.assertEqual(audit.tail_percent(ccw, (50, 25, 10)), 50)
        self.assertEqual(audit.tail_percent(audit.CAPS.index('prepared: fear cure'), (50, 25, 10)), 25)
        self.assertEqual(audit.tail_percent(audit.CAPS.index('prepared: detect invisible'), (50, 25, 10)), 0,
                         '#1433: Detect Invisible takes no tail')
        self.assertEqual(audit.tail_percent(audit.CAPS.index('identify runes'), (50, 25, 10)), 10)
        self.assertEqual(audit.tail_percent(audit.CAPS.index('recall reserve'), (50, 25, 10)), 0)


if __name__ == '__main__':
    unittest.main()
