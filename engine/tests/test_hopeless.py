"""Native decision regression for the hopeless fight's channel (#1678, review of #1679 at 7243f9f)."""

import os
from pathlib import Path
import subprocess
import tempfile
import unittest

from pborg_fixture import write_pborg_config

ROOT = Path(__file__).resolve().parents[2]
GAME = ROOT / "build/rust-test/game/angband"
CASES = ("channel", "channel-late", "channel-forbidden", "stairs", "stairs-on")


@unittest.skipUnless(GAME.is_file(), "test-hopeless build required")
class HopelessChannelTest(unittest.TestCase):
    def run_case(self, case):
        with tempfile.TemporaryDirectory(prefix="hopeless-") as directory:
            paths = {name: Path(directory) / name for name in ("user", "save", "archive", "panic", "scores")}
            for path in paths.values():
                path.mkdir()
            config = (ROOT / "harness/pborg.yaml").read_text(encoding="utf-8")
            scary = (ROOT / "harness/scary_monsters.txt").read_text()
            if case == "channel-forbidden":
                # Review of #1679 at 1211f13, P2: a monster the Borg may not
                # melee (throws only).
                scary += "cave orc | 50 | | attack | hopeless fixture | throws\n"
            write_pborg_config(paths["user"], config)
            (paths["user"] / "scary_monsters.txt").write_text(scary)
            env = {key: value for key, value in os.environ.items() if not key.startswith(("BORG_", "BORGH_"))}
            env.update(BORG_CORE="borg-rs", BORG_TEST_HOPELESS=case, BORG_PARAM_HOPELESS_FIGHT="1")
            run = subprocess.run(
                [str(GAME), "-mborgh", "-n", *(f"-d{key}={value}" for key, value in paths.items()),
                 "--", "-seed", "101", "-race", "0", "-class", "0",
                 "-menu-letters", "-start-depth", "5", "-keys", "250"],
                cwd=GAME.parent, env=env, capture_output=True, text=True, timeout=30,
            )
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        self.assertIn(f"#1678 channel passed: {case}", run.stdout)

    def test_channel(self):
        for case in CASES:
            with self.subTest(case=case):
                self.run_case(case)


if __name__ == "__main__":
    unittest.main()
