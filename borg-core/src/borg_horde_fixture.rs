//! Engine-backed regression for the Recall horde predicate (#1693).

use super::*;
use crate::borg_caution::{horde_wait, recall_restricts};
use crate::borg_flow_kill::BorgKill;
use crate::borg_magic::{borg_get_spell_number, BORG_MAGIC_TEST};
use crate::headers::list_mon_spells_h::RSF_MAX;
use crate::headers::list_tvals_h::{TV_SCROLL, TV_STAFF};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug)]
struct Aim {
    at: loc,
    score: i32,
    hits: i32,
    accepted: bool,
}

#[derive(Clone, Debug, Default)]
struct Candidate {
    score: i32,
    hits: i32,
    aims: Vec<Aim>,
    targets: BTreeSet<(usize, i32)>,
}

#[derive(Clone, Default)]
pub(super) struct Probe {
    current: Candidate,
    candidates: BTreeMap<i32, Candidate>,
    pub(super) winner: Option<i32>,
}

impl Probe {
    pub(super) fn record_hit(&mut self, monster: usize, score: i32, attack_type: i32) {
        if score > 0 {
            self.current.targets.insert((monster, attack_type));
        }
    }

    pub(super) fn record_aim(&mut self, at: loc, score: i32, hits: i32, accepted: bool) {
        self.current.aims.push(Aim {
            at,
            score,
            hits,
            accepted,
        });
    }

    pub(super) fn finish_candidate(&mut self, kind: i32, score: i32, hits: i32) {
        self.current.score = score;
        self.current.hits = hits;
        self.candidates
            .insert(kind, std::mem::take(&mut self.current));
    }
}

fn add_monster(st: &mut BorgState, name: &[u8], at: loc, awake: bool, hp: i16) -> usize {
    let race_id = (1..engine::r_max())
        .find(|&i| engine::race_name(i) == name)
        .expect("known monster");
    let race = engine::race(race_id);
    let mut kill = BorgKill {
        r_idx: race_id as u16,
        known: true,
        awake,
        seen: true,
        pos: at,
        speed: race.speed as u8,
        power: hp,
        observed_health: Some((hp, hp)),
        when: st.borg.time.now,
        ..BorgKill::BLANK
    };
    for flag in 1..RSF_MAX {
        if engine::flag_has(&race.spell_flags, flag as i32) {
            kill.spell[usize::from(kill.ranged_attack)] = flag as u8;
            kill.ranged_attack += 1;
        }
    }
    let index = st.kills.nxt as usize;
    st.kills.kills[index] = kill;
    st.kills.nxt += 1;
    st.kills.cnt += 1;
    st.cave.grid_mut(at.x, at.y).kill = index as u8;
    index
}

fn give_item(st: &mut BorgState, tval: u32, sval: i32) {
    let kind_id = (1..engine::k_max())
        .find(|&i| {
            let kind = engine::kind(i);
            kind.tval as u32 == tval && i32::from(kind.sval) == sval
        })
        .expect("known item");
    let item = &mut st.items.items[0];
    item.aware = true;
    item.ident = true;
    item.kind = kind_id as u32;
    item.tval = tval as u8;
    item.sval = sval as u8;
    item.iqty = 1;
    item.pval = 5;
    item.value = engine::kind_cost_of(kind_id);
    st.borg.has[kind_id] = 1;
}

fn learn(st: &mut BorgState, spell: borg_spells) {
    let index = borg_get_spell_number(st, spell);
    assert!(index >= 0, "the current class has the test spell");
    let magic = &mut st.magic.magics[index as usize];
    magic.status = BORG_MAGIC_TEST;
    magic.sfail = 0;
    st.borg.book_idx[magic.book as usize] = 0;
}

