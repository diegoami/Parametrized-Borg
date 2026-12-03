"""Run the constructed #1239 Priest kit through native town commands."""

import os
from pathlib import Path
import re
import shutil
import subprocess
import tempfile
import unittest


from pborg_fixture import write_pborg_config

ROOT = Path(__file__).resolve().parents[2]
GAME = ROOT / "build/rust-test/game/angband"


@unittest.skipUnless(GAME.is_file(), "test-town-loadout build required")
# #1577: this file checks the town weight allowance (BI_CARRY / 2) that the
# speed carry cost replaces; pin the compiled default (0). The carry cost's own
# native cases are #1598.
class TownLoadoutTest(unittest.TestCase):
    def run_case(self, case, expect="", **params):
        reserve = case.startswith("reserve-overweight")
        arrival = reserve or case in ("arrival", "arrival-shop")
        speed_budget = case in ("budget-speed", "budget-speed-borrow")
        ammo_reserve = "57" if reserve or case == "arrival-shop" else "20" if case in ("trim", "arrival") else "0"
        with tempfile.TemporaryDirectory(prefix="town-loadout-") as directory:
            paths = {name: Path(directory) / name for name in ("user", "save", "archive", "panic", "scores")}
            for path in paths.values():
                path.mkdir()
            write_pborg_config(paths["user"])
            shutil.copyfile(ROOT / "harness/scary_monsters.txt", paths["user"] / "scary_monsters.txt")
            messages = Path(directory) / "messages.log"
            env = {
                key: val for key, val in os.environ.items() if not key.startswith(("BORG_", "BORGH_"))
            }
            env.update(
                BORG_CORE="borg-rs",
                BORG_TEST_TOWN_LOADOUT=case,
                BORG_PARAM_TOWN_SHOP_OVERLOADED="2" if arrival else "1",
                BORG_PARAM_JUNK_EXPLORATION_FIRST="1" if reserve or speed_budget or case in ("reserve-swap", "swap-spare", "zero-sale", "budget-protected") else "0",
                BORG_PARAM_TOWN_LOADOUT_POWER_LOSS="3000",
                BORG_PARAM_TOWN_CARRY_SPEED_COST="0",
                BORG_PARAM_TOWN_QUIVER_TRIM_RESERVE__PRIEST=ammo_reserve,
                BORG_PARAM_TOWN_RECALL_URGENT_DEPTH="5",
                BORG_PARAM_TOWN_HOME_RESERVE="1" if reserve or speed_budget or case in ("reserve-overlap", "reserve-swap", "reserve-book", "reserve-budget", "swap-spare", "arrival-shop", "zero-sale", "budget-protected") else "0",
                BORG_PARAM_CAUTION_TOWN_NEVER_SCARY="1",
                BORG_PARAM_CAUTION_SCARY_NAMED_MONSTERS="0",
                BORG_PARAM_CAUTION_SCARY_DAMAGE_PERCENT="0",
                # #1509: the fixture's excluded Home stack is Second Sight, a kind
                # the core now uses with this switch on (shipped 1).
                BORG_PARAM_ITEM_USE_SECOND_SIGHT="0",
            )
            env["BORG_PARAM_TOWN_LIGHT_RESERVE_TURNS__PRIEST"] = "0"
            env.update(params)
            env["BORG_PARAM_TOWN_STAPLE_OIL__PRIEST"] = "0"
            result = subprocess.run(
                [str(GAME), "-mborgh", "-n", *(f"-d{name}={path}" for name, path in paths.items()),
                 "--", "-seed", "101", "-race", "0", "-class", "3", "-menu-letters",
                 "-msglog", str(messages), "-keys", "1800" if arrival else "750"],
                cwd=GAME.parent, env=env, capture_output=True, text=True, timeout=30,
            )
            log = messages.read_text()
            self.assertEqual(result.returncode, 0, result.stderr + log[-4000:])
            marker = "#1264 exploration reserve" if reserve else "#1239 town loadout"
            self.assertIn(f"{marker} passed: {case}{expect}\n", result.stdout, log[-6000:])
        return log

    def test_trim_and_full_home_swap_store_the_mace(self):
        log = self.run_case("trim")
        self.assertLess(log.index("# Town headroom dropping"), log.index("# Town loadout: preparing a lighter kit"))
        self.assertLess(log.index("# Town loadout: preparing a lighter kit"), log.index("# Town loadout: displaced gear stored at Home"))

    def test_arrival_trims_and_deposits_gear_before_shopping(self):
        log = self.run_case("arrival")
        dropped = log.index("# Dropping surplus Rounded Pebbles")
        exchange = log.index("# Town loadout: preparing a lighter kit")
        deposit = log.index("# Town loadout: displaced gear stored at Home")
        recall = re.search(r"You have .*\bWord of Recall", log)
        self.assertIsNotNone(recall, log[-4000:])
        self.assertLess(dropped, exchange)
        self.assertLess(exchange, deposit)
        self.assertLess(deposit, recall.start())

    def test_full_home_without_storage_has_no_safe_proposal(self):
        self.run_case("no-storage")

    def test_departs_overweight_with_recall_from_home(self):
        log = self.run_case("reserve-overweight")
        restock = log.index("# Town restock: accepting weight for an exploration reserve")
        self.assertRegex(log[restock:], r"You have .*\bWord of Recall")

    def test_departs_overweight_with_recall_from_a_shop(self):
        log = self.run_case("reserve-overweight-shop")
        restock = log.index("# Town restock: accepting weight for an exploration reserve")
        self.assertRegex(log[restock:], r"You bought .*\bWord of Recall")

    def test_arrival_buys_lighter_gear_and_stores_displaced_piece(self):
        log = self.run_case("arrival-shop")
        exchange = log.index("# Town loadout: preparing a lighter kit")
        bought = log.index("You bought ", exchange)
        deposit = log.index("# Town loadout: displaced gear stored at Home", bought)
        self.assertRegex(log[bought:deposit], r"You are (?:wielding|wearing) ")
        recall = re.search(r"You have .*\bWord of Recall", log[deposit:])
        self.assertIsNotNone(recall, log[-4000:])

    def test_heavier_home_upgrade_can_be_proposed_after_a_strength_gain(self):
        self.run_case("restore")

    def test_excluded_effect_item_is_evicted_ahead_of_a_priority_potion(self):
        self.run_case("reserve-overlap")

    def test_resist_swap_at_home_is_never_replacement_stock(self):
        # #1317: a Ring of Resist Poison with no carried power stays protected.
        self.run_case("reserve-swap")

    def test_one_dungeon_book_spare_is_a_scarce_reserve(self):
        # #1318: a Priest dungeon book at Home is Scarce; the Mage one and the
        # single carried copy are not.
        self.run_case("reserve-book")

    def test_tiny_slot_groups_put_the_rest_of_the_home_outside_the_budget(self):
        # #1435: no slot in either group over the Priest's Home.
        self.run_case("reserve-budget", BORG_PARAM_TOWN_HOME_SLOT_GROUPS="1", BORG_PARAM_TOWN_HOME_GEAR_SLOTS="0",
                      BORG_PARAM_TOWN_HOME_SUPPLY_SLOTS="0")

    def test_a_move_budget_of_one_evicts_one_stack(self):
        # #1443: two stacks outside the budget, one move.
        self.run_case("reserve-budget", BORG_PARAM_TOWN_HOME_SLOT_GROUPS="1", BORG_PARAM_TOWN_HOME_GEAR_SLOTS="0",
                      BORG_PARAM_TOWN_HOME_SUPPLY_SLOTS="0", BORG_PARAM_TOWN_HOME_MAX_MOVES="1")

    def test_an_artifact_over_the_melee_cap_is_given_for_zero_gold(self):
        # #1448: the shop quotes 0 under birth_no_selling and takes it; it is not dropped.
        # Rereview of #1479: at the shipped town mode (borg_param_town_shop_overloaded: 2).
        # #1586 ships the cap at 0; this case keeps the #1448 cap of two.
        log = self.run_case("zero-sale", BORG_PARAM_TOWN_SHOP_OVERLOADED="2", BORG_PARAM_TOWN_HOME_MELEE_SPARES="2")
        self.assertRegex(log, r"You had [^\n]*Glaive of Pain")
        self.assertNotRegex(log, r"You (?:drop|have no more) [^\n]*Glaive of Pain")

    def test_a_challenger_the_pack_must_keep_does_not_evict_the_home_source(self):
        # PR #1479 review: the gate reserve keeps the staff whole; the Home scroll keeps its slot.
        self.run_case("budget-protected", BORG_PARAM_TOWN_HOME_SUPPLY_SLOTS="1")

    def test_a_gate_stash_the_discard_rules_do_not_know_competes_for_a_full_supply_group(self):
        # Rereview of #1479: Potions of Speed, banked above the gate floor at shipped town mode 2,
        # replace the weaker Home source of another capability in a one-slot supply group.
        self.run_case(
            "budget-speed",
            BORG_PARAM_TOWN_HOME_SUPPLY_SLOTS="1",
            BORG_PARAM_TOWN_HOME_BORROW_FREE="0",
            BORG_PARAM_TOWN_SHOP_OVERLOADED="2",
        )

    def test_home_supply_can_stay_in_a_borrowed_gear_slot(self):
        self.run_case(
            "budget-speed-borrow",
            BORG_PARAM_TOWN_HOME_SUPPLY_SLOTS="1",
            BORG_PARAM_TOWN_SHOP_OVERLOADED="2",
        )

    def test_a_pooled_device_stack_sheds_only_its_empty_copy(self):
        # #1718 (re-reviews of #1692 and #1695): two Staves of Detect Evil sharing one
        # charge, through the live model's spare arm, split and reserve floor.
        self.run_case("device-pooled", BORG_PARAM_TOWN_SHOP_OVERLOADED="2")

    def test_the_active_swap_stays_in_the_pack(self):
        # #1315: the active armour swap is never stored, sold or dropped.
        self.run_case("swap-spare")


    def test_a_plain_shovel_is_the_tunnelling_swap(self):
        # #1320: a Shovel (DIG_1, pval 0) at max depth 30 gets the reward.
        self.run_case("digger-swap", " on", BORG_PARAM_SWAP_DIGGER_TUNNEL="1")

    def test_the_c_pval_reading_gives_a_shovel_no_reward(self):
        # #1320 at 0: C's pval reading, so the Shovel is not a swap.
        self.run_case("digger-swap", " off", BORG_PARAM_SWAP_DIGGER_TUNNEL="0")


if __name__ == "__main__":
    unittest.main()
