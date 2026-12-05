"""#1473: the town arrival unload against the planner's own disposals.

A CL13 Mage (borg-cemetery incidents/2026-11-29-mage-town-recall-churn)
arrived overweight, dropped 8 Word of Recall and 5 Cure Critical Wounds,
then sold spare books, a staff and a potion and bought the Recall back.
The fixture gives the level-5 Warrior record that kit: 10 Recall, 16 Cure
Light, 11 Cure Serious, 9 Cure Critical Wounds, 18 Phase Door, 2 Remove
Hunger, three spare Books of Magic Spells and a Staff of Detect Evil, at
Strength 8 (over the departure room), 5 (encumbered after the sales) or 3
(no safe kit fits).

Seed 105 gives every case a first visit no town monster interrupts. Each
case reads that one uninterrupted town visit: the messages before the first
think below the town (trace-core.jsonl `depth`, the native level change), so
a later visit's purchases never count (review of #1476). What the Borg
carries when it leaves is the fixture's count, followed through the native
"You have ..." messages of that visit.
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
FIXTURE = ROOT / "engine/tests/fixtures/arrival-supply-surplus.build"
# tval:sval, list-tvals.h and object.txt at the pin in engine/UPSTREAM.
CURE_LIGHT, CURE_SERIOUS, CURE_CRITICAL = "26:8", "26:9", "26:10"
PHASE_DOOR = "25:1"
REMOVE_HUNGER = "25:22"
DETECT_EVIL_STAFF = "22:10"
SURPLUS_DROP = re.compile(r"You drop (an?|\d+) (.*?) \{borg ignore surplus\}")
NAMES = {"Word of Recall": "Scrolls? of Word of Recall", "Cure Critical Wounds": "Potions? of Cure Critical Wounds",
         "Phase Door": "Scrolls? of Phase Door", "Remove Hunger": "Scrolls? of Remove Hunger"}


def copies(word):
    return 1 if word in ("a", "an") else int(word)


# #1577: this file checks the town weight allowance (BI_CARRY / 2) that the
# speed carry cost replaces; pin the compiled default (0). The carry cost's own
# native cases are #1598.
class Visit:
    def __init__(self, log, kit):
        self.log = log
        self.kit = kit

    def carried(self, kind):
        """The copies of `kind` carried at the end of the visit."""
        pattern = NAMES[kind]
        count = self.kit[kind]
        for line in self.log.splitlines():
            if re.search(rf"You have no more {pattern}", line):
                count = 0
            elif match := re.search(rf"You have (an?|\d+) {pattern}", line):
                count = copies(match[1])
            elif match := re.search(rf"You (?:had|drop) (an?|\d+) {pattern}", line):
                # store.c:store_sell with birth_no_selling names the copies
                # sold; a drop, on the floor or into the Home, those dropped.
                count -= copies(match[1])
        return count

    def lost(self, kind):
        """Copies of `kind` dropped as surplus or sold (a Home deposit keeps them)."""
        pattern = NAMES[kind]
        sold = re.findall(rf"You had (an?|\d+) {pattern}", self.log)
        dropped = re.findall(rf"You drop (an?|\d+) {pattern}[^\n]*\{{borg ignore surplus\}}", self.log)
        return sum(copies(word) for word in sold + dropped)

    def drops(self):
        kinds = []
        for match in SURPLUS_DROP.finditer(self.log):
            kind = re.sub(r"^(Potion|Scroll)s? of ", "", match[2])
            if not kinds or kinds[-1] != kind:
                kinds.append(kind)
        return kinds

    def room(self):
        """The departure note's free weight and the room asked for."""
        match = re.search(r"# Town departure room: weight (-?\d+) free \(keep (\d+)\)", self.log)
        assert match, "no departure note in the visit"
        return int(match[1]), int(match[2])


