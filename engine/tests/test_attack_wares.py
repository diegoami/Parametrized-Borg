"""#1507: the Wand of Dragon's Breath and the Scroll of Dispel Undead, in a game.

Both are behind switches (attack_dragons_breath_wand,
attack_dispel_undead_scroll), shipped 1 since the owner's word of 2026-11-29; the
tests set them explicitly. With a switch at 0 the ware is never used; at 1
the wand is aimed and its effect menu answered with the element's letter, and
the scroll is read only with an undead in view.
"""

import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import unittest

from pborg_fixture import write_pborg_config

ROOT = Path(__file__).resolve().parents[2]
GAME = next((p for p in (ROOT / "build/rust-test/game/angband", ROOT / "build/rust/game/angband") if p.is_file()), None)
KIT = ROOT / "engine/tests/fixtures/warrior-level5.build"

# tval and sval from list-tvals.h and object.txt at the pin in engine/UPSTREAM.
DRAGONS_BREATH = (23, 26)
DISPEL_UNDEAD = (25, 19)


@unittest.skipUnless(GAME, "an engine build is required")
class AttackWaresTest(unittest.TestCase):
    def launch(self, ware, charges, monster, distance, params):
        with tempfile.TemporaryDirectory(prefix="attack-wares-") as directory:
            out = Path(directory)
            paths = {name: out / name for name in ("user", "save", "archive", "panic", "scores")}
            for path in paths.values():
                path.mkdir()
            write_pborg_config(paths["user"])
            shutil.copyfile(ROOT / "harness/scary_monsters.txt", paths["user"] / "scary_monsters.txt")
            # The known 72 HP build with its pack contents replaced by the ware.
            records = [
                line for line in KIT.read_text().splitlines()
                if line != "end" and (
                    not line.startswith("item:") or line.split(":")[4] != "-1"
                    or line.startswith(("item:19:", "item:28:", "item:32:", "item:33:"))
                )
            ]
            records.append(f"item:{ware[0]}:{ware[1]}:{2 if ware == DISPEL_UNDEAD else 1}:-1:0:0:0:{charges}:0:1")
            build = out / "start.build"
            build.write_text("\n".join([*records, "end"]) + "\n")
            env = {k: v for k, v in os.environ.items() if not k.startswith(("BORG_", "BORGH_"))}
            env.update(BORG_CORE="borg-rs", BORG_RUN_DIR=str(out))
            # #1711: a synthetic start on DL1 knows no up staircase, so the
            # shipped explore_stair_exit_stranded would send the Borg exploring
            # away from the ware's target within the 60 keys; these tests are
            # about the ware, so the start plays as before #1711.
            params = {"explore_stair_exit_stranded": 0, **params}
            env.update({f"BORG_PARAM_{name.upper()}": str(value) for name, value in params.items()})
            messages = out / "messages.log"
            args = [
                str(GAME), "-mborgh", "-n", *(f"-d{key}={value}" for key, value in paths.items()),
                "--", "-seed", "101", "-race", "0", "-class", "0", "-menu-letters",
                "-keys", "60", "-msglog", str(messages), "-start-build", str(build),
                "-start-depth", "1", "-start-monsters", f"{monster}:1:{distance}",
            ]
            run = subprocess.run(args, cwd=GAME.parent, env=env, capture_output=True, text=True, timeout=60)
            self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
            frames = [json.loads(line) for line in (out / "trace-core.jsonl").read_text().splitlines()]
            return messages.read_text(), frames

    def test_the_wand_is_aimed_and_its_menu_answered_with_the_switch_on(self):
        messages, frames = self.launch(DRAGONS_BREATH, 3, "kobold", 8, {"attack_dragons_breath_wand": 1})
        self.assertIn("# Aiming Wand of Dragon's Breath", messages)
        # The best element at a kobold is the first (acid, kind 170): aim,
        # the target key, then the menu's `b` (`a` is "one of ... at random").
        self.assertRegex(messages, r"\battack (?:type )?170\b")
        self.assertTrue(any(ord("a") in f["keys"] and f["keys"][-1] == ord("b") for f in frames), "the menu answer")
        # The device roll may fail (a Warrior has little skill): either way
        # the wand was used or tried, which the game reports.
        self.assertTrue("charges remaining" in messages or "failed to use the wand" in messages, messages[-400:])

    def test_the_wand_is_left_alone_with_the_switch_off(self):
        messages, _ = self.launch(DRAGONS_BREATH, 3, "kobold", 8, {"attack_dragons_breath_wand": 0})
        self.assertNotIn("Dragon's Breath", messages)

    def test_the_scroll_is_read_at_an_undead_only(self):
        params = {"attack_dispel_undead_scroll": 1}
        messages, _ = self.launch(DISPEL_UNDEAD, 0, "zombified_kobold", 5, params)
        self.assertIn("# Reading Scrolls of Dispel Undead.", messages)
        self.assertIn("The zombified kobold dissolves!", messages)
        messages, _ = self.launch(DISPEL_UNDEAD, 0, "kobold", 5, params)
        self.assertNotIn("Reading Scrolls of Dispel Undead", messages)
        messages, _ = self.launch(DISPEL_UNDEAD, 0, "zombified_kobold", 5, {"attack_dispel_undead_scroll": 0})
        self.assertNotIn("Reading Scrolls of Dispel Undead", messages)


if __name__ == "__main__":
    unittest.main()
