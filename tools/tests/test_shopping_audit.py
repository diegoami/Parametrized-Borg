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
        self.assertEqual(audit.tails_of(curves), (0, 0, 25, 0))
        self.assertEqual(audit.tails_of(curves[:audit.TAIL_POLICY]), (0, 0, 0, 0), 'an older record has no row')
        row = [audit.CAPS.index('book 0'), 100 * unit, -unit, 0, 0]
        self.assertEqual(audit.coverage(row, 2 * unit), 100 * unit, 'no tail: nothing past the requirement')
        self.assertEqual(audit.coverage(row, 2 * unit, (0, 0, 25, 0)), 100 * unit + 100 * unit * 25 // 100 // 2)
        ccw = audit.PREP_CCW
        self.assertEqual(audit.tail_percent(ccw, (50, 25, 10)), 50)
        self.assertEqual(audit.tail_percent(audit.CAPS.index('prepared: fear cure'), (50, 25, 10)), 25)
        invisible = audit.CAPS.index('prepared: detect invisible')
        self.assertEqual(audit.tail_percent(invisible, (50, 25, 10, 0)), 0, '#1433: Detect Invisible takes no tail')
        self.assertEqual(audit.tail_percent(invisible, (50, 25, 10, 25)), 25, 'a plan before #1433: the shared one')
        self.assertEqual(audit.tail_percent(audit.CAPS.index('identify runes'), (50, 25, 10)), 10)
        self.assertEqual(audit.tail_percent(audit.CAPS.index('recall reserve'), (50, 25, 10)), 0)

    def test_a_plan_before_1433_keeps_its_detect_invisible_tail(self):
        # Review of #1485, P2: a row without the flag is a plan recorded before
        # the change, which took the shared tail on Detect Invisible.
        unit = audit.UNIT
        invisible = audit.CAPS.index('prepared: detect invisible')
        curves = [[i, 0, unit, 0, 0] for i in range(len(audit.CAPS))]
        curves[invisible] = [invisible, 100 * unit, -4 * unit, 0, 0]
        curves[audit.TAIL_POLICY] = [audit.TAIL_POLICY, 0, unit, 25, 0]
        before = audit.tails_of(curves)
        self.assertGreater(audit.value(curves, invisible, 5 * unit, before), audit.value(curves, invisible, 4 * unit, before))
        curves[audit.TAIL_POLICY][2] += audit.INVISIBLE_UNTAILED
        after = audit.tails_of(curves)
        self.assertEqual(audit.value(curves, invisible, 5 * unit, after), audit.value(curves, invisible, 4 * unit, after))


class StapleKneeTest(unittest.TestCase):
    """Review of #1485, P3: Phase Door, oil, food and light see their amount
    through the staple knee, as the live planner's Model::value does."""

    def test_a_spare_phase_door_is_worth_less_past_the_knee(self):
        unit = audit.UNIT
        phase, knee = audit.CAPS.index('phase'), audit.CAPS.index('staple: Phase Door')
        curves = [[i, 0, unit, 0, 0] for i in range(len(audit.CAPS))]
        curves[phase] = [phase, 1000 * unit, 5 * unit, 0, 0]
        plain = audit.value(curves, phase, 9 * unit, (0, 0, 0, 0))
        self.assertEqual(plain, audit.coverage(curves[phase], 9 * unit), 'no knee row: the plain curve')
        # a knee at 8 copies of one unit each, 80 percent decay (the shipped shape)
        curves[knee] = [knee, unit * audit.KNEE_UNIT + 80, -8 * unit, 0, 0]
        decayed = audit.value(curves, phase, 9 * unit, (0, 0, 0, 0))
        self.assertLess(decayed, plain)
        self.assertEqual(audit.value(curves, phase, 8 * unit, (0, 0, 0, 0)), audit.coverage(curves[phase], 8 * unit),
                         'inside the knee: unchanged')
        self.assertEqual(audit.decayed(9 * unit, 8 * unit, unit, 80), 8 * unit + unit * 80 // 100)


class CappedAndStoredTest(unittest.TestCase):
    """Review of 0498d529, P3: an offer the purchase cap left none of is not priced,
    and the multi-cure bonus is scored against the pack plus the Home."""

    def record(self, cap, curves_row, available=None):
        unit = audit.UNIT
        curves = [[i, 0, unit, 0, 0] for i in range(len(audit.CAPS))]
        curves[cap] = curves_row
        params = [0] * 24
        record = {'paction': 7, 'gold': 5000, 'level': 5, 'params': params, 'limits': [0, 10],
                  'capability_curves': curves, 'capability_supplies': [[0, 1, cap, 4 * unit]],
                  'shops': [[0, [[1, 0, 0, 0, 25]]]], 'wares': []}
        if available is not None:
            record['available'] = available
        return record

    def reason(self, record):
        import json
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / 'town.jsonl'
            path.write_text(json.dumps(record) + '\n')
            return audit.leave_steps(str(path))[0]['reason']

    def test_an_offer_at_the_cap_is_not_gold_kept(self):
        unit = audit.UNIT
        phase = audit.CAPS.index('phase reserve')
        row = [phase, 100 * unit, -3 * unit, 0, 0]
        self.assertEqual(self.reason(self.record(phase, row)), 'gold kept', 'on offer: worth buying')
        self.assertEqual(self.reason(self.record(phase, row, available=[[0, 1, 0]])), 'demand met', 'capped out')
        self.assertEqual(self.reason(self.record(phase, row, available=[[0, 1, 5]])), 'gold kept', 'room left')

    def test_a_device_at_the_home_covers_the_multi_cure_bonus(self):
        unit = audit.UNIT
        multi = audit.MULTI_CURE
        self.assertIsNotNone(multi)
        free = [multi, 400 * unit, -4 * unit, 0, 0]
        stored = [multi, 400 * unit, -4 * unit, 0, 4 * unit]
        self.assertEqual(self.reason(self.record(multi, free)), 'gold kept', 'nothing owned: the bonus is worth buying')
        self.assertEqual(self.reason(self.record(multi, stored)), 'demand met', 'covered at the Home')


if __name__ == '__main__':
    unittest.main()
