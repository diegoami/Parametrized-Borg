//! Engine-linked probes used by `harness/adoption/v19r`.

use core::ffi::{c_char, CStr};

use crate::borg_cave_view::BORG_VIEW;
use crate::borg_fight_attack::borg_attack;
use crate::borg_flow_kill::observe_kill_diff;
use crate::borg_headers::borg_trait_h::{BI_CURHP, BI_SPEED, BI_STR};
use crate::borg_inventory::{borg_equipment, borg_inventory};
use crate::borg_io::{borg_flush, borg_inkey};
use crate::borg_item::borg_find_all_items;
use crate::borg_magic::borg_cheat_spells;
use crate::borg_messages::borg_parse;
use crate::borg_power::borg_power;
use crate::borg_think_dungeon::borg_think_dungeon;
use crate::borg_trait::borg_notice;
use crate::borg_update::borg_update;
use crate::engine;
use crate::headers::player_h::STAT_MAX;

const BORG_OKAY: u16 = 0x08;
const GOAL_RECOVER: i32 = 9;

#[no_mangle]
extern "C" fn borg_rs_carry_init() -> bool {
    engine::enter(|st| {
        crate::borg_init::borg_init(st);
        !st.init.init_failure
    })
}

#[no_mangle]
extern "C" fn borg_rs_carry_speed() -> i32 {
    engine::enter(|st| {
        borg_equipment(st);
        borg_inventory(st);
        borg_notice(st, true);
        borg_notice(st, true);
        st.borg.tr(BI_SPEED)
    })
}

#[no_mangle]
unsafe extern "C" fn borg_rs_carry_stats(expected: *const [i32; STAT_MAX as usize]) -> bool {
    // The scenario supplies the engine's current effective stats.
    let expected = unsafe { &*expected };
    engine::enter(|st| {
        borg_equipment(st);
        borg_inventory(st);
        borg_notice(st, true);
        let actual: [i32; STAT_MAX as usize] = std::array::from_fn(|i| st.borg.trait_[BI_STR as usize + i]);
        println!("game stats={expected:?}; Borg stats={actual:?}");
        actual == *expected
    })
}

#[no_mangle]
extern "C" fn borg_rs_carry_phase_setup(stuck: bool) {
    engine::enter(|st| {
        st.borg.c = engine::player_grid();
        st.borg.status.active = true;
        st.borg.time.level = st.borg.time.now;
        st.borg.time.town = st.borg.time.now;
        borg_find_all_items(st);
        borg_notice(st, true);
        st.borg.avoidance = st.borg.tr(BI_CURHP) as i16;
        borg_update(st);
        let (width, height) = engine::cave_size();
        for y in 0..height {
            for x in 0..width {
                let grid = st.cave.grid_mut(x, y);
                grid.feat = engine::square_feat(x, y);
                grid.info |= BORG_OKAY;
            }
        }
        st.stairs.less.num = 0;
        st.stairs.more.num = 0;
        st.borg.goal.leaving = false;
        st.borg.goal.fleeing = false;
        st.borg.times_twitch = if stuck { 4 } else { 0 };
    });
}

#[no_mangle]
extern "C" fn borg_rs_carry_phase_decide() -> u32 {
    engine::enter(|st| {
        st.borg.c = engine::player_grid();
        borg_flush(st);
        borg_find_all_items(st);
        borg_notice(st, true);
        st.borg.power = borg_power(st);
        st.borg.avoidance = st.borg.tr(BI_CURHP) as i16;
        let stuck_before = st.borg.times_twitch;
        borg_think_dungeon(st);
        st.borg.time.now += 10;
        u32::from(st.borg.times_twitch.wrapping_sub(stuck_before) == 1)
            | (u32::from(st.borg.goal.leaving) << 1)
    })
}

#[no_mangle]
extern "C" fn borg_rs_carry_next_key() -> u32 {
    engine::enter(|st| borg_inkey(st, true))
}

