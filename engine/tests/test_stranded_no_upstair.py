"""#1711 at shipped settings: stranded with no up staircase known, then
leashed again (review of #1715).

A seeded Human Mage (seed 325) plays to game turn 93,000 with the shipped
`harness/pborg.yaml`. At game turn 91,307 it bounces (#1705: down, then
straight back up), so it arrives on a down staircase with no up staircase
known. The test checks, in the game's own notes:

1. it is stranded for that reason, with a down staircase known and no up
   one (`explore_stair_exit_stranded`, #1711);
2. it explores without a leash until an up staircase is known, and only
   then is leashed again;
3. on that think the exploration flow planned while stranded is dropped
   (review of #1715, finding 1);
4. the next exploration flow is the stair-anchored mixed one.

Two more cases (re-review of #1715): seed 321's Rogue, stranded by a Phase
Door with an up staircase known but no route to it, is leashed again when
the route comes back with no new staircase; and a synthetic start with no
staircase known is stranded at the shipped setting and never at 0.

Seed 325's game is played with `stairs_take_up_underfoot` 0 (#1732): at 1
the Mage takes the up staircase it stands on at game turn 59,591 in the
think that chose it, which is another game from there on, with no bounce at
91,307. That switch is not what this case tests.

Seeds 321 and 325 are played with `explore_mixed_not_in_stair_scum` 0
(#1732): at 1 their early levels, under stair scum, are explored without the
mixed walk, which is another game from there on.

Seeds 321 and 325 are played with `fast_fragile_stairs` 0 (#1745): at 1 the
Rogue runs for the stairs from a marked monster at game turn 17,517, which is
another game from there on.

The games are long, so a different rustc can play another game from the same
seed (borg-zoo#942), as for the smoke references; the failure message then
says so.

Seed 325's game is played with `recall_stairs_first` 0 (#1725): at 1 the
Mage takes the up staircase it stands on at game turn 59,591 instead of
reading Word of Recall, which is another game from there on, with no bounce
at 91,307. That switch is not what this case tests.
"""

import os
from pathlib import Path
import re
import subprocess
import tempfile
import unittest

from pborg_fixture import HISTORICAL_HEALTH_GAME, use_historical_monster_health


ROOT = Path(__file__).resolve().parents[2]
GAME = ROOT / "build/rust/game/angband"

STRANDED = "# Stranded (no up staircase known; up staircases known 0, down "
LEASHED = "# Leashed again (up staircases known "
DROPPED = "# Leashed again: the exploration planned while stranded is dropped."


HINT = " (a different game from this seed? borg-zoo#942: rustc decides the game)"
# #1728 keeps (and throws) ammunition with no launcher; the seeded games below
# were found before it, so they play it off. #1763's Neutralize Poison and
# Detect Invisible curves (no poison or Detect Invisible rows) postdate them too,
# and so do #1770's breeder hunt, corridor stand, sleeper at distance 2 and unarmed flight;
# so does v17's repeat count of one before a device command (item_use_no_repeat).
PINNED = ("borg_param_junk_keep_unlaunched_ammo=0;borg_param_attack_throw_unlaunched_ammo=0;"
          "borg_param_town_neutralize_curve_percent=0;borg_param_town_prepared_poison=2;borg_param_town_invisible_curve_percent=100;borg_param_town_prepared_invisible=3;"
          "borg_param_kill_flow_sleeping_close=0;borg_param_caution_breeder_hunt_before_take=0;"
          "borg_param_caution_breeder_choke=0;borg_param_caution_unarmed_leave=0;"
          # PR 1776: the retreat percent and the breeder trail postdate them too.
          "borg_param_caution_retreat_danger_percent=0;borg_param_caution_retreat_danger_percent_breeders=0;"
          "borg_param_caution_breeder_trail=0;"
          "borg_param_item_use_no_repeat=0;"
          # The low-level flight changes (the up staircase first in a flight, a down
          # staircase as the Stranded anchor, stair scum to level 5) postdate them.
          "borg_param_caution_flee_up_first=0;borg_param_explore_stranded_down_anchor=0;"
          "borg_param_stair_scum_max_hp=24;borg_param_stair_scum_max_hp__druid=30;"
          "borg_param_stair_scum_max_level__warrior=4;"
          "borg_param_caution_breeder_trail_turns=60;borg_param_caution_breeder_trail_radius=8;"
          "borg_param_caution_breeder_trail_steps=40")


