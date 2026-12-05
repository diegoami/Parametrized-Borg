"""Track P3: real pinned Zoo profile -> pborg.yaml -> core parameter parsing.

Small contract cells, not a population experiment. Import the zoo's
committed tree, never its working Python files or cached modules. The run
uses the pinned adapter's YAML path. The frontend derives
the diagnostic directory from -summary; profile settings alone select the core.

#540: the environment overrides (BORG_CORE; and, since #1339, the retired BORG_ERRAND,
BORG_STOPSCARED and BORG_ERRANDS_PLAN) are the core's own contract. The adapter clears every
ambient BORG_* variable, so those tests run the game directly (`direct`): the
pinned adapter's own YAML (`config_text`) and command line (`command`),
with the override in the environment.
"""
import hashlib
import importlib
import importlib.util
import json
import os
import subprocess
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
GAME = ROOT / 'build/rust/game'
ZOO = Path(os.environ.get('BORG_ZOO_CONTRACT_REPO', ROOT / 'vendor/borg-zoo-adapter'))
AVAILABLE = (GAME / 'angband').is_file() and (ZOO / '.git').exists()
# The adapter's word for a core that stops before play with exit 2: a
# harness failure, or a configuration error on a specimen that pins a scary
# list or plan (borg-zoo#233).
REFUSED = ('harness_failure', 'config_error')
if os.environ.get('BORG_ZOO_CONTRACT_REQUIRED') == '1' and not AVAILABLE:
    raise RuntimeError('core profile contract requires the build and pinned vendor/borg-zoo')