#[no_mangle]
extern "C" fn borg_rs_carry_crush_attack(x: i32, y: i32) -> bool {
    engine::enter(|st| {
        st.borg.status.active = true;
        st.borg.c = engine::player_grid();
        borg_find_all_items(st);
        borg_notice(st, true);
        st.borg.avoidance = st.borg.tr(BI_CURHP) as i16;
        borg_cheat_spells(st);
        let (width, height) = engine::cave_size();
        for y in 0..height {
            for x in 0..width {
                let grid = st.cave.grid_mut(x, y);
                grid.feat = engine::square_feat(x, y);
                grid.info |= BORG_OKAY | BORG_VIEW;
            }
        }
        if !observe_kill_diff(st, y, x) {
            return false;
        }
        let kill = st.kills.kills[st.cave.grid(x, y).kill as usize];
        println!("tracked HP={}, injury={}", kill.power, kill.injury);
        borg_attack(st, false);
        true
    })
}

#[no_mangle]
extern "C" fn borg_rs_carry_observe(x: i32, y: i32) -> i32 {
    engine::enter(|st| {
        st.borg.c = engine::player_grid();
        borg_find_all_items(st);
        borg_notice(st, true);
        st.borg.avoidance = st.borg.tr(BI_CURHP) as i16;
        borg_update(st);
        for y in 0..engine::cave_size().1 {
            for x in 0..engine::cave_size().0 {
                let grid = st.cave.grid_mut(x, y);
                grid.feat = engine::square_feat(x, y);
                grid.info |= BORG_OKAY;
            }
        }
        i32::from(st.cave.grid(x, y).kill)
    })
}

#[no_mangle]
extern "C" fn borg_rs_carry_remembers(index: i32, passes: u32) -> bool {
    engine::enter(|st| {
        st.borg.c = engine::player_grid();
        st.borg.see_inv = 0;
        borg_notice(st, true);
        for _ in 0..passes {
            st.borg.time.now += 1;
            borg_update(st);
        }
        st.kills.kills[index as usize].r_idx != 0
    })
}

#[no_mangle]
extern "C" fn borg_rs_carry_monster_speed(index: i32, refresh: bool) -> i32 {
    engine::enter(|st| {
        if refresh {
            st.borg.time.now += 1;
            borg_update(st);
        }
        let kill = st.kills.kills[index as usize];
        let danger = crate::borg_danger::borg_danger(st, kill.pos.y, kill.pos.x, 1, true, false);
        let speed = kill.effective_speed();
        println!("tracked speed={speed}, danger at monster={danger}");
        speed
    })
}

#[no_mangle]
extern "C" fn borg_rs_carry_light_setup(beam: bool) {
    borg_rs_carry_phase_setup(false);
    engine::enter(|st| {
        st.borg.time.wizard_light = st.borg.time.now;
        if beam {
            let (width, height) = engine::cave_size();
            for y in 0..height {
                for x in 0..width {
                    let pos = crate::headers::z_type_h::loc { x, y };
                    if engine::distance(st.borg.c, pos) > 1 {
                        st.cave.grid_mut(x, y).feat = 0;
                    }
                }
            }
        }
    });
}

#[no_mangle]
extern "C" fn borg_rs_carry_light_step(beam: bool, update: bool) -> bool {
    engine::enter(|st| {
        if update {
            st.borg.time.now += if beam { 1 } else { 10 };
            borg_update(st);
        }
        borg_flush(st);
        if beam {
            crate::borg_light::borg_light_beam(st, false)
        } else {
            crate::borg_light::borg_check_light_only(st)
        }
    })
}

#[no_mangle]
extern "C" fn borg_rs_carry_light_equip() -> u32 {
    engine::enter(|st| {
        borg_find_all_items(st);
        borg_notice(st, true);
        crate::borg_light::borg_maintain_light(st) as u32
    })
}