class StrandedNoUpstairTest(unittest.TestCase):
    def play(self, seed, race, cls, turns, flags="menu", overrides="", *, historical_health=False):
        """The game's messages.log lines, at shipped settings plus OVERRIDES
        (`borg_param_NAME=VALUE;...`)."""
        with tempfile.TemporaryDirectory(prefix="stranded-no-upstair-") as directory:
            out = Path(directory) / "run"
            env = {key: value for key, value in os.environ.items()
                   if key == "BORG_CEMETERY_DIR"
                   or not key.startswith(("BORG_", "BORGH_", "ANGBAND_BIN", "PBORG_"))}
            env.update(BORG_CORE="borg-rs")
            # The small kobold was scary to level 5-8 (C's list) when these games
            # were recorded; the shipped list has it at 2-4.
            scary = Path(directory) / "scary_monsters.txt"
            scary.write_text((ROOT / "harness/scary_monsters.txt").read_text()
                             .replace("small kobold | 2-4", "small kobold | 5-8"))
            env.update(BORG_SCARY_LIST=str(scary))
            env.update(BORG_TXT_SET=";".join(part for part in (PINNED, overrides) if part))
            if historical_health:
                use_historical_monster_health(env)
            result = subprocess.run(
                [str(ROOT / "harness/run.sh"), str(out), str(seed), str(race), str(cls), str(turns), flags],
                cwd=ROOT, env=env, capture_output=True, text=True, timeout=600,
            )
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            return (out / "messages.log").read_text().splitlines()

    @unittest.skipUnless(GAME.is_file(), "native build required")
    def test_switch_on_and_off_at_a_start_with_no_staircase_known(self):
        """A synthetic DL2 start knows no staircase: stranded at once at the
        shipped setting; never with explore_stair_exit_stranded 0."""
        flags = "menu,start-depth=2"
        on = self.play(592754909, 10, 1, 300, flags)
        self.assertTrue(any(STRANDED + "0)" in line for line in on), on[:40])
        off = self.play(592754909, 10, 1, 300, flags, "borg_param_explore_stair_exit_stranded=0")
        self.assertFalse([line for line in off if "# Stranded (" in line or "# Leashed again" in line], off[:40])

    @unittest.skipUnless(HISTORICAL_HEALTH_GAME.is_file(), "historical fixture build required")
    def test_a_route_restored_to_a_known_up_staircase_leashes_again(self):
        """Seed 321's Human Rogue: a Phase Door at game turn 48,183 leaves it
        with an up staircase known and no route to it (stranded); its walk
        joins the route again at 48,438 with no new staircase, and the
        transition is seen: leashed again (review of #1715)."""
        # #1732: the game this case was recorded on (see the module docstring).
        lines = self.play(321, 0, 6, 49000, overrides="borg_param_explore_mixed_not_in_stair_scum=0;"
                          "borg_param_stair_scum_max_hp=28;"
                          "borg_param_fast_fragile_stairs=0", historical_health=True)
        lost = [i for i, line in enumerate(lines)
                if "# Stranded (no route to a known up staircase; up staircases known 1," in line]
        self.assertTrue(lost, "no stranding by an unreachable up staircase" + HINT)
        s = lost[0]
        back = next((i for i in range(s + 1, len(lines)) if LEASHED in lines[i]), None)
        self.assertIsNotNone(back, "never leashed again" + HINT)
        self.assertIn(LEASHED + "1,", lines[back], "the same up staircase, now reachable")
        self.assertFalse([line for line in lines[s:back] if "# New staircase" in line],
                         "no new staircase between: the route came back")

    @unittest.skipUnless(HISTORICAL_HEALTH_GAME.is_file(), "historical fixture build required")
    def test_stranded_until_an_up_staircase_is_known_then_leashed_again(self):
        # #1725, #1732: the game this case was recorded on (see the module docstring).
        lines = self.play(325, 0, 1, 93000, overrides="borg_param_recall_stairs_first=0;"
                          "borg_param_stairs_take_up_underfoot=0;"
                          "borg_param_explore_mixed_not_in_stair_scum=0;"
                          "borg_param_fast_fragile_stairs=0", historical_health=True)
        hint = HINT
        dropped = [i for i, line in enumerate(lines) if line.endswith(DROPPED)]
        self.assertTrue(dropped, "no stranded flow was dropped on being leashed again" + hint)
        d = dropped[0]
        self.assertIn(LEASHED, lines[d - 1], "the drop follows the leashed-again note")
        up, down = map(int, re.search(r"up staircases known (\d+), down (\d+)", lines[d - 1]).groups())
        self.assertGreaterEqual(up, 1, lines[d - 1])

        # 1: the stranding before it: no up staircase known, a down one known.
        before = [i for i in range(d) if STRANDED in lines[i] or LEASHED in lines[i]]
        self.assertTrue(before and STRANDED in lines[before[-2]], "stranded before being leashed again" + hint)
        s = before[-2]
        self.assertGreaterEqual(int(re.search(r"down (\d+)\)", lines[s]).group(1)), 1,
                                "a known down staircase is no anchor: " + lines[s])
        # The arrival: a bounce in one game turn, down then up (#1705).
        turn = lines[s].split()[1]
        arrival = [line for line in lines[max(0, s - 12):s] if line.split()[1:2] == [turn]]
        self.assertTrue(any("maze of down staircases" in line for line in arrival), arrival)
        self.assertTrue(any("maze of up staircases" in line for line in arrival), arrival)

        # 2: no leash while stranded: unleashed (C's) exploration, never the
        # stair-anchored kinds, until the up staircase.
        flows = [line for line in lines[s:d] if "# Flowing toward dark" in line]
        self.assertTrue(flows, "it explored while stranded")
        self.assertFalse([line for line in flows if "dark-mix" in line or "dark-bfs" in line], flows[:5])

        # 3 and 4: the next exploration is the stair-anchored mixed walk, planned
        # on the same think: the unleashed flow is not followed on for a step
        # (without the drop the Borg steps on and plans it a game turn later).
        after = next(line for line in lines[d + 1:] if "# Flowing toward" in line)
        self.assertIn("dark-mix", after, "mixed exploration resumes after being leashed again")
        self.assertEqual(after.split()[1], lines[d].split()[1],
                         "planned on the think it is leashed again: " + after)


if __name__ == "__main__":
    unittest.main()
