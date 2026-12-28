#!/usr/bin/env python3
"""borg-core/ is borg-rs's crate vendored at borg-core/PIN (docs/PROVENANCE.md,
docs/SPEC.md §2 amendment). This tool keeps that copy honest and refreshable
(review #227, finding 9).

  scripts/borg-core-vendor.py delta [--repo vendor/borg-rs]
      our changes to borg-rs at the pin, as a patch (paths under borg-core/)
  scripts/borg-core-vendor.py check [--repo vendor/borg-rs]
      borg-core/ is borg-rs at the pin, plus our own files (OURS) and the
      files carrying our hooks (HOOKED); exit 1 otherwise
  scripts/borg-core-vendor.py refresh REV [--repo vendor/borg-rs]
      re-vendor at REV: each file merged three ways (base: borg-rs at the
      pin, theirs: borg-rs at REV, ours: borg-core/), our own files kept,
      PIN written; conflicts are left marked in the file and listed (exit 1)

borg-rs's layout maps onto borg-core/ as MAP says. A refresh goes in its own
PR, with the parity check of docs/HANDOVER.md (BORG_CORE=borg-rs,
against a fresh build of borg-rs at REV).
"""

import argparse
import difflib
import importlib.util
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
CORE = ROOT / 'borg-core'

# borg-rs path (a directory ends in '/') -> path under borg-core/.
MAP = [
    ('borg-rs/', ''),
    ('harness/borg.txt', 'pborg.yaml'),
    ('angband/src/borg/borg-init.c', 'c-reference/borg-init.c'),
    ('angband/src/borg/borg.txt', 'c-reference/borg.txt'),
]
# Donor fixture bridges whose harness lives outside the vendored crate.
DONOR_ONLY = {'src/carry_scenarios.rs'}

