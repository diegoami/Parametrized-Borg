"""#1573: spare equipment leaves the pack on the first town visit.

A CL24 Mage (Borg Cemetery PR #184, incidents/2026-11-30-watch-mage-spare-
shield-armour-4076889) left town carrying a Wicker Shield of Resist Acid
[2,+2] while wearing the same shield at [2,+4], and Soft Leather Armour of
Resist Acid while wearing a Robe of Resist Fire, 12.4 lb over its carry
allowance. The fixture gives the level-5 Warrior record plain pieces of the
same shape (the build format makes no ego items): a worn Wicker Shield
[2,+4] with a spare at [2,+2], a spare Robe beside the worn Soft Leather
Armour, a spare Sling beside a worn Long Bow, and an unidentified (unaware)
Ring of Resist Fire and Cold. A second kit wears a Wicker Shield and carries
a better Leather Shield, the upgrade that must be worn, not unloaded.

Each case reads the first town visit: the messages before the first think
below the town (trace-core.jsonl `depth`). In a store, store.c:store_sell
says "You drop <item> (<letter>)." for a Home deposit and "You had <item>"
for a sale under birth_no_selling; a floor drop carries the
`{borg ignore surplus}` inscription of borg_junk::drop_surplus.
"""

import json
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
BASE = ROOT / "engine/tests/fixtures/warrior-level5.build"
# tval:sval:number:slot:to_h:to_d:to_a:pval:timeout:aware (synthetic-build.c).
# list-tvals.h: 14 shield, 16 soft armour, 5 bow, 21 ring; svals in
# object.txt order. Equipment slots (body.txt): 1 bow, 6 body, 8 shield.
SPARES = [
    "item:14:1:1:8:0:0:4:0:0:1",    # worn Wicker Shield [2,+4]
    "item:14:1:1:-1:0:0:2:0:0:1",   # spare Wicker Shield [2,+2]
    "item:16:1:1:-1:0:0:0:0:0:1",   # spare Robe [2,+0]; Soft Leather Armour worn
    "item:5:3:1:1:0:0:0:0:0:1",     # worn Long Bow (x3)
    "item:5:1:1:-1:0:0:0:0:0:1",    # spare Sling (x2)
    "item:21:10:1:-1:0:0:0:0:0:0",  # unaware Ring of Resist Fire and Cold
]
UPGRADE = [
    "item:14:1:1:8:0:0:0:0:0:1",    # worn Wicker Shield [2,+0]
    "item:14:3:1:-1:0:0:3:0:0:1",   # carried Leather Shield [8,+3]
]

# Review of #1578 (P1): a full pack (23 stacks, list-tvals.h 25 scroll, 26
# potion) and a stack of two Leather Shields [8,+3] that beat the worn Wicker
# Shield [2,+0]: the plan cannot wear one while the stack would not leave its
# slot.
FULL_PACK = [
    "item:14:1:1:8:0:0:0:0:0:1",
    "item:14:3:2:-1:0:0:3:0:0:1",
    *(f"item:25:{sval}:1:-1:0:0:0:0:0:1" for sval in (2, 3, 4, 5, 7, 8)),
    *(f"item:26:{sval}:1:-1:0:0:0:0:0:1" for sval in range(1, 10)),
]

# #1586: two body armours (a Robe and a Soft Leather Armour [8,-2] under the
# worn [8,+0]) fill a Home gear group of two; the spare Wicker Shield [2,+2]
# then has no room, and the cheaper armour gives way to it.
DISPLACE = [
    "item:14:1:1:8:0:0:4:0:0:1",
    "item:16:1:1:-1:0:0:0:0:0:1",
    "item:16:2:1:-1:0:0:-2:0:0:1",
    "item:14:1:1:-1:0:0:2:0:0:1",
]