#[no_mangle]
extern "C" fn borg_rs_carry_terrain_refresh() {
    engine::enter(|st| {
        st.borg.c = engine::player_grid();
        let (width, height) = engine::cave_size();
        for y in 0..height {
            for x in 0..width {
                st.cave.grid_mut(x, y).feat = engine::square_feat(x, y);
            }
        }
        crate::borg_cave_view::borg_update_view(st);
    });
}

#[no_mangle]
extern "C" fn borg_rs_carry_in_view(x: i32, y: i32, project: bool) -> bool {
    engine::enter(|st| {
        if project {
            let here = st.borg.c;
            crate::borg_projection::borg_projectable(st, here.y, here.x, y, x)
        } else {
            st.cave.grid(x, y).info & BORG_VIEW != 0
        }
    })
}

#[no_mangle]
extern "C" fn borg_rs_carry_danger_here(reset: bool) -> i32 {
    engine::enter(|st| {
        if reset {
            st.danger.wipe = true;
            st.danger.fear_region.iter_mut().for_each(|row| row.fill(0));
        }
        let here = st.borg.c;
        crate::borg_danger::borg_danger(st, here.y, here.x, 1, true, false)
    })
}

#[no_mangle]
extern "C" fn borg_rs_carry_defend() -> bool {
    engine::enter(|st| {
        st.borg.status.anti_summon = true;
        st.borg.time.antisummon = st.borg.time.now;
        st.borg.need_shift_panel = false;
        let here = st.borg.c;
        let danger = crate::borg_danger::borg_danger(st, here.y, here.x, 1, true, false);
        borg_flush(st);
        println!("danger={danger}");
        crate::borg_fight_defend::borg_defend(st, danger)
    })
}

#[no_mangle]
extern "C" fn borg_rs_carry_rest_walk_setup(mode: u32) {
    borg_rs_carry_phase_setup(false);
    engine::enter(|st| {
        let hp = st.borg.tr(BI_CURHP) as u16;
        st.danger.fear_region.iter_mut().for_each(|row| row.fill(0));
        for (x, fear) in st.danger.fear_monsters[12].iter_mut().take(40).enumerate() {
            *fear = match mode {
                1 => hp / 10,
                2 if x <= 30 => hp / 10,
                3 => if x > 30 { hp / 10 } else { hp / 4 + 1 },
                4 => 2,
                _ => 0,
            };
        }
        match mode {
            1 => st.danger.fear_region[1][..3].fill(hp / 20),
            2 => st.danger.fear_region[1][..2].fill(hp / 20),
            3 => st.danger.fear_region[1][3] = hp / 20,
            _ => {}
        }
    });
}

#[no_mangle]
extern "C" fn borg_rs_carry_rest_walk_step() -> bool {
    engine::enter(|st| {
        st.borg.c = engine::player_grid();
        borg_flush(st);
        crate::borg_flow::borg_flow_old(st, GOAL_RECOVER)
            || crate::borg_recover::borg_recover(st)
            || crate::borg_flow_misc::borg_flow_recover(st, 50)
    })
}

#[no_mangle]
extern "C" fn borg_rs_carry_dark_setup(vault: bool, distant: bool, vein: bool) {
    borg_rs_carry_phase_setup(false);
    engine::enter(|st| {
        crate::borg_cave_view::borg_update_view(st);
        st.borg.status.vault = vault;
        if !distant {
            for y in 11..=13 {
                for x in 1..=3 {
                    st.cave.grid_mut(x, y).feat = 0;
                }
            }
        }
        if vein {
            st.flow_misc.track_vein.num = 1;
            st.flow_misc.track_vein.x[0] = 19;
            st.flow_misc.track_vein.y[0] = 11;
        }
    });
}