# Files of ours only: never in borg-rs.
OURS = {'PIN', 'src/config_file.rs', 'src/params.rs', 'src/core_trace.rs', 'src/attack_preference.rs', 'src/scary_list.rs', 'src/borg_lightless.rs', 'src/borg_town_hunt.rs', 'src/borg_cursed.rs', 'src/borg_fast_fragile.rs', 'src/borg_kit.rs', 'src/borg_lone_target.rs', 'src/borg_unseen_belief.rs', 'src/borg_stair_scum.rs', 'src/borg_trap_way.rs', 'src/borg_level_feeling.rs', 'src/borg_blind.rs', 'src/borg_leash.rs', 'src/borg_poison.rs', 'src/borg_loop.rs', 'src/borg_ranged.rs', 'src/borg_combat_heal.rs', 'src/borg_healing_restock.rs', 'src/borg_town_home.rs', 'src/borg_town_loadout.rs', 'src/borg_town_recall_loadout.rs'}
OURS.add('src/borg_spare_gear.rs')
OURS.update({'src/borg_town_home_budget.rs', 'src/borg_town_gate_reserve.rs'})  # #1435, #1417
OURS.add('src/borg_town_carry.rs')  # #1577
OURS.add('src/borg_town_quiver.rs')  # #1652
OURS.add('src/borg_chest.rs')  # #1726
OURS.add('src/headers/mon_lore_h.rs')  # #1610: monster recall and visibility
OURS.add('src/testdata/1763-ranger-494434901-plans.jsonl')  # #1763: plan records for the first-neutralize test
OURS.add('src/testdata/1763-detect-invisible-first-visits.jsonl')  # #1763: first visits for the first-invisible test
# borg-rs files that carry our changes (marked `borg-reborn-rs (#2xx)`, or
# the package rename and lints table in Cargo.toml).
HOOKED = {
    'src/borg_cave_util.rs',  # #1811: the receiving view/projection paths own rubble visibility
    'src/borg_trait_swap.rs',  # #1315: swap_carry_min_depth; #1320: swap_digger_tunnel
    'src/borg_inventory.rs', 'src/borg_item_val.rs',  # #1109: known Hard Biscuit fallback when Hungry
    'src/borg_item_enchant.rs', 'src/borg_item_decurse.rs',  # #680 neutral policy extraction
    'src/borg_item_wear.rs', 'src/borg_store_buy.rs',  # #1235: torch wear ties use remaining fuel; #1361: wear_digger_keeps_weapon; #1505: wear_ranked_power_check
    'src/borg_item_decurse.rs', 'src/borg_item_analyze.rs',  # #830: can_decurse and borg_object_value_known are shared with the cursed-equipment module; the swap decurse reads a scroll only for an item worth its price
    'src/borg_think_store.rs', 'src/borg_home_power.rs',  # #433 inventory parameters
    'src/borg_reincarnate.rs',  # #447: refresh plan cap after reincarnation; #1664: no carry price from the dead character
    'src/borg_trip.rs',  # #795: trace the live trip preparedness check
    'src/borg_prepared.rs',  # #447: independent plan cap
    'src/borg_headers/borg_h.rs', 'src/borg_town_solve.rs',  # #810: Black Market reserve
    'src/borg_town_usefulness.rs',  # #400/#443: accepted receiving planner item values
    'src/borg_town_capability.rs',  # #380: retain physical Phase Door value
    'src/borg_town_shadow.rs',  # #460: no knowledge-only purchases (effective_params)
    'src/borg_town_dispose.rs',  # #1048: physical Home stock policy facts
    'src/borg_town_utility.rs',  # #451: Remove Hunger disposition test
    'src/borg_town_dump.rs',  # #797: Phase Door stock and first-contact receipts
    'src/borg_town_record.rs',  # #651: plan schema 12 (what a visit bought is not stored)
    'src/state.rs',  # #840: the basic kit's state
    'src/borg_flow_take.rs',  # #732: C's take leashes read from c_leash (parameters)
    'src/borg_magic.rs', 'src/borg_magic_play.rs',  # #694: Fox Form's study rating (magic_fox_form_study_rating)
    'src/borg_trait.rs',  # #451: Remove Hunger scrolls counted beside the rations under the town plan
    'src/borg_town_budget.rs',  # #493: explicit gold reserve in Budget::of
    'src/borg_junk.rs',  # #470: discard Deep Descent on sight; #1361: the remove trial keeps a wielded digger
    'src/borg_item.rs',  # #775: defer uninscribing carried items until normal form
    'src/borg_flow_kill.rs',  # #503: no breeder scary level without an easy escape; melee classes hunt breeders; named scary monsters behind a flag
    'src/borg_flow_stairs.rs',  # #557: no flight down a staircase while rising
    'src/borg_flow_misc.rs',  # #597: the twitch refuses lava
    'src/borg_update.rs',  # #503: door-opened scare behind caution_scary_named_monsters; #929: a miss in view is not a wall; #1664: the depth for the carry price on leaving town; #1706: grids seen now, the remembered terrain
    'src/borg_store_sell.rs',  # #470: historical chooser sells one of each unaware kind
    'src/borg_town_packing.rs',  # #1652: extra quiver allocations at the class's percent (Packing::extra, slots_for_units)
    'src/borg_town_live.rs',  # #507: a planned purchase asks for its copies
    'src/borg.rs',  # #530: scary goals and stand flags. #1213: removed potion-testing state. #1235: remember planned torch radius.
    'src/borg_store_buy.rs',  # #507: types the purchase quantity, logs the copies bought
    'src/borg_object_log.rs',  # #507: a purchase of several copies is one log line
    'src/borg_cave_light.rs',  # #796: level-local dark-entry attempt tracking
    'src/borg_cave.rs',  # #1119: allocate the map in standalone lighting tests; #1706: seen_feat, the terrain the player remembers
    'src/borg_light.rs',  # #685: no detection spell by panel below a level; #884: radius branches, dark frontier and Light Beam read the own light radius; #1235: shortest-burning replacement torch at equal radius
    'src/borg_cave_view.rs',  # #917: passable rubble stops sight behind view_rubble_blocks_sight
    'src/borg_flow_dark.rs',  # #884: flow_dark_2 looks just outside the own light radius
    'src/borg_projection.rs',  # #884: borg_los_light, line of sight through projectable grids only; #929: no wall guess on the Borg's grid; #1706: line of sight on the remembered terrain
    'src/borg_flow.rs',  # #551: a Druid's flight step casts Fox Form first; #1361, #1464: carried_digger_skill restores the teleport readiness
    'build.rs',  # #328: receiving recorder integrity checker path
    'src/headers/option_h.rs',  # #328: receiving upstream player_options ABI
    'src/headers/mod.rs',  # #1610: monster recall and visibility declarations
    'src/borg_fight_perm.rs',  # review of #1584: no Heroism that expires before the next action (#1604)
    'src/borg_town_stock.rs',  # #1589: a light that gives the class no light is not counted (#1604)

    'Cargo.toml', 'src/borg_power.rs', 'src/borg_item_use.rs', 'src/borg_fight_defend.rs', 'src/borg_fight_attack.rs', 'src/borg_caution.rs', 'src/borg_danger.rs', 'src/borg_escape.rs', 'src/borg_recover.rs', 'src/borg_io.rs', 'src/borg_commands.rs', 'src/borg_init.rs', 'src/borg_messages.rs', 'src/borg_think.rs',
    'src/borg_messages_react.rs',  # #1213: remove the unknown-item Recall prompt exception
    'src/borg_headers/borg_fight_attack_h.rs',  # #1507: attack ids 170-175 (Dragon's Breath wand, Dispel Undead scroll)
    'src/borg_log.rs',  # #1303: return cleanly when a map export cannot open a file
    'src/headers/object_h.rs',  # #1773: struct chest_trap without `code` (Angband 57ec343de); borg-rs carries the same at v17
    'src/borg_think_dungeon.rs', 'src/borg_think_dungeon_util.rs', 'src/engine.rs', 'src/lib.rs',
    'src/borg_formulas.rs',  # #1577: a durable try-on leaves out the encumbrance; #1774: v16 brand names read as the x2 trait (with borg_trait.rs)
}