@unittest.skipUnless(GAME.is_file(), "test-junk-consumables build required")
class TownUnloadSparesTest(unittest.TestCase):
    def first_visit(self, items, *, unload=True, params=None):
        records = BASE.read_text().replace("end\n", "".join(f"{item}\n" for item in items) + "end\n")
        with tempfile.TemporaryDirectory(prefix="unload-spares-") as directory:
            root = Path(directory)
            paths = {name: root / name for name in ("user", "save", "archive", "panic", "scores")}
            for path in paths.values():
                path.mkdir()
            config = (ROOT / "harness/pborg.yaml").read_text()
            self.assertIn("\nborg_param_town_unload_spares: 1\n", config, "shipped on")
            write_pborg_config(paths["user"], config)
            shutil.copyfile(ROOT / "harness/scary_monsters.txt", paths["user"] / "scary_monsters.txt")
            build = root / "start.build"
            build.write_text(records)
            env = {key: value for key, value in os.environ.items() if not key.startswith(("BORG_", "BORGH_"))}
            env.update(BORG_CORE="borg-rs", BORG_RUN_DIR=str(root), BORGH_TEST_JUNK_CONSUMABLES="town",
                       BORG_PARAM_CAUTION_TOWN_NEVER_SCARY="1",
                       BORG_PARAM_TOWN_UNLOAD_SPARES="1" if unload else "0")
            env.update(params or {})
            messages = root / "messages.log"
            result = subprocess.run(
                [str(GAME), "-mborgh", "-n", *(f"-d{name}={path}" for name, path in paths.items()),
                 "--", "-seed", "105", "-race", "0", "-class", "0", "-menu-letters",
                 "-start-build", str(build), "-keys", "2500", "-msglog", str(messages)],
                env=env, cwd=GAME.parent, capture_output=True, text=True, timeout=120,
            )
            log = messages.read_text()
            self.assertEqual(result.returncode, 0, result.stderr + log[-4000:])
            frames = [json.loads(line) for line in (root / "trace-core.jsonl").read_text().splitlines()]
            left = next((frame["turn"] for frame in frames if frame["depth"] != 0), None)
            # A message line is "<key> <game turn> <type> <text>".
            visit = [line for line in log.splitlines() if left is None or int(line.split(" ", 2)[1]) < left]
            return "\n".join(visit)

    def assertLeft(self, log, name):
        """The piece left the pack: a Home deposit, a sale or a floor drop."""
        self.assertRegex(log, rf"You (?:drop|had) an? {name}\b", log[-6000:])

    def test_every_spare_leaves_before_the_first_purchase(self):
        log = self.first_visit(SPARES)
        self.assertIn("# Town: unloading spare gear", log)
        # Identified spares go to Home, which has room ("You drop <item> (<letter>).").
        for name in (r"Wicker Shield \[2,\+2\]", r"Robe \[2,\+0\]", r"Sling"):
            self.assertRegex(log, rf"You drop an? {name}[^\n{{]*\([a-w]\)\.", name)
        # The unidentified ring goes to a shop (0 gold, no selling).
        self.assertRegex(log, r"You had an? [^\n]*Ring")
        self.assertNotRegex(log, r"You drop [^\n]*Ring[^\n]*borg ignore")
        # The worn pieces stay.
        self.assertNotRegex(log, r"You (?:drop|had) a (?:Long Bow|Wicker Shield \[2,\+4\]|Soft Leather Armour)")
        bought = re.search(r"You bought ", log)
        if bought:
            for name in ("Wicker Shield \\[2,\\+2\\]", "Robe", "Sling"):
                first = re.search(rf"You (?:drop|had) an? {name}", log)
                self.assertLess(first.start(), bought.start(), name)

    def test_spares_home_refuses_are_dropped(self):
        # #1435: no Home slot for gear, so Home accepts no spare piece.
        log = self.first_visit(SPARES, params={"BORG_PARAM_TOWN_HOME_GEAR_SLOTS": "0"})
        for name in (r"Wicker Shield \[2,\+2\]", r"Robe \[2,\+0\]", r"Sling"):
            self.assertRegex(log, rf"You drop an? {name}[^\n]*\{{borg ignore surplus", name)
        self.assertRegex(log, r"You had an? [^\n]*Ring")

    def test_a_full_pack_keeps_one_copy_of_an_upgrade(self):
        # No Home gear slot either, so the extra copy is dropped, not stored.
        log = self.first_visit(FULL_PACK, params={"BORG_PARAM_TOWN_HOME_GEAR_SLOTS": "0"})
        self.assertIn("You are wearing a Leather Shield [8,+3]", log)
        self.assertNotRegex(log, r"You drop 2 Leather Shields")
        # The displaced shield is not stored: Home has no gear slot.
        self.assertNotRegex(log, r"You drop a Wicker Shield \[2,\+0\] \([a-w]\)\.")

    def test_a_full_pack_keeps_one_copy_in_town_mode_1(self):
        # Re-review of #1578: town_shop_overloaded 1 runs the ranked cleanup on
        # arrival; it keeps one copy of the blocked upgrade too.
        log = self.first_visit(FULL_PACK, params={"BORG_PARAM_TOWN_HOME_GEAR_SLOTS": "0",
                                                  "BORG_PARAM_TOWN_SHOP_OVERLOADED": "1"})
        self.assertIn("You are wearing a Leather Shield [8,+3]", log)
        self.assertNotRegex(log, r"You (?:drop|had) 2 Leather Shields")

    def test_spares_home_refuses_are_dropped_in_town_mode_1(self):
        # Fourth review of #1578: in mode 1 the ranked cleanup's stash keeps the
        # gear cap too, before the planner records its Home budget.
        log = self.first_visit(SPARES, params={"BORG_PARAM_TOWN_HOME_GEAR_SLOTS": "0",
                                               "BORG_PARAM_TOWN_SHOP_OVERLOADED": "1"})
        for name in (r"Wicker Shield \[2,\+2\]", r"Robe \[2,\+0\]", r"Sling"):
            self.assertRegex(log, rf"You drop an? {name}[^\n]*\{{borg ignore surplus", name)
            self.assertNotRegex(log, rf"You drop an? {name}[^\n{{]*\([a-w]\)\.", name)

    def test_a_spare_for_an_empty_slot_displaces_a_second_spare(self):
        log = self.first_visit(DISPLACE, params={"BORG_PARAM_TOWN_HOME_GEAR_SLOTS": "2"})
        self.assertIn("gives way to the spare", log)
        shield = re.search(r"You drop a Wicker Shield \[2,\+2\] \([a-w]\)\.", log)
        self.assertIsNotNone(shield, "the shield is stored at Home")
        # One of the two armours left Home first; the other stays there.
        before = log[:shield.start()]
        self.assertRegex(before, r"# Town: Home slot \d+ gives way to the spare in slot \d+")
        self.assertRegex(before, r"You (?:have|had) (?:a |an )?(?:Robe|Soft Leather Armour)")

    def test_without_displacement_the_shield_is_dropped(self):
        log = self.first_visit(DISPLACE, params={"BORG_PARAM_TOWN_HOME_GEAR_SLOTS": "2",
                                                 "BORG_PARAM_TOWN_HOME_SPARE_DISPLACEMENT": "0"})
        self.assertNotIn("gives way to the spare", log)
        self.assertRegex(log, r"You drop a Wicker Shield \[2,\+2\][^\n]*\{borg ignore surplus")

    def test_two_spares_per_slot_keep_both_armours(self):
        # town_home_spares_per_slot 2: two body armours are within the limit.
        log = self.first_visit(DISPLACE, params={"BORG_PARAM_TOWN_HOME_GEAR_SLOTS": "2",
                                                 "BORG_PARAM_TOWN_HOME_SPARES_PER_SLOT": "2"})
        self.assertNotIn("gives way to the spare", log)
        self.assertRegex(log, r"You drop a Wicker Shield \[2,\+2\][^\n]*\{borg ignore surplus")

    def test_off_keeps_the_earlier_cleanup(self):
        log = self.first_visit(SPARES, unload=False)
        self.assertNotIn("# Town: unloading spare gear", log)

    def test_an_upgrade_is_worn_and_not_unloaded(self):
        log = self.first_visit(UPGRADE)
        self.assertIn("You are wearing a Leather Shield", log)
        self.assertNotRegex(log, r"You (?:drop|had) a Leather Shield")


if __name__ == "__main__":
    unittest.main()
