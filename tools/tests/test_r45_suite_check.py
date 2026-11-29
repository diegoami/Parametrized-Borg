"""The parity suite gate requires a successful receipt for every named cell."""
import importlib.util
import json
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest
from tools.tests.test_shadow_check import valid_flow_row, valid_receiving_row


SCRIPT = Path(__file__).resolve().parents[2] / 'harness/check-r45-suite.py'
spec = importlib.util.spec_from_file_location('r45_suite_check', SCRIPT)
gate = importlib.util.module_from_spec(spec)
spec.loader.exec_module(gate)

CELL = 'full-0-warrior-0'
PIN = '1' * 40


def write_fields(path, **fields):
    path.write_text(''.join(f'{key}={value}\n' for key, value in fields.items()))


class R45SuiteCheckTest(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.root = Path(directory.name)
        self.cell = self.root / CELL
        self.cell.mkdir()
        digest = '2' * 64
        self.manifest = {
            'suite': 'full', 'suite_sha256': gate.SUITES['full'], 'borg_txt_sha256': gate.SHIPPED,
            'build_id_git_rev': PIN, 'build_id_git_dirty': 'no', 'build_id_inputs_dirty': 'no',
            'binary_sha256': digest, 'build_id_binary_sha256': digest, 'binary_sha256_end': digest,
            'build_id_source_sha256': digest, 'checkout_source_sha256': digest,
            f'run_config.{CELL}': f'menu {digest}',
        }
        write_fields(self.root / 'manifest', **self.manifest)
        self.config = {'borg_core': 'borg-rs', 'borg_core_overrides': 'on',
                       'borg_shadow': 'check', 'borg_txt_sha256': digest}
        write_fields(self.cell / 'config.txt', **self.config)
        (self.cell / 'run_exit').write_text('0\n')
        for filename in gate.SHADOW_FILES:
            (self.cell / filename).touch()

    def check(self, mode='check', names=None, pin=PIN):
        return gate.arm_receipt(self.root, mode, 'full', names or {CELL}, pin)

    def test_receipt_accepts_the_pinned_native_without_the_shadow_field(self):
        self.manifest['build_id_git_rev'] = gate.NATIVE
        write_fields(self.root / 'manifest', **self.manifest)
        del self.config['borg_shadow']
        write_fields(self.cell / 'config.txt', **self.config)
        for filename in gate.SHADOW_FILES:
            (self.cell / filename).unlink()
        self.check(mode='off', pin=gate.NATIVE)

    def test_missing_cell_and_missing_shadow_file_fail(self):
        with self.assertRaisesRegex(ValueError, 'missing cells'):
            self.check(names={CELL, 'full-0-warrior-1'})
        (self.cell / 'shadow-stats.jsonl').unlink()
        with self.assertRaisesRegex(ValueError, 'missing shadow-stats.jsonl'):
            self.check()

    def test_failed_cell_wrong_arm_and_changed_config_fail(self):
        (self.cell / 'run_exit').write_text('2\n')
        with self.assertRaisesRegex(ValueError, 'unsuccessful cell'):
            self.check()
        (self.cell / 'run_exit').write_text('0\n')
        with self.assertRaisesRegex(ValueError, 'expected recorded shadow mode switch'):
            self.check(mode='switch')
        self.config['borg_txt_sha256'] = '3' * 64
        write_fields(self.cell / 'config.txt', **self.config)
        with self.assertRaisesRegex(ValueError, 'effective settings hash differs'):
            self.check()

    def test_wrong_source_and_changed_binary_fail(self):
        with self.assertRaisesRegex(ValueError, 'expected build_id_git_rev'):
            self.check(pin='a' * 40)
        self.manifest['binary_sha256_end'] = '3' * 64
        write_fields(self.root / 'manifest', **self.manifest)
        with self.assertRaisesRegex(ValueError, 'binary_sha256_end differs'):
            self.check()

    def make_smoke_arm(self, root, mode, make_shadow_row):
        reference = gate.HARNESS / 'reference' / 'smoke-borg-rs'
        shutil.copytree(reference, root, ignore=shutil.ignore_patterns('REFERENCE'))
        manifest = dict(
            self.manifest, suite='smoke', suite_sha256=gate.SUITES['smoke'],
            build_id_git_rev=gate.NATIVE if mode == 'off' else PIN,
            overrides='none', binary_impl='rust', borg_impl_env='rust',
            impl_check='ok', build_check='ok',
        )
        del manifest[f'run_config.{CELL}']
        config = dict(self.config, flags='menu', borg_shadow=mode)
        for cell in root.iterdir():
            manifest[f'run_config.{cell.name}'] = f"menu {config['borg_txt_sha256']}"
            write_fields(cell / 'config.txt', **config)
            (cell / 'run_exit').write_text('0\n')
            if mode != 'off':
                row = dict(make_shadow_row(), mode=mode)
                (cell / 'shadow-stats.jsonl').write_text(json.dumps(row) + '\n')
                (cell / 'shadow.jsonl').touch()
        write_fields(root / 'manifest', **manifest)
        (root / 'DONE').touch()

    def test_executable_cli_validates_both_readers(self):
        modes = [
            ('R4.5', [], valid_receiving_row),
            ('R5', ['--r5'], valid_flow_row),
        ]
        for milestone, flags, make_shadow_row in modes:
            with self.subTest(milestone=milestone):
                roots = [self.root / milestone / mode for mode in gate.ARMS]
                for root, mode in zip(roots, gate.ARMS, strict=True):
                    self.make_smoke_arm(root, mode, make_shadow_row)
                command = [sys.executable, SCRIPT, '--suite', 'smoke', '--candidate',
                           PIN, *flags, *roots]
                result = subprocess.run(command, capture_output=True, text=True)
                self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
                self.assertIn('check: zero shadow mismatches across 3 cells', result.stdout)
                self.assertIn('switch: zero shadow mismatches across 3 cells', result.stdout)

                reports = {}
                for root, mode in zip(roots[1:], gate.ARMS[1:], strict=True):
                    report = root / f'shadow-coverage-{mode}.json'
                    if not flags:
                        self.assertFalse(report.exists())
                        continue
                    reports[report] = report.read_bytes()
                    content = json.loads(reports[report])
                    self.assertEqual(content['schema'], 'borg-reborn-rs/shadow-gate-report@1')
                    self.assertEqual(content['surface'], 'r5')
                    self.assertEqual(content['expected_mode'], mode)
                    self.assertEqual(content['runs'], 3)
                    points = make_shadow_row()['counts']['stateful_points']
                    self.assertEqual(
                        {name: count for name, count in content['counts']['entry_points'].items()
                         if name.startswith('flow.')},
                        {name: 3 * count for name, count in points.items()
                         if name.startswith('flow.')},
                    )
                if reports:
                    result = subprocess.run(command, capture_output=True, text=True)
                    self.assertEqual(result.returncode, 1)
                    self.assertIn('File exists', result.stderr)
                    for report, previous in reports.items():
                        self.assertEqual(report.read_bytes(), previous)
                        report.unlink()

                (roots[1] / 'smoke-warrior-1' / 'messages.log').write_text('different message\n')
                result = subprocess.run(command, capture_output=True, text=True)
                self.assertEqual(result.returncode, 1)
                self.assertTrue(result.stderr.startswith(f'{milestone} suite gate failed: '))
                self.assertIn(str(gate.HARNESS / 'diff'), result.stderr)

                manifest = roots[0] / 'manifest'
                manifest.unlink()
                result = subprocess.run(command, capture_output=True, text=True)
                self.assertEqual(result.returncode, 1)
                self.assertTrue(result.stderr.startswith(f'{milestone} suite gate failed: '))
                self.assertIn(str(manifest), result.stderr)

    def test_help_describes_both_readers(self):
        result = subprocess.run([sys.executable, SCRIPT, '--help'],
                                check=True, capture_output=True, text=True)
        self.assertIn('--r5', result.stdout)
        self.assertIn('R5 shadow-stats@10', result.stdout)
        self.assertIn('default mode checks historical R4.5 shadow-stats@9', result.stdout)


if __name__ == '__main__':
    unittest.main()
