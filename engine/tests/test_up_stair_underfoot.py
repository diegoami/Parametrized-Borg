"""#1732: bored, wanting to go up and standing on an up staircase, the Borg
takes it in the same think (`stairs_take_up_underfoot`).

Half-Troll Rogue 997402916 (borg-zoo run 47013395228) arrives on DL1 from
town at game turn 11,471, on the connected up staircase, and decides to
leave by the up stairs. Before #1732 the walk there cost 0 and queued no
key, and the think went on to its other options (in the zoo's game, the
twitch Recall). At the shipped setting the next key is `<`.

A different rustc can play another game from the same seed (borg-zoo#942),
as for the smoke references; the failure message then says so.
"""

import os
from pathlib import Path
import subprocess
import tempfile
import unittest

from pborg_fixture import HISTORICAL_HEALTH_GAME, use_historical_monster_health


ROOT = Path(__file__).resolve().parents[2]

TURN = "11471"
DECIDED = "# Looking for up stairs.  Going up."
TAKEN = "# Taking the up stair underfoot (#1732)"
HINT = " (a different game from this seed? borg-zoo#942: rustc decides the game)"


@unittest.skipUnless(HISTORICAL_HEALTH_GAME.is_file(), "historical fixture build required")
class UpStairUnderfootTest(unittest.TestCase):
    def play(self, overrides=""):
        """The Rogue's messages.log lines to game turn 11,500, at shipped
        settings plus OVERRIDES (`borg_param_NAME=VALUE;...`)."""
        with tempfile.TemporaryDirectory(prefix="up-stair-underfoot-") as directory:
            out = Path(directory) / "run"
            env = {key: value for key, value in os.environ.items()
                   if key == "BORG_CEMETERY_DIR"
                   or not key.startswith(("BORG_", "BORGH_", "ANGBAND_BIN", "PBORG_"))}
            env.update(BORG_CORE="borg-rs")
            # #1732: the Rogue's game was recorded with mixed exploration
            # beside stair scum; with explore_mixed_not_in_stair_scum its
            # early levels (max HP below 28) play another game. #1728 (#1733)
            # keeps and throws this Rogue's pebbles; the game was recorded
            # before it.
            pinned = ";".join([
                "borg_param_explore_mixed_not_in_stair_scum=0",
                "borg_param_stair_scum_max_hp=28",
                "borg_param_junk_keep_unlaunched_ammo=0",
                "borg_param_attack_throw_unlaunched_ammo=0",
                # #1763: the Neutralize Poison and Detect Invisible curves, with
                # no poison or Detect Invisible rows, postdate the recording.
                "borg_param_town_neutralize_curve_percent=0",
                "borg_param_town_prepared_poison=2",
                "borg_param_town_invisible_curve_percent=100",
                "borg_param_town_prepared_invisible=3",
                # #1770: the breeder hunt, the corridor stand, the sleeper
                # at distance 2 and the unarmed flight postdate the recording.
                "borg_param_kill_flow_sleeping_close=0",
                "borg_param_caution_breeder_hunt_before_take=0",
                "borg_param_caution_breeder_choke=0",
                "borg_param_caution_unarmed_leave=0",
                # PR 1776: the retreat percent and the breeder trail postdate the recording.
                "borg_param_caution_retreat_danger_percent=0",
                "borg_param_caution_retreat_danger_percent_breeders=0",
                "borg_param_caution_breeder_trail=0",
            ])
            env.update(PBORG_SET=f"{pinned};{overrides}" if overrides else pinned)
            use_historical_monster_health(env)
            result = subprocess.run(
                [str(ROOT / "harness/run.sh"), str(out), "997402916", "7", "6", "11500", "menu"],
                cwd=ROOT, env=env, capture_output=True, text=True, timeout=600,
            )
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            return (out / "messages.log").read_text().splitlines()

    def test_the_up_staircase_underfoot_is_taken_in_the_think_that_chose_it(self):
        lines = self.play()
        taken = [i for i, line in enumerate(lines) if line.endswith(TAKEN) and line.split()[1] == TURN]
        self.assertTrue(taken, "no take at game turn 11,471" + HINT)
        t = taken[0]
        self.assertTrue(lines[t - 1].endswith(DECIDED), lines[t - 1])
        self.assertEqual(lines[t - 1].split()[0], lines[t].split()[0], "the think that decided to go up")
        self.assertIn("You enter a maze of up staircases.", lines[t + 1], "the next key is <")

    def test_switch_off_is_the_earlier_play(self):
        """At 0, and with #1725's `recall_stairs_first` 0 (which would take
        the same staircase before the Recall), the zoo's game: the walk fails
        and the think reads Word of Recall (review of #1735)."""
        lines = self.play("borg_param_stairs_take_up_underfoot=0;borg_param_recall_stairs_first=0")
        self.assertFalse([line for line in lines if TAKEN in line])
        decided = [i for i, line in enumerate(lines) if line.endswith(DECIDED) and line.split()[1] == TURN]
        self.assertTrue(decided, "no decision to go up at game turn 11,471" + HINT)
        d = decided[-1]
        after = [line for line in lines[d:] if line.split()[0] == lines[d].split()[0]]
        self.assertIn("# Bored but unable to flow to up stairs.", "\n".join(after))
        self.assertIn("# Recalling (twitchy)", "\n".join(after), "the think reads Recall")


if __name__ == "__main__":
    unittest.main()
