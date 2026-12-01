"""Exercise Recall-first loadout exchanges with the native Priest kit."""

import os
from pathlib import Path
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
class TownRecallLoadoutTest(unittest.TestCase):
    def run_case(self, case):
        with tempfile.TemporaryDirectory(prefix="town-loadout-") as directory:
            paths = {name: Path(directory) / name for name in ("user", "save", "archive", "panic", "scores")}
            for path in paths.values():
                path.mkdir()
            write_pborg_config(paths["user"])
            shutil.copyfile(ROOT / "harness/scary_monsters.txt", paths["user"] / "scary_monsters.txt")
            messages = Path(directory) / "messages.log"
            env = {key: val for key, val in os.environ.items() if not key.startswith(("BORG_", "BORGH_"))}
            env.update(
                BORG_CORE="borg-rs",
                BORG_TEST_TOWN_RECALL_LOADOUT=case,
                BORG_PARAM_TOWN_SHOP_OVERLOADED="0",
                # #1652: the quiver case runs without the Recall-first loadout
                # (no exchange offered) and without the ranked spare cleanup,
                # which would drop the kit's filler gloves first.
                BORG_PARAM_TOWN_LOADOUT_POWER_LOSS="0" if case == "full-pack-quiver" else "3000",
                BORG_PARAM_JUNK_GEAR_ALTERNATIVES="0" if case == "full-pack-quiver" else "1",
                BORG_PARAM_TOWN_CARRY_SPEED_COST="0",
                BORG_PARAM_TOWN_QUIVER_TRIM_RESERVE__PRIEST="20" if case == "trim" else "0",
                BORG_PARAM_TOWN_RECALL_URGENT_DEPTH="5",
                BORG_PARAM_CAUTION_TOWN_NEVER_SCARY="1",
                BORG_PARAM_CAUTION_SCARY_NAMED_MONSTERS="0",
                BORG_PARAM_CAUTION_SCARY_DAMAGE_PERCENT="0",
            )
            if case == "restore":
                env["BORG_PARAM_TOWN_LIGHT_RESERVE_TURNS__PRIEST"] = "0"
            result = subprocess.run(
                [str(GAME), "-mborgh", "-n", *(f"-d{name}={path}" for name, path in paths.items()),
                 "--", "-seed", "101", "-race", "0", "-class", "3", "-menu-letters",
                 "-msglog", str(messages), "-keys", "750"],
                cwd=GAME.parent, env=env, capture_output=True, text=True, timeout=30,
            )
            log = messages.read_text()
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr + log[-4000:])
            issue = "#1652" if case == "full-pack-quiver" else "#1239"
            self.assertIn(f"{issue} town loadout passed: {case}", result.stdout, log[-6000:])
        return log

    def test_full_home_replacement_opens_a_slot_for_the_mace(self):
        self.assertNotIn("# Town headroom dropping", self.run_case("full-home"))

    def test_quiver_trim_leaves_an_overweight_kit(self):
        log = self.run_case("trim")
        self.assertLess(log.index("# Town headroom dropping"), log.index("# Town loadout: wearing replacement"))
        self.assertLess(log.index("# Town loadout: wearing replacement"), log.index("# Town loadout: confirmed displaced gear"))

    def test_full_pack_can_exchange_a_single_carried_replacement(self):
        self.run_case("full-pack")

    def test_full_pack_quiver_allocation_gives_way_for_recall(self):
        # #1652: at the Priest's shipped 46, without the Recall-first
        # exchange, the slot Recall needs comes from the quiver's second
        # allocation. The #1239 cases run at the same shipped value: there the
        # exchange goes first (owner, review of #1653).
        log = self.run_case("full-pack-quiver")
        self.assertIn("# Quiver gives way", log)
        self.assertNotIn("# Town loadout: wearing replacement", log)

    def test_full_home_without_a_replacement_slot_falls_back(self):
        self.run_case("no-storage")

    def test_rejected_deposit_leaves_the_mace_unprotected(self):
        log = self.run_case("deposit-failed")
        self.assertIn("# Town loadout: gear move failed to make progress", log)
        self.assertNotIn("# Town loadout: confirmed displaced gear", log)

    def test_heavy_upgrade_returns_when_a_later_visit_has_capacity(self):
        self.run_case("restore")


if __name__ == "__main__":
    unittest.main()