#[no_mangle]
extern "C" fn borg_rs_carry_dark_step() -> bool {
    use crate::borg_flow::borg_flow_old;
    use crate::borg_flow_dark::borg_flow_dark;
    use crate::borg_flow_misc::{borg_flow_vault, borg_flow_vein};
    const GOAL_TAKE: i32 = 2;
    const GOAL_DARK: i32 = 4;
    const GOAL_VAULT: i32 = 8;

    engine::enter(|st| {
        st.borg.c = engine::player_grid();
        let here = st.borg.c;
        st.cave.grid_mut(here.x, here.y).feat = engine::square_feat(here.x, here.y);
        borg_flush(st);
        borg_flow_old(st, GOAL_TAKE) || borg_flow_vein(st, true, 5)
            || borg_flow_vein(st, false, 10) || borg_flow_old(st, GOAL_DARK)
            || borg_flow_old(st, GOAL_VAULT) || (st.borg.status.vault && borg_flow_vault(st, 35))
            || borg_flow_vein(st, false, 250) || borg_flow_dark(st, true) || borg_flow_dark(st, false)
    })
}

#[no_mangle]
extern "C" fn borg_rs_carry_sale_plan() -> i32 {
    engine::enter(|st| {
        borg_find_all_items(st);
        borg_notice(st, true);
        st.borg.power = borg_power(st);
        st.borg.goal.shop = -1;
        st.borg.goal.ware = -1;
        st.borg.goal.item = -1;
        if crate::borg_store_sell::borg_think_shop_sell_useless(st) {
            i32::from(st.borg.goal.item)
        } else {
            -1
        }
    })
}

#[no_mangle]
extern "C" fn borg_rs_carry_swap_weight_boundary() -> bool {
    use crate::borg_headers::borg_trait_h::{BI_CARRY, BI_WEIGHT};
    use crate::borg_item::{borg_item_weight, inven_wield};

    engine::enter(|st| {
        borg_find_all_items(st);
        borg_notice(st, true);
        let carry = st.borg.tr(BI_CARRY);
        let over = st.borg.tr(BI_WEIGHT) - carry / 2;
        let step = carry / 10;
        let weight = i32::from(borg_item_weight(&st.items.items[inven_wield() as usize]));
        over >= step && (over - weight) / step < over / step
    })
}

#[no_mangle]
extern "C" fn borg_rs_carry_swap() -> i32 {
    engine::enter(|st| {
        if st.trait_swap.weapon_swap == 0 {
            println!("SETUPFAIL no swap weapon");
            return -1;
        }
        st.borg.time.now += 1;
        st.borg.avoidance = 30000;
        let here = st.borg.c;
        let p = crate::borg_danger::borg_danger(st, here.y, here.x, 1, true, false);
        borg_flush(st);
        i32::from(crate::borg_item_wear::borg_backup_swap(st, p))
    })
}

#[no_mangle]
extern "C" fn borg_rs_carry_dive_setup(up: bool) -> bool {
    use crate::headers::list_terrain_h::{FEAT_FLOOR, FEAT_LESS};

    borg_rs_carry_phase_setup(false);
    engine::enter(|st| {
        st.cave.grid_mut(10, 10).feat = FEAT_LESS as u8;
        st.cave.grid_mut(20, 12).feat = FEAT_FLOOR as u8;
        if up {
            let track = &mut st.stairs.less;
            track.num = 1;
            track.x[0] = 10;
            track.y[0] = 10;
        }
        if let Some(reason) = crate::borg_prepared::borg_prepared_c(st, 6) {
            println!("SETUPFAIL not prepared: {:?}", String::from_utf8_lossy(&reason));
            return false;
        }
        st.borg.stair_more = false;
        st.borg.stair_less = false;
        let left = crate::borg_think_dungeon_util::borg_leave_level(st, false);
        !left && st.borg.stair_more
    })
}

