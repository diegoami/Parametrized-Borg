"""Stage the shipped PBorg YAML for an engine test."""
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]


def write_pborg_config(user, text=None):
    if text is None:
        text = (ROOT / 'harness/pborg.yaml').read_text(encoding='utf-8')
    (user / 'pborg.yaml').write_bytes(text.encode('utf-8'))


def write_recorded_pborg_config(user, text):
    """Fill omitted settings with the historical defaults used by these archives."""
    # The archived files contain common settings. An explicit common parameter
    # also replaces its compiled class defaults in the original parser.
    recorded = {line.partition(':')[0] for line in text.splitlines()
                if line.startswith('borg_')}
    historical = (ROOT / 'harness/pborg-legacy-defaults.yaml').read_text(encoding='utf-8')
    defaults = []
    for line in historical.splitlines():
        key = line.partition(':')[0]
        if key.startswith('borg_') and key.split('__', 1)[0] not in recorded:
            defaults.append(line)
    defaults.append('borg_profile_base: none')
    write_pborg_config(user, text.rstrip('\n') + '\n' + '\n'.join(defaults) + '\n')
