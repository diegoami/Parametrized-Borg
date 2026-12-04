"""Run the native cursed spare disposal regression from #1231."""

import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import unittest


from pborg_fixture import write_pborg_config

ROOT = Path(__file__).resolve().parents[2]
GAME = ROOT / "build/rust-test/game/angband"


@unittest.skipUnless(GAME.is_file(), "test-cursed-spares build required")
class CursedSparesTest(unittest.TestCase):
    def test_dispose_cursed_spares(self):
        self.run_fixture("1", "#1231 cursed spare actions passed")

    def test_refuel_and_drop_in_angband(self):
        self.run_fixture("live-lantern", "#1231 cursed lantern refuel and drop passed")

    def test_quiver_dump_steps_off_a_glyph_first(self):
        # #1626: the fixture reads the setting and asserts either outcome.
        for value, word in (("1", "on"), ("0", "off")):
            with self.subTest(junk_clear_floor_quiver_makeway=value):
                self.run_fixture("quiver-dump-floor", f"#1626 quiver dump floor passed: {word}",
                                 BORG_PARAM_JUNK_CLEAR_FLOOR_QUIVER_MAKEWAY=value)

    def test_unlaunched_ammo_is_kept_then_dropped_first(self):
        # #1728: Rogue 997402916's 19 pebbles; the fixture reads the setting.
        for value in ("40", "0"):
            with self.subTest(junk_keep_unlaunched_ammo=value):
                self.run_fixture("unlaunched-ammo", f"#1728 unlaunched ammo passed: {value}",
                                 BORG_PARAM_JUNK_KEEP_UNLAUNCHED_AMMO=value)

    def run_fixture(self, case, expected, **settings):
        with tempfile.TemporaryDirectory(prefix="cursed-spares-") as directory:
            paths = {name: Path(directory) / name for name in ("user", "save", "archive", "panic", "scores")}
            for path in paths.values():
                path.mkdir()
            write_pborg_config(paths["user"])
            shutil.copyfile(ROOT / "harness/scary_monsters.txt", paths["user"] / "scary_monsters.txt")
            env = {key: value for key, value in os.environ.items() if not key.startswith(("BORG_", "BORGH_"))}
            env.update(BORG_CORE="borg-rs", BORG_TEST_CURSED_SPARES=case,
                       BORG_PARAM_JUNK_EXPLORATION_FIRST="1", **settings)
            run = subprocess.run(
                [str(GAME), "-mborgh", "-n", *(f"-d{key}={value}" for key, value in paths.items()),
                 "--", "-seed", "101", "-race", "1", "-class", "1", "-menu-letters", "-start-depth", "5", "-keys", "250"],
                cwd=GAME.parent, env=env, capture_output=True, text=True, timeout=30,
            )
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        self.assertIn(expected, run.stdout)


if __name__ == "__main__":
    unittest.main()
