"""Native regressions for the blind heal (#1714, #1712; re-review of #1716)."""

import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import unittest

from pborg_fixture import write_pborg_config

ROOT = Path(__file__).resolve().parents[2]
GAME = ROOT / "build/rust-test/game/angband"


@unittest.skipUnless(GAME.is_file(), "test-combat-heal build required")
class BlindHealTest(unittest.TestCase):
    def run_case(self, case, **params):
        with tempfile.TemporaryDirectory(prefix="blind-heal-") as directory:
            paths = {name: Path(directory) / name for name in ("user", "save", "archive", "panic", "scores")}
            for path in paths.values():
                path.mkdir()
            write_pborg_config(paths["user"])
            shutil.copyfile(ROOT / "harness/scary_monsters.txt", paths["user"] / "scary_monsters.txt")
            env = {key: value for key, value in os.environ.items() if not key.startswith(("BORG_", "BORGH_"))}
            env.update(BORG_CORE="borg-rs", BORG_TEST_BLIND_HEAL=case)
            env.update({f"BORG_PARAM_{key.upper()}": str(value) for key, value in params.items()})
            run = subprocess.run(
                [str(GAME), "-mborgh", "-n", *(f"-d{key}={value}" for key, value in paths.items()),
                 "--", "-seed", "101", "-race", "0", "-class", "0",
                 "-menu-letters", "-start-depth", "5", "-keys", "250"],
                cwd=GAME.parent, env=env, capture_output=True, text=True, timeout=60,
            )
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        self.assertIn(f"#1716 blind fixture passed: {case}", run.stdout)

    def test_a_failed_device_heal_is_no_damage(self):
        self.run_case("device-failure")

    def test_the_rod_waits_for_an_observed_damage(self):
        self.run_case("rod-cold-start", caution_blind_rod_curing=1, blind_heal_rounds=3,
                      caution_blind_cure_chance=100)


if __name__ == "__main__":
    unittest.main()
