"""Tests for scripts/make-world.py (#704) on a small synthetic lib/.

Run: python3 -m unittest discover -s scripts/tests
"""

import importlib.util
import io
import tempfile
import unittest
from contextlib import redirect_stderr, redirect_stdout
from pathlib import Path

HERE = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location('make_world', HERE.parent / 'make-world.py')
mw = importlib.util.module_from_spec(spec)
spec.loader.exec_module(mw)

MONSTERS = '''# header
name:soldier
depth:2
rarity:1
flags:MALE

name:white worm mass
depth:1
rarity:1
flags:MULTIPLY | NEVER_BLOW

name:yellow worm mass
depth:3
rarity:2
flags:MULTIPLY

name:giant white mouse
depth:1
rarity:1
flags:RAND_50 | MULTIPLY
'''

TRAPS = '''# header
name:glyph of warding:glyph of warding
appear:0:0:0
flags:RUNE

name:strange rune:teleport rune
appear:1:1:0
flags:TRAP | FLOOR | MAGICAL

name:discolored spot:fire trap
appear:2:3:0
flags:TRAP | FLOOR

name:pit:pit
appear:1:2:0
flags:TRAP | FLOOR
'''


def appear(text, desc):
    rec = [r for r in mw.records(text) if r[0].strip().endswith(':' + desc)][0]
    return [line for line in rec if line.startswith('appear:')][0].strip()


def field(text, name, key):
    rec = [r for r in mw.records(text) if r[0].strip() == f'name:{name}'][0]
    return int([line for line in rec if line.startswith(key + ':')][0].split(':')[1])