#[no_mangle]
extern "C" fn borg_rs_carry_dive_arrive(flee: bool, scary: bool, danger: bool) {
    engine::enter(|st| {
        st.borg.c = engine::player_grid();
        borg_inventory(st);
        borg_notice(st, true);
        st.borg.goal.fleeing = flee;
        st.borg.mon.scary = scary;
        st.borg.avoidance = st.borg.tr(BI_CURHP) as i16;
        if danger {
            borg_update(st);
            let here = st.borg.c;
            let p = crate::borg_danger::borg_danger(st, here.y, here.x, 1, true, false);
            st.borg.avoidance = (p - 1) as i16;
            st.borg.stair_more = true;
        }
        let here = st.borg.c;
        st.cave.grid_mut(here.x, here.y).feat = crate::headers::list_terrain_h::FEAT_MORE as u8;
        borg_flush(st);
        crate::borg_caution::borg_caution(st);
    });
}

#[no_mangle]
extern "C" fn borg_rs_carry_desperate_start(down: bool, danger: bool) {
    use crate::headers::list_terrain_h::{FEAT_LESS, FEAT_MORE};

    borg_rs_carry_phase_setup(false);
    engine::enter(|st| {
        let track = if down { &mut st.stairs.more } else { &mut st.stairs.less };
        track.num = 1;
        track.x[0] = 18;
        track.y[0] = 11;
        st.cave.grid_mut(18, 11).feat = if down { FEAT_MORE } else { FEAT_LESS } as u8;
        st.borg.stair_less = false;
        st.borg.stair_more = false;
        if danger {
            let here = st.borg.c;
            let p = crate::borg_danger::borg_danger(st, here.y, here.x, 1, true, false);
            st.borg.avoidance = (p - 1) as i16;
            borg_flush(st);
            crate::borg_caution::borg_caution(st);
        }
    });
}

#[no_mangle]
extern "C" fn borg_rs_carry_desperate_arrive(danger: bool, later: bool) {
    engine::enter(|st| {
        if danger {
            for index in 1..i32::from(st.kills.nxt) {
                if st.kills.kills[index as usize].r_idx != 0 {
                    crate::borg_flow_kill::borg_delete_kill(st, index);
                }
            }
            st.danger.fear_region.iter_mut().for_each(|row| row.fill(0));
            st.danger.fear_monsters.iter_mut().for_each(|row| row.fill(0));
        }
        st.borg.time.now += if later { 20 } else { 1 };
        st.borg.c = engine::player_grid();
        st.borg.avoidance = st.borg.tr(BI_CURHP) as i16;
        st.borg.goal.type_0 = 0;
        borg_notice(st, true);
        borg_flush(st);
        crate::borg_caution::borg_caution(st);
    });
}

#[no_mangle]
extern "C" fn borg_rs_carry_sight_line(update: bool) -> u32 {
    engine::enter(|st| {
        if update {
            borg_notice(st, true);
            borg_update(st);
        } else {
            crate::borg_cave_view::borg_update_view(st);
            crate::borg_cave_light::borg_update_light(st);
        }
        let here = st.borg.c;
        (1..=9).fold(0, |mask, dx| {
            if st.cave.grid(here.x + dx, here.y).info & crate::borg_cave_light::BORG_LIGHT != 0 {
                mask | (1 << (dx - 1))
            } else {
                mask
            }
        })
    })
}

#[no_mangle]
extern "C" fn borg_rs_carry_explore_frontier(unknown: bool) -> bool {
    engine::enter(|st| {
        let here = st.borg.c;
        let grid = st.cave.grid_mut(here.x + 2, here.y);
        if grid.info & BORG_VIEW == 0 {
            println!("SETUPFAIL frontier is outside the Borg view");
            return false;
        }
        if unknown {
            grid.feat = 0;
        }
        crate::borg_flow_dark::borg_flow_dark_2(st, -1, None)
    })
}

#[no_mangle]
extern "C" fn borg_rs_carry_spell_fail(imagined: bool) -> i32 {
    use crate::borg_headers::borg_magic_h::NETHER_BOLT;

    engine::enter(|st| {
        borg_notice(st, true);
        if imagined {
            let (_, height) = engine::cave_size();
            st.borg.c.y = height + 20;
        }
        let chance = crate::borg_magic::borg_spell_fail_rate(st, NETHER_BOLT);
        st.borg.c = engine::player_grid();
        chance
    })
}

