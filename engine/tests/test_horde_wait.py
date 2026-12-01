"""Native regressions for the Recall horde predicate and attack scorer."""

import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import unittest

from pborg_fixture import write_pborg_config

ROOT = Path(__file__).resolve().parents[2]
GAME = ROOT / "build/rust-test/game/angband"
CASES = {
    "ball": 0,
    "second-place": 0,
    "acid-spray": 1,
    "dragon-breath": 0,
    "lightning": 2,
    "volcanic": 2,
    "dispel-undead": 0,
    "whirlwind": 8,
    "mass-sleep": 2,
    "aim-pairing": 0,
    "off-horde": 0,
}


@unittest.skipUnless(GAME.is_file(), "native fixture build required")
class HordeWaitTest(unittest.TestCase):
    def test_group_attacks_when_recalling(self):
        for case, player_class in CASES.items():
            with self.subTest(case=case):
                self.run_case(case, player_class)

    def run_case(self, case, player_class):
        with tempfile.TemporaryDirectory(prefix="horde-wait-") as directory:
            paths = {name: Path(directory) / name for name in ("user", "save", "archive", "panic", "scores")}
            for path in paths.values():
                path.mkdir()
            write_pborg_config(paths["user"])
            shutil.copyfile(ROOT / "harness/scary_monsters.txt", paths["user"] / "scary_monsters.txt")
            env = {key: value for key, value in os.environ.items() if not key.startswith(("BORG_", "BORGH_"))}
            env.update(
                BORG_CORE="borg-rs",
                BORG_TEST_HORDE_WAIT=case,
                BORG_PARAM_ATTACK_WAND_PARANOIA_CHANCE="0",
                BORG_PARAM_ATTACK_ROD_PARANOIA_CHANCE="0",
            )
            run = subprocess.run(
                [str(GAME), "-mborgh", "-n", *(f"-d{key}={value}" for key, value in paths.items()),
                 "--", "-seed", "101", "-race", "0", "-class", str(player_class),
                 "-menu-letters", "-start-depth", "5", "-keys", "250"],
                cwd=GAME.parent, env=env, capture_output=True, text=True, timeout=30,
            )
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        self.assertIn(f"Recall horde fixture passed: {case}", run.stdout, run.stdout + run.stderr)


if __name__ == "__main__":
    unittest.main()