def git(repo, *args, check=True, binary=False):
    r = subprocess.run(['git', '-C', str(repo), *args], capture_output=True, text=not binary)
    if check and r.returncode:
        raise SystemExit(f"borg-core-vendor: git {' '.join(args)}: {r.stderr if not binary else r.stderr.decode()}")
    return r


def donor(repo, rev):
    """{borg-core path: blob id} of borg-rs at rev, through MAP."""
    out = {}
    for src, dst in MAP:
        listing = git(repo, 'ls-tree', '-r', rev, '--', src.rstrip('/')).stdout
        for line in listing.splitlines():
            meta, path = line.split('\t', 1)
            rel = dst + path[len(src):] if src.endswith('/') else dst
            if rel not in DONOR_ONLY:
                out[rel] = meta.split()[2]
    return out


def blob(repo, oid):
    return git(repo, 'cat-file', 'blob', oid, binary=True).stdout


def donor_file(repo, oid, path):
    data = blob(repo, oid)
    if path == 'pborg.yaml':
        script = ROOT / 'harness/pborg-config.py'
        spec = importlib.util.spec_from_file_location('legacy_pborg_config', script)
        converter = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(converter)
        yaml = converter.convert(data.decode('utf-8'))
        return ('\n'.join(line.rstrip() for line in yaml.splitlines()).rstrip() + '\n').encode('utf-8')
    return data


def ours():
    """{borg-core path: bytes} of the working tree's borg-core/."""
    return {str(p.relative_to(CORE)): p.read_bytes() for p in sorted(CORE.rglob('*')) if p.is_file()}