class MakeWorldTest(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.lib = Path(self.tmp.name) / 'lib'
        for d in mw.DIRS:
            (self.lib / d).mkdir(parents=True)
        (self.lib / 'gamedata' / 'monster.txt').write_text(MONSTERS)
        (self.lib / 'gamedata' / 'constants.txt').write_text('mon-gen:repro-max:100\nworld:max-depth:128\n')
        (self.lib / 'gamedata' / 'object.txt').write_text('untouched\n')
        (self.lib / 'gamedata' / 'trap.txt').write_text(TRAPS)

    def tearDown(self):
        self.tmp.cleanup()

    def make(self, config):
        cfg = Path(self.tmp.name) / 'w.txt'
        cfg.write_text(config)
        # A fresh output directory per call: with one shared `out`, every
        # call after a refusal failed on "out exists" instead of what it tests.
        self.calls = getattr(self, 'calls', 0) + 1
        out = Path(self.tmp.name) / ('out' if self.calls == 1 else f'out{self.calls}')
        so, se = io.StringIO(), io.StringIO()
        with redirect_stdout(so), redirect_stderr(se):
            mw.main(['--config', str(cfg), '--lib', str(self.lib), '--out', str(out)])
        return out, so.getvalue().strip()

    def test_breeders_are_favoured_against_the_rest(self):
        out, sha = self.make('breeder_weight = 4\nbreeder_depth_shift = 2\nrepro_max = 50\n')
        m = (out / 'gamedata' / 'monster.txt').read_text()
        self.assertEqual(field(m, 'soldier', 'rarity'), 4, 'a non-breeder is rarer')
        self.assertEqual(field(m, 'white worm mass', 'rarity'), 1, 'a breeder keeps its rarity')
        self.assertEqual(field(m, 'yellow worm mass', 'depth'), 1, 'shallower by 2')
        self.assertEqual(field(m, 'white worm mass', 'depth'), 1, 'never shallower than 1')
        self.assertIn('mon-gen:repro-max:50', (out / 'gamedata' / 'constants.txt').read_text())
        self.assertEqual((out / 'gamedata' / 'object.txt').read_text(), 'untouched\n')
        self.assertEqual(len(sha), 64)
        self.assertTrue(all((out / d).is_dir() for d in mw.DIRS))

    def test_only_and_except_choose_the_breeders(self):
        out, _ = self.make('breeder_weight = 2\nbreeders_only = worm\nbreeders_except = yellow\n')
        m = (out / 'gamedata' / 'monster.txt').read_text()
        self.assertEqual(field(m, 'white worm mass', 'rarity'), 1, 'a favoured worm')
        self.assertEqual(field(m, 'yellow worm mass', 'rarity'), 4, 'excepted: weighted like the rest')
        self.assertEqual(field(m, 'giant white mouse', 'rarity'), 2, 'not a worm: weighted like the rest')

    def test_no_setting_is_the_games_own_data(self):
        out, sha = self.make('# nothing\n')
        self.assertEqual((out / 'gamedata' / 'monster.txt').read_text(), MONSTERS)
        out2 = Path(self.tmp.name) / 'out2'
        with redirect_stdout(io.StringIO()) as so, redirect_stderr(io.StringIO()):
            mw.main(['--config', str(Path(self.tmp.name) / 'w.txt'), '--lib', str(self.lib), '--out', str(out2)])
        self.assertEqual(so.getvalue().strip(), sha, 'the data hash is deterministic')

    def test_favour_names_any_race(self):
        out, _ = self.make('favour = Soldier\nfavour_weight = 8\n')
        m = (out / 'gamedata' / 'monster.txt').read_text()
        self.assertEqual(field(m, 'soldier', 'rarity'), 1, 'the named race keeps its rarity')
        self.assertEqual(field(m, 'white worm mass', 'rarity'), 8, 'a breeder not named: weighted like the rest')
        self.assertEqual(field(m, 'yellow worm mass', 'rarity'), 16)
        self.assertEqual(field(m, 'yellow worm mass', 'depth'), 3, 'depths unchanged')

    def test_favour_refusals(self):
        for bad in ('favour = soldir\nfavour_weight = 4\n', 'favour_weight = 4\n',
                    'favour = soldier\nfavour_weight = 4\nbreeder_weight = 2\n',
                    'favour = soldier\nfavour_weight = 4\nbreeder_depth_shift = 1\n',
                    'favour = soldier\nfavour_weight = 51\n',
                    'favour = , ,\nbreeder_weight = 4\n',   # review of #971: an empty list is not "no favour"
                    'favour =\nfavour_weight = 4\n',
                    # review of #971: favour alone (weight 1) changed nothing
                    # and reported success; a weight of 1 is no world either.
                    'favour = soldier\n',
                    'favour = soldier\nfavour_weight = 1\n'):
            with self.assertRaises(SystemExit, msg=bad):
                self.make(bad)

    def test_trap_favour_makes_the_named_trap_likelier(self):
        out, _ = self.make('trap_favour = Teleport Rune\ntrap_favour_weight = 8\n')
        t = (out / 'gamedata' / 'trap.txt').read_text()
        self.assertEqual(appear(t, 'teleport rune'), 'appear:1:1:0', 'the named trap keeps its rarity')
        self.assertEqual(appear(t, 'fire trap'), 'appear:16:3:0', 'others rarer, depth unchanged')
        self.assertEqual(appear(t, 'pit'), 'appear:8:2:0')
        self.assertEqual(appear(t, 'glyph of warding'), 'appear:0:0:0', 'never generated: untouched')
        self.assertEqual((out / 'gamedata' / 'monster.txt').read_text(), MONSTERS, 'monsters untouched')

    def test_no_trap_setting_leaves_traps(self):
        out, _ = self.make('breeder_weight = 2\n')
        self.assertEqual((out / 'gamedata' / 'trap.txt').read_text(), TRAPS)

    def test_trap_favour_refusals(self):
        for bad in ('trap_favour = teleport rune\n', 'trap_favour_weight = 4\n',
                    'trap_favour = teleport rune\ntrap_favour_weight = 1\n',
                    'trap_favour = teleprot rune\ntrap_favour_weight = 4\n',
                    'trap_favour = glyph of warding\ntrap_favour_weight = 4\n',  # never generated
                    'trap_favour = teleport rune\ntrap_favour_weight = 51\n',  # fire trap: 2 x 51 > 100
                    'trap_favour = , ,\ntrap_favour_weight = 4\n'):
            with self.assertRaises(SystemExit, msg=bad):
                self.make(bad)

    def test_refusals(self):
        with self.assertRaises(SystemExit):
            self.make('breeder_wieght = 4\n')
        with self.assertRaises(SystemExit):
            self.make('breeder_weight = 101\n')  # 1 x 101 > 100: never generated
        for bad in ('repro_max = 0\n', 'repro_max = many\n', 'breeder_weight = 2\nbreeder_weight = 3\n', 'breeder_depth_shift = -1\n'):
            with self.assertRaises(SystemExit, msg=bad):
                self.make(bad)


if __name__ == '__main__':
    unittest.main()
