"""Verify identification by town sale and deliberate use of known items."""

import os
from pathlib import Path
import subprocess
import tempfile
import unittest

from pborg_fixture import HISTORICAL_HEALTH_GAME, use_historical_monster_health


ROOT = Path(__file__).resolve().parents[2]


@unittest.skipUnless(HISTORICAL_HEALTH_GAME.is_file(), "historical fixture build required")
class UnknownConsumablesTest(unittest.TestCase):
    def replay_messages(self, healing_restock):
        with tempfile.TemporaryDirectory(prefix="unknown-consumables-") as directory:
            output = Path(directory) / "run"
            env = {
                name: value for name, value in os.environ.items()
                if not name.startswith(("BORG_", "BORGH_", "ANGBAND_"))
                or name in ("BORG_CEMETERY_DIR", "BORG_DEATH_RECORDS_DIR")
            }
            # On the prior core these overrides took the safe tasting branch
            # with the Light Purple Potion at full HP and zero danger.
            env.update(
                BORG_CORE="borg-rs",
                # The historical confusion encounter uses the original route.
                BORG_PARAM_RESTOCK_HEALING=healing_restock,
                # Match the route to the confusion encounter used by this replay.
                BORG_PARAM_CAUTION_RISING_SKIP_HELD_STAIRS="0",
                BORG_PARAM_ATTACK_THROW_SURPLUS="0",
                # Keep the route to the historical identification and sale.
                BORG_PARAM_TOWN_SHOP_OVERLOADED="1",
                BORG_PARAM_TOWN_GEAR_HOME_BACKUPS="0",
                BORG_PARAM_TOWN_TORCH_PURCHASE_LIMIT="0",
                # #1577's speed-based carry cost buys a different kit: keep the
                # historical weight limit that this replay's purchases followed.
                BORG_PARAM_TOWN_CARRY_SPEED_COST="0",
                # #1433 and #1503 lowered the Phase Door reserve (6 to 3) and the Warrior's
                # curve and knee after this replay's purchases: pin the earlier values.
                BORG_PARAM_TOWN_PHASE_RESERVE="6",
                BORG_PARAM_TOWN_PHASE_CURVE_SCALE_PERCENT__WARRIOR="53",
                BORG_PARAM_TOWN_STAPLE_PHASE__WARRIOR="10",
                BORG_PARAM_ITEM_USE_IDLE="0",
                BORG_PARAM_EXPLORE_MIX_DEPTH_ADJUSTED_LEVEL="0",
                # #1732: the replay was recorded with mixed exploration
                # running beside stair scum.
                BORG_PARAM_EXPLORE_MIXED_NOT_IN_STAIR_SCUM="0",
                BORG_PARAM_PREPARED_DL2_MIN_HP="30",
                BORG_PARAM_PREPARED_DL2_MIN_CLEVEL__WARRIOR="0",
                BORG_PARAM_PREPARED_DL34_MIN_HP__WARRIOR="50",
                BORG_PARAM_PREPARED_DL34_MIN_CLEVEL__WARRIOR="4",
                BORG_PARAM_PREPARED_DL59_MIN_HP__WARRIOR="60",
                BORG_PARAM_PREPARED_DL59_MIN_CLEVEL__WARRIOR="6",
                BORG_PARAM_ITEM_TEST_UNKNOWN_POTIONS="1",
                BORG_PARAM_ITEM_TEST_UNKNOWN_MIN_HP="1",
                BORG_PARAM_ITEM_TEST_UNKNOWN_MIN_HP_PERCENT="1",
                # #1770: the breeder hunt, the corridor stand, the sleeper at
                # distance 2 and the unarmed flight postdate this replay.
                BORG_PARAM_KILL_FLOW_SLEEPING_CLOSE="0",
                BORG_PARAM_CAUTION_BREEDER_HUNT_BEFORE_TAKE="0",
                BORG_PARAM_CAUTION_BREEDER_CHOKE="0",
                BORG_PARAM_CAUTION_UNARMED_LEAVE="0",
                # PR 1776: the retreat percent and the breeder trail postdate this replay.
                BORG_PARAM_CAUTION_RETREAT_DANGER_PERCENT="0",
                BORG_PARAM_CAUTION_RETREAT_DANGER_PERCENT_BREEDERS="0",
                BORG_PARAM_CAUTION_BREEDER_TRAIL="0",
                # The low-level flight changes and the smaller trail postdate this replay.
                BORG_PARAM_CAUTION_FLEE_UP_FIRST="0",
                BORG_PARAM_EXPLORE_STRANDED_DOWN_ANCHOR="0",
                BORG_PARAM_STAIR_SCUM_MAX_HP="24",
                BORG_PARAM_STAIR_SCUM_MAX_HP__DRUID="30",
                BORG_PARAM_STAIR_SCUM_MAX_LEVEL__WARRIOR="4",
                BORG_PARAM_CAUTION_BREEDER_TRAIL_TURNS="60",
                BORG_PARAM_CAUTION_BREEDER_TRAIL_RADIUS="8",
                BORG_PARAM_CAUTION_BREEDER_TRAIL_STEPS="40",
            )
            use_historical_monster_health(env)
            result = subprocess.run(
                [str(ROOT / "harness/run.sh"), str(output), "101", "0", "0", "30000", "menu"],
                cwd=ROOT, env=env, capture_output=True, text=True, timeout=60,
            )
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            messages = (output / "messages.log").read_text()

        self.assertNotIn("# Testing unknown potion", messages)
        self.assertNotIn("# Quaffing Light Purple Potion", messages)
        self.assertNotIn("# Quaffing Orange Speckled Potion", messages)
        self.assertNotRegex(messages, r'# Reading Scrolls? titled "co pro eleas"')
        return messages

    def assert_events_in_order(self, messages, events):
        offset = 0
        for event in events:
            position = messages.find(event, offset)
            self.assertGreaterEqual(position, offset, event)
            offset = position + len(event)

    def test_unknown_potions_and_scrolls_reach_town_and_known_items_are_usable(self):
        messages = self.replay_messages("0")
        self.assert_events_in_order(messages, [
            "You have a Light Purple Potion",
            "You have 4 Orange Speckled Potions",
            "# Selling Light Purple Potion",
            "# Selling Orange Speckled Potions",
            "You had a Potion of Cure Light Wounds",
            '# Selling Scrolls titled "co pro eleas"',
            "You had a Scroll of Blessing",
            "# Reading Scroll of Blessing.",
            "# Quaffing Potion of Cure Serious Wounds.",
            "You are no longer confused.",
        ])

    def test_healing_restock_preserves_the_planned_unknown_potion_sale(self):
        messages = self.replay_messages("1")
        self.assert_events_in_order(messages, [
            "You have 4 Orange Speckled Potions",
            "# Returning to town: low on healing potions",
            "# Selling Orange Speckled Potions",
            "You had a Potion of Cure Light Wounds",
        ])


if __name__ == "__main__":
    unittest.main()
