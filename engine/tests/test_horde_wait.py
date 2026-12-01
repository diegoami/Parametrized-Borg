"""Native regressions for horde_wait's group-attack check (#1693, #1678)."""

import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import unittest

from pborg_fixture import write_pborg_config

ROOT = Path(__file__).resolve().parents[2]
GAME = ROOT / "build/rust-test/game/angband"
# (case, class): 0 Warrior, 1 Mage, 2 Druid, 8 Blackguard (class.txt order).
CASES = (
    ("ball", 0),
    ("ball-second", 0),
    ("acid-spray", 1),
    ("dragons-breath", 0),
    ("lightning-strike", 2),
    ("volcanic-eruption", 2),
    ("dispel-undead", 0),
    ("whirlwind", 8),
    ("mass-sleep", 2),
    ("aim-pairing", 0),
    ("dispel-evil-off-horde", 0),
)


@unittest.skipUnless(GAME.is_file(), "test-horde-wait build required")
class HordeWaitTest(unittest.TestCase):
    def run_case(self, case, klass):
        with tempfile.TemporaryDirectory(prefix="horde-wait-") as directory:
            paths = {name: Path(directory) / name for name in ("user", "save", "archive", "panic", "scores")}
            for path in paths.values():
                path.mkdir()
            write_pborg_config(paths["user"])
            shutil.copyfile(ROOT / "harness/scary_monsters.txt", paths["user"] / "scary_monsters.txt")
            env = {key: value for key, value in os.environ.items() if not key.startswith(("BORG_", "BORGH_"))}
            # The device paranoia rolls would drop an attack at random.
            env.update(
                BORG_CORE="borg-rs",
                BORG_TEST_HORDE_WAIT=case,
                BORG_PARAM_ATTACK_UNKNOWN_DEVICE_PARANOIA_CHANCE="0",
                BORG_PARAM_ATTACK_WAND_PARANOIA_CHANCE="0",
            )
            run = subprocess.run(
                [str(GAME), "-mborgh", "-n", *(f"-d{key}={value}" for key, value in paths.items()),
                 "--", "-seed", "101", "-race", "0", "-class", str(klass),
                 "-menu-letters", "-start-depth", "5", "-keys", "250"],
                cwd=GAME.parent, env=env, capture_output=True, text=True, timeout=60,
            )
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        self.assertIn(f"#1693 horde fixture passed: {case}", run.stdout)

    def test_cases(self):
        for case, klass in CASES:
            with self.subTest(case=case):
                self.run_case(case, klass)


if __name__ == "__main__":
    unittest.main()