@unittest.skipUnless(AVAILABLE, 'build and pinned vendor/borg-zoo required')
class CoreProfileContractTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.tmp = tempfile.TemporaryDirectory()
        cls.root = Path(cls.tmp.name)
        spec = importlib.util.spec_from_file_location('core_profile_zoo_check', ROOT / 'harness/zoo-check.py')
        checker = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(checker)
        pin = checker.ZOO_PIN.read_text().strip()
        error = checker.zoo_identity_error(ZOO, pin)
        if error:
            raise AssertionError(error)
        tree = cls.root / 'pinned-zoo'
        tree.mkdir()
        checker.pinned_tree(ZOO, pin, tree)
        cls.catalogue, _ = checker.import_zoo(tree)
        cls.adapter = importlib.import_module('zoo.borgrs')
        if not Path(cls.adapter.__file__).resolve().is_relative_to(tree):
            raise AssertionError('adapter did not come from the pinned archive')
        cls.build = cls.root / 'build'
        cls.build.mkdir()
        (cls.build / 'game').symlink_to(GAME, target_is_directory=True)
        for filename in ('pborg.yaml', 'pborg-settings.py'):
            (cls.build / filename).write_bytes((ROOT / 'harness' / filename).read_bytes())
        cls.editor = cls.adapter.yaml_editor(cls.build)
        ident = dict(l.split('=', 1) for l in (GAME.parent / 'BUILD_ID').read_text().splitlines() if '=' in l)
        cls.ref = ident['git_rev']
        cls.binary_sha = hashlib.sha256((GAME / 'angband').read_bytes()).hexdigest()
        if cls.binary_sha != ident['binary_sha256']:
            raise AssertionError('build identity does not match the binary')
        # #535: the shipped borg.txt names a scary list; the specimen pins it
        # and the build carries it, as the zoo's build does (borg-zoo#233).
        name = 'scary_monsters.txt'
        (cls.build / 'scary_lists').mkdir()
        (cls.build / 'scary_lists' / name).write_bytes((ROOT / 'harness' / name).read_bytes())
        cls.scary_lists = {name: hashlib.sha256((ROOT / 'harness' / name).read_bytes()).hexdigest()}
        (cls.build / 'build.json').write_text(json.dumps({
            'source_commit': cls.ref, 'impl': 'rust', 'binary_sha256': cls.binary_sha,
            'scary_lists': cls.scary_lists,
            'pborg_template_sha256': cls.adapter.sha256(cls.build / 'pborg.yaml'),
        }))

    @classmethod
    def tearDownClass(cls):
        cls.tmp.cleanup()

    def cell(self, name, settings, overrides=None):
        profile = {'description': 'core parameter contract', 'settings': settings}
        cat = {
            'profiles': {name: profile},
            'suites': {'contract': {'cap': 300, 'wall_seconds': 600, 'birth': 'fixed'}},
            'specimens': {'specimens': {'reborn': {
                'ref': self.ref, 'impl': 'rust', 'kind': 'borg-rs',
                'exact_turns': True, 'depth_stream': True,
                'scary_lists': self.scary_lists,
            }}},
        }
        cell = {'suite': 'contract', 'specimen': 'reborn', 'profile': name, 'seed': 29}
        out = self.root / 'cells' / self.catalogue.cell_key(cell)
        # No ambient core or parameter override can make this pass.
        env = {k: v for k, v in os.environ.items() if not k.startswith('BORG_')}
        env.update(overrides or {})
        with patch.dict(os.environ, env, clear=True):
            record = self.adapter.run_cell(cell, self.build, self.root / 'cells', cat)
        self.assertEqual(record['profile_sha256'], self.catalogue.profile_sha256(profile))
        config = (out / 'user/pborg.yaml').read_text()
        self.assertFalse((out / 'user/borg.txt').exists())
        self.assertEqual(record['pborg_yaml_sha256'], hashlib.sha256(config.encode()).hexdigest())
        self.assertEqual(record['config_sha256'], hashlib.sha256(config.encode()).hexdigest())
        self.assertIsNone(self.adapter.check_config(config, profile, yaml_settings=self.editor.settings(config)))
        return out, record

    def direct(self, name, settings, overrides):
        """#540: the pinned adapter's YAML and command line for this
        profile, run directly with `overrides` in the environment (the
        adapter clears every ambient BORG_* variable). Returns the cell
        directory and the adapter's outcome vocabulary for the exit."""
        profile = {'description': 'core environment contract', 'settings': settings}
        suite = {'cap': 300, 'wall_seconds': 600, 'birth': 'fixed'}
        spec = {'ref': self.ref, 'impl': 'rust', 'kind': 'borg-rs',
                'exact_turns': True, 'depth_stream': True}
        cell = {'suite': 'contract', 'specimen': 'reborn', 'profile': name, 'seed': 29}
        out = self.root / 'direct' / name
        for d in ('user', 'save', 'archive', 'panic', 'scores'):
            (out / d).mkdir(parents=True)
        text = self.adapter.config_text(self.build, profile, 0, 0)
        name, _ = self.adapter.scary_name(profile, text, yaml_settings=self.editor.settings(text))
        scary = None
        if name:
            data = (self.build / 'scary_lists' / name).read_bytes()
            sha = hashlib.sha256(data).hexdigest()
            self.assertEqual(sha, self.scary_lists[name], 'the build carries the pinned list')
            (out / 'user' / name).write_bytes(data)
            scary = {'name': name, 'sha256': sha}
        (out / 'user/pborg.yaml').write_bytes(text.encode('utf-8'))
        argv = self.adapter.command(self.build / 'game' / 'angband', out, cell, 0, 0, suite, spec)
        env = {k: v for k, v in os.environ.items() if not k.startswith('BORG_')}
        env.update(overrides, TZ='UTC', LANG='C.UTF-8', LC_ALL='C.UTF-8')
        with (out / 'stderr.log').open('w') as err:
            rc = subprocess.run(argv, cwd=self.build / 'game', env=env, stdout=subprocess.DEVNULL,
                                stderr=err, timeout=suite['wall_seconds']).returncode
        summary_path = out / 'summary.json'
        summary = json.loads(summary_path.read_text()) if summary_path.is_file() else None
        if rc != 0 and not summary:
            return out, {'outcome': 'harness_failure', 'error': f'exit code {rc}', 'summary': None,
                         'scary_list': scary}
        stop = summary.get('stop_reason') if summary else None
        outcome = {'turns': 'turn_cap', 'borg_stopped': 'borg_stopped', 'death': 'death'}.get(stop, stop)
        return out, {'outcome': outcome, 'error': None, 'summary': summary, 'scary_list': scary}

    def test_integer_profile_selects_core_and_resolves_parameters(self):
        examples = json.loads((ROOT / 'docs/examples/core-calibration-profiles.json').read_text())
        settings = dict(examples['profiles']['core-recover-rest-8']['settings'])
        settings['borg_param_power_equipment_unidentified_weapon_bonus'] = 0
        settings['borg_param_attack_preference_mage_spell_permille'] = 1600
        settings['borg_param_town_phase_reserve__warrior'] = 3
        out, record = self.cell('core-trial', settings)
        self.assertEqual(record['outcome'], 'turn_cap', record)
        settings = {s['name']: s for s in json.loads((out / 'params-core.json').read_text())}
        for name, value in [('recover_rest_sp_tenths', 8), ('power_equipment_unidentified_weapon_bonus', 0)]:
            self.assertEqual((settings[name]['value'], settings[name]['origin']), (value, 'borg.txt'))
        # #520: the legacy per-class name sets the Mage's class value.
        mage = settings['attack_preference_spell_permille']['class_values']['mage']
        self.assertEqual((mage['value'], mage['origin']), (1600, 'borg.txt'))
        receipt = json.loads((out / 'settings-resolved.json').read_text())
        self.assertEqual(receipt['schema'], 'borg-settings-resolved@1')
        self.assertEqual((receipt['class_index'], receipt['class_name']), (0, 'warrior'))
        # The legacy per-class name set above reaches the Warrior's effective settings.
        self.assertEqual(receipt['effective_settings']['town_phase_reserve'], 3)
        # #1606: the Warrior's shipped Phase Door knee comes from the
        # profile and equals the compiled class default, so the receipt omits it.
        warrior_knee = settings['town_staple_phase']['class_values']['warrior']
        self.assertEqual((warrior_knee['value'], warrior_knee['origin']), (10, 'borg.txt'))
        self.assertNotIn('town_staple_phase', receipt['effective_settings'])
        self.assertNotIn('attack_preference_spell_permille', receipt['effective_settings'])
        self.assertTrue((out / 'trace-core.jsonl').stat().st_size)
        self.assertEqual(record['binary_sha256'], self.binary_sha)
        self.assertEqual(json.loads((out / 'summary.json').read_text())['game_turns'], 300)
        # #535: the shipped scary list reached the game, pinned (borg-zoo#233).
        self.assertEqual((out / 'user/scary_monsters.txt').read_bytes(),
                         (ROOT / 'harness/scary_monsters.txt').read_bytes())
        self.assertEqual(record['scary_list']['sha256'], self.scary_lists['scary_monsters.txt'], record)

    def test_invalid_profile_value_fails_instead_of_using_default(self):
        out, record = self.cell('invalid', {
            'borg_reborn_core': 1, 'borg_param_recover_rest_sp_tenths': 11,
        })
        self.assertIn(record['outcome'], REFUSED, record)
        self.assertIn('exit code 2', record['error'])
        self.assertIn('recover_rest_sp_tenths: 11 outside 0..=10', (out / 'stderr.log').read_text())
        self.assertFalse((out / 'params-core.json').exists())

    def test_zero_keeps_original_core_profiles_working(self):
        out, record = self.cell('original', {'borg_reborn_core': 0})
        self.assertEqual(record['outcome'], 'turn_cap', record)
        self.assertTrue((out / 'params.json').is_file())
        self.assertFalse((out / 'params-core.json').exists())

    def test_invalid_numeric_core_selector_is_not_an_original_core_run(self):
        for value in [2, 7, True]:
            with self.subTest(value=value):
                out, record = self.cell(f'invalid-core-{value}', {'borg_reborn_core': value})
                self.assertIn(record['outcome'], REFUSED, record)
                self.assertIn('exit code 2', record['error'])
                self.assertIn('pborg.yaml borg_reborn_core: invalid core selector',
                              (out / 'stderr.log').read_text())
                self.assertFalse((out / 'params-core.json').exists())
                self.assertFalse((out / 'params.json').exists())

    def test_environment_selector_precedence_in_actual_process(self):
        for value in ['', 'true', '2', 'borg_rs']:
            with self.subTest(value=value):
                out, record = self.direct('invalid-env-' + (value or 'empty'),
                                       {'borg_reborn_core': 1}, {'BORG_CORE': value})
                self.assertEqual(record['outcome'], 'harness_failure', record)
                self.assertIn('exit code 2', record['error'])
                self.assertIn('BORG_CORE: invalid core selector',
                              (out / 'stderr.log').read_text())
        out, record = self.direct('valid-env-wins', {'borg_reborn_core': 7},
                                {'BORG_CORE': 'borg-rs'})
        self.assertEqual(record['outcome'], 'turn_cap', record)
        self.assertTrue((out / 'params-core.json').exists())
        # The direct run plays the shipped list, pinned by its hash (#535).
        name = 'scary_monsters.txt'
        self.assertEqual(record['scary_list'], {'name': name, 'sha256': self.scary_lists[name]}, record)
        self.assertEqual(self.editor.settings((out / 'user/pborg.yaml').read_text())['borg_scary_list'], name)
        self.assertEqual((out / 'user' / name).read_bytes(), (ROOT / 'harness' / name).read_bytes())

    # #1339: the errands, /stopscared and the plans were retired. Off, their
    # settings load (a pborg.yaml line with a warning); on, the run stops.
    def test_retired_settings_that_would_select_a_feature_stop_the_run(self):
        # (A zoo profile carries plain values only: `ladder`, not `/dive 2`.)
        for setting, value in [('borg_reborn_errand', 'ladder'), ('borg_reborn_errand', 2),
                               ('borg_reborn_stopscared', 50)]:
            with self.subTest(setting=setting, value=value):
                out, record = self.cell(f'retired-{setting}-{value}',
                                        {'borg_reborn_core': 1, setting: value})
                self.assertIn(record['outcome'], REFUSED, record)
                self.assertIn('exit code 2', record['error'])
                stderr = (out / 'stderr.log').read_text()
                self.assertIn(f'pborg.yaml {setting}:', stderr)
                self.assertIn('retired (#1339)', stderr)
                self.assertFalse((out / 'trace-core.jsonl').exists())
        for variable, value in [('BORG_ERRAND', '/town'), ('BORG_STOPSCARED', 'flee'),
                                ('BORG_ERRANDS_PLAN', 'errands_plan.txt')]:
            with self.subTest(variable=variable):
                out, record = self.direct('retired-env-' + variable.lower(),
                                       {'borg_reborn_core': 1}, {variable: value})
                self.assertEqual(record['outcome'], 'harness_failure', record)
                self.assertIn(f'{variable}: {value!r}'.replace("'", '"'),
                              (out / 'stderr.log').read_text())

    def test_retired_settings_left_off_are_ignored(self):
        out, record = self.cell('retired-off-file', {
            'borg_reborn_core': 1, 'borg_reborn_errand': 'none', 'borg_reborn_stopscared': 'off',
        })
        self.assertEqual(record['outcome'], 'turn_cap', record)
        stderr = (out / 'stderr.log').read_text()
        self.assertIn('pborg.yaml borg_reborn_errand is retired and ignored', stderr)
        self.assertIn('pborg.yaml borg_reborn_stopscared is retired and ignored', stderr)
        for name, overrides in [('none', {'BORG_ERRAND': 'none'}), ('empty', {'BORG_ERRAND': ''}),
                                ('fear-off', {'BORG_STOPSCARED': 'off'})]:
            out, record = self.direct('retired-off-env-' + name, {'borg_reborn_core': 1}, overrides)
            self.assertEqual(record['outcome'], 'turn_cap', record)
            self.assertTrue((out / 'params-core.json').exists())

    def test_original_core_ignores_retired_errand_settings(self):
        out, record = self.direct('original-ignores-errand',
                               {'borg_reborn_core': 0, 'borg_reborn_errand': 7},
                               {'BORG_ERRAND': 'dvie 2', 'BORG_STOPSCARED': 'bogus'})
        self.assertEqual(record['outcome'], 'turn_cap', record)
        self.assertTrue((out / 'params.json').exists())
        self.assertFalse((out / 'params-core.json').exists())

    def test_non_utf8_retired_environment_is_not_silently_ignored(self):
        out, record = self.direct('retired-bytes', {'borg_reborn_core': 1},
                               {'BORG_STOPSCARED': os.fsdecode(b'\xff')})
        self.assertEqual(record['outcome'], 'harness_failure', record)
        self.assertIn('BORG_STOPSCARED: invalid non-UTF-8 value', (out / 'stderr.log').read_text())