#[no_mangle]
extern "C" fn borg_rs_carry_vein(quartz: bool, capable: bool) -> bool {
    use crate::borg_flow::borg_can_dig;
    use crate::headers::list_terrain_h::{FEAT_MAGMA_K, FEAT_QUARTZ_K};

    borg_rs_carry_phase_setup(false);
    engine::enter(|st| {
        st.core.rand_local = 1000;
        st.borg.times_twitch = 27;
        let track = &mut st.flow_misc.track_vein;
        track.num = 0;
        for (x, y) in [(12, 7), (16, 10)] {
            if x == 12 && !quartz {
                continue;
            }
            let i = track.num as usize;
            track.x[i] = x;
            track.y[i] = y;
            track.num += 1;
            st.cave.grid_mut(x, y).info |= BORG_VIEW;
        }
        if !borg_can_dig(st, true, FEAT_MAGMA_K as u8)
            || borg_can_dig(st, true, FEAT_QUARTZ_K as u8) != capable
        {
            println!("SETUPFAIL staging does not reproduce the required mining skills");
            return false;
        }
        borg_flush(st);
        crate::borg_flow_misc::borg_flow_vein(st, true, 35)
    })
}

#[no_mangle]
unsafe extern "C" fn borg_rs_carry_group_report(
    text: *const c_char,
    race: u32,
    x: i32,
    y: i32,
    want_deaths: i32,
    want_remaining: i32,
) -> bool {
    // The scenario supplies a valid NUL-terminated message from the engine.
    let text = unsafe { CStr::from_ptr(text) }.to_bytes();
    engine::enter(|st| {
        let count = |st: &crate::state::BorgState| {
            st.kills.kills.iter().filter(|kill| u32::from(kill.r_idx) == race).count()
        };
        let before = count(st);
        if before != 3 || text.is_empty() {
            println!("SETUPFAIL tracked={before}, message={text:?}");
            return false;
        }
        let ghost = usize::from(engine::z_info().r_max) - 1;
        let deaths = st.kills.race_death[race as usize];
        let ghosts = st.kills.race_count[ghost];
        st.msgs.num = 0;
        st.msgs.len = 0;
        borg_parse(st, Some(text));
        borg_parse(st, None);
        st.borg.goal.g = crate::headers::z_type_h::loc { x, y };
        st.borg.time.now += 1;
        borg_update(st);
        let deaths = i32::from(st.kills.race_death[race as usize] - deaths);
        let ghosts = st.kills.race_count[ghost] - ghosts;
        let remaining = count(st);
        println!("game said {:?}, deaths={deaths}, ghost={ghosts}, remaining={remaining}",
            String::from_utf8_lossy(text));
        deaths == want_deaths && ghosts == 0 && remaining == want_remaining as usize
    })
}

#[no_mangle]
unsafe extern "C" fn borg_rs_carry_message(text: *const c_char, expected: *const c_char) -> bool {
    // Both strings are live and NUL-terminated for the duration of the probe.
    let text = unsafe { CStr::from_ptr(text) }.to_bytes();
    let expected = unsafe { CStr::from_ptr(expected) }.to_bytes();
    engine::enter(|st| {
        st.msgs.num = 0;
        st.msgs.len = 0;
        borg_parse(st, Some(text));
        borg_parse(st, None);

        let reaction = if st.msgs.num > 0 {
            let end = usize::try_from(st.msgs.len - 1).unwrap();
            &st.msgs.buf[..end]
        } else {
            b""
        };
        println!(
            "game said {:?}, Borg queued {:?}",
            String::from_utf8_lossy(text),
            String::from_utf8_lossy(reaction),
        );
        reaction.starts_with(expected)
    })
}
