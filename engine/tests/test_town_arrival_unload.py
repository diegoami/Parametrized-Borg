"""#1473: the town arrival unload against the planner's own disposals.

A CL13 Mage (borg-cemetery incidents/2026-11-29-mage-town-recall-churn)
arrived overweight, dropped 8 Word of Recall and 5 Cure Critical Wounds,
then sold spare books, a staff and a potion and bought the Recall back.
The fixture gives the level-5 Warrior record that kit: 10 Recall, 16 Cure
Light, 11 Cure Serious, 9 Cure Critical Wounds, 18 Phase Door, 2 Remove
Hunger, three spare Books of Magic Spells and a Staff of Detect Evil, at
Strength 8 (over the departure room), 5 (encumbered after the sales) or 3
(no safe kit fits). Each case reads the first town visit, up to the
planner's departure note.
"""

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
FIXTURE = ROOT / "engine/tests/fixtures/arrival-supply-surplus.build"
CURE_CRITICAL_WOUNDS = "26:10"  # tval:sval, list-tvals.h and object.txt at the pin
SURPLUS_DROP = re.compile(r"You drop (an?|\d+) (.*?) \{borg ignore surplus\}")


@unittest.skipUnless(GAME.is_file(), "test-junk-consumables build required")
class TownArrivalUnloadTest(unittest.TestCase):
    def first_visit(self, strength, *, shipped=True, store_without=None):
        with tempfile.TemporaryDirectory(prefix="arrival-unload-") as directory:
            root = Path(directory)
            paths = {name: root / name for name in ("user", "save", "archive", "panic", "scores")}
            for path in paths.values():
                path.mkdir()
            config = (ROOT / "harness/pborg.yaml").read_text()
            for name in ("town_arrival_planned_disposals", "junk_drop_by_value"):
                self.assertIn(f"\nborg_param_{name}: 1\n", config)
            write_pborg_config(paths["user"], config)
            shutil.copyfile(ROOT / "harness/scary_monsters.txt", paths["user"] / "scary_monsters.txt")
            build = root / "start.build"
            build.write_text(re.sub(r"(?m)^stats:\d+:", f"stats:{strength}:", FIXTURE.read_text()))
            env = {key: value for key, value in os.environ.items() if not key.startswith(("BORG_", "BORGH_"))}
            env.update(BORG_CORE="borg-rs", BORG_RUN_DIR=str(root), BORGH_TEST_JUNK_CONSUMABLES="town",
                       BORG_PARAM_CAUTION_TOWN_NEVER_SCARY="1")
            if not shipped:
                env.update(BORG_PARAM_TOWN_ARRIVAL_PLANNED_DISPOSALS="0", BORG_PARAM_JUNK_DROP_BY_VALUE="0")
            if store_without:
                env["BORGH_TEST_STORE_WITHOUT"] = store_without
            messages = root / "messages.log"
            result = subprocess.run(
                [str(GAME), "-mborgh", "-n", *(f"-d{name}={path}" for name, path in paths.items()),
                 "--", "-seed", "101", "-race", "0", "-class", "0", "-menu-letters",
                 "-start-build", str(build), "-keys", "1800", "-msglog", str(messages)],
                env=env, cwd=GAME.parent, capture_output=True, text=True, timeout=120,
            )
            log = messages.read_text()
            self.assertEqual(result.returncode, 0, result.stderr + log[-4000:])
            departure = log.find("# Town departure room")
            self.assertGreater(departure, 0, "the Borg never left town on its first visit")
            return log[:departure], result.stdout

    @staticmethod
    def drops(visit):
        kinds = []
        for match in SURPLUS_DROP.finditer(visit):
            kind = re.sub(r"^(Potion|Scroll)s? of ", "", match[2])
            if not kinds or kinds[-1] != kind:
                kinds.append(kind)
        return kinds

    def assert_kept(self, visit):
        for kind in ("Word of Recall", "Cure Critical Wounds"):
            self.assertNotRegex(visit, rf"You drop [^\n]*{kind}", kind)

    def test_the_old_order_drops_recall_it_then_buys_back(self):
        # The defect this fixture reproduces, with both switches off.
        visit, _ = self.first_visit(8, shipped=False)
        self.assertIn("Word of Recall", self.drops(visit))
        dropped = visit.index("You drop a Scroll of Word of Recall")
        self.assertRegex(visit[dropped:], r"You bought (?:a|\d+) Scrolls? of Word of Recall")
        self.assertLess(dropped, visit.index("# Selling Books of Magic Spells"))

    def test_the_planner_sheds_its_own_disposals_before_any_supply(self):
        visit, _ = self.first_visit(8)
        self.assert_kept(visit)
        first_sale = visit.index("# Selling Books of Magic Spells")
        self.assertIsNone(SURPLUS_DROP.search(visit[:first_sale]), "a supply was dropped before the planner's sale")

    def test_an_encumbered_pack_drops_the_cheapest_copies_first(self):
        visit, _ = self.first_visit(5)
        kinds = self.drops(visit)
        self.assertTrue(kinds, "the fixture should still need drops after the planner's sales")
        self.assert_kept(visit)
        self.assertIn(kinds[0], ("Phase Door", "Cure Light Wounds"))
        self.assertLess(visit.index("# Selling Books of Magic Spells"), SURPLUS_DROP.search(visit).start())

    def test_cure_critical_wounds_out_of_stock_is_still_kept(self):
        visit, stdout = self.first_visit(5, store_without=CURE_CRITICAL_WOUNDS)
        self.assertRegex(stdout, r"borgh: fixture removed [1-9]\d* store stacks of 26:10")
        self.assertNotRegex(visit, r"You bought [^\n]*Cure Critical Wounds")
        self.assert_kept(visit)

    def test_no_safe_fit_still_departs_and_keeps_recall(self):
        visit, _ = self.first_visit(3)
        self.assertNotRegex(visit, r"You drop [^\n]*Word of Recall")
        self.assertTrue(self.drops(visit))


if __name__ == "__main__":
    unittest.main()