pub(crate) fn run(st: &mut BorgState, case: &str) -> ! {
    let center = loc { x: 40, y: 20 };
    crate::borg_cave::borg_init_cave(st);
    st.borg.c = center;
    for y in 7..=33 {
        for x in 27..=53 {
            let square = st.cave.grid_mut(x, y);
            square.feat = FEAT_FLOOR as u8;
            square.info = BORG_OKAY | BORG_VIEW;
        }
    }
    st.kills.kills.fill(BorgKill::BLANK);
    st.kills.nxt = 1;
    st.kills.cnt = 0;
    st.borg.goal = Default::default();
    st.borg.goal.recalling = 10;
    st.borg.mon.scary = false;
    st.borg.avoidance = 50;
    st.danger = Default::default();
    st.borg.has.fill(0);
    st.items.items[..usize::from(engine::z_info().pack_size)].fill(crate::borg_item::blank_item());
    st.borg.book_idx.fill(-1);
    for spell in &mut st.magic.magics {
        spell.status = BORG_MAGIC_TEST - 1;
    }
    for (trait_id, value) in [
        (BI_CDEPTH, 5),
        (BI_CURHP, 100),
        (BI_MAXHP, 100),
        (BI_CURSP, 200),
        (BI_MAXSP, 200),
        (BI_CLEVEL, 50),
        (BI_MAXCLEVEL, 50),
        (BI_DEV, 150),
        (BI_FAIL1, 100),
        (BI_FAIL2, 0),
        (BI_THN, 160),
    ] {
        st.borg.trait_[trait_id as usize] = value;
    }
    let monsters = match case {
        "aim-pairing" => [(3, -1), (3, 1), (-3, 0), (0, -3), (0, 3), (2, -2), (-2, 2)],
        "whirlwind" | "mass-sleep" => [(1, 0), (0, 1), (-2, 0), (0, -2), (3, 0), (0, 3), (3, 1)],
        "second-place" => [(1, 0), (2, 0), (3, 0), (0, 3), (0, -3), (-3, 0), (3, 1)],
        _ => [(2, 0), (3, 0), (3, 1), (0, 2), (-2, 0), (0, -2), (-2, 2)],
    };
    let race: &[u8] = match case {
        "dispel-undead" => b"skeleton kobold",
        "off-horde" => b"giant white mouse",
        "mass-sleep" => b"stone giant",
        _ => b"kobold",
    };
    let mut horde = BTreeSet::new();
    for (dx, dy) in monsters {
        let at = loc {
            x: center.x + dx,
            y: center.y + dy,
        };
        horde.insert(add_monster(
            st,
            race,
            at,
            true,
            if case == "second-place" { 200 } else { 60 },
        ));
    }
    let mut far_target = None;
    let (kind, min_hits, expected_wait) = match case {
        "ball" | "second-place" => {
            give_item(st, TV_WAND, st.item_val.sv_wand_fire_ball);
            if case == "second-place" {
                st.borg.trait_[BI_TODAM as usize] = 300;
                st.borg.trait_[BI_BLOWS as usize] = 8;
            }
            (BF_WAND_FIRE_BALL, 2, false)
        }
        "acid-spray" => {
            learn(st, ACID_SPRAY);
            (BF_SPELL_ACID_SPRAY, 2, false)
        }
        "dragon-breath" => {
            give_item(st, TV_WAND, st.item_val.sv_wand_dragons_breath);
            (BF_WAND_DRAGONS_BREATH_ACID, 2, false)
        }
        "lightning" => {
            learn(st, LIGHTNING_STRIKE);
            (BF_SPELL_LIGHTNING_STRIKE, 2, false)
        }
        "volcanic" => {
            learn(st, VOLCANIC_ERUPTION);
            (BF_SPELL_VOLCANIC_ERUPTION, 2, false)
        }
        "dispel-undead" => {
            give_item(st, TV_SCROLL, st.item_val.sv_scroll_dispel_undead);
            (BF_SCROLL_DISPEL_UNDEAD, 2, false)
        }
        "whirlwind" => {
            learn(st, WHIRLWIND_ATTACK);
            (BF_SPELL_WHIRLWIND_ATTACK, 2, false)
        }
        "mass-sleep" => {
            learn(st, MASS_SLEEP);
            (BF_SPELL_SLEEP_III, 0, true)
        }
        "aim-pairing" => {
            // Four other horde members are awake and nearby, but outside view.
            // Only the two to the east and the isolated one to the west are aims.
            for (dx, dy) in monsters[3..].iter().copied() {
                let grid = st.cave.grid_mut(center.x + dx, center.y + dy);
                grid.info &= !BORG_VIEW;
                grid.kill = 0;
            }
            add_monster(
                st,
                b"ancient black dragon",
                loc { x: 43, y: 20 },
                false,
                1000,
            );
            give_item(st, TV_WAND, st.item_val.sv_wand_fire_ball);
            (BF_WAND_FIRE_BALL, 1, true)
        }
        "off-horde" => {
            far_target = Some(add_monster(st, b"snaga", loc { x: 46, y: 20 }, true, 60));
            give_item(st, TV_STAFF, st.item_val.sv_staff_dispel_evil);
            (BF_STAFF_DISPEL_EVIL, 0, true)
        }
        _ => panic!("unknown Recall horde fixture {case}"),
    };
    assert_ne!(param(Param::caution_recall_horde_wait), 0);
    assert!(st.borg.goal.recalling > 0);
    assert!(tr(st, BI_CDEPTH) >= 2);
    assert!(!recall_restricts(st));
    let radius = param(Param::caution_recall_horde_radius);
    let nearby = st.kills.kills[1..st.kills.nxt as usize]
        .iter()
        .filter(|kill| {
            kill.r_idx != 0 && kill.awake && engine::distance(center, kill.pos) <= radius
        })
        .count();
    assert!(
        nearby as i32 >= param(Param::caution_recall_horde_count),
        "{nearby} nearby"
    );
    st.fight_attack.horde_probe = Some(Probe::default());
    let waits = horde_wait(st);
    let probe = st.fight_attack.horde_probe.take().unwrap();
    let candidate = probe
        .candidates
        .get(&(kind as i32))
        .expect("the named candidate was ranked");
    println!(
        "{case}: winner {:?}, candidate {kind}, score {}, candidate hits {}, aggregate hits {}",
        probe.winner, candidate.score, candidate.hits, st.fight_attack.est_horde_hits
    );
    assert!(candidate.score > 0, "{case}: {candidate:?}");
    assert!(candidate.hits >= min_hits, "{case}: {candidate:?}");
    if expected_wait {
        assert_eq!(candidate.hits, min_hits, "{case}: {candidate:?}");
        assert_eq!(
            st.fight_attack.est_horde_hits, min_hits,
            "{case}: {candidate:?}"
        );
    } else {
        assert!(st.fight_attack.est_horde_hits >= min_hits);
    }
    match case {
        "ball" => assert_eq!(probe.winner, Some(kind as i32)),
        "second-place" => {
            assert_eq!(probe.winner, Some(BF_THRUST as i32));
            let winner = &probe.candidates[&(BF_THRUST as i32)];
            assert!(winner.score > 0 && winner.hits < 2);
        }
        "mass-sleep" => assert!(
            candidate
                .targets
                .iter()
                .filter(|(index, attack_type)| horde.contains(index)
                    && *attack_type == BORG_ATTACK_OLD_SLEEP as i32)
                .count()
                >= 2,
            "{candidate:?}"
        ),
        "aim-pairing" => {
            assert!(
                candidate
                    .aims
                    .iter()
                    .any(|aim| aim.at.x >= 42 && aim.hits >= 2 && aim.score <= 0 && !aim.accepted),
                "{candidate:?}"
            );
            assert!(
                candidate
                    .aims
                    .iter()
                    .any(|aim| aim.at.x <= 39 && aim.hits == 1 && aim.accepted),
                "{candidate:?}"
            );
        }
        "off-horde" => assert!(candidate
            .targets
            .contains(&(far_target.unwrap(), BORG_ATTACK_DISP_EVIL as i32))),
        _ => {}
    }
    assert_eq!(waits, expected_wait, "{case}");
    println!("Recall horde fixture passed: {case}");
    std::process::exit(0);
}
