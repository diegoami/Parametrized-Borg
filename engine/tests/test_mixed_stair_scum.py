"""#1732: no mixed exploration while stair scum is active
(`explore_mixed_not_in_stair_scum`).

Smoke mage-2 (seed 102, Elf Mage, max HP below stair scum's 28) arrives on DL1
at game turn 551. Stair scum's safe area rejects every frontier grid the
mixed walk would target, so with both active the walk found nothing and
declared the level done on the first think ("Mixed exploration: nothing
reachable left ..."), and `borg_leave_level` left on its own path. At the
shipped setting the mixed walk does not run under stair scum, and the level
is left by stair scum's own rule.

A different rustc can play another game from the same seed (borg-zoo#942),
as for the smoke references; the failure message then says so.
"""

import os
from pathlib import Path
import subprocess
import tempfile
import unittest


ROOT = Path(__file__).resolve().parents[2]
GAME = ROOT / "build/rust/game/angband"

MIXED_DONE = "# Mixed exploration: nothing reachable left"
SCUM_LEAVES = "# Stair scum: nothing left inside the safe area; taking the stairs"
HINT = " (a different game from this seed? borg-zoo#942: rustc decides the game)"


@unittest.skipUnless(GAME.is_file(), "native build required")
class MixedStairScumTest(unittest.TestCase):
    def play(self, overrides=""):
        """Smoke mage-2's messages.log lines to game turn 700."""
        with tempfile.TemporaryDirectory(prefix="mixed-stair-scum-") as directory:
            out = Path(directory) / "run"
            env = {key: value for key, value in os.environ.items()
                   if key == "BORG_CEMETERY_DIR"
                   or not key.startswith(("BORG_", "BORGH_", "ANGBAND_BIN", "PBORG_"))}
            env.update(BORG_CORE="borg-rs")
            if overrides:
                env.update(PBORG_SET=overrides)
            result = subprocess.run(
                [str(ROOT / "harness/run.sh"), str(out), "102", "2", "1", "700", "menu"],
                cwd=ROOT, env=env, capture_output=True, text=True, timeout=600,
            )
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            return (out / "messages.log").read_text().splitlines()

    def test_stair_scum_leaves_without_the_mixed_walk(self):
        lines = self.play()
        self.assertFalse([line for line in lines if MIXED_DONE in line],
                         "the mixed walk ran under stair scum")
        self.assertTrue([line for line in lines if SCUM_LEAVES in line],
                        "stair scum left a level by its own rule" + HINT)

    def test_switch_off_runs_both(self):
        lines = self.play("borg_param_explore_mixed_not_in_stair_scum=0")
        done = [line for line in lines if MIXED_DONE in line]
        self.assertTrue(done, "the mixed walk declared a level done" + HINT)
        self.assertIn("(0 frontier grids known)", done[0])


if __name__ == "__main__":
    unittest.main()
