"""Run from the repository root with python3 -m unittest discover -s tools/tests."""
import unittest

from tools.town_departure_reference import Supply, solve


class DepartureTests(unittest.TestCase):
    def test_fourth_potion_occupies_no_extra_slot(self):
        # #1673: four CLW, one shop copy for 20, marginal value 316, slot price 2500.
        # The first three values are fixture assumptions. The fifth adds no utility.
        values = (0, 3000, 4000, 5000, 5316, 5316)
        plan = solve([Supply(4, 1, 20)], slots=1, gold=20, slot_cost=2500,
                     gold_value=0, kit_value=lambda counts: values[counts[0]])
        self.assertEqual((plan.counts, plan.changes, plan.remaining_gold), ((4,), (0,), 20))

    def test_equal_utility_keeps_the_current_count(self):
        values = (0, 3000, 4000, 5316, 5316)
        plan = solve([Supply(4, 0, 0)], slots=1, gold=0, slot_cost=2500,
                     gold_value=0, kit_value=lambda counts: values[counts[0]])
        self.assertEqual((plan.counts, plan.changes), ((4,), (0,)))

    def test_joint_swap_frees_room_and_settles(self):
        # Each component is useless alone. The pair beats the current kit.
        def choose(stock, gold):
            return solve(stock, slots=2, gold=gold, slot_cost=1, gold_value=1,
                         kit_value=lambda n: 10 * n[0] + 30 * bool(n[1] and n[2]))

        plan = choose([Supply(1, 0, 0), Supply(0, 1, 3), Supply(0, 2, 4)], 11)
        self.assertEqual(plan.changes, (-1, 1, 1))
        self.assertEqual(plan.remaining_gold, 4)
        settled = choose([Supply(0, 0, 0), Supply(1, 0, 3), Supply(1, 1, 4)], plan.remaining_gold)
        self.assertEqual(settled.changes, (0, 0, 0))

    def test_no_selling_cannot_fund_an_unaffordable_swap(self):
        plan = solve([Supply(1, 0, 5), Supply(0, 1, 20)], slots=1, gold=19,
                     slot_cost=0, gold_value=0, kit_value=lambda n: n[0] + 99 * n[1])
        self.assertEqual(plan.changes, (0, 0))

    def test_invalid_budget_is_rejected(self):
        for slots, gold in ((-1, 0), (0, -1)):
            with self.subTest(slots=slots, gold=gold), self.assertRaises(ValueError):
                solve([], slots=slots, gold=gold, slot_cost=0, gold_value=0,
                      kit_value=lambda counts: 0)

    def test_overfull_pack_breaks_equal_discard_tie_in_supply_order(self):
        plan = solve([Supply(1, 0, 0), Supply(1, 0, 0)], slots=1, gold=0,
                     slot_cost=0, gold_value=0, kit_value=sum)
        self.assertEqual(plan.changes, (-1, 0))