@unittest.skipUnless(GAME.is_file(), "test-junk-consumables build required")
class TownArrivalUnloadTest(unittest.TestCase):
    def first_visit(self, strength, *, shipped=True, store_without=None, kit=None, settings=None, env=None):
        records = FIXTURE.read_text()
        records = re.sub(r"(?m)^stats:\d+:", f"stats:{strength}:", records)
        for kind, qty in (kit or {}).items():
            if qty == 0:
                records = re.sub(rf"(?m)^item:{kind}:.*\n", "", records)
            else:
                records = re.sub(rf"(?m)^item:{kind}:\d+:", f"item:{kind}:{qty}:", records)
        counts = {
            "Word of Recall": int(re.search(r"(?m)^item:25:24:(\d+):", records)[1]),
            "Cure Critical Wounds": int(re.search(r"(?m)^item:26:10:(\d+):", records)[1]),
            "Phase Door": int(re.search(r"(?m)^item:25:1:(\d+):", records)[1]),
            "Remove Hunger": int(re.search(r"(?m)^item:25:22:(\d+):", records)[1]),
        }
        with tempfile.TemporaryDirectory(prefix="arrival-unload-") as directory:
            root = Path(directory)
            paths = {name: root / name for name in ("user", "save", "archive", "panic", "scores")}
            for path in paths.values():
                path.mkdir()
            config = (ROOT / "harness/pborg.yaml").read_text()
            for name in ("town_arrival_planned_disposals", "junk_drop_by_value"):
                self.assertIn(f"\nborg_param_{name}: 1\n", config)
            for name, value in (settings or {}).items():
                config, n = re.subn(rf"(?m)^{name}: .*$", f"{name}: {value}", config)
                self.assertEqual(n, 1, name)
            write_pborg_config(paths["user"], config)
            shutil.copyfile(ROOT / "harness/scary_monsters.txt", paths["user"] / "scary_monsters.txt")
            build = root / "start.build"
            build.write_text(records)
            extra_env = env or {}
            env = {key: value for key, value in os.environ.items() if not key.startswith(("BORG_", "BORGH_"))}
            env.update(BORG_CORE="borg-rs", BORG_RUN_DIR=str(root), BORGH_TEST_JUNK_CONSUMABLES="town",
                       BORG_PARAM_CAUTION_TOWN_NEVER_SCARY="1",
                       BORG_PARAM_TOWN_CARRY_SPEED_COST="0")
            if not shipped:
                env.update(BORG_PARAM_TOWN_ARRIVAL_PLANNED_DISPOSALS="0", BORG_PARAM_JUNK_DROP_BY_VALUE="0")
            if store_without:
                env["BORGH_TEST_STORE_WITHOUT"] = store_without
            env.update(extra_env)
            messages = root / "messages.log"
            result = subprocess.run(
                [str(GAME), "-mborgh", "-n", *(f"-d{name}={path}" for name, path in paths.items()),
                 "--", "-seed", "105", "-race", "0", "-class", "0", "-menu-letters",
                 "-start-build", str(build), "-keys", "2500", "-msglog", str(messages)],
                env=env, cwd=GAME.parent, capture_output=True, text=True, timeout=120,
            )
            log = messages.read_text()
            self.assertEqual(result.returncode, 0, result.stderr + log[-4000:])
            if store_without:
                self.assertRegex(result.stdout, rf"borgh: fixture removed \d+ store stacks of {store_without}")
            frames = [json.loads(line) for line in (root / "trace-core.jsonl").read_text().splitlines()]
            left = next((frame["turn"] for frame in frames if frame["depth"] != 0), None)
            self.assertIsNotNone(left, "the Borg never left town")
            # A message line is "<key> <game turn> <type> <text>".
            visit = [line for line in log.splitlines() if int(line.split(" ", 2)[1]) < left]
            return Visit("\n".join(visit), counts)

    def assert_kept(self, visit, recall, ccw):
        self.assertEqual(visit.lost("Word of Recall"), 0)
        self.assertEqual(visit.lost("Cure Critical Wounds"), 0)
        self.assertGreaterEqual(visit.carried("Word of Recall"), recall)
        self.assertGreaterEqual(visit.carried("Cure Critical Wounds"), ccw)

    def test_the_old_order_drops_recall_before_the_planner_sells(self):
        # The defect this fixture reproduces, with both switches off.
        # #1433 and #1503 lowered the Phase Door reserve (6 to 3) after this fixture: the
        # reserve of 6 is pinned so the visit still reaches the Recall drop.
        visit = self.first_visit(8, shipped=False, settings={"borg_param_town_phase_reserve": 6})
        self.assertIn("Word of Recall", visit.drops())
        self.assertLess(visit.log.index("You drop a Scroll of Word of Recall"),
                        visit.log.index("# Selling Books of Magic Spells"))
        self.assertLess(visit.carried("Word of Recall"), 10)

    def test_the_planner_sheds_its_own_disposals_before_any_supply(self):
        visit = self.first_visit(8)
        first_sale = visit.log.index("# Selling Books of Magic Spells")
        self.assertIsNone(SURPLUS_DROP.search(visit.log[:first_sale]), "a supply was dropped before the planner's sale")
        self.assert_kept(visit, recall=10, ccw=4)
        free, keep = visit.room()
        self.assertGreaterEqual(free, keep)

    def test_an_encumbered_pack_drops_the_cheapest_copies_first_and_leaves_with_room(self):
        visit = self.first_visit(5)
        kinds = visit.drops()
        self.assertTrue(kinds, "the fixture should still need drops after the planner's sales")
        self.assertIn(kinds[0], ("Phase Door", "Cure Light Wounds"))
        self.assertLess(visit.log.index("# Selling Books of Magic Spells"), SURPLUS_DROP.search(visit.log).start())
        # Several surplus copies of one stack go in one command.
        self.assertRegex(visit.log, r"You drop \d+ [^\n]*\{borg ignore surplus\}")
        self.assert_kept(visit, recall=10, ccw=4)
        free, keep = visit.room()
        self.assertGreaterEqual(free, keep, "the departure trim should restore the room after the purchases")

    def test_cure_critical_wounds_out_of_stock_is_still_kept(self):
        visit = self.first_visit(5, store_without=CURE_CRITICAL)
        self.assertNotRegex(visit.log, r"You bought [^\n]*Cure Critical Wounds")
        self.assert_kept(visit, recall=10, ccw=4)

    def test_the_depth_gate_is_a_floor_with_no_cure_critical_wounds_to_buy(self):
        # Review of #1476 (P1): a DL10 trip, CCW out of stock and little
        # else to shed. The gate's 3 Cure Critical Wounds stay carried.
        visit = self.first_visit(3, store_without=CURE_CRITICAL,
                                 kit={CURE_LIGHT: 4, CURE_SERIOUS: 4, PHASE_DOOR: 6},
                                 settings={"borg_town_target_depth": 10})
        self.assertNotRegex(visit.log, r"leaving with [0-2] of 3 Cure Critical Wounds")
        self.assertGreaterEqual(visit.carried("Cure Critical Wounds"), 3)

    def test_the_third_critical_potion_is_bought_for_the_dl10_gate(self):
        # #1438: a DL10 trip with one Cure Critical Wounds, weaker cures already
        # stocked and gold to spare. The gate wants three Critical, and Cure
        # Light and Serious do not stand in for them. This is an outcome test:
        # the purchase is overdetermined (the staples, the prepared row and its
        # tail, the healing reserve and the Home reserves all reward Critical
        # potions; with the floor off and all of those zeroed the Borg still
        # bought five), so it does not show the floor drives it. The floor's
        # own value is proven in the planner model (`the_ccw_row_covers_the_
        # departure_gate`), and its shortage note in the test below.
        visit = self.first_visit(8, kit={CURE_CRITICAL: 1, CURE_LIGHT: 4, CURE_SERIOUS: 4, PHASE_DOOR: 6},
                                 settings={"borg_town_target_depth": 10})
        self.assertRegex(visit.log, r"You bought [^\n]*Cure Critical Wounds")
        self.assertGreaterEqual(visit.carried("Cure Critical Wounds"), 3)
        self.assertNotRegex(visit.log, r"leaving with \d of 3 Cure Critical Wounds")

    def test_a_missing_third_critical_potion_is_noted_and_weaker_cures_do_not_cover_it(self):
        # #1438: the same trip with no Cure Critical Wounds in the Alchemist.
        visit = self.first_visit(8, store_without=CURE_CRITICAL,
                                 kit={CURE_CRITICAL: 1, CURE_LIGHT: 4, CURE_SERIOUS: 4, PHASE_DOOR: 6},
                                 settings={"borg_town_target_depth": 10})
        self.assertNotRegex(visit.log, r"You bought [^\n]*Cure Critical Wounds")
        self.assertEqual(visit.carried("Cure Critical Wounds"), 1)
        self.assertRegex(visit.log, r"# Town: leaving with 1 of 3 Cure Critical Wounds for DL10; weaker cures do not count")
        # The note is the floor's: with the floor off the same visit reports nothing.
        off = self.first_visit(8, store_without=CURE_CRITICAL,
                               kit={CURE_CRITICAL: 1, CURE_LIGHT: 4, CURE_SERIOUS: 4, PHASE_DOOR: 6},
                               settings={"borg_town_target_depth": 10, "borg_param_town_ccw_gate_floor": 0})
        self.assertNotRegex(off.log, r"leaving with \d of \d Cure Critical Wounds")
        self.assertEqual(off.carried("Cure Critical Wounds"), 1)

    def test_a_refused_home_deposit_does_not_hold_the_borg_in_town(self):
        # Re-review of #1476 (P1): the departure deposit of protected surplus
        # alone (no staff to store, no Home reserve, no planner storing), with
        # every Home command dropped as if the game refused it
        # (BORG_TEST_DROP_STORE_COMMAND, test-town-review builds).
        # The Phase Door reserve of 6 is pinned (#1433, #1503 lowered it to 3), so the visit
        # still attempts the Cure Critical Wounds deposit.
        setup = dict(kit={DETECT_EVIL_STAFF: 0},
                     settings={"borg_param_town_home_reserve": 0, "borg_param_town_store_keep_min": 99,
                               "borg_param_town_phase_reserve": 6})
        accepted = self.first_visit(5, **setup)
        self.assertRegex(accepted.log, r"You drop (?:an?|\d+) Potions? of Cure Critical Wounds \(")
        refused = self.first_visit(5, **setup, env={"BORG_TEST_DROP_STORE_COMMAND": "7"})
        self.assertLessEqual(refused.log.count("# Town plan: sale made no inventory change"), 3)
        self.assertEqual(refused.lost("Cure Critical Wounds"), 0)
        refused.room()  # the planner reached its departure

    def test_the_shopping_planner_does_not_retry_a_refused_home_deposit(self):
        # Re-review of #1476 at a2c5f8bd (P1): the unmodified kit, every Home
        # command refused. The planner's own deposits (after the torch
        # purchases) are not chosen again once refused, and the Borg leaves.
        visit = self.first_visit(5, env={"BORG_TEST_DROP_STORE_COMMAND": "7"})
        self.assertLessEqual(visit.log.count("# Town plan: sale made no inventory change"), 6)
        self.assertEqual(visit.lost("Cure Critical Wounds"), 0)
        self.assertEqual(visit.lost("Word of Recall"), 0)
        visit.room()  # the planner reached its departure

    def test_the_unvalued_shed_keeps_the_cure_critical_floor(self):
        # #1681, re-review of #1684 at 44afb883 (P2): with the carry cost, a
        # slowed arrival first sheds the copies the curves value at nothing
        # (junk_shed_unvalued), before the planner's priced disposals, through
        # the same guarded pick as any supply drop. A DL10 trip with no prepared
        # Cure Critical Wounds row (town_prepared_percent 0) still keeps the
        # gate's three: the Remove Hunger backlog goes first, no CCW goes.
        # An outcome test: here a CCW copy is never worth nothing (the healing
        # curve values it), so the old unguarded pick (44afb883) passes too.
        # The guard is structural: unvalued_drop is supply_choice's own pick,
        # with its gate floor (ccw_spare) and quantity cap (most_of).
        env = {"BORG_PARAM_TOWN_CARRY_SPEED_COST": "1", "BORG_PARAM_TOWN_PREPARED_PERCENT": "0"}
        visit = self.first_visit(3, kit={CURE_CRITICAL: 3, REMOVE_HUNGER: 20},
                                 settings={"borg_town_target_depth": 10}, env=env)
        drop = re.search(r"You drop (\d+) Scrolls of Remove Hunger \{borg ignore surplus\}", visit.log)
        self.assertIsNotNone(drop, "the backlog was not shed")
        sale = re.search(r"# Selling ", visit.log)
        self.assertTrue(sale is None or drop.start() < sale.start(), "a planner sale came before the backlog")
        self.assertEqual(visit.lost("Cure Critical Wounds"), 0)
        self.assertGreaterEqual(visit.carried("Cure Critical Wounds"), 3)
        # Off, the backlog is not shed on arrival.
        off = self.first_visit(3, kit={CURE_CRITICAL: 3, REMOVE_HUNGER: 20}, settings={"borg_town_target_depth": 10},
                               env={**env, "BORG_PARAM_JUNK_SHED_UNVALUED": "0"})
        self.assertGreaterEqual(off.carried("Remove Hunger"), visit.carried("Remove Hunger"))

    def test_no_safe_fit_still_departs_and_spends_protected_copies_last(self):
        # Encumbered with nothing safe left to shed, Recall and Cure Critical
        # Wounds go last, Recall no lower than town_recall_reserve (2).
        visit = self.first_visit(3)
        kinds = visit.drops()
        protected = [i for i, kind in enumerate(kinds) if kind in ("Word of Recall", "Cure Critical Wounds")]
        unprotected = [i for i, kind in enumerate(kinds) if i not in protected]
        self.assertTrue(unprotected)
        self.assertTrue(not protected or min(protected) > max(unprotected), kinds)
        self.assertGreaterEqual(visit.carried("Word of Recall"), 2)


if __name__ == "__main__":
    unittest.main()
