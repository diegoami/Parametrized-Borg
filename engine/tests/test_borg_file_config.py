"""Actual native startup with missing, malformed and unreadable pborg.yaml files."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[2]
GAME = ROOT / 'build/rust/game'


@unittest.skipUnless((GAME / 'angband').is_file(), 'native build required')
class BorgFileConfigTest(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory(prefix='borg-file-')
        self.addCleanup(self.tmp.cleanup)
        self.root = Path(self.tmp.name)

    def launch(self, name, content=None, overrides=None, directory=False, raw_user=False,
               shipped=False, remove_yaml=False, turns=200):
        out = self.root / name
        out.mkdir()
        for kind in ['user', 'save', 'archive', 'panic', 'scores']:
            (out / kind).mkdir()
        user = out / 'user'
        if raw_user:
            user = out / os.fsdecode(b'user-\xff')
            user.mkdir()
        config = user / 'pborg.yaml'
        if shipped:
            subprocess.run([ROOT / 'harness/prepare-pborg-config.sh', user], check=True)
            if remove_yaml:
                config.unlink()
            elif content is not None:
                config.write_bytes(content)
        elif directory:
            config.mkdir()
        elif content is not None:
            config.write_bytes(content)
        argv = ['./angband', '-mborgh', '-n', '-uBorg']
        argv += [f'-d{kind}={user if kind == "user" else out / kind}'
                 for kind in ['user', 'save', 'archive', 'panic', 'scores']]
        argv += ['--', '-seed', '29', '-race', '0', '-class', '0', '-turns', str(turns),
                 '-keylog', str(out / 'keys.log'), '-summary', str(out / 'summary.json'),
                 '-msglog', str(out / 'messages.log'),
                 '-statelog', str(out / 'state.log'), '-menu-letters', '-exact-turns']
        env = {k: v for k, v in os.environ.items() if not k.startswith('BORG_')}
        locale = 'en_US.UTF-8' if sys.platform == 'darwin' else 'C.UTF-8'
        env.update(TZ='UTC', LANG=locale, LC_ALL=locale)
        env.update(overrides or {})
        result = subprocess.run(argv, cwd=GAME, env=env, text=True,
                                capture_output=True, timeout=60)
        return out, result

    def assert_parameter_sources(self, actual, explicit, file_parameters=()):
        actual = json.loads((actual / 'params-core.json').read_text())
        explicit = json.loads((explicit / 'params-core.json').read_text())
        for param in explicit:
            if param['name'] in file_parameters:
                continue
            scopes = [param, *param.get('class_values', {}).values(),
                      *param.get('race_values', {}).values()]
            for scope in scopes:
                if scope['origin'] == 'borg.txt':
                    scope['origin'] = 'embedded'
        self.assertEqual(actual, explicit)

    def test_missing_file_plays_like_the_shipped_settings(self):
        shipped, result = self.launch('shipped', shipped=True, turns=3000)
        self.assertEqual(result.returncode, 0, result.stderr)
        cases = {
            'missing-yaml': {'shipped': True, 'remove_yaml': True},
            'empty-user': {},
            'empty-file': {'content': b''},
            'empty-user-forced-core': {'overrides': {'BORG_CORE': 'borg-rs'}},
        }
        for name, options in cases.items():
            with self.subTest(name=name):
                missing, result = self.launch(name, turns=3000, **options)
                self.assertEqual(result.returncode, 0, result.stderr)
                warning = 'pborg.yaml is missing; using the built-in PBorg profile'
                self.assertEqual(result.stderr.count(warning), int(name != 'empty-file'), result.stderr)
                self.assertEqual((missing / 'user/pborg.yaml').exists(), name == 'empty-file')
                self.assert_parameter_sources(missing, shipped)
                for log in ('settings-resolved.json',
                            'keys.log', 'messages.log', 'state.log'):
                    self.assertEqual((missing / log).read_bytes(), (shipped / log).read_bytes(), log)

    def test_a_partial_file_is_laid_over_the_shipped_settings(self):
        # #1648: a file with only some settings keeps the shipped values of
        # every other one, so it plays like the shipped file; with
        # borg_profile_base: none it plays its own settings alone.
        shipped, result = self.launch('shipped-full', shipped=True, turns=3000)
        self.assertEqual(result.returncode, 0, result.stderr)
        partial, result = self.launch(
            'partial', b'borg_reborn_core: "borg-rs"\nborg_param_danger_haste_counted_once: 1\n', turns=3000)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertNotIn('is missing', result.stderr)
        self.assert_parameter_sources(partial, shipped, ('danger_haste_counted_once',))
        for log in ('settings-resolved.json', 'keys.log', 'messages.log', 'state.log'):
            self.assertEqual((partial / log).read_bytes(), (shipped / log).read_bytes(), log)
        alone, result = self.launch('alone', b'borg_profile_base: none\nborg_reborn_core: "borg-rs"\n')
        self.assertEqual(result.returncode, 0, result.stderr)
        core = json.loads((alone / 'params-core.json').read_text())
        haste = next(p for p in core if p['name'] == 'danger_haste_counted_once')
        self.assertEqual((haste['value'], haste['origin']), (1, 'default'))
        _, result = self.launch('bad-base', b'borg_profile_base: compiled\n')
        self.assertEqual(result.returncode, 2, result.stderr)
        self.assertIn('borg_profile_base', result.stderr)

    def test_compiled_profile_plays_like_the_shipped_settings(self):
        shipped, result = self.launch('full-profile', shipped=True, turns=3000)
        self.assertEqual(result.returncode, 0, result.stderr)
        compiled, result = self.launch(
            'compiled-profile',
            b'borg_profile_base: none\nborg_reborn_core: "borg-rs"\nborg_scary_list: scary_monsters.txt\n',
            shipped=True, turns=3000,
        )
        self.assertEqual(result.returncode, 0, result.stderr)
        for log in ('settings-resolved.json', 'keys.log', 'messages.log', 'state.log'):
            self.assertEqual((compiled / log).read_bytes(), (shipped / log).read_bytes(), log)
        params = json.loads((compiled / 'params-core.json').read_text())
        self.assertTrue(params)
        self.assertTrue(all(param['origin'] == 'default' for param in params))

    def test_valid_files_keep_their_core_selection(self):
        for core in [0, 1]:
            out, result = self.launch(f'valid-{core}', f'borg_reborn_core: {core}\n'.encode())
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertTrue((out / ('params-core.json' if core else 'params.json')).is_file())
            self.assertFalse(json.loads((out / 'summary.json').read_text())['dead'])

    def test_watcher_preflight_uses_the_yaml_scariness_setting(self):
        user = self.root / 'user'
        user.mkdir()
        (user / 'pborg.yaml').write_text(
            'borg_reborn_core: "borg-rs"\nborg_scary_list: "custom.txt" # edited setting\n')
        argv = ['./angband', '-mborgh']
        argv.extend(f'-d{kind}={self.root / kind}' for kind in ('user', 'save', 'archive', 'panic', 'scores'))
        argv += ['--', '-check-pborg-settings']
        env = {k: v for k, v in os.environ.items() if not k.startswith('BORG_')}
        failed = subprocess.run(argv, cwd=GAME, env=env, text=True, capture_output=True, timeout=5)
        self.assertEqual(failed.returncode, 2, failed.stderr)
        self.assertIn(str(user / 'custom.txt'), failed.stderr)
        (user / 'custom.txt').write_text('')
        ok = subprocess.run(argv, cwd=GAME, env=env, text=True, capture_output=True, timeout=5)
        self.assertEqual(ok.returncode, 0, ok.stderr)

    def test_invalid_utf8_and_unreadable_paths_do_not_select_a_default_arm(self):
        for core in [0, 1]:
            _, result = self.launch(f'invalid-{core}',
                                    f'borg_reborn_core: {core}\n# '.encode() + b'\xff')
            self.assertEqual(result.returncode, 2, result.stderr)
            self.assertIn('pborg.yaml: cannot read configuration', result.stderr)
            self.assertIn('UTF-8', result.stderr)
        _, result = self.launch('directory', directory=True)
        self.assertEqual(result.returncode, 2, result.stderr)
        self.assertIn('pborg.yaml: cannot read configuration', result.stderr)

    def test_environment_precedence_and_parameter_loader_read_policy(self):
        content = b'borg_reborn_core: 1\n# \xff'
        out, result = self.launch('env-original', content, {'BORG_CORE': 'reborn'})
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertTrue((out / 'params.json').is_file())
        _, result = self.launch('env-vendored', content, {
            'BORG_CORE': 'borg-rs', 'BORG_STOPSCARED': 'off', 'BORG_ERRAND': 'none',
        })
        self.assertEqual(result.returncode, 2, result.stderr)
        self.assertIn('pborg.yaml: cannot read configuration', result.stderr)

    def test_a_retired_plan_stops_a_borg_rs_run(self):
        # #1339: the plans were retired; one that would apply stops the run.
        content = b'borg_reborn_core: 1\nborg_plan: errands_plan.txt\n'
        _, result = self.launch('file-plan', content)
        self.assertEqual(result.returncode, 2, result.stderr)
        self.assertIn('pborg.yaml borg_plan: "errands_plan.txt" would select', result.stderr)
        _, result = self.launch('env-plan', b'borg_reborn_core: 1\n', {
            'BORG_CORE': 'borg-rs', 'BORG_ERRANDS_PLAN': 'plan.txt',
        })
        self.assertEqual(result.returncode, 2, result.stderr)
        self.assertIn('BORG_ERRANDS_PLAN: "plan.txt" would select', result.stderr)
        # Review of #1340: an inert variable does not mask an active file line.
        for value in ['', 'none']:
            _, result = self.launch(f'masked-plan-{value or "empty"}', content,
                                    {'BORG_CORE': 'borg-rs', 'BORG_ERRANDS_PLAN': value})
            self.assertEqual(result.returncode, 2, result.stderr)
            self.assertIn('pborg.yaml borg_plan: "errands_plan.txt" would select', result.stderr)
        # The reborn core never read the file's plan line ...
        out, result = self.launch('original-plan', b'borg_reborn_core: 0\nborg_plan: x.txt\n')
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertTrue((out / 'params.json').is_file())
        # ... but an explicit plan in the environment stops it too (review of #1340).
        _, result = self.launch('original-env-plan', b'borg_reborn_core: 0\n',
                                {'BORG_ERRANDS_PLAN': 'plan.txt'})
        self.assertEqual(result.returncode, 2, result.stderr)
        self.assertIn('BORG_ERRANDS_PLAN: "plan.txt" would select', result.stderr)
        out, result = self.launch('original-env-plan-none', b'borg_reborn_core: 0\n',
                                  {'BORG_ERRANDS_PLAN': 'none'})
        self.assertEqual(result.returncode, 0, result.stderr)

    @unittest.skipUnless(os.name == 'posix', 'OS-byte paths require POSIX')
    def test_valid_config_in_a_non_utf8_user_directory(self):
        out, result = self.launch('raw-path', b'borg_reborn_core: 1\n', raw_user=True)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertTrue((out / 'params-core.json').is_file())
