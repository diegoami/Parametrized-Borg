"""Native regressions for the walk-away dead end (#1727)."""

import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import unittest

from pborg_fixture import write_pborg_config

ROOT = Path(__file__).resolve().parents[2]
GAME = ROOT / "build/rust-test/game/angband"
CASES = ("no-missile", "missile", "mobile-threat", "no-line-of-fire", "walk-to-fire", "pebbles", "second-angle", "new-blocker", "attack-resets", "no-ray", "deep-descent", "stair-melee", "clean-way", "melee")


@unittest.skipUnless(GAME.is_file(), "test-stair-handoff build required")
class DeadEndTest(unittest.TestCase):
    def run_case(self, case):
        with tempfile.TemporaryDirectory(prefix="dead-end-") as directory:
            paths = {name: Path(directory) / name for name in ("user", "save", "archive", "panic", "scores")}
            for path in paths.values():
                path.mkdir()
            write_pborg_config(paths["user"])
            shutil.copyfile(ROOT / "harness/scary_monsters.txt", paths["user"] / "scary_monsters.txt")
            env = {key: value for key, value in os.environ.items() if not key.startswith(("BORG_", "BORGH_"))}
            env.update(BORG_CORE="borg-rs", BORG_TEST_DEAD_END=case)
            # A Warrior (class 0): no spell is an attack.
            run = subprocess.run(
                [str(GAME), "-mborgh", "-n", *(f"-d{key}={value}" for key, value in paths.items()),
                 "--", "-seed", "101", "-race", "0", "-class", "0",
                 "-menu-letters", "-start-depth", "5", "-keys", "250"],
                cwd=GAME.parent, env=env, capture_output=True, text=True, timeout=60,
            )
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        self.assertIn(f"#1727 dead-end fixture passed: {case}", run.stdout)

    def test_cases(self):
        for case in CASES:
            with self.subTest(case=case):
                self.run_case(case)


if __name__ == "__main__":
    unittest.main()