def pin():
    return (CORE / 'PIN').read_text().split()[0]


def delta(repo):
    base, mine = donor(repo, pin()), ours()
    out = []
    for rel in sorted(set(base) | set(mine)):
        old = donor_file(repo, base[rel], rel) if rel in base else None
        new = mine.get(rel)
        if old == new:
            continue
        text = lambda b: [] if b is None else b.decode('utf-8', 'surrogateescape').splitlines(keepends=True)
        out.extend(difflib.unified_diff(text(old), text(new),
                                        '/dev/null' if old is None else f'a/borg-core/{rel}',
                                        '/dev/null' if new is None else f'b/borg-core/{rel}'))
    return ''.join(out)


def check(repo):
    base, mine = donor(repo, pin()), ours()
    problems = []
    for rel in sorted(set(base) | set(mine)):
        if rel in OURS:
            if rel in base:
                problems.append(f'{rel}: declared ours, but borg-rs has it')
            continue
        if rel not in mine:
            problems.append(f'{rel}: in borg-rs at the pin, missing here')
        elif rel not in base:
            problems.append(f'{rel}: not in borg-rs at the pin, and not declared ours')
        elif donor_file(repo, base[rel], rel) != mine[rel] and rel not in HOOKED:
            problems.append(f'{rel}: differs from borg-rs at the pin, and not declared hooked')
    return problems


def refresh(repo, rev):
    rev = git(repo, 'rev-parse', rev + '^{commit}').stdout.strip()
    base, theirs, mine = donor(repo, pin()), donor(repo, rev), ours()
    conflicts = []
    for rel in sorted(set(base) | set(theirs) | set(mine)):
        if rel in OURS:
            continue
        path = CORE / rel
        b = donor_file(repo, base[rel], rel) if rel in base else None
        t = donor_file(repo, theirs[rel], rel) if rel in theirs else None
        o = mine.get(rel)
        if t == b:
            continue  # borg-rs did not change it: ours stands
        if o == b:  # we did not change it: take theirs
            if t is None:
                path.unlink()
            else:
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_bytes(t)
            continue
        if t is None and o is None:
            continue  # both sides removed it (re-review #227, 8)
        if t is None or o is None or b is None:
            conflicts.append(f'{rel}: changed on one side, added or removed on the other')
            continue
        with tempfile.TemporaryDirectory() as tmp:
            fb, ft = Path(tmp) / 'base', Path(tmp) / 'theirs'
            fb.write_bytes(b), ft.write_bytes(t)
            r = subprocess.run(['git', 'merge-file', '-L', 'ours', '-L', 'pin', '-L', rev[:12], str(path), str(fb), str(ft)],
                               capture_output=True)
            if r.returncode:
                conflicts.append(f'{rel}: conflict, marked in the file')
    (CORE / 'PIN').write_text(rev + '\n')
    return conflicts


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument('command', choices=('delta', 'check', 'refresh'))
    ap.add_argument('rev', nargs='?')
    ap.add_argument('--repo', type=Path, default=ROOT / 'vendor/borg-rs')
    a = ap.parse_args(argv)
    if a.command == 'delta':
        sys.stdout.write(delta(a.repo))
        return 0
    if a.command == 'check':
        problems = check(a.repo)
        for p in problems:
            print(f'borg-core-vendor: {p}')
        print(f"borg-core/ against borg-rs {pin()[:12]}: {'ok' if not problems else f'{len(problems)} problems'}")
        return 1 if problems else 0
    if not a.rev:
        ap.error('refresh needs REV')
    conflicts = refresh(a.repo, a.rev)
    for c in conflicts:
        print(f'borg-core-vendor: {c}')
    print(f"borg-core/ re-vendored at {pin()[:12]}: {len(conflicts)} conflicts")
    return 1 if conflicts else 0


if __name__ == '__main__':
    sys.exit(main())
