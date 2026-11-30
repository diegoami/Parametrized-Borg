"""#1558: Word of Recall before the Rod of Recall, and the rod when reading is blocked.

A level-5 Warrior on DL5 with no food or spare light, a Rod of Recall and two
Scrolls of Word of Recall: the trip policy recalls to town to restock. With
item_use_consumables_first the scroll is read first. Without a light source
the scroll cannot be read (borg_read_scroll: can_read_now), and the rod is the
fallback. With the switch at 0 the rod is zapped first, as before.
"""

import os
from pathlib import Path
import subprocess
import tempfile
import unittest


ROOT = Path(__file__).resolve().parents[2]
GAME = ROOT / "build/rust/game/angband"
WARRIOR = ROOT / "engine/tests/fixtures/warrior-level5.build"

# Angband's kind numbers for the pinned engine in lib/gamedata/object.txt.
ROD_OF_RECALL = "item:24:24:1:-1:0:0:0:0:0:1"
WORD_OF_RECALL = "item:25:24:2:-1:0:0:0:0:0:1"
RECALL_NOTE = "# Recalling to town"


@unittest.skipUnless(GAME.is_file(), "native build required")
class ConsumablesFirstRecallTest(unittest.TestCase):
    def first_recall(self, enabled, light):
        # Rations (tval 28) go so that the trip wants a restock; without
        # `light`, the wielded and the spare torches (tval 19) go too.
        dropped = ("item:28:",) if light else ("item:28:", "item:19:")
        base = [line for line in WARRIOR.read_text().splitlines()
                if line != "end" and not line.startswith(dropped)]
        with tempfile.TemporaryDirectory(prefix="consumables-first-") as directory:
            fixture = Path(directory) / "recall.build"
            fixture.write_text("\n".join([*base, ROD_OF_RECALL, WORD_OF_RECALL, "end", ""]))
            out = Path(directory) / "run"
            env = {key: value for key, value in os.environ.items()
                   if not key.startswith(("BORG_", "BORGH_", "ANGBAND_BIN"))}
            env.update(BORG_CORE="borg-rs",
                       BORG_TXT_SET=f"borg_param_item_use_consumables_first={enabled}")
            result = subprocess.run(
                [str(ROOT / "harness/run.sh"), str(out), "101", "0", "0", "1500",
                 "menu,start-depth=5", "--", "-start-build", str(fixture)],
                cwd=ROOT, env=env, capture_output=True, text=True, timeout=120,
            )
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            messages = (out / "messages.log").read_text().splitlines()
        uses = [line.split(" ", 3)[3] for line in messages
                if line.split(" ", 3)[3:] and line.split(" ", 3)[3].startswith(
                    ("# Zapping Rod of Recall", "# Reading Scroll"))]
        self.assertTrue(uses, "\n".join(messages[:80]))
        return uses[0]

    def test_scroll_before_rod(self):
        self.assertTrue(self.first_recall(1, light=True).startswith("# Reading Scroll"))

    def test_rod_first_with_the_switch_off(self):
        self.assertTrue(self.first_recall(0, light=True).startswith("# Zapping Rod of Recall"))

    def test_rod_when_the_scroll_cannot_be_read(self):
        self.assertTrue(self.first_recall(1, light=False).startswith("# Zapping Rod of Recall"))


if __name__ == "__main__":
    unittest.main()
