//! Port of `borg-light.c`: handle light and lighting.
//!
//! Copyright (c) 1997 Ben Harrison, James E. Wilson, Robert A. Koeneke
//! Copyright (c) 2007-9 Andi Sidwell, Chris Carr, Ed Graham, Erik Osheim
//!
//! This work is free software; you can redistribute it and/or modify it
//! under the terms of either:
//!
//! a) the GNU General Public License as published by the Free Software
//!    Foundation, version 2, or
//!
//! b) the "Angband License":
//!    This software may be copied and distributed for educational, research,
//!    and not for profit purposes provided that this copyright and statement
//!    are included in all such copies.  Other copyrights may also apply.

use crate::borg::BorgTime;
use crate::borg_cave::{AUTO_MAX_X, AUTO_MAX_Y};
use crate::borg_cave_light::{engine_distance, engine_light_shape, own_light_radius, BORG_LIGHT};
use crate::borg_cave_util::{borg_cave_floor_bold, borg_cave_floor_grid, borg_panel_hgt, borg_panel_wid};
use crate::borg_inventory::{borg_slot, borg_slot_in_pack};
use crate::borg_io::{borg_keypress, borg_note, borg_note_bytes};
use crate::borg_item::{inven_wield, quiver_start, BorgItem};
use crate::borg_item_use::{
    borg_activate_item, borg_aim_wand, borg_equips_rod, borg_read_scroll, borg_use_staff,
    borg_zap_rod, idle_use_safe,
};
use crate::borg_magic::{borg_get_spell_power, borg_spell, borg_spell_fail, borg_spell_legal_fail, borg_spell_okay_fail};
use crate::borg_messages_react::borg_react;
use crate::borg_projection::known_projectable;
use crate::borg_update::Detect;
use crate::engine;
use crate::params::{value as param, Param};
use crate::borg_headers::borg_magic_h::{
    borg_spells, CALL_LIGHT, CLAIRVOYANCE, CREATE_DARKNESS, DETECTION, DETECT_EVIL, DETECT_LIFE, DETECT_MONSTERS,
    DETECT_STAIRS, FIND_TRAPS_DOORS_STAIRS, FUME_OF_MORDOR, LIGHT_ROOM, OBJECT_DETECTION,
    MAGIC_MISSILE, NETHER_BOLT, PHASE_DOOR, READ_MINDS, SEEK_BATTLE, SENSE_SURROUNDINGS,
    SPEAR_OF_LIGHT, TELEPORT_SELF,
};
use crate::borg_headers::borg_trait_h::{
    BI_CDEPTH, BI_CLASS, BI_CLEVEL, BI_ESP, BI_ISBLIND, BI_ISCONFUSED, BI_ISCUT, BI_ISIMAGE, BI_ISPOISONED,
    BI_CURSP, BI_ISWEAK, BI_LIGHT, BI_MAXCLEVEL,
};
use crate::headers::list_object_flags_h::{OF_BURNS_OUT, OF_LIGHT_2, OF_LIGHT_3, OF_NO_FUEL, OF_STICKY, OF_TAKES_FUEL};
use crate::headers::list_object_modifiers_h::OBJ_MOD_LIGHT;
use crate::headers::list_terrain_h::{FEAT_NONE, FEAT_PASS_RUBBLE};
use crate::headers::list_tvals_h::{TV_FLASK, TV_LIGHT, TV_WAND};
use crate::headers::ui_event_h::keycode_t;
use crate::state::BorgState;
use std::collections::{BTreeMap, BTreeSet};

const CLASS_DRUID: i32 = 2;

/// `CLASS_NECROMANCER` is the only class with `PF_UNLIGHT` in class.txt.
pub(crate) const CLASS_NECROMANCER: i32 = 4;

/// Grid info flag: ignore the game map for this grid (`BORG_IGNORE_MAP`).
const BORG_IGNORE_MAP: u16 = 0x100;

/// The result of `borg_maintain_light` (`enum borg_need`, same values).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
#[allow(clippy::enum_variant_names)] // C's BORG_NO_NEED / BORG_MET_NEED / BORG_UNMET_NEED
pub enum BorgNeed {
    /// `BORG_NO_NEED`
    NoNeed = 0,
    /// `BORG_MET_NEED`
    MetNeed = 1,
    /// `BORG_UNMET_NEED`
    UnmetNeed = 2,
}

/// `borg_timer(t)`: game turns since `t`.
fn borg_timer(st: &BorgState, t: BorgTime) -> BorgTime {
    st.borg.time.now.wrapping_sub(t)
}

/// `!t || borg_timer(t) >= n`: never done, or at least `n` turns ago.
fn due(st: &BorgState, t: BorgTime, n: BorgTime) -> bool {
    t == 0 || borg_timer(st, t) >= n
}

/// `INVEN_LIGHT`: the light source slot.
pub(crate) fn inven_light() -> i32 { light_slot(inven_wield() as usize) as i32 }

/// `all_letters_nohjkl[i]` as a key (a C `char`, sign-extended to
/// `keycode_t`).
fn letter(i: i32) -> keycode_t {
    engine::all_letters_nohjkl(i) as i8 as keycode_t
}

/// A key for a character literal.
fn key(c: u8) -> keycode_t {
    keycode_t::from(c)
}

/// True if one of the four panels around (q_x, q_y) is not yet marked in
/// the given detection array (the four `if (!borg_detect_x[..][..])`
/// tests; all four are read, as in C).
fn undetected(st: &mut BorgState, what: Detect, q_y: i32, q_x: i32) -> bool {
    let a = st.update.detect(what, q_y, q_x);
    let b = st.update.detect(what, q_y, q_x + 1);
    let c = st.update.detect(what, q_y + 1, q_x);
    let d = st.update.detect(what, q_y + 1, q_x + 1);
    !a || !b || !c || !d
}

/// Check to see if the surrounding dungeon should be darkened
/// (`borg_check_dark_only`). This is only done for necromancers.
fn borg_check_dark_only(st: &mut BorgState) -> bool {
    /* Only necromancers like the dark */
    if st.borg.tr(BI_CLASS) != CLASS_NECROMANCER {
        return false;
    }

    /* Don't bother because we only just did it */
    /* necromancers borrow the call light counter for darkness */
    if st.borg.time.call_light != 0 && borg_timer(st, st.borg.time.call_light) < 7 {
        return false;
    }
    let mut floors = 0;

    /* Scan the surrounding 5x5 area for lit tiles. */
    let (cx, cy) = (st.borg.c.x, st.borg.c.y);
    for y in cy - 2..=cy + 2 {
        for x in cx - 2..=cx + 2 {
            /* Bounds check */
            if !engine::square_in_bounds_fully(x, y) {
                continue;
            }

            /* Must be a glowing floor grid */
            if borg_cave_floor_grid(st.cave.grid(x, y)) && engine::square_isglow(x, y) {
                floors += 1;
            }
        }
    }

    /* Don't bother unless there are enough unlit floors */
    /* 11 is the empirical cutoff point for sensible behaviour here */
    if floors < 11 {
        return false;
    }

    if borg_spell_fail(st, CREATE_DARKNESS, 40) {
        borg_note(st, "# Calling Darkness in the dungeon");
        st.borg.time.call_light = st.borg.time.now;
        return true;
    }

    false
}

/// Check to see if the surrounding dungeon should be illuminated, and if
/// it should, do it (`borg_check_light_only`).
///
/// This is when resting to heal.  I don't want him teleporting into a room,
/// resting to heal while there is a dragon sitting in a dark corner waiting
/// to breathe on him.
///
/// Returns true if it did something, false otherwise.
pub fn borg_check_light_only(st: &mut BorgState) -> bool {
    /* Never in town, when blind or when hallucinating */
    if st.borg.tr(BI_CDEPTH) == 0 {
        return false;
    }
    if st.borg.tr(BI_ISBLIND) != 0 || st.borg.tr(BI_ISIMAGE) != 0 {
        return false;
    }

    // borg-reborn-rs (#1273): spend cheap scrolls before mana or the room heuristics.
    if light_scroll_idle_spend() && try_read_light_scroll(st, unglowing_on_panel, |st, sval| {
        !engine::player_is_shapechanged() && borg_read_scroll(st, sval)
    }) {
        borg_note(st, "# Illuminating the dungeon with a scroll");
        borg_react(st, b"SELF:lite", b"SELF:lite");
        st.borg.time.call_light = st.borg.time.now;
        return true;
    }

    /* Use wizard light sometimes */
    if due(st, st.borg.time.wizard_light, 1000)
        && (borg_activate_item(st, st.act.clairvoyance)
            || borg_activate_item(st, st.act.enlightenment)
            || borg_spell_fail(st, FUME_OF_MORDOR, 40)
            || borg_spell_fail(st, CLAIRVOYANCE, 40))
    {
        borg_note(st, "# Wizard lighting the dungeon");
        st.borg.time.wizard_light = st.borg.time.now;
        return true;
    }

    /* necromancers like the dark */
    if st.borg.tr(BI_CLASS) == CLASS_NECROMANCER {
        return borg_check_dark_only(st);
    }

    /* Work out if there's any reason to light */

    /* Don't bother because we only just did it */
    if st.borg.time.call_light != 0 && borg_timer(st, st.borg.time.call_light) < 7 {
        return false;
    }

    let (cx, cy) = (st.borg.c.x, st.borg.c.y);
    // borg-reborn-rs (#884): the radius branches read the Borg's own light
    // radius (BI_LIGHT at cave_light_engine_radius 0, C's test; the
    // engine's BI_LIGHT - 1 at 1, so a torch takes the radius-1 test).
    // BI_LIGHT 1 (a Ring of Light without a light source) is radius 0 at
    // switch 1 and keeps C's corner test; only no light at all (BI_LIGHT 0)
    // takes neither test and calls light, as in C (review of #894).
    let radius = own_light_radius(st);
    let uses_corner_test = radius == 1 || (radius == 0 && st.borg.tr(BI_LIGHT) >= 1);
    if uses_corner_test {
        let mut corners = 0;

        /* Scan diagonal neighbors.
         *
         * 4 corners   3 corners    2 corners    1 corner    0 corners
         * ###         ##.  #..     ##.  #..     .#.         .#.  ... .#.
         * .@.         .@.  .@.     .@.  .@.     .@.         #@#  .@. .@.
         * ###         ###  ###     ##.  #..     ##.         .#.  ... .#.
         *
         * There's actually no way to tell which are rooms and which are
         * corridors from diagonals except 4 (always a corridor) and
         * 0 (always a room).  This is why we only use it for radius 1 light.
         */
        for i in 4..8 {
            /* Get location */
            let x = cx + i32::from(engine::ddx_ddd(i));
            let y = cy + i32::from(engine::ddy_ddd(i));

            /* Bounds check */
            if !engine::square_in_bounds_fully(x, y) {
                continue;
            }

            let ag = st.cave.grid(x, y);

            /* Location must be known */
            if u32::from(ag.feat) == FEAT_NONE {
                corners += 1;
            }

            /* Location must be a wall/door */
            if !borg_cave_floor_grid(ag) {
                corners += 1;
            }
        }

        /* This is quite an arbitrary cutoff */
        if corners > 2 {
            return false;
        }
    } else if radius > 1 {
        let mut floors = 0;

        /* Scan the surrounding 5x5 area for unlit tiles.
         *
         * Radius two light misses out the four corners but otherwise
         * illuminates a 5x5 grid, which is 21 grids illuminated incl player.
         */
        for y in cy - 2..=cy + 2 {
            for x in cx - 2..=cx + 2 {
                /* Bounds check */
                if !engine::square_in_bounds_fully(x, y) {
                    continue;
                }

                let ag = st.cave.grid(x, y);

                /* Must be a floor grid lit by torchlight, not by magic */
                if borg_cave_floor_grid(ag)
                    && (ag.info & BORG_LIGHT) != 0
                    && !engine::square_isglow(x, y)
                {
                    floors += 1;
                }
            }
        }

        /* Don't bother unless there are enough unlit floors */
        /* 11 is the empirical cutoff point for sensible behaviour here */
        if floors < 11 {
            return false;
        }
    }

    // Devices use the donor's immediate dark-floor check. Room spells
    // already check their own, potentially larger, illumination footprint.
    let device_needs_light = cfg!(feature = "vanilla-angband")
        || !uses_corner_test
        || !engine::square_isglow(cx, cy)
        || (0..8).any(|i| {
            let x = cx + i32::from(engine::ddx_ddd(i));
            let y = cy + i32::from(engine::ddy_ddd(i));
            engine::square_in_bounds_fully(x, y)
                && borg_cave_floor_grid(st.cave.grid(x, y))
                && !engine::square_isglow(x, y)
        });
    if (device_needs_light
        && (borg_activate_item(st, st.act.illumination)
            || borg_activate_item(st, st.act.light)
            || borg_zap_rod(st, st.item_val.sv_rod_illumination)
            || borg_use_staff(st, st.item_val.sv_staff_light)
            || (!light_scroll_idle_spend() && borg_read_scroll(st, st.item_val.sv_scroll_light))))
        || cast_room_lighting(
            st, uses_corner_test, param(Param::light_first_cast_require_dark) != 0,
            borg_spell_fail, unglowing_on_panel,
        )
    {
        borg_note(st, "# Illuminating the dungeon");
        borg_react(st, b"SELF:lite", b"SELF:lite");
        st.borg.time.call_light = st.borg.time.now;
        return true;
    }

    false
}

type GridPosition = (i32, i32);

#[derive(Default)]
pub(crate) struct RoomLighting {
    pending: Option<(GridPosition, bool)>,
    dark_after_cast: BTreeMap<GridPosition, BTreeSet<GridPosition>>,
}

impl RoomLighting {
    fn minimum_radius<I: Iterator<Item = GridPosition>>(
        &self,
        from: GridPosition,
        require_nearby_dark_floor: impl FnOnce() -> bool,
        dark_floors: impl FnOnce() -> I,
    ) -> Option<i32> {
        // A confirmed cast leaves a snapshot of the dark floor it did not
        // reach. Newly observed floor can justify trying the room flood again.
        if let Some(previous) = self.dark_after_cast.get(&from) {
            return dark_floors().any(|grid| !previous.contains(&grid)).then_some(0);
        }
        // An unglowing casting square can still be in an unlit room.
        if !require_nearby_dark_floor() {
            return Some(0);
        }
        // #1119: From a glowing square, look for evidence that the spell's
        // LIGHT_WEAK sphere can light more ground, including outside rooms.
        dark_floors().map(|(y, x)| engine_distance(y - from.0, x - from.1)).min()
    }

    pub(crate) fn confirm_message(&mut self, msg: &[u8]) {
        // effect-handler-general.c, effect_handler_LIGHT_AREA.
        if msg == b"You are surrounded by a white light." {
            if let Some((_, confirmed)) = &mut self.pending {
                *confirmed = true;
            }
        }
    }

    fn finish(&mut self, here: GridPosition, dark_floors: impl FnOnce() -> BTreeSet<GridPosition>) {
        if self.pending.take() == Some((here, true)) {
            self.dark_after_cast.insert(here, dark_floors());
        }
    }
}

fn unglowing_on_panel(y: i32, x: i32) -> bool {
    engine::panel_contains(y, x) && !engine::square_isglow(x, y)
}

fn observed_dark_floors<'a>(
    st: &'a BorgState,
    is_unglowing_on_panel: impl Fn(i32, i32) -> bool + 'a,
) -> impl Iterator<Item = GridPosition> + 'a {
    let count = st.view.view_n as usize;
    st.view.view_y[..count].iter().zip(&st.view.view_x[..count]).filter_map(move |(&y, &x)| {
        let (y, x) = (i32::from(y), i32::from(x));
        let grid = st.cave.grid(x, y);
        (u32::from(grid.feat) != FEAT_NONE
            && borg_cave_floor_grid(grid)
            && is_unglowing_on_panel(y, x)).then_some((y, x))
    })
}

pub(crate) fn light_scroll_idle_spend() -> bool {
    param(Param::light_scroll_idle_spend) != 0
}

/// A scroll is cheap enough to light any dark square, including corridors.
fn try_read_light_scroll(
    st: &mut BorgState,
    is_unglowing_on_panel: impl Fn(i32, i32) -> bool,
    read: impl FnOnce(&mut BorgState, i32) -> bool,
) -> bool {
    if st.borg.tr(BI_CDEPTH) == 0 || st.borg.tr(BI_CLASS) == CLASS_NECROMANCER || !idle_use_safe(st) {
        return false;
    }

    let here = (st.borg.c.y, st.borg.c.x);
    if !is_unglowing_on_panel(here.0, here.1)
        || st.light.room_lighting.minimum_radius(
            here,
            || false,
            || observed_dark_floors(st, &is_unglowing_on_panel),
        ).is_none()
    {
        return false;
    }

    if !read(st, st.item_val.sv_scroll_light) {
        return false;
    }
    st.light.room_lighting.pending = Some((here, false));
    true
}

fn cast_room_lighting(
    st: &mut BorgState,
    uses_corner_test: bool,
    require_dark_for_first_cast: bool,
    mut cast: impl FnMut(&mut BorgState, borg_spells, i32) -> bool,
    is_unglowing_on_panel: impl Fn(i32, i32) -> bool,
) -> bool {
    let here = (st.borg.c.y, st.borg.c.x);
    let minimum_radius = if uses_corner_test {
        let Some(radius) = st.light.room_lighting.minimum_radius(
            here,
            || require_dark_for_first_cast && !is_unglowing_on_panel(here.0, here.1),
            || observed_dark_floors(st, &is_unglowing_on_panel),
        ) else {
            return false;
        };
        radius
    } else {
        0
    };
    if !try_room_lighting(minimum_radius, |spell| cast(st, spell, 40)) {
        return false;
    }
    if uses_corner_test {
        st.light.room_lighting.pending = Some((here, false));
    }
    true
}

fn try_room_lighting(minimum_radius: i32, mut cast: impl FnMut(borg_spells) -> bool) -> bool {
    // class.txt, Light Room and Call Light: LIGHT_AREA floods the room
    // (cave-map.c:light_room), and SPHERE:LIGHT_WEAK lights grids up to 2
    // and 1 away respectively (project-feat.c:project_feature_handler_LIGHT_WEAK).
    [(LIGHT_ROOM, 2), (CALL_LIGHT, 1)].into_iter()
        .any(|(spell, radius)| radius >= minimum_radius && cast(spell))
}

/// Resolve the attempt after the map and view have observed the lighting effect.
pub(crate) fn finish_room_lighting(st: &mut BorgState) {
    observe_room_lighting(st, unglowing_on_panel);
}

fn observe_room_lighting(st: &mut BorgState, is_unglowing_on_panel: impl Fn(i32, i32) -> bool) {
    let here = (st.borg.c.y, st.borg.c.x);
    if st.light.room_lighting.pending.is_some() {
        let mut lighting = std::mem::take(&mut st.light.room_lighting);
        lighting.finish(here, || observed_dark_floors(st, is_unglowing_on_panel).collect());
        st.light.room_lighting = lighting;
    }
}

/// The arrival square or the forward sector after a single step. A wait,
/// bump, teleport on the same level or redraw is not an entry.
fn entry_direction(previous: Option<(i32, i32)>, current: (i32, i32)) -> Option<(i32, i32)> {
    let Some((py, px)) = previous else { return Some((0, 0)); };
    let (dy, dx) = (current.0 - py, current.1 - px);
    (dy.abs().max(dx.abs()) == 1).then_some((dy, dx))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum FrontierGrid {
    Floor,
    Unknown,
    Blocked,
}

fn dark_frontier(
    (y, x): (i32, i32), direction: (i32, i32), radius: i32, engine_shape: bool,
    grid: impl Fn(i32, i32) -> FrontierGrid,
) -> bool {
    let (dy, dx) = direction;
    (-1..=1).any(|sy| (-1..=1).any(|sx| {
        if (sy == 0 && sx == 0) || ((dy != 0 || dx != 0) && sy * dy + sx * dx <= 0) {
            return false;
        }
        let lit = lit_steps((sy, sx), radius, engine_shape);
        grid(y + sy * (lit + 1), x + sx * (lit + 1)) == FrontierGrid::Unknown
            && (1..=lit).all(|step| grid(y + sy * step, x + sx * step) == FrontierGrid::Floor)
    }))
}

/// borg-reborn-rs (#884, review of #894): how many steps along the ray
/// `(sy, sx)` are within the light. With the engine's shape, the steps at
/// engine `distance()` <= radius (a diagonal step at radius 2: only the
/// first, since (2,2) is at distance 3); otherwise the radius itself, the
/// shape of C's light (which lights (2,2)).
fn lit_steps((sy, sx): (i32, i32), radius: i32, engine_shape: bool) -> i32 {
    if !engine_shape {
        return radius;
    }
    (1..=radius).take_while(|&k| engine_distance(sy * k, sx * k) <= radius).count() as i32
}

fn entering_unexamined_dark(st: &BorgState) -> bool {
    let (y, x) = (st.borg.c.y, st.borg.c.x);
    let steps = &st.flow.track_step;
    if steps.num == 0 || engine::square_isglow(x, y) {
        return false;
    }
    let previous = (steps.num >= 2).then(|| steps.at(steps.num as usize - 2));
    let Some(direction) = entry_direction(previous, (y, x)) else { return false };
    // The grid just beyond personal light must still be unknown, along a
    // continuous run of known floor. Do not inspect that grid in the engine.
    // borg-reborn-rs (#884): the Borg's own light radius (BI_LIGHT - 1
    // under cave_light_engine_radius 1, so a torch looks at distance 2).
    dark_frontier((y, x), direction, own_light_radius(st).max(1), engine_light_shape(), |y, x| {
        if !engine::square_in_bounds_fully(x, y) {
            FrontierGrid::Blocked
        } else if u32::from(st.cave.grid(x, y).feat) == FEAT_NONE {
            FrontierGrid::Unknown
        } else if borg_cave_floor_bold(st, y, x) {
            FrontierGrid::Floor
        } else {
            FrontierGrid::Blocked
        }
    })
}

fn fits_detection_reserve(sp: i32, cost: i32, reserve: i32) -> bool {
    cost >= 0 && sp - cost >= reserve
}

/// #796: the two broad detectors behind #685's level gate. Detect Evil
/// misses non-evil monsters, and Seek Battle misses fear-immune ones (the
/// floating eye is both). Keep those on the ordinary branch.
fn detect_on_dark_entry(st: &mut BorgState, panel: (i32, i32)) -> bool {
    if param(Param::light_detect_dark_entry) == 0 || st.borg.tr(BI_CDEPTH) == 0
        || st.light.detected_entries.contains(&panel)
        || st.borg.goal.fleeing || st.borg.goal.leaving || !entering_unexamined_dark(st)
    {
        return false;
    }
    let Some(response_cost) = [PHASE_DOOR, TELEPORT_SELF, MAGIC_MISSILE, NETHER_BOLT].into_iter()
        .filter(|&spell| borg_spell_legal_fail(st, spell, 40))
        .map(|spell| borg_get_spell_power(st, spell))
        .min()
    else {
        return false;
    };
    let reserve = param(Param::light_detect_dark_entry_reserve_sp).max(response_cost)
        .max(crate::borg_recover::recovery_sp_floor(st));
    let sp = st.borg.tr(BI_CURSP);
    for (spell, name) in [(DETECT_MONSTERS, "Detect Monsters"), (READ_MINDS, "Read Minds")] {
        let cost = borg_get_spell_power(st, spell);
        if fits_detection_reserve(sp, cost, reserve) && borg_spell_fail(st, spell, 40) {
            st.light.detected_entries.insert(panel);
            borg_note(st, &format!("# Dark entry detection: {name} (SP {sp}, cost {cost}, reserve {reserve})"));
            return true;
        }
    }
    false
}

/// Detect Life scans a rectangle of radius 22 rows by 40 columns (class.txt).
fn life_scan_covers((y, x): (i32, i32), (origin_y, origin_x): (i32, i32)) -> bool {
    (y - origin_y).abs() <= 22 && (x - origin_x).abs() <= 40
}

fn life_scan_due(st: &BorgState) -> bool {
    let c = st.borg.c;
    st.borg.tr(BI_CLASS) == CLASS_DRUID && st.borg.tr(BI_CDEPTH) > 0
        && !st.borg.goal.fleeing && !st.borg.goal.leaving
        && st.light.detect_life_last_attempt.is_none_or(|last| due(st, last, 20))
        && !st.light.detect_life_attempts.iter().any(|&origin| life_scan_covers((c.y, c.x), origin))
}

fn record_life_scan_attempt(st: &mut BorgState) {
    let c = st.borg.c;
    st.light.detect_life_attempts.insert((c.y, c.x));
    st.light.detect_life_last_attempt = Some(st.borg.time.now);
}

/// #1523: an optional living-only scan. The game reports contacts through
/// the map update. The retry guard also applies if the cast fails.
fn detect_life(st: &mut BorgState) -> bool {
    if param(Param::light_detect_life) == 0 || !life_scan_due(st) {
        return false;
    }

    let reserve = crate::borg_recover::recovery_sp_floor(st).max(1);
    let cost = borg_get_spell_power(st, DETECT_LIFE);
    let c = st.borg.c;
    if !fits_detection_reserve(st.borg.tr(BI_CURSP), cost, reserve)
        || crate::borg_danger::borg_danger(st, c.y, c.x, 1, false, true) != 0
        || !borg_spell_fail(st, DETECT_LIFE, 40)
    {
        return false;
    }

    record_life_scan_attempt(st);
    borg_note(st, "# Checking for living monsters.");
    true
}

/// Refuel, call lite, detect traps/doors/walls/evil, etc
/// (`borg_check_light`).
///
/// Note that we refuel whenever our lite starts to get low.
///
/// Note that we detect traps/doors/walls/evil at least once in each
/// panel, as soon as possible after entering a new panel.
///
/// We use the special "SELF" messages to "borg_react()" to delay the
/// processing of DETECTION and "call lite" until we know if it has
/// worked or not.
pub fn borg_check_light(st: &mut BorgState) -> bool {
    /* Never in town when mature (scary guy) */
    if st.borg.tr(BI_MAXCLEVEL) > 10 && st.borg.tr(BI_CDEPTH) == 0 {
        return false;
    }

    /* Never when compromised, save your mana */
    if st.borg.tr(BI_ISBLIND) != 0
        || st.borg.tr(BI_ISCONFUSED) != 0
        || st.borg.tr(BI_ISIMAGE) != 0
        || st.borg.tr(BI_ISPOISONED) != 0
        || st.borg.tr(BI_ISCUT) != 0
        || st.borg.tr(BI_ISWEAK) != 0
    {
        return false;
    }

    /* Extract the panel */
    let q_x = st.core.w_x / borg_panel_wid();
    let q_y = st.core.w_y / borg_panel_hgt();

    /* Determine if we need to detect traps, doors, walls, evil, objects */
    let mut do_trap = undetected(st, Detect::Trap, q_y, q_x);
    let mut do_door = undetected(st, Detect::Door, q_y, q_x);
    let mut do_wall = undetected(st, Detect::Wall, q_y, q_x);
    let mut do_evil = undetected(st, Detect::Evil, q_y, q_x);
    let do_obj = undetected(st, Detect::Obj, q_y, q_x);

    /* Dont bother if I have ESP */
    if st.borg.tr(BI_ESP) != 0 {
        do_evil = false;
    }

    /* Only look for monsters in town, not walls, etc (scary guy) */
    if st.borg.tr(BI_CDEPTH) == 0 {
        do_trap = false;
        do_door = false;
        do_wall = false;
    }

    /*** Do Things ***/
    let t = st.borg.time;

    /* Find traps and doors and evil */
    if (do_trap || do_door || do_evil)
        && (due(st, t.detect_traps, 5) || due(st, t.detect_evil, 5) || due(st, t.detect_doors, 5))
        && st.borg.tr(BI_CDEPTH) != 0
        && (borg_activate_item(st, st.act.detect_all)
            || borg_activate_item(st, st.act.mapping)
            || borg_zap_rod(st, st.item_val.sv_rod_detection)
            || borg_spell_fail(st, SENSE_SURROUNDINGS, 40))
    {
        borg_note(st, "# Checking for traps, doors, and evil.");

        borg_react(st, b"SELF:TDE", b"SELF:TDE");

        st.borg.time.detect_traps = st.borg.time.now;
        st.borg.time.detect_doors = st.borg.time.now;
        st.borg.time.detect_evil = st.borg.time.now;
        st.borg.time.detect_obj = st.borg.time.now;

        return true;
    }

    /* Find evil */
    // borg-reborn-rs (#685): below light_detect_evil_spell_min_level the
    // panel check casts no detection spell. A low-level caster's few SP go
    // to it on every new panel and it then rests for mana; Detect Evil
    // misses the animals that kill it on DL1. 0 = C.
    let detect_spell_ok = st.borg.tr(BI_CLEVEL) >= param(Param::light_detect_evil_spell_min_level);
    if do_evil && due(st, st.borg.time.detect_evil, 20) && if detect_spell_ok {
        borg_spell_fail(st, DETECT_EVIL, 40)
            || borg_spell_fail(st, DETECT_MONSTERS, 40)
            || borg_spell_fail(st, READ_MINDS, 40)
            || borg_spell_fail(st, SEEK_BATTLE, 40)
    } else {
        detect_on_dark_entry(st, (q_y, q_x))
    } {
        borg_note(st, "# Checking for monsters.");

        borg_react(st, b"SELF:evil", b"SELF:evil");

        st.borg.time.detect_evil = st.borg.time.now;

        return true;
    }

    if do_evil && detect_life(st) {
        return true;
    }

    /* Find traps and doors (and stairs) */
    if (do_trap || do_door)
        && (due(st, st.borg.time.detect_traps, 5) || due(st, st.borg.time.detect_doors, 5))
        && st.borg.tr(BI_CDEPTH) != 0
        && (borg_activate_item(st, st.act.detect_all)
            || borg_activate_item(st, st.act.mapping)
            || borg_spell_fail(st, DETECTION, 40)
            || borg_spell_fail(st, FIND_TRAPS_DOORS_STAIRS, 40)
            || borg_spell_fail(st, DETECT_STAIRS, 40))
    {
        borg_note(st, "# Checking for traps, doors & stairs.");

        borg_react(st, b"SELF:both", b"SELF:both");

        st.borg.time.detect_traps = st.borg.time.now;
        st.borg.time.detect_doors = st.borg.time.now;

        return true;
    }

    /* Find traps */
    if do_trap
        && due(st, st.borg.time.detect_traps, 7)
        && st.borg.tr(BI_CDEPTH) != 0
        && (borg_spell_fail(st, DETECTION, 40) || borg_spell_fail(st, FIND_TRAPS_DOORS_STAIRS, 40))
    {
        borg_note(st, "# Checking for traps.");

        borg_react(st, b"SELF:trap", b"SELF:trap");

        st.borg.time.detect_traps = st.borg.time.now;

        return true;
    }

    /* Find doors */
    if do_door
        && due(st, st.borg.time.detect_doors, 9)
        && st.borg.tr(BI_CDEPTH) != 0
        && (borg_activate_item(st, st.act.detect_all)
            || borg_activate_item(st, st.act.mapping)
            || borg_spell_fail(st, DETECTION, 40)
            || borg_spell_fail(st, FIND_TRAPS_DOORS_STAIRS, 40))
    {
        borg_note(st, "# Checking for doors.");

        borg_react(st, b"SELF:door", b"SELF:door");

        st.borg.time.detect_doors = st.borg.time.now;

        return true;
    }

    /* Find walls */
    if do_wall
        && due(st, st.borg.time.detect_walls, 15)
        && st.borg.tr(BI_CDEPTH) != 0
        && (borg_activate_item(st, st.act.mapping)
            || borg_read_scroll(st, st.item_val.sv_scroll_mapping)
            || borg_use_staff(st, st.item_val.sv_staff_mapping)
            || borg_zap_rod(st, st.item_val.sv_rod_mapping)
            || borg_spell(st, SENSE_SURROUNDINGS))
    {
        borg_note(st, "# Checking for walls.");

        borg_react(st, b"SELF:wall", b"SELF:wall");

        st.borg.time.detect_walls = st.borg.time.now;

        /* Clear the BORG_IGNORE_MAP flag:  immediately after detection
         * want to use the map's information rather than what the borg
         * remembers. */
        for y in 0..AUTO_MAX_Y {
            for g in st.cave.row_mut(y) {
                g.info &= !BORG_IGNORE_MAP;
            }
        }
        return true;
    }

    /* Find objects */
    if do_obj
        && due(st, st.borg.time.detect_obj, 20)
        && (borg_activate_item(st, st.act.detect_objects)
            || borg_spell_fail(st, OBJECT_DETECTION, 40))
    {
        borg_note(st, "# Checking for objects.");

        borg_react(st, b"SELF:obj", b"SELF:obj");

        st.borg.time.detect_obj = st.borg.time.now;

        return true;
    }

    /* Do the actual illumination bit */
    borg_check_light_only(st)
}

/// Refuel a lantern (`borg_refuel_lantern`).
fn borg_refuel_lantern(st: &mut BorgState) -> bool {
    let pack_size = i32::from(engine::z_info().pack_size);
    let lantern = st.item_val.sv_light_lantern;

    /* Look for a flask of oil */
    let mut i = borg_slot(st, TV_FLASK as i32, st.item_val.sv_flask_oil);

    /* None available check for lantern */
    if i < 0 {
        /* get first lantern */
        i = (0..pack_size)
            .find(|&k| {
                let item = &st.items.items[k as usize];
                item.iqty != 0 && u32::from(item.tval) == TV_LIGHT && i32::from(item.sval) == lantern
            })
            .unwrap_or(-1);

        if i >= 0 {
            /* loop through lanterns (they should be next to each other) */
            while i < pack_size {
                let item = &st.items.items[i as usize];
                if u32::from(item.tval) != TV_LIGHT || i32::from(item.sval) != lantern {
                    i = -1;
                    break;
                }

                /* if this lantern is "Everburning" skip it, and it better
                 * have some oil left */
                if !engine::flag_has(&item.flags, OF_NO_FUEL as i32) && item.timeout > 0 {
                    break;
                }
                i += 1;
            }

            if i >= pack_size {
                i = -1;
            }
        }
    }

    /* Still none */
    if i < 0 {
        return false;
    }

    /* Cant refuel a torch with oil */
    if i32::from(st.items.items[inven_light() as usize].sval) != lantern {
        return false;
    }

    refuel_with(st, i);
    true
}

fn refuel_with(st: &mut BorgState, i: i32) {
    /* Log the message */
    let item = &st.items.items[i as usize];
    let mut note = b"# Refueling with ".to_vec();
    note.extend(item.desc.iter().take_while(|&&c| c != 0).map(|&c| c as u8));
    note.push(b'.');
    borg_note_bytes(st, &note);

    /* Perform the action */
    borg_keypress(st, key(b'F'));
    borg_keypress(st, letter(i));

    /* Clear "shop" goals */
    st.borg.goal.item = -1;
    st.borg.goal.ware = st.borg.goal.item;
    st.borg.goal.shop = st.borg.goal.ware;
}

/// Index of the light slot given the first equipment slot.
pub(crate) fn light_slot(first: usize) -> usize {
    first + 5
}

#[derive(Debug, PartialEq, Eq)]
enum LightAction {
    Refuel(usize),
    Wear(usize),
}

fn has_flag(item: &BorgItem, flag: u32) -> bool {
    engine::flag_has(&item.flags, flag as i32)
}

fn light_stack_turns(item: &BorgItem) -> i32 {
    if item.cursed || u32::from(item.tval) != TV_LIGHT { return 0; }
    // Angband's object_split copies the light's full timeout to the wielded
    // copy and leaves the other copies at the same timeout (obj-pile.c).
    i32::from(item.timeout.max(0)) * i32::from(item.iqty)
}

/// Fuel available to a character who is currently relying on a lit torch.
pub(crate) fn torch_fuel_turns(st: &BorgState) -> Option<i32> {
    let equipped = &st.items.items[inven_light() as usize];
    if equipped.iqty == 0 || u32::from(equipped.tval) != TV_LIGHT
        || i32::from(equipped.sval) != st.item_val.sv_light_torch || equipped.timeout <= 0
        || has_flag(equipped, OF_NO_FUEL) || engine::player_has(crate::headers::list_player_flags_h::PF_UNLIGHT)
    {
        return None;
    }
    Some(torch_reserve_turns(equipped, &st.items.items[..inven_wield() as usize], light_suit(st)))
}

/// The turns of usable light a worn torch has behind it: its own stack and
/// each carried light the class can use. A Lantern of Shadows adds nothing to
/// a Ranger's reserve (#1589, re-review): its fuel gives the Ranger no light.
fn torch_reserve_turns(equipped: &BorgItem, pack: &[BorgItem], suit: LightSuit) -> i32 {
    light_stack_turns(equipped)
        + pack.iter().filter(|item| counts_for(suit, item)).map(light_stack_turns).sum::<i32>()
}

/// borg-reborn-rs (#1574, review of 30a5f200, P2, 4): fuel available to a character
/// relying on a lit fuelled lantern: what it holds plus the pack's Flasks of Oil, each
/// 7500 turns (`object.txt`, "Flask of Oil", pval:7500). None for any other light.
pub(crate) fn lantern_fuel_turns(st: &BorgState) -> Option<i32> {
    let equipped = &st.items.items[inven_light() as usize];
    if equipped.iqty == 0 || u32::from(equipped.tval) != TV_LIGHT || !has_flag(equipped, OF_TAKES_FUEL)
        || has_flag(equipped, OF_NO_FUEL) || engine::player_has(crate::headers::list_player_flags_h::PF_UNLIGHT)
        // #1589 (re-review): oil does not light a lantern that gives the class no light.
        || !counts_as_light(st, equipped)
    {
        return None;
    }
    let oil = st.item_val.sv_flask_oil;
    let flasks: i32 = st.items.items[..inven_wield() as usize].iter()
        .filter(|it| it.iqty > 0 && u32::from(it.tval) == TV_FLASK && i32::from(it.sval) == oil)
        .map(|it| i32::from(it.iqty)).sum();
    Some(i32::from(equipped.timeout.max(0)) + flasks * FLASK_TURNS)
}

/// What a flask of oil refuels (`object.txt`, "Flask of Oil", pval:7500).
pub(crate) const FLASK_TURNS: i32 = 7500;

/// borg-reborn-rs (#1110): the light goal of a trip: the trip's turns or
/// `town_light_reserve_turns`, whichever is larger, scaled while
/// breadth-first exploration applies (`explore_bfs_light_percent`). The
/// town planner, the torch replenishment, the oil-throw guard and the
/// fuel-junking guard all read this one goal (review of #1113).
pub(crate) fn fuel_goal(st: &BorgState, journey: crate::borg_town_utility::Journey) -> i64 {
    scaled_goal(journey.fuel_goal(i64::from(param(Param::town_light_reserve_turns))),
        crate::borg_flow_dark::bfs_supply_percent(st, true))
}

/// `goal` x `percent` / 100 (100 = the goal itself).
pub(crate) fn scaled_goal(goal: i64, percent: i32) -> i64 {
    goal.saturating_mul(i64::from(percent.max(0))) / 100
}

#[cfg(test)]
mod bfs_fuel_goal_tests {
    use super::scaled_goal;

    #[test]
    fn twenty_thousand_turns_on_hand_fall_short_while_breadth_first_applies() {
        // Review of #1113: a short trip (3,000 turns) under the 20,000-turn
        // reserve. Off, 20,000 turns on hand meet the goal; at the shipped
        // 150 the goal is 30,000, so the replenishment buys torches and the
        // throw and junking guards keep the fuel (all read `fuel_goal`).
        let goal = 3_000_i64.max(20_000);
        let on_hand = 20_000;
        assert!(on_hand >= scaled_goal(goal, 100), "off: no replenishment");
        assert_eq!(scaled_goal(goal, 150), 30_000);
        assert!(on_hand < scaled_goal(goal, 150), "on: two more torches wanted");
        // A long trip past the reserve scales the same way.
        assert_eq!(scaled_goal(40_000_i64.max(20_000), 150), 60_000);
    }
}

/// Keep a usable fuel stack when discarding it would break the configured
/// reserve. Torch-only characters cannot count oil as light.
pub(crate) fn keep_fuel_stack(st: &BorgState, slot: usize) -> bool {
    let reserve = param(Param::town_light_reserve_turns);
    if reserve == 0 || !crate::borg_town_live::active(st) || slot >= inven_wield() as usize {
        return false;
    }
    let equipped = &st.items.items[inven_light() as usize];
    if has_flag(equipped, OF_NO_FUEL) || engine::player_has(crate::headers::list_player_flags_h::PF_UNLIGHT) {
        return false;
    }
    let pack = &st.items.items[..inven_wield() as usize];
    let Some(remaining) = fuel_without(equipped, pack, slot, st.item_val.sv_flask_oil, light_suit(st)) else {
        return false;
    };
    let goal = fuel_goal(st, crate::borg_town_utility::Journey::of(st));
    i64::from(remaining) < goal
}

/// The turns of fuel the kit keeps without the stack in `slot`, or `None` when
/// that stack has none to keep. Oil counts for a worn lantern that gives the
/// class light (#1589, re-review: not for a Lantern of Shadows, whose light a
/// Ranger cannot use), and a carried light the class cannot use counts for
/// nothing.
fn fuel_without(equipped: &BorgItem, pack: &[BorgItem], slot: usize, oil: i32, suit: LightSuit) -> Option<i32> {
    let lantern = has_flag(equipped, OF_TAKES_FUEL) && counts_for(suit, equipped);
    let fuel = |item: &BorgItem| {
        if lantern && !item.cursed && u32::from(item.tval) == TV_FLASK && i32::from(item.sval) == oil {
            i32::from(item.pval.max(0)) * i32::from(item.iqty)
        } else if counts_for(suit, item) {
            light_stack_turns(item)
        } else {
            0
        }
    };
    if fuel(&pack[slot]) == 0 { return None; }
    Some(fuel(equipped) + pack.iter().enumerate()
        .filter(|(index, _)| *index != slot).map(|(_, item)| fuel(item)).sum::<i32>())
}

// borg-reborn-rs (#1235): share the refuel check when choosing a lantern to wear.
fn refillable_lantern(item: &BorgItem) -> bool {
    // cmd-obj.c:1071 (do_cmd_refill); obj-util.c:743 (obj_can_refill).
    item.iqty != 0
        && u32::from(item.tval) == TV_LIGHT
        && has_flag(item, OF_TAKES_FUEL)
        && !has_flag(item, OF_NO_FUEL)
}

fn is_oil_flask(item: &BorgItem, oil: i32) -> bool {
    item.iqty != 0
        && u32::from(item.tval) == TV_FLASK
        && i32::from(item.sval) == oil
        && !has_flag(item, OF_NO_FUEL)
}

fn lantern_fuel_slot(pack: &[BorgItem], oil: i32) -> Option<usize> {
    pack.iter().position(|item| is_oil_flask(item, oil))
        .or_else(|| pack.iter().position(|item| refillable_lantern(item) && item.timeout > 0))
}

fn light_action(
    equipped: &BorgItem, pack: &[BorgItem], oil: i32, radius: i32, partial_first: Option<i16>, suit: LightSuit,
) -> Option<LightAction> {
    let fuel_slot = lantern_fuel_slot(pack, oil);
    // #1589 (review): oil and a turn spent on a lantern that gives no light.
    if refillable_lantern(equipped) && equipped.timeout == 0 && suit.serves(equipped) {
        if let Some(slot) = fuel_slot {
            return Some(LightAction::Refuel(slot));
        }
    }

    if has_flag(equipped, OF_STICKY) {
        return None;
    }

    let current = if equipped.iqty != 0 && light_powered(equipped) {
        light_contribution(equipped)
    } else {
        0
    };
    best_light(pack, radius - current, |item| {
        light_powered(item) || (refillable_lantern(item) && fuel_slot.is_some())
    }, partial_first, suit)
    .map(LightAction::Wear)
}

fn light_powered(item: &BorgItem) -> bool {
    item.timeout > 0 || has_flag(item, OF_NO_FUEL)
}

/// The point at which dungeon light recovery treats a light as running out.
pub(crate) fn light_running_out(item: &BorgItem) -> bool {
    item.iqty != 0 && item.timeout <= 3 && !has_flag(item, OF_NO_FUEL)
}

// Innate radius plus the light modifier (player-calcs.c:calc_light).
pub(crate) fn light_contribution(item: &BorgItem) -> i32 {
    let innate = if has_flag(item, OF_LIGHT_2) {
        2
    } else if has_flag(item, OF_LIGHT_3) {
        3
    } else {
        0
    };
    innate + i32::from(item.modifiers[OBJ_MOD_LIGHT as usize])
}

/// borg-reborn-rs (#1589): which lights the character's kit can use, with
/// `light_class_vision`. Every class but the Necromancer needs light: `Lit`
/// serves only a light that gives some, so a Lantern of Shadows (`LIGHT_3`
/// with `LIGHT[-4]`, lib/gamedata/ego_item.txt:136-143) is neither a
/// replacement nor a backup. The Necromancer (`PF_UNLIGHT`) sees by unlight
/// while the kit's light is at most 1, as far as `2 + level / 6 - cur_light`
/// (cave-view.c:update_view_one, 771-779), so `Unlit` serves only a light
/// that lowers it: the same lantern, and no plain one. `Any` is the earlier
/// play: every light with a radius.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LightSuit {
    Any,
    Lit,
    Unlit,
}

pub(crate) fn light_suit(st: &BorgState) -> LightSuit {
    if param(Param::light_class_vision) == 0 {
        LightSuit::Any
    } else if st.borg.tr(BI_CLASS) == CLASS_NECROMANCER {
        LightSuit::Unlit
    } else {
        LightSuit::Lit
    }
}

impl LightSuit {
    /// The light is of the kind this kit uses, whatever its fuel.
    pub(crate) fn serves(self, item: &BorgItem) -> bool {
        match self {
            LightSuit::Any => true,
            LightSuit::Lit => light_contribution(item) > 0,
            LightSuit::Unlit => unlight_adjusted(item, true) < 0,
        }
    }
}

/// `light_contribution` as `calc_light` counts it for the class: an Unlight
/// class's positive `LIGHT` modifier gives one less (player-calcs.c:1631-1634).
fn unlight_adjusted(item: &BorgItem, unlight: bool) -> i32 {
    light_contribution(item) - i32::from(unlight && item.modifiers[OBJ_MOD_LIGHT as usize] > 0)
}

/// What one worn item adds to the engine's `cur_light`
/// (player-calcs.c:calc_light, 1615-1644): a light with no fuel adds nothing.
pub(crate) fn engine_light(item: &BorgItem, unlight: bool) -> i32 {
    if item.iqty == 0 || u32::from(item.tval) == TV_LIGHT && !has_flag(item, OF_NO_FUEL) && item.timeout == 0 {
        return 0;
    }
    unlight_adjusted(item, unlight)
}

/// The engine's `cur_light` for worn equipment.
pub(crate) fn kit_light(equipment: &[BorgItem], unlight: bool) -> i32 {
    equipment.iter().map(|item| engine_light(item, unlight)).sum()
}

/// borg-reborn-rs (#1589): `BI_LIGHT` for the Necromancer's power term.
/// `borg_notice` floors the trait at 1 ("count them as having light if they
/// have none"), which hides the negative light of a Lantern of Shadows; with
/// `light_class_vision` the engine's `cur_light` of the worn kit stands in
/// while the trait is at most 1, so the wear, shop and Home rankings
/// (`borg_power_equipment`) see the larger unlight sight.
pub(crate) fn necromancer_light(st: &BorgState) -> i32 {
    let light = st.borg.tr(BI_LIGHT);
    if param(Param::light_class_vision) == 0 || light > 1 {
        return light;
    }
    kit_light(&st.items.items[inven_wield() as usize..quiver_start() as usize], true).min(light)
}

fn permanent_light(item: &BorgItem) -> bool {
    item.iqty > 0 && u32::from(item.tval) == TV_LIGHT && !item.cursed
        && !item.curses.contains(&true) && has_flag(item, OF_NO_FUEL) && light_contribution(item) > 0
}

fn covers_spare_light(permanent: &BorgItem, spare: &BorgItem) -> bool {
    if light_contribution(permanent) < light_contribution(spare)
        || spare.activ_idx != 0 && permanent.activ_idx != spare.activ_idx { return false; }
    let mut spare = *spare;
    // The radius was compared explicitly. Refill and burnout mechanics
    // do not add benefits beyond what a permanent light provides.
    for flag in [OF_LIGHT_2, OF_LIGHT_3, OF_BURNS_OUT, OF_TAKES_FUEL, OF_NO_FUEL] {
        let bit = (flag as i32 - engine::FLAG_START) as usize;
        spare.flags[bit / 8] &= !(1 << (bit % 8));
    }
    spare.modifiers[OBJ_MOD_LIGHT as usize] = 0;
    crate::borg_spare_gear::known_properties_cover(permanent, &spare)
}

/// The empty lantern shell to release, with `light_spare_lanterns` on. It
/// does not depend on the ranked gear cleanup: `surplus_light`'s other half
/// needs `town_gear_home_backups` and `junk_gear_alternatives`, this does not.
pub(crate) fn lantern_shell_slot(st: &BorgState) -> Option<usize> {
    if param(Param::light_spare_lanterns) == 0 { return None; }
    empty_lantern_shell(&st.items.items[inven_light() as usize], &st.items.items[..inven_wield() as usize])
}

/// borg-reborn-rs (#1546): the plain partly used torch to drop, with
/// `light_drop_partial_torches` on. Like `lantern_shell_slot`, it does not
/// depend on the ranked gear cleanup.
pub(crate) fn partial_torch_drop_slot(st: &BorgState) -> Option<usize> {
    partial_torch_drop_slots(st).first().copied()
}

/// Every partly used torch `partial_torch_drop_slot` could name, shortest
/// first (re-review of #1552: a pack-room scan off clear floor skips them all).
pub(crate) fn partial_torch_drop_slots(st: &BorgState) -> Vec<usize> {
    if param(Param::light_drop_partial_torches) == 0
        || engine::player_has(crate::headers::list_player_flags_h::PF_UNLIGHT)
    {
        return Vec::new();
    }
    let v = &st.item_val;
    if v.fuel_torch <= 0 { return Vec::new(); }
    droppable_partial_torches(
        &st.items.items[inven_light() as usize],
        &st.items.items[..inven_wield() as usize],
        v.sv_light_torch,
        v.sv_flask_oil,
        v.fuel_torch,
        i64::from(v.fuel_lamp),
        fuel_goal(st, crate::borg_town_utility::Journey::of(st)),
        light_suit(st),
    )
}

/// A plain partly used torch: clean, below a new torch's fuel, known, not an
/// artifact or ego, no inscription or unknown rune ({..}).
fn plain_partial_torch(item: &BorgItem, torch: i32, full: i16) -> bool {
    partial_torch(item, torch, full)
        && item.aware
        && !item.needs_ident
        && item.art_idx == 0
        && item.ego_idx == 0
        && !item.desc.contains(&(b'{' as core::ffi::c_char))
}

/// The worn light is better than `spare`: clean, lit and not running out,
/// and brighter (a Torch or Lantern of Brightness), or a lantern or a
/// permanent light at least as bright.
fn better_than_torch(worn: &BorgItem, spare: &BorgItem, torch: i32) -> bool {
    worn.iqty != 0 && u32::from(worn.tval) == TV_LIGHT && !worn.cursed && !worn.curses.contains(&true)
        && light_powered(worn) && !light_running_out(worn)
        && (light_contribution(worn) > light_contribution(spare)
            || i32::from(worn.sval) != torch && light_contribution(worn) >= light_contribution(spare))
}

/// The pack slot of the shortest plain partly used torch
/// (`plain_partial_torch`) while a better light is worn (`better_than_torch`).
/// Each takes a pack slot of its own: a copy split off a stack keeps its own
/// timeout (obj-pile.c:object_stackable). It goes only while the light left
/// still meets the trip's light goal (`fuel_goal`): a permanent light always
/// does; a lantern counts its fuel, its spare lanterns and oil
/// (`lantern_fuel_on_hand`) and the other torches; a brighter torch counts
/// its own fuel and the other torches (#1263: a lantern with no oil keeps
/// its backup torches).
///
/// All the eligible slots, shortest first; each is eligible on its own (the
/// goal is checked without that one torch), and the first is the one to drop.
fn droppable_partial_torches(
    worn: &BorgItem, pack: &[BorgItem], torch: i32, oil: i32, full: i16, capacity: i64, goal: i64,
    suit: LightSuit,
) -> Vec<usize> {
    let turns = |item: &BorgItem| if clean_torch(item, torch) { i64::from(light_stack_turns(item)) } else { 0 };
    let torches = pack.iter().map(turns).sum::<i64>();
    let worn_turns = if has_flag(worn, OF_NO_FUEL) {
        None
    } else {
        Some(lantern_fuel_on_hand(worn, pack, oil, capacity, suit).unwrap_or_else(|| turns(worn)))
    };
    let mut slots: Vec<usize> = pack.iter().enumerate()
        .filter(|&(_, item)| {
            plain_partial_torch(item, torch, full)
                && better_than_torch(worn, item, torch)
                && worn_turns.is_none_or(|own| own + torches - turns(item) >= goal)
        })
        .map(|(slot, _)| slot)
        .collect();
    slots.sort_by_key(|&slot| (pack[slot].timeout, slot));
    slots
}

/// borg-reborn-rs (#1540): a light source whose only properties are the ones
/// a light has: the radius (`LIGHT_2`, `LIGHT_3`, the `LIGHT` modifier of a
/// Lantern of Brightness), its fuel rules and nothing else. It is known (every
/// rune learned, no inscription), clean, not an artifact and has no
/// activation, resistance, brand, slay, other modifier or other flag.
/// obj-properties.h gives a torch `BURNS_OUT | LIGHT_2` and a lantern
/// `TAKES_FUEL | LIGHT_3`; `EASY_KNOW` and `IGNORE_FIRE` are kind and element
/// flags, not in `flags`. An Unlight character (the Necromancer) has no use
/// for such a light, whatever its radius (`unlight_dead_weight`).
pub(crate) fn light_only_light(item: &BorgItem) -> bool {
    if item.iqty == 0 || u32::from(item.tval) != TV_LIGHT || !item.aware || !item.ident
        || item.needs_ident || item.cursed || item.curses.contains(&true) || item.art_idx != 0
        || item.activ_idx != 0 || item.desc.contains(&(b'{' as core::ffi::c_char))
        || item.to_a != 0 || item.to_h != 0 || item.to_d != 0
    {
        return false;
    }
    let mut flags = item.flags;
    for flag in [OF_LIGHT_2, OF_LIGHT_3, OF_TAKES_FUEL, OF_BURNS_OUT, OF_NO_FUEL] {
        let bit = (flag as i32 - engine::FLAG_START) as usize;
        flags[bit / 8] &= !(1 << (bit % 8));
    }
    flags.iter().all(|&byte| byte == 0)
        && item.modifiers.iter().enumerate().all(|(index, &m)| m == 0 || index == OBJ_MOD_LIGHT as usize)
        && item.el_info.iter().all(|element| element.res_level == 0)
        && !item.brands.contains(&true)
        && item.slays.iter().all(|&slay| slay == 0)
}

/// borg-reborn-rs (#1540): the Necromancer (the only `PF_UNLIGHT` class)
/// sees by unlight and casts its spells in the dark; a lit slot ends both, and
/// `borg_notice` already discounts a radius-1 light. A light that offers
/// nothing but light (`light_only_light`) is dead weight in its pack: 5 lb and
/// a slot for the length of the game (#1540: a Lantern of Brightness, ~795,000
/// game ticks). Under `town_refused_kind_policy`, beside the Unlight kinds of
/// #1375 (Wooden Torch, Scroll of Light), which keep their own path; the
/// junk, town and Home routines ask it.
pub(crate) fn unlight_dead_weight(st: &BorgState, item: &BorgItem) -> bool {
    param(Param::town_refused_kind_policy) != 0
        && st.borg.tr(BI_CLASS) == CLASS_NECROMANCER
        && light_only_light(item)
        // A Wooden Torch is already the policy's refused kind: the shop buys
        // it (`# Selling Wooden Torches`), where this rule would drop it.
        && !crate::borg_town_capability::refused_kind(st, u32::from(item.tval), i32::from(item.sval))
}

/// borg-reborn-rs (#1589): a known, clean light a class that needs light
/// cannot use as light (`LightSuit::Lit`): a Lantern of Shadows adds stealth
/// and light resistance, but its `LIGHT[-4]` cancels the lantern's +3, so it is
/// no replacement and no backup. Artifacts, cursed or inscribed pieces and
/// pieces with unknown runes keep their own paths.
pub(crate) fn unsuitable_light(st: &BorgState, item: &BorgItem) -> bool {
    unsuitable_for(light_suit(st), item)
}

fn unsuitable_for(suit: LightSuit, item: &BorgItem) -> bool {
    suit == LightSuit::Lit
        && item.iqty != 0 && u32::from(item.tval) == TV_LIGHT && item.aware && !item.needs_ident
        && !item.cursed && !item.curses.contains(&true) && item.art_idx == 0
        && !item.desc.contains(&(b'{' as core::ffi::c_char))
        && !LightSuit::Lit.serves(item)
}

/// borg-reborn-rs (#1589, review): whether a light is a light source for the
/// town's counting: the carried lights, the urgent Light need and the light
/// reserve. A lit class does not count a light that gives it no light (a
/// Lantern of Shadows), so the Borg neither skips the urgent purchase for one
/// nor buys one to meet it. An Unlight class and `light_class_vision` 0 count
/// every light, as before.
pub(crate) fn counts_as_light(st: &BorgState, item: &BorgItem) -> bool {
    counts_for(light_suit(st), item)
}

fn counts_for(suit: LightSuit, item: &BorgItem) -> bool {
    suit != LightSuit::Lit || LightSuit::Lit.serves(item)
}

/// A light the character has no use for: a light-only one for an Unlight
/// class (`unlight_dead_weight`, #1540), or one that gives a lit class no
/// light (`unsuitable_light`, #1589). The junk, town and Home routines ask it.
pub(crate) fn useless_light(st: &BorgState, item: &BorgItem) -> bool {
    unlight_dead_weight(st, item) || unsuitable_light(st, item)
}

pub(crate) fn surplus_light(st: &BorgState) -> Option<usize> {
    let worn = &st.items.items[inven_light() as usize];
    let pack = &st.items.items[..inven_wield() as usize];
    if let Some(slot) = pack.iter().position(|item| useless_light(st, item)) { return Some(slot); }
    if let Some(slot) = lantern_shell_slot(st) { return Some(slot); }
    if let Some(slot) = partial_torch_drop_slot(st) { return Some(slot); }
    if !crate::borg_town_live::gear_home_backups() { return None; }
    if !permanent_light(worn) { return None; }
    pack.iter().position(|item| {
        if item.iqty == 0 || u32::from(item.tval) != TV_LIGHT || !item.aware || item.needs_ident
            || item.cursed || item.curses.contains(&true) || item.art_idx != 0
            || item.desc.contains(&(b'{' as core::ffi::c_char))
        { return false; }
        // #1307: the ranked gear plan owns permanent lights, so both
        // routines keep the same backup.
        if has_flag(item, OF_NO_FUEL) {
            return false;
        }
        covers_spare_light(worn, item)
            || pack.iter().any(|light| permanent_light(light) && covers_spare_light(light, item))
    })
}

/// borg-reborn-rs (#1413): the empty shell a refuel from a lantern stack
/// leaves behind. `refill_lamp` splits one copy off the donor stack and sets
/// its fuel to 0 (cmd-obj.c:1008), and no other cleanup releases a fuelled
/// light, so the shell stayed in the pack for tens of thousands of turns.
/// It is plain: known, clean, not an artifact or ego, no brighter than the
/// worn lantern and carrying no inscription or unknown rune ({..}).
fn plain_lantern_shell(item: &BorgItem, worn: &BorgItem) -> bool {
    refillable_lantern(item)
        && item.timeout == 0
        && item.aware
        && !item.needs_ident
        && !item.cursed
        && !item.curses.contains(&true)
        && item.art_idx == 0
        && item.ego_idx == 0
        && !item.desc.contains(&(b'{' as core::ffi::c_char))
        && light_contribution(item) <= light_contribution(worn)
}

/// The pack slot of a plain empty lantern while a clean lantern with fuel is
/// worn: the shell adds no fuel and no light the worn lantern lacks, and
/// refuelling the worn lantern beats refuelling the shell, so nothing makes it
/// a backup. A worn lantern that is empty, cursed or not a refillable lantern
/// keeps every shell (#1413).
pub(crate) fn empty_lantern_shell(worn: &BorgItem, pack: &[BorgItem]) -> Option<usize> {
    if !refillable_lantern(worn) || worn.timeout <= 0 || worn.cursed || worn.curses.contains(&true) {
        return None;
    }
    pack.iter().position(|item| plain_lantern_shell(item, worn))
}

/// The turns a worn lantern can still burn from what is carried: its own
/// fuel plus what each clean refillable lantern copy and each clean Flask of
/// Oil adds when it is poured in. The Borg refuels below `REFUEL_BELOW`, and
/// the engine caps the lamp at `capacity` and empties the donor whatever
/// overflowed (cmd-obj.c:1008, `refill_lamp`), so a copy adds at most
/// `capacity` less the turns left at that moment (#1413, review).
/// A carried lantern the cleanup will discard (`unsuitable_for`: a Lantern of
/// Shadows for a lit class) pours in nothing, so the pickup and torch-drop
/// reserves agree with `surplus_light` (#1589, re-review).
/// `None` when the worn light is not a clean, refillable lantern.
fn lantern_fuel_on_hand(worn: &BorgItem, pack: &[BorgItem], oil: i32, capacity: i64, suit: LightSuit) -> Option<i64> {
    if !refillable_lantern(worn) || worn.cursed || worn.curses.contains(&true) { return None; }
    let room = (capacity - i64::from(REFUEL_BELOW - 1)).max(0);
    let spare = |item: &BorgItem| -> i64 {
        let copy = if item.cursed || item.curses.contains(&true) || unsuitable_for(suit, item) { 0 }
            else if refillable_lantern(item) { i64::from(item.timeout.max(0)) }
            else if is_oil_flask(item, oil) { i64::from(item.pval.max(0)) }
            else { 0 };
        copy.min(room) * i64::from(item.iqty)
    };
    Some(i64::from(worn.timeout.max(0)) + pack.iter().map(spare).sum::<i64>())
}

/// A floor lantern is not worth the walk when the carried fuel already meets
/// the trip's light goal (`fuel_goal`, #1413). Below the goal the walk
/// stays, so a character that needs the fuel still takes it; the engine's
/// `pickup_always` still takes a lantern stepped on. The floor object's
/// runes are not read (fair information): an ego or Everburning lantern looks
/// like any other until picked up.
pub(crate) fn skip_floor_lantern(st: &BorgState, kidx: usize) -> bool {
    if param(Param::light_spare_lanterns) == 0 || kidx == 0 { return false; }
    let kind = engine::kind(kidx);
    if kind.tval as u32 != TV_LIGHT || i32::from(kind.sval) != st.item_val.sv_light_lantern {
        return false;
    }
    let worn = &st.items.items[inven_light() as usize];
    let pack = &st.items.items[..inven_wield() as usize];
    skips_floor_lantern(
        light_suit(st), worn, pack, st.item_val.sv_flask_oil, i64::from(engine::z_info().fuel_lamp),
        fuel_goal(st, crate::borg_town_utility::Journey::of(st)),
    )
}

/// The carried fuel meets `goal`, for a worn lantern that gives the class
/// light: oil poured into a Lantern of Shadows lights a Ranger nothing, so a
/// working floor lantern stays worth the walk (#1589, re-review).
fn skips_floor_lantern(suit: LightSuit, worn: &BorgItem, pack: &[BorgItem], oil: i32, capacity: i64, goal: i64) -> bool {
    counts_for(suit, worn) && lantern_fuel_on_hand(worn, pack, oil, capacity, suit).is_some_and(|fuel| fuel >= goal)
}

/// borg-reborn-rs (#1235): a clean torch that will be consumed when its fuel runs out.
/// See engine/angband/src/player-util.c:719 (player_update_light).
pub(crate) fn burning_torch(item: &BorgItem) -> bool {
    item.iqty != 0
        && u32::from(item.tval) == TV_LIGHT
        && !item.cursed
        && item.timeout > 0
        && has_flag(item, OF_BURNS_OUT)
        && !has_flag(item, OF_NO_FUEL)
}

pub(crate) fn shorter_torch(candidate: &BorgItem, incumbent: &BorgItem) -> bool {
    candidate.timeout < incumbent.timeout
        && burning_torch(candidate)
        && burning_torch(incumbent)
        && light_contribution(candidate) == light_contribution(incumbent)
}

/// borg-reborn-rs (#1546): a clean Wooden Torch (ego or not) with fuel.
fn clean_torch(item: &BorgItem, torch: i32) -> bool {
    burning_torch(item) && i32::from(item.sval) == torch && !item.curses.contains(&true)
}

/// borg-reborn-rs (#1546): a clean torch below a new torch's fuel
/// (`fuel_torch`, obj-make.c:860). A copy split off a stack keeps its own
/// timeout and stacks only with an equal one (obj-pile.c:object_stackable),
/// so each such torch takes a pack slot of its own until it is burnt.
fn partial_torch(item: &BorgItem, torch: i32, full: i16) -> bool {
    clean_torch(item, torch) && item.timeout < full
}

/// borg-reborn-rs (#1546): the fuel a new torch has, while
/// `light_burn_partial_torches` is on.
pub(crate) fn partial_torch_fuel(st: &BorgState) -> Option<i16> {
    (param(Param::light_burn_partial_torches) != 0 && st.item_val.fuel_torch > 0).then_some(st.item_val.fuel_torch)
}

/// borg-reborn-rs (#1546): a torch the wear routines leave in the pack, with
/// `light_burn_partial_torches` on: no torch replaces a clean torch still
/// burning in the light slot (a brighter one left the displaced torch, with
/// 4,028 turns, in the pack for good), and a full torch, brighter or not,
/// waits while a partly burnt clean torch is carried. The light maintenance
/// then lights the shortest partial torch first (`best_light`). A torch with
/// unknown runes ({??}, `needs_ident`) is still tried on (owner, #1546: "try
/// the unknown torch"): wielding it teaches its runes, and the torch it
/// displaced is then a partial one like any other.
pub(crate) fn torch_waits(st: &BorgState, candidate: &BorgItem) -> bool {
    partial_torch_fuel(st).is_some_and(|full| torch_waits_for(
        candidate,
        &st.items.items[inven_light() as usize],
        &st.items.items[..inven_wield() as usize],
        st.item_val.sv_light_torch,
        full,
    ))
}

fn torch_waits_for(candidate: &BorgItem, worn: &BorgItem, pack: &[BorgItem], torch: i32, full: i16) -> bool {
    if u32::from(candidate.tval) != TV_LIGHT || i32::from(candidate.sval) != torch || candidate.needs_ident {
        return false;
    }
    clean_torch(worn, torch)
        || candidate.timeout >= full && pack.iter().any(|item| partial_torch(item, torch, full))
}

/// `suit`: the lights the kit can use (`LightSuit`, #1589). `partial_first`:
/// with `light_burn_partial_torches`, a new torch's fuel.
/// When a torch is the light to wear, a partly burnt clean torch goes before
/// a full one of any brightness (#1546). Only among torches: when the
/// brightest light is not a torch (a brighter lantern or a permanent light),
/// it is worn as before.
fn best_light(
    pack: &[BorgItem],
    other_radius: i32,
    usable: impl Fn(&BorgItem) -> bool,
    partial_first: Option<i16>,
    suit: LightSuit,
) -> Option<usize> {
    let candidates = pack.iter()
        .enumerate()
        .filter(|(_, item)| {
            item.iqty != 0
                && u32::from(item.tval) == TV_LIGHT
                && !item.cursed
                && usable(item)
                // An Unlight kit wants less light, not a radius (#1589).
                && suit.serves(item)
                && (suit == LightSuit::Unlit || other_radius + light_contribution(item) > 0)
        });
    let (slot, best) = candidates.clone().max_by_key(|(slot, item)| {
        (light_powered(item), light_contribution(item), std::cmp::Reverse(*slot))
    })?;
    if !burning_torch(best) {
        return Some(slot);
    }

    if let Some(full) = partial_first {
        let torch = i32::from(best.sval);
        let shortest = candidates.clone()
            .filter(|(_, item)| partial_torch(item, torch, full))
            .min_by_key(|(slot, item)| (item.timeout, *slot));
        if let Some((slot, _)) = shortest { return Some(slot); }
    }

    // borg-reborn-rs (#1235): compare one copy's timeout after choosing
    // the kind of light (engine/angband/src/obj-pile.c:784, object_split).
    candidates
        .filter(|(_, item)| shorter_torch(item, best))
        .min_by_key(|(slot, item)| (item.timeout, *slot))
        .map(|(slot, _)| slot)
        .or(Some(slot))
}

/// Replace a harmful light in one wield command. The spare must already
/// have power, and its contribution plus the rest of the worn gear must
/// leave a positive radius (as in `light_action`).
/// `partial_first`: as in `best_light` (review of #1552: a cursed light was
/// replaced by a full torch ahead of a partial one).
pub(crate) fn uncursed_light_replacement(
    equipped: &BorgItem, pack: &[BorgItem], radius: i32, partial_first: Option<i16>, suit: LightSuit,
) -> Option<usize> {
    let current = if light_powered(equipped) { light_contribution(equipped) } else { 0 };
    best_light(pack, radius - current, light_powered, partial_first, suit)
}

fn has_clean_spare(equipped: &BorgItem, pack: &[BorgItem], radius: i32, suit: LightSuit) -> bool {
    let current = if light_powered(equipped) { light_contribution(equipped) } else { 0 };
    best_light(pack, radius - current, |item| light_powered(item) && !light_running_out(item), None, suit).is_some()
}

/// #1231: keep a cursed light available through an imminent loss of light.
pub(crate) fn has_clean_light(st: &BorgState, pack: &[BorgItem]) -> bool {
    let equipped = &st.items.items[inven_light() as usize];
    let radius = st.borg.tr(BI_LIGHT);
    (equipped.iqty != 0 && !equipped.cursed && light_powered(equipped)
        && !light_running_out(equipped) && radius > 0)
        || has_clean_spare(equipped, pack, radius, light_suit(st))
}

fn can_use_cursed_lantern_fuel(
    equipped: &BorgItem, pack: &[BorgItem], slot: usize, oil: i32, radius: i32, capacity: i32, suit: LightSuit,
) -> bool {
    let donor = &pack[slot];
    !equipped.cursed
        && refillable_lantern(equipped)
        // #1589 (re-review): not into a lantern that gives the class no light.
        && suit.serves(equipped)
        && i32::from(equipped.timeout) < capacity
        && refillable_lantern(donor)
        && donor.timeout > 0
        && !has_clean_spare(equipped, pack, radius, suit)
        && !pack.iter().any(|item| {
            !item.cursed && (is_oil_flask(item, oil) || (refillable_lantern(item) && item.timeout > 0))
        })
}

/// #1231: use an otherwise disposable lantern's fuel if it is the only
/// reserve. Refilling transfers fuel without wearing the donor. The next
/// disposal decision sees the emptied lantern (cmd-obj.c:refill_lamp).
pub(crate) fn borg_refuel_from_cursed_spare(st: &mut BorgState, slot: usize) -> bool {
    if st.borg.tr(BI_CDEPTH) == 0
        || engine::player_has(crate::headers::list_player_flags_h::PF_UNLIGHT)
    {
        return false;
    }
    if !can_use_cursed_lantern_fuel(
        &st.items.items[inven_light() as usize], &st.items.items[..inven_wield() as usize],
        slot, st.item_val.sv_flask_oil, st.borg.tr(BI_LIGHT), i32::from(engine::z_info().fuel_lamp),
        light_suit(st),
    ) {
        return false;
    }
    refuel_with(st, slot as i32);
    true
}

/// Restore carried light without relying on ordinary equipment power or wear cooldowns.
pub(crate) fn borg_restore_light(st: &mut BorgState) -> bool {
    let action = light_action(
        &st.items.items[inven_light() as usize],
        &st.items.items[..inven_wield() as usize],
        st.item_val.sv_flask_oil,
        st.borg.tr(BI_LIGHT),
        partial_torch_fuel(st),
        light_suit(st),
    );
    match action {
        Some(LightAction::Refuel(slot)) => refuel_with(st, slot as i32),
        Some(LightAction::Wear(slot)) => {
            borg_note(st, "# Wearing a working light source.");
            borg_keypress(st, key(b'w'));
            borg_keypress(st, letter(slot as i32));
        }
        None => return false,
    }
    true
}

// borg-reborn-rs (#1235): choose a replacement only when the light slot is empty.
#[derive(Debug, PartialEq, Eq)]
enum LightMaintenance {
    NoNeed,
    UnmetNeed,
    RefuelLantern,
    Wear(usize),
}

/// Start looking for a replacement before the last torch burns out.
const TORCH_RESTOCK_TURNS: i16 = 250;

/// A worn lantern is refuelled below this many turns (`light_maintenance`).
const REFUEL_BELOW: i16 = 1000;

/// Whether the equipped light is about to expire without a replacement.
pub(crate) fn light_needs_restock(st: &BorgState, fuel_turns: i32) -> bool {
    if st.items.items.is_empty() || st.borg.tr(BI_CLASS) == CLASS_NECROMANCER {
        return false;
    }
    let light = &st.items.items[inven_light() as usize];
    let radius = st.borg.tr(BI_LIGHT);
    if light.iqty == 0 || u32::from(light.tval) != TV_LIGHT
        || light.timeout <= 0 || i32::from(light.timeout) > fuel_turns
        || has_flag(light, OF_NO_FUEL) || radius > light_contribution(light)
    {
        return false;
    }

    let pack = &st.items.items[..inven_wield() as usize];
    let oil = st.item_val.sv_flask_oil;
    if refillable_lantern(light) && lantern_fuel_slot(pack, oil).is_some() {
        return false;
    }
    light_action(light, pack, oil, radius, None, light_suit(st)).is_none()
}

fn light_maintenance(
    light: &BorgItem, pack: &[BorgItem], torch: i32, lantern: i32, oil: i32, partial_first: Option<i16>,
    suit: LightSuit,
) -> LightMaintenance {
    use LightMaintenance::*;
    if u32::from(light.tval) == TV_LIGHT {
        if i32::from(light.sval) == torch {
            // Keep the existing departure check while the current torch burns.
            if light.timeout <= TORCH_RESTOCK_TURNS && borg_slot_in_pack(pack, TV_LIGHT as i32, torch) < 0 {
                return UnmetNeed;
            }

            /* Torches automatically disappear when they get to 0 turns
             * so we don't need to actively swap them out */
            return NoNeed;
        }

        /* Refuel current lantern if needed */
        if i32::from(light.sval) == lantern && light.timeout < REFUEL_BELOW && suit.serves(light) {
            return RefuelLantern;
        }
        NoNeed
    } else {
        let known_lantern = |item: &BorgItem| item.aware && i32::from(item.sval) == lantern;
        best_light(pack, 0, |item| known_lantern(item) && light_powered(item), None, suit)
            .or_else(|| best_light(pack, 0, |item| {
                item.aware && i32::from(item.sval) == torch && burning_torch(item)
            }, partial_first, suit))
            .or_else(|| {
                lantern_fuel_slot(pack, oil)?;
                best_light(pack, 0, |item| {
                    known_lantern(item) && item.timeout == 0 && refillable_lantern(item)
                }, None, suit)
            })
            .map_or(UnmetNeed, Wear)
    }
}

/// Refuel the light if it is needed (`borg_maintain_light`).
pub fn borg_maintain_light(st: &mut BorgState) -> BorgNeed {
    let light = &st.items.items[inven_light() as usize];

    /* necromancers like the dark */
    if has_flag(light, OF_NO_FUEL) || st.borg.tr(BI_CLASS) == CLASS_NECROMANCER {
        return BorgNeed::NoNeed;
    }

    match light_maintenance(
        light,
        &st.items.items[..inven_wield() as usize],
        st.item_val.sv_light_torch,
        st.item_val.sv_light_lantern,
        st.item_val.sv_flask_oil,
        partial_torch_fuel(st),
        light_suit(st),
    ) {
        LightMaintenance::NoNeed => BorgNeed::NoNeed,
        LightMaintenance::UnmetNeed => BorgNeed::UnmetNeed,
        LightMaintenance::RefuelLantern => {
            if borg_refuel_lantern(st) {
                BorgNeed::MetNeed
            } else {
                BorgNeed::UnmetNeed
            }
        }
        LightMaintenance::Wear(slot) => {
            borg_keypress(st, key(b'w'));
            borg_keypress(st, letter(slot as i32));
            BorgNeed::MetNeed
        }
    }
}

/// borg-reborn-rs (#995): remember the observed terrain for each aimed
/// direction at the last beam origin. Spell, rod and wand share the history.
#[derive(Clone, Default)]
pub struct HallwayBeams {
    origin: Option<(i32, i32)>,
    terrain: [Option<Vec<u8>>; 4],
}

impl HallwayBeams {
    fn tried(&self, origin: (i32, i32), direction: usize, terrain: &[u8]) -> bool {
        self.origin == Some(origin) && self.terrain[direction].as_deref() == Some(terrain)
    }

    fn record(&mut self, origin: (i32, i32), direction: usize, terrain: Vec<u8>) {
        if self.origin != Some(origin) {
            self.terrain = Default::default();
            self.origin = Some(origin);
        }
        self.terrain[direction] = Some(terrain);
    }
}

/// LINE uses the projection range and stops at a blocking grid
/// (src/effect-handler-attack.c:effect_handler_LINE:173-180,
/// src/project.c:project_path:293-335). Unknown terrain may be open.
fn hallway_beam_terrain(st: &BorgState, dx: i32, dy: i32) -> Vec<u8> {
    let (cx, cy) = (st.borg.c.x, st.borg.c.y);
    let mut terrain = Vec::new();
    for step in 1..=i32::from(engine::z_info().max_range) {
        let (x, y) = (cx + dx * step, cy + dy * step);
        if !(0..AUTO_MAX_X).contains(&x) || !(0..AUTO_MAX_Y).contains(&y) {
            break;
        }
        let grid = st.cave.grid(x, y);
        terrain.push(grid.feat);
        let feat = u32::from(grid.feat);
        if feat != FEAT_NONE && !known_projectable(feat, grid.trap, engine::feat_is_shop(i32::from(grid.feat))) {
            break;
        }
    }
    terrain
}

/// One direction test of `borg_light_beam`: are the grids `0..=light`
/// steps (`first..=light`) from the Borg along `(dx, dy)` all floor or
/// unknown, with the grid `light + 1` steps away (`beyond`) unknown?
/// Returns `None` if the test does not apply (off the map or the panel),
/// else whether it is blocked. C bug 22: the west test starts at step 1.
fn beam_blocked(st: &BorgState, dx: i32, dy: i32, first: i32, light: i32) -> Option<bool> {
    let (cx, cy) = (st.borg.c.x, st.borg.c.y);
    let (bx, by) = (cx + dx * (light + 1), cy + dy * (light + 1));

    /* Look just beyond my light */
    let beyond_unknown = u32::from(st.cave.grid(bx, by).feat) == FEAT_NONE;

    /* Must be on the panel */
    if !engine::panel_contains(by, bx) {
        return None;
    }

    /* Check each grid in our light radius along the course */
    for i in first..=light {
        let (x, y) = (cx + dx * i, cy + dy * i);
        let feat = u32::from(st.cave.grid(x, y).feat);
        let passes = (borg_cave_floor_bold(st, y, x) || feat == FEAT_NONE)
            && (cfg!(feature = "vanilla-angband") || feat != FEAT_PASS_RUBBLE || i == 0);
        if !passes || !beyond_unknown {
            return Some(true);
        }
    }
    Some(false)
}

/// The shipped hallway fix is disabled only for legacy profiles and replays.
pub(crate) fn hallway_beam_guard_enabled() -> bool {
    param(Param::light_hallway_repeat_guard) != 0
}

/// Look down a hallway and possibly light it up using the Light Beam
/// spell, a rod or a wand (`borg_light_beam`). With `simulation`, only
/// tell whether it would.
///
/// This spell is mostly used when the borg is moving through the dungeon
/// under boosted bravery. This will allow him to "see" if anyone is there.
///
/// Borg has a problem when not on map centering mode and casting the beam
/// repeatedly, down or up when at the edge of a panel.
pub fn borg_light_beam(st: &mut BorgState, simulation: bool) -> bool {
    let mut spell_ok = false;

    /* Weak/dark is very unhappy */
    if st.borg.tr(BI_ISWEAK) != 0 {
        return false;
    }

    /* Require the ability */
    if borg_spell_okay_fail(st, SPEAR_OF_LIGHT, 20)
        || (-1 != crate::borg_inventory::borg_slot_charged(st, TV_WAND as i32, st.item_val.sv_wand_light) && {
            /* C calls borg_slot() again for the index */
            let w = crate::borg_inventory::borg_slot_charged(st, TV_WAND as i32, st.item_val.sv_wand_light);
            st.items.items[w as usize].pval != 0
        })
        || borg_equips_rod(st, st.item_val.sv_rod_light)
    {
        spell_ok = true;
    }

    if !spell_ok {
        return false;
    }

    let near_panel_edge = st.borg.c.y - engine::term_geometry().offset_y > borg_panel_hgt() - 2;
    let light = own_light_radius(st);
    let guard = hallway_beam_guard_enabled();
    try_hallway_beam(
        st, simulation, light, near_panel_edge, guard,
        |st, dx, dy, first| {
            if beam_blocked(st, dx, dy, first, light) != Some(false) {
                return None;
            }
            Some(if guard { hallway_beam_terrain(st, dx, dy) } else { Vec::new() })
        },
        |st, dir| {
            if borg_spell_fail(st, SPEAR_OF_LIGHT, 20)
                || borg_zap_rod(st, st.item_val.sv_rod_light)
                || borg_aim_wand(st, st.item_val.sv_wand_light)
            {
                borg_keypress(st, (dir + i32::from(b'0')) as keycode_t);
                borg_note(st, "# Illuminating this hallway");
                return true;
            }
            false
        },
    )
}

fn try_hallway_beam(
    st: &mut BorgState, simulation: bool, light: i32, near_panel_edge: bool, guard: bool,
    open_ray: impl Fn(&BorgState, i32, i32, i32) -> Option<Vec<u8>>,
    queue_beam: impl FnOnce(&mut BorgState, i32) -> bool,
) -> bool {
    let (cx, cy) = (st.borg.c.x, st.borg.c.y);
    /* Preserve C's first viable direction when deciding whether to yield. */
    let tests = [
        (cy - light - 1 > 0, 0, -1, 0, 8),
        (cy + light + 1 < AUTO_MAX_Y, 0, 1, 0, 2),
        (cx + light + 1 < AUTO_MAX_X, 1, 0, 0, 6),
        (cx - light - 1 > 0, -1, 0, 1, 4),
    ];
    let Some((direction, dir, terrain)) = tests.into_iter().enumerate().find_map(
        |(direction, (in_map, dx, dy, first, dir))| {
            if !in_map || light < first {
                return None;
            }
            open_ray(st, dx, dy, first).map(|terrain| (direction, dir, terrain))
        },
    ) else {
        return false;
    };
    if (dir == 2 || dir == 8) && near_panel_edge {
        return false;
    }

    if guard && st.borg.hallway_beams.tried((cx, cy), direction, &terrain) {
        return false;
    }
    if simulation {
        return true;
    }
    if !queue_beam(st, dir) {
        return false;
    }

    // Mana, rod recharge and rests leave a queued direction tried.
    if guard {
        st.borg.hallway_beams.record((cx, cy), direction, terrain);
    }
    true
}



#[cfg(test)]
mod room_lighting_tests {
    use super::{cast_room_lighting, observe_room_lighting, try_read_light_scroll, GridPosition, RoomLighting, CLASS_NECROMANCER};
    use crate::borg_cave::CaveState;
    use crate::borg_headers::borg_magic_h::{CALL_LIGHT, LIGHT_ROOM};
    use crate::borg_headers::borg_trait_h::{BI_CDEPTH, BI_CLASS, BI_LIGHT, BI_MAX};
    use crate::headers::list_terrain_h::FEAT_FLOOR;
    use crate::state::BorgState;
    use std::collections::BTreeSet;

    const CAST_FROM: GridPosition = (44, 46);

    #[test]
    fn light_scrolls_are_spent_on_quiet_dark_squares_even_with_radius_one() {
        let mut st = BorgState::default();
        st.borg.trait_ = vec![0; BI_MAX as usize];
        st.borg.trait_[BI_CDEPTH as usize] = 1;
        st.borg.trait_[BI_LIGHT as usize] = 2;
        st.item_val.sv_scroll_light = 17;
        (st.borg.c.y, st.borg.c.x) = CAST_FROM;
        let dark = |_, _| true;
        let read = |_: &mut BorgState, sval| {
            assert_eq!(sval, 17);
            true
        };

        st.borg.trait_[BI_CLASS as usize] = CLASS_NECROMANCER;
        assert!(!try_read_light_scroll(&mut st, dark, read));
        st.borg.trait_[BI_CLASS as usize] = 0;
        st.borg.goal.fleeing = true;
        assert!(!try_read_light_scroll(&mut st, dark, read));
        st.borg.goal.fleeing = false;
        assert!(!try_read_light_scroll(&mut st, |_, _| false, read));
        assert!(try_read_light_scroll(&mut st, dark, read));

        st.light.room_lighting.confirm_message(b"You are surrounded by a white light.");
        observe_room_lighting(&mut st, dark);
        assert!(!try_read_light_scroll(&mut st, dark, read));
        st.borg.c.x += 1;
        assert!(try_read_light_scroll(&mut st, dark, read));
    }

    #[test]
    fn both_room_lighting_spells_remember_a_confirmed_cast() {
        for learned_spell in [LIGHT_ROOM, CALL_LIGHT] {
            let mut st = BorgState::default();
            (st.borg.c.y, st.borg.c.x) = CAST_FROM;
            let mut cast = |_: &mut BorgState, spell, max_failure| {
                assert_eq!(max_failure, 40);
                spell == learned_spell
            };
            let no_observed_dark_floor = |_, _| false;
            let unglowing_casting_square = |y, x| (y, x) == CAST_FROM;

            assert!(cast_room_lighting(&mut st, true, true, &mut cast, unglowing_casting_square));
            st.light.room_lighting.confirm_message(b"You are surrounded by a white light.");
            observe_room_lighting(&mut st, no_observed_dark_floor);

            st.borg.c.x += 1;
            observe_room_lighting(&mut st, no_observed_dark_floor);
            st.borg.c.x -= 1;
            let unexpected_cast = |_: &mut BorgState, _, _| panic!("revisit tried a spell");
            assert!(!cast_room_lighting(&mut st, true, true, unexpected_cast, no_observed_dark_floor));
            st.borg.c.x += 1;
            assert!(!cast_room_lighting(&mut st, true, true, unexpected_cast, no_observed_dark_floor));
        }
    }

    #[test]
    fn first_cast_from_glow_respects_the_learned_spells_radius() {
        let (y, x) = CAST_FROM;

        for (dy, dx, learned_spell, expected_attempts) in [
            (1, 1, CALL_LIGHT, &[LIGHT_ROOM, CALL_LIGHT][..]),
            (1, 1, LIGHT_ROOM, &[LIGHT_ROOM][..]),
            (1, 2, CALL_LIGHT, &[LIGHT_ROOM][..]),
            (1, 2, LIGHT_ROOM, &[LIGHT_ROOM][..]),
            (2, 2, CALL_LIGHT, &[][..]),
            (2, 2, LIGHT_ROOM, &[][..]),
        ] {
            let dark_floor = (y + dy, x + dx);
            let mut st = BorgState { cave: CaveState::empty_for_test(), ..Default::default() };
            (st.borg.c.y, st.borg.c.x) = CAST_FROM;
            st.view.view_n = 2;
            for (i, (gy, gx)) in [CAST_FROM, dark_floor].into_iter().enumerate() {
                st.view.view_y[i] = gy as u8;
                st.view.view_x[i] = gx as u8;
                st.cave.grid_mut(gx, gy).feat = FEAT_FLOOR as u8;
            }

            let mut attempted = Vec::new();
            let cast = cast_room_lighting(&mut st, true, true, |_, spell, max_failure| {
                assert_eq!(max_failure, 40);
                attempted.push(spell);
                spell == learned_spell
            }, |y, x| (y, x) == dark_floor);

            assert_eq!(attempted, expected_attempts, "spell {learned_spell:?}, offset ({dy}, {dx})");
            assert_eq!(cast, expected_attempts.contains(&learned_spell));
            assert_eq!(st.light.room_lighting.pending, cast.then_some((CAST_FROM, false)));
        }
    }

    #[test]
    fn cast_order_is_preserved_with_gate_off_or_larger_carried_light() {
        let mut st = BorgState::default();
        (st.borg.c.y, st.borg.c.x) = CAST_FROM;
        for (uses_corner_test, require_dark_for_first_cast) in [(true, false), (false, true)] {
            let mut attempted = Vec::new();
            let mut cast = |_: &mut BorgState, spell, _| {
                attempted.push(spell);
                false
            };
            assert!(!cast_room_lighting(&mut st, uses_corner_test, require_dark_for_first_cast, &mut cast, |_, _| {
                panic!("cast should not need darkness evidence");
            }));
            assert_eq!(attempted, [LIGHT_ROOM, CALL_LIGHT]);
        }
    }

    #[test]
    fn newly_observed_dark_floor_can_justify_a_recast() {
        let mut lighting = RoomLighting::default();
        let unchanged_dark_floor = (44, 50);
        lighting.pending = Some((CAST_FROM, false));
        lighting.confirm_message(b"You are surrounded by a white light.");
        lighting.finish(CAST_FROM, || BTreeSet::from([unchanged_dark_floor]));

        assert_eq!(lighting.minimum_radius(CAST_FROM, || true, || [unchanged_dark_floor].into_iter()), None);
        assert_eq!(lighting.minimum_radius(CAST_FROM, || true, || [unchanged_dark_floor, (44, 53)].into_iter()), Some(0));
    }

    #[test]
    fn failed_or_unobserved_casts_leave_the_square_eligible() {
        let mut lighting = RoomLighting::default();
        lighting.pending = Some((CAST_FROM, false));
        lighting.confirm_message(b"You failed to concentrate hard enough!");
        lighting.finish(CAST_FROM, BTreeSet::new);
        assert_eq!(lighting.minimum_radius(CAST_FROM, || false, std::iter::empty), Some(0));

        lighting.pending = Some((CAST_FROM, false));
        lighting.confirm_message(b"You are surrounded by a white light.");
        lighting.finish((44, 47), BTreeSet::new);
        assert_eq!(lighting.minimum_radius(CAST_FROM, || false, std::iter::empty), Some(0));
    }
}

#[cfg(test)]
mod dark_entry_tests {
    use super::*;

    #[test]
    fn living_scan_keeps_its_own_coverage_and_cooldown() {
        let mut st = BorgState::default();
        st.borg.trait_ = vec![0; crate::borg_headers::borg_trait_h::BI_MAX as usize];
        st.borg.trait_[BI_CLASS as usize] = CLASS_DRUID;
        st.borg.trait_[BI_CDEPTH as usize] = 1;
        st.borg.time.now = 100;
        st.update.detect_evil = vec![vec![false; 3]; 3];

        assert!(life_scan_due(&st));
        record_life_scan_attempt(&mut st);
        assert_eq!(st.borg.time.detect_evil, 0);
        assert!(st.update.detect_evil.iter().flatten().all(|covered| !covered));
        assert!(!life_scan_due(&st));

        st.borg.c.x = 41;
        assert!(!life_scan_due(&st), "cooldown outside the scanned area");
        st.borg.time.now += 20;
        assert!(life_scan_due(&st));
        st.borg.c.x = 40;
        st.borg.c.y = 22;
        assert!(!life_scan_due(&st), "edge of the last scan");
        st.borg.c.y = 23;
        assert!(life_scan_due(&st));
        st.borg.goal.fleeing = true;
        assert!(!life_scan_due(&st));
    }

    #[test]
    fn dark_entry_requires_a_new_level_or_a_single_step() {
        assert_eq!(entry_direction(None, (12, 8)), Some((0, 0)));
        assert_eq!(entry_direction(Some((12, 7)), (12, 8)), Some((0, 1)));
        assert_eq!(entry_direction(Some((11, 9)), (12, 8)), Some((1, -1)));
        assert_eq!(entry_direction(Some((12, 8)), (12, 8)), None);
        assert_eq!(entry_direction(Some((16, 1)), (12, 8)), None);
    }

    #[test]
    fn the_dark_frontier_is_unknown_forward_of_known_floor() {
        use FrontierGrid::{Blocked, Floor, Unknown};

        let grid = |y, x| match (y, x) {
            (10, 11) => Floor,
            (10, 12) => Unknown,
            _ => Blocked,
        };
        assert!(dark_frontier((10, 10), (0, 1), 1, false, grid));
        assert!(dark_frontier((10, 10), (0, 0), 1, false, grid));
        assert!(!dark_frontier((10, 10), (0, -1), 1, false, grid));
        assert!(!dark_frontier((10, 10), (0, 1), 2, false, grid));
        assert!(!dark_frontier((10, 10), (0, 1), 1, false, |_, _| Unknown));
        assert!(!dark_frontier((10, 10), (0, 1), 1, false, |_, _| Floor));
        // The engine's shape gives the same rays at radius 1.
        assert!(dark_frontier((10, 10), (0, 1), 1, true, grid));
        assert!(!dark_frontier((10, 10), (0, -1), 1, true, grid));
    }

    /// #884 (review of #894): with the engine's shape a lantern (radius 2)
    /// lights two orthogonal steps but one diagonal step, (2,2) being at
    /// distance 3; C's shape counts two steps on every ray.
    #[test]
    fn lit_steps_follow_the_engine_distance() {
        assert_eq!(lit_steps((0, 1), 2, true), 2);
        assert_eq!(lit_steps((1, 1), 2, true), 1);
        assert_eq!(lit_steps((1, 1), 1, true), 1);
        assert_eq!(lit_steps((1, 1), 3, true), 2);
        assert_eq!(lit_steps((1, 1), 2, false), 2);
        use FrontierGrid::{Blocked, Floor, Unknown};
        // Diagonal at radius 2: (1,1) floor and (2,2) unknown is the
        // frontier with the engine's shape, not with C's.
        let grid = |y, x| match (y, x) {
            (11, 11) => Floor,
            (12, 12) => Unknown,
            _ => Blocked,
        };
        assert!(dark_frontier((10, 10), (1, 1), 2, true, grid));
        assert!(!dark_frontier((10, 10), (1, 1), 2, false, grid));
    }

    #[test]
    fn dark_entry_does_not_spend_its_response_reserve() {
        assert!(!fits_detection_reserve(1, 1, 1), "Detect Life spends the reserve");
        assert!(fits_detection_reserve(2, 1, 1), "Detect Life leaves the reserve");
        assert!(!fits_detection_reserve(3, 2, 2));
        assert!(fits_detection_reserve(4, 2, 2));
        assert!(!fits_detection_reserve(5, 2, 4));
        assert!(!fits_detection_reserve(10, -1, 2));
    }
}

#[cfg(test)]
mod lightless_tests {
    use super::*;
    use crate::borg_item::blank_item;

    const TORCH: i32 = 1;
    const LANTERN: i32 = 2;
    const OIL: i32 = 1;

    fn light(flags: &[u32], timeout: i16) -> BorgItem {
        let mut item = blank_item();
        item.iqty = 1;
        item.tval = TV_LIGHT as u8;
        item.timeout = timeout;
        for flag in flags {
            let offset = (*flag as i32 - engine::FLAG_START) as usize;
            item.flags[offset / 8] |= 1 << (offset % 8);
        }
        item
    }

    #[test]
    fn a_permanent_light_covers_equal_radius_fuel_and_keeps_distinct_benefits() {
        let worn = light(&[OF_LIGHT_3, OF_NO_FUEL], 0);
        let mut torch = light(&[OF_LIGHT_2, OF_BURNS_OUT], 5000);
        torch.modifiers[OBJ_MOD_LIGHT as usize] = 1;
        assert!(permanent_light(&worn));
        assert!(covers_spare_light(&worn, &torch));
        torch.modifiers[OBJ_MOD_LIGHT as usize] = 2;
        assert!(!covers_spare_light(&worn, &torch));
        torch.modifiers[OBJ_MOD_LIGHT as usize] = 1;
        torch.el_info[0].res_level = 1;
        assert!(!covers_spare_light(&worn, &torch));
    }

    fn torch(timeout: i16) -> BorgItem {
        let mut item = light(&[OF_LIGHT_2, OF_BURNS_OUT], timeout);
        item.sval = TORCH as u8;
        item.aware = true;
        item
    }

    #[test]
    fn replacements_use_the_shortest_burning_torch_in_either_pack_order() {
        let empty = blank_item();
        let mut equipped = torch(5000);
        let mut full = torch(5000);
        full.iqty = 4;
        let short = torch(73);
        let medium = torch(3000);
        for (mut pack, first, second) in [([full, short, medium], 1, 2), ([medium, full, short], 2, 0)] {
            assert_eq!(light_maintenance(&empty, &pack, TORCH, LANTERN, OIL, None, LightSuit::Any), LightMaintenance::Wear(first));
            assert_eq!(light_action(&empty, &pack, 1, 0, None, LightSuit::Any), Some(LightAction::Wear(first)));

            equipped.cursed = true;
            assert_eq!(uncursed_light_replacement(&equipped, &pack, 2, None, LightSuit::Any), Some(first));
            pack[first] = empty;
            assert_eq!(light_maintenance(&empty, &pack, TORCH, LANTERN, OIL, None, LightSuit::Any), LightMaintenance::Wear(second));
            assert_eq!(light_action(&empty, &pack, 1, 0, None, LightSuit::Any), Some(LightAction::Wear(second)));
            assert_eq!(uncursed_light_replacement(&equipped, &pack, 2, None, LightSuit::Any), Some(second));
        }
    }

    #[test]
    fn replacement_prefers_brightness_and_requires_clean_usable_torches() {
        let empty = blank_item();
        let mut bright = torch(5000);
        bright.modifiers[OBJ_MOD_LIGHT as usize] = 1;
        let mut burnt = bright;
        burnt.timeout = 0;
        let mut cursed = bright;
        cursed.timeout = 1;
        cursed.cursed = true;
        let pack = [torch(73), burnt, cursed, bright];
        assert_eq!(light_maintenance(&empty, &pack, TORCH, LANTERN, OIL, None, LightSuit::Any), LightMaintenance::Wear(3));
        assert_eq!(light_action(&empty, &pack, 1, 0, None, LightSuit::Any), Some(LightAction::Wear(3)));
        assert_eq!(light_maintenance(&empty, &pack[1..3], TORCH, LANTERN, OIL, None, LightSuit::Any), LightMaintenance::UnmetNeed);
    }

    #[test]
    fn maintenance_leaves_a_working_torch_equipped() {
        for timeout in [1, 73, 250, 251, 5000] {
            let equipped = torch(timeout);
            let pack = [torch(1), torch(5000)];
            assert_eq!(light_maintenance(&equipped, &pack, TORCH, LANTERN, OIL, None, LightSuit::Any), LightMaintenance::NoNeed);
        }
        assert_eq!(light_maintenance(&torch(250), &[], TORCH, LANTERN, OIL, None, LightSuit::Any), LightMaintenance::UnmetNeed);
        assert_eq!(light_maintenance(&torch(251), &[], TORCH, LANTERN, OIL, None, LightSuit::Any), LightMaintenance::NoNeed);
    }

    #[test]
    fn maintenance_keeps_the_departure_check_separate_from_replacement() {
        let equipped = torch(250);
        let spent = torch(0);
        let cursed = BorgItem { cursed: true, ..torch(73) };
        for spare in [spent, cursed] {
            let pack = [spare];
            assert_eq!(
                light_maintenance(&equipped, &pack, TORCH, LANTERN, OIL, None, LightSuit::Any),
                LightMaintenance::NoNeed,
            );
            assert_eq!(
                light_maintenance(&blank_item(), &pack, TORCH, LANTERN, OIL, None, LightSuit::Any),
                LightMaintenance::UnmetNeed,
            );
        }
    }

    #[test]
    fn maintenance_prefers_working_lights_to_an_empty_lantern() {
        let empty = blank_item();
        let mut lantern = light(&[OF_TAKES_FUEL, OF_LIGHT_3], 15000);
        lantern.sval = LANTERN as u8;
        lantern.aware = true;
        let drained = BorgItem { timeout: 0, ..lantern };
        let cursed = BorgItem { cursed: true, ..lantern };
        let mut oil = blank_item();
        oil.iqty = 1;
        oil.tval = TV_FLASK as u8;
        oil.sval = OIL as u8;

        assert_eq!(
            light_maintenance(&empty, &[drained, torch(73), cursed, oil], TORCH, LANTERN, OIL, None, LightSuit::Any),
            LightMaintenance::Wear(1),
        );
        assert_eq!(
            light_maintenance(&empty, &[lantern, torch(73), drained], TORCH, LANTERN, OIL, None, LightSuit::Any),
            LightMaintenance::Wear(0),
        );
        assert_eq!(
            light_maintenance(&empty, &[drained, oil], TORCH, LANTERN, OIL, None, LightSuit::Any),
            LightMaintenance::Wear(0),
        );
        assert_eq!(
            light_maintenance(&empty, &[cursed, drained], TORCH, LANTERN, OIL, None, LightSuit::Any),
            LightMaintenance::Wear(1),
        );
        assert_eq!(
            light_maintenance(&empty, &[drained], TORCH, LANTERN, OIL, None, LightSuit::Any),
            LightMaintenance::UnmetNeed,
        );
    }

    #[test]
    fn each_torch_in_a_stack_has_its_own_full_timeout() {
        let mut torch = light(&[OF_LIGHT_2], 5000);
        torch.iqty = 3;
        assert_eq!(light_stack_turns(&torch), 15000);
        torch.iqty -= 1;
        assert_eq!(light_stack_turns(&torch), 10000);
    }

    #[test]
    fn refuels_an_empty_lantern_before_replacing_it() {
        let equipped = light(&[OF_TAKES_FUEL, OF_LIGHT_2], 0);
        let spare_torch = light(&[OF_LIGHT_2], 30);
        let mut flask = blank_item();
        flask.iqty = 1;
        flask.tval = TV_FLASK as u8;
        flask.sval = 1;
        let spare_lantern = light(&[OF_TAKES_FUEL, OF_LIGHT_2], 30);
        assert_eq!(
            light_action(&equipped, &[spare_torch, spare_lantern, flask], 1, 0, None, LightSuit::Any),
            Some(LightAction::Refuel(2)),
        );
        assert_eq!(
            light_action(&equipped, &[spare_torch], 1, 0, None, LightSuit::Any),
            Some(LightAction::Wear(0)),
        );
        assert_eq!(light_action(&equipped, &[equipped], 1, 0, None, LightSuit::Any), None);
    }
    #[test]
    fn only_reserve_fuel_is_used_before_discarding_a_cursed_lantern() {
        let mut equipped = light(&[OF_TAKES_FUEL, OF_LIGHT_3], 1200);
        let mut donor = light(&[OF_TAKES_FUEL, OF_LIGHT_3], 7500);
        donor.cursed = true;
        let clean = light(&[OF_LIGHT_2], 5000);
        let mut flask = blank_item();
        flask.iqty = 1;
        flask.tval = TV_FLASK as u8;
        flask.sval = 1;
        flask.pval = 7500;
        let uses_donor = |equipped: &BorgItem, pack: &[BorgItem]| {
            can_use_cursed_lantern_fuel(equipped, pack, 0, 1, 3, 15000, LightSuit::Any)
        };

        assert!(uses_donor(&equipped, &[donor]));
        assert!(!uses_donor(&equipped, &[donor, clean]));
        assert!(!uses_donor(&equipped, &[donor, flask]));
        equipped.timeout = 15000;
        assert!(!uses_donor(&equipped, &[donor]));
        equipped.timeout = 8700;
        donor.timeout = 0;
        assert!(!uses_donor(&equipped, &[donor]));
    }

    #[test]
    fn cursed_light_swap_counts_light_from_other_gear() {
        let mut cursed_torch = light(&[OF_LIGHT_2], 100);
        cursed_torch.cursed = true;
        let dim_spare = light(&[], 30);

        // The spare cannot light the Borg on its own. Other gear can.
        assert_eq!(uncursed_light_replacement(&cursed_torch, &[dim_spare], 2, None, LightSuit::Any), None);
        assert_eq!(uncursed_light_replacement(&cursed_torch, &[dim_spare], 3, None, LightSuit::Any), Some(0));

        let empty_spare = light(&[OF_TAKES_FUEL, OF_LIGHT_2], 0);
        assert_eq!(uncursed_light_replacement(&cursed_torch, &[empty_spare], 3, None, LightSuit::Any), None);
    }

    #[test]
    fn wears_the_brightest_powered_spare() {
        let empty = blank_item();
        let torch = light(&[OF_LIGHT_2], 30);
        let lantern = light(&[OF_LIGHT_3], 30);
        assert_eq!(
            light_action(&empty, &[torch, lantern], 1, 0, None, LightSuit::Any),
            Some(LightAction::Wear(1)),
        );
    }

}

// borg-reborn-rs (#1413): the empty shell a lantern refuel leaves, and the fuel
// a floor lantern is weighed against.
#[cfg(test)]
mod partial_torch_tests {
    use super::*;
    use crate::borg_item::blank_item;

    const TORCH: i32 = 1;
    const LANTERN: i32 = 2;
    /// constants.txt: `fuel_torch` (obj-make.c:860 gives a new torch this much).
    const FULL: i16 = 5000;
    const ON: Option<i16> = Some(FULL);

    fn torch(timeout: i16) -> BorgItem {
        let mut item = blank_item();
        item.iqty = 1;
        item.tval = TV_LIGHT as u8;
        item.sval = TORCH as u8;
        item.aware = true;
        item.timeout = timeout;
        for flag in [OF_LIGHT_2, OF_BURNS_OUT] {
            let offset = (flag as i32 - engine::FLAG_START) as usize;
            item.flags[offset / 8] |= 1 << (offset % 8);
        }
        item
    }

    fn brightness(timeout: i16) -> BorgItem {
        let mut item = torch(timeout);
        item.ego_idx = 1;
        item.modifiers[OBJ_MOD_LIGHT as usize] = 1;
        item
    }

    fn lantern(timeout: i16) -> BorgItem {
        let mut item = torch(timeout);
        item.sval = LANTERN as u8;
        item.flags = blank_item().flags;
        for flag in [OF_LIGHT_2, OF_TAKES_FUEL] {
            let offset = (flag as i32 - engine::FLAG_START) as usize;
            item.flags[offset / 8] |= 1 << (offset % 8);
        }
        item
    }

    fn next_torch(pack: &[BorgItem], partial_first: Option<i16>) -> Option<usize> {
        best_light(pack, 0, light_powered, partial_first, LightSuit::Any)
    }

    /// The Blackguard of #1546 on DL2, game turn 1,202,534: a plain torch
    /// with 4,028 turns burning, a Wooden Torch of Brightness just picked up,
    /// four full torches and the partial ones seen at the later pause.
    fn recorded_pack() -> [BorgItem; 5] {
        [BorgItem { iqty: 4, ..torch(FULL) }, brightness(FULL), torch(3116), torch(3764), torch(4177)]
    }

    #[test]
    fn the_burning_torch_is_not_swapped_for_a_brighter_one() {
        let worn = torch(4028);
        let pack = recorded_pack();
        for candidate in &pack {
            assert!(torch_waits_for(candidate, &worn, &pack, TORCH, FULL));
        }
        // A burning Torch of Brightness is not swapped back for a plain one either.
        assert!(torch_waits_for(&torch(3116), &brightness(4000), &pack, TORCH, FULL));
        // Only torches wait: a lantern is the wear routines' choice as before.
        assert!(!torch_waits_for(&lantern(7500), &worn, &pack, TORCH, FULL));
    }

    #[test]
    fn a_torch_with_unknown_runes_is_still_tried_on() {
        // The smoke Warrior: a picked-up {??} torch (a Torch of Brightness)
        // is worn to learn its runes, over a burning torch or ahead of the
        // partial ones.
        let unknown = BorgItem { needs_ident: true, ..brightness(FULL) };
        let pack = recorded_pack();
        assert!(!torch_waits_for(&unknown, &torch(4791), &pack, TORCH, FULL));
        assert!(!torch_waits_for(&unknown, &blank_item(), &pack, TORCH, FULL));
        // Once its runes are known it waits like any other torch.
        let known = BorgItem { needs_ident: false, ..unknown };
        assert!(torch_waits_for(&known, &torch(4791), &pack, TORCH, FULL));
    }

    #[test]
    fn the_partial_torches_burn_shortest_first_before_any_full_torch() {
        let mut pack = recorded_pack().to_vec();
        // Each burns out in turn and the light maintenance lights the next:
        // 3,116, 3,764, 4,177, and only then the brighter torch.
        for expected in [3116, 3764, 4177] {
            let slot = next_torch(&pack, ON).unwrap();
            assert_eq!(pack[slot].timeout, expected);
            pack.remove(slot);
        }
        let slot = next_torch(&pack, ON).unwrap();
        assert_eq!(slot, 1, "the Torch of Brightness once no partial torch is left");
        // Pack order does not matter.
        let mut reversed = recorded_pack();
        reversed.reverse();
        assert_eq!(reversed[next_torch(&reversed, ON).unwrap()].timeout, 3116);
        // Off: the brighter torch first, as before (#1235).
        assert_eq!(next_torch(&recorded_pack(), None), Some(1));
    }

    #[test]
    fn a_full_torch_waits_while_a_partial_one_is_carried() {
        let empty = blank_item();
        let pack = recorded_pack();
        // The light slot is empty: the wear routines leave the full torches
        // and the brighter one to the partial ones.
        assert!(torch_waits_for(&pack[0], &empty, &pack, TORCH, FULL));
        assert!(torch_waits_for(&pack[1], &empty, &pack, TORCH, FULL));
        assert!(!torch_waits_for(&pack[2], &empty, &pack, TORCH, FULL));
        // With no partial torch left, a full one (the brighter first) may be worn.
        let full_only = [pack[0], pack[1]];
        assert!(!torch_waits_for(&pack[1], &empty, &full_only, TORCH, FULL));
        assert_eq!(next_torch(&full_only, ON), Some(1));
    }

    #[test]
    fn the_light_the_character_relies_on_stays_usable() {
        let pack = recorded_pack();
        // #1263: a cursed worn torch (or one with a curse rune) may still be
        // replaced, and an empty light slot always gets a torch.
        let cursed = BorgItem { cursed: true, ..torch(4028) };
        let mut rune = torch(4028);
        rune.curses[1] = true;
        for worn in [cursed, rune] {
            assert!(!torch_waits_for(&pack[2], &worn, &pack, TORCH, FULL));
        }
        assert!(next_torch(&pack, ON).is_some());
        // A cursed, exhausted or unfuelled partial torch is not lit first.
        let unusable = [BorgItem { cursed: true, ..torch(100) }, torch(0), BorgItem { iqty: 2, ..torch(FULL) }];
        assert_eq!(next_torch(&unusable, ON), Some(2));
        assert!(!torch_waits_for(&unusable[2], &blank_item(), &unusable, TORCH, FULL));
        // A brighter light still comes first: a Lantern of Brightness is
        // not displaced by a partial torch.
        let mut bright_lantern = lantern(7500);
        bright_lantern.modifiers[OBJ_MOD_LIGHT as usize] = 1;
        assert_eq!(next_torch(&[torch(100), bright_lantern], ON), Some(1));
    }
}

#[cfg(test)]
mod partial_torch_drop_tests {
    use super::*;
    use crate::borg_item::blank_item;

    const TORCH: i32 = 1;
    const LANTERN: i32 = 2;
    const OIL: i32 = 1;
    /// constants.txt: `fuel_torch` and `fuel_lamp`.
    const FULL: i16 = 5000;
    const CAPACITY: i64 = 15_000;
    /// The shipped light goal: `town_light_reserve_turns` 20,000 at
    /// `explore_bfs_light_percent` 150.
    const GOAL: i64 = 30_000;

    fn light(sval: i32, flags: &[u32], timeout: i16) -> BorgItem {
        let mut item = blank_item();
        item.iqty = 1;
        item.tval = TV_LIGHT as u8;
        item.sval = sval as u8;
        item.aware = true;
        item.timeout = timeout;
        for flag in flags {
            let offset = (*flag as i32 - engine::FLAG_START) as usize;
            item.flags[offset / 8] |= 1 << (offset % 8);
        }
        item
    }

    fn torch(timeout: i16) -> BorgItem { light(TORCH, &[OF_LIGHT_2, OF_BURNS_OUT], timeout) }

    fn brightness(timeout: i16) -> BorgItem {
        BorgItem { ego_idx: 1, ..torch(timeout) }.with_light(1)
    }

    fn lantern(timeout: i16) -> BorgItem { light(LANTERN, &[OF_LIGHT_2, OF_TAKES_FUEL], timeout) }

    fn everburning() -> BorgItem { light(LANTERN, &[OF_LIGHT_2, OF_NO_FUEL], 0) }

    trait WithLight { fn with_light(self, modifier: i16) -> Self; }
    impl WithLight for BorgItem {
        fn with_light(mut self, modifier: i16) -> Self {
            self.modifiers[OBJ_MOD_LIGHT as usize] = modifier;
            self
        }
    }

    fn oil(quantity: u8) -> BorgItem {
        let mut item = blank_item();
        item.iqty = quantity;
        item.tval = TV_FLASK as u8;
        item.sval = OIL as u8;
        item.aware = true;
        item.pval = 7500;
        item
    }

    fn drop(worn: &BorgItem, pack: &[BorgItem], goal: i64) -> Option<usize> {
        droppable_partial_torches(worn, pack, TORCH, OIL, FULL, CAPACITY, goal, LightSuit::Any).first().copied()
    }

    #[test]
    fn every_eligible_partial_torch_is_named_shortest_first() {
        // Re-review of #1552: two partial torches under a permanent light are
        // both eligible, so a pack-room scan off clear floor skips both.
        let pack = [torch(4000), BorgItem { iqty: 2, ..torch(FULL) }, torch(2000)];
        assert_eq!(droppable_partial_torches(&everburning(), &pack, TORCH, OIL, FULL, CAPACITY, GOAL, LightSuit::Any), [2, 0]);
        // Under a lantern without oil neither is.
        assert!(droppable_partial_torches(&lantern(7_000), &pack, TORCH, OIL, FULL, CAPACITY, GOAL, LightSuit::Any).is_empty());
    }

    /// The Blackguard of #1546 at turn 1,210,765: the Torch of Brightness worn.
    fn recorded_pack() -> Vec<BorgItem> {
        vec![BorgItem { iqty: 4, ..torch(FULL) }, torch(4028), torch(3116), torch(3764), torch(4177)]
    }

    #[test]
    fn under_a_brighter_torch_the_partial_torches_go_shortest_first_down_to_the_goal() {
        let worn = brightness(FULL);
        let mut pack = recorded_pack();
        // 40,085 turns: the 3,116 goes, then the 3,764; at 33,205 the
        // 4,028 and the 4,177 are needed and stay.
        for expected in [3116, 3764] {
            let slot = drop(&worn, &pack, GOAL).unwrap();
            assert_eq!(pack[slot].timeout, expected);
            pack.remove(slot);
        }
        assert_eq!(drop(&worn, &pack, GOAL), None);
        // Pack order does not matter.
        let mut reversed = recorded_pack();
        reversed.reverse();
        assert_eq!(reversed[drop(&worn, &reversed, GOAL).unwrap()].timeout, 3116);
    }

    #[test]
    fn a_lantern_or_a_permanent_light_is_better_and_counts_its_own_fuel() {
        let pack = [torch(2000), torch(4000)];
        // A permanent light always meets the goal: every partial torch goes.
        assert_eq!(drop(&everburning(), &pack, GOAL), Some(0));
        // A full lantern and two flasks: 15,000 + 2 x 7,500 (each pour capped
        // at 15,000 - 999) plus 4,000 meets 30,000; the 2,000 goes.
        let mut fuelled = pack.to_vec();
        fuelled.push(oil(2));
        assert_eq!(drop(&lantern(15_000), &fuelled, GOAL), Some(0));
        // #1263: a lantern with no oil keeps its backup torches.
        assert_eq!(drop(&lantern(7_000), &pack, GOAL), None);
        // A Lantern of Brightness is better than a plain torch too.
        assert_eq!(drop(&everburning().with_light(1), &pack, GOAL), Some(0));
    }

    #[test]
    fn a_plain_worn_torch_is_not_better_and_keeps_its_partial_torches() {
        // The case of #1235: the shortest is burnt next instead.
        let pack = [BorgItem { iqty: 8, ..torch(FULL) }, torch(73), torch(3000)];
        assert_eq!(drop(&torch(FULL), &pack, GOAL), None);
    }

    #[test]
    fn only_a_plain_partial_torch_goes() {
        let worn = everburning();
        let mut inscribed = torch(1000);
        inscribed.desc[0] = b'{' as core::ffi::c_char;
        for kept in [
            torch(FULL),
            BorgItem { iqty: 3, ..torch(FULL) },
            brightness(1000),
            BorgItem { art_idx: 1, ..torch(1000) },
            BorgItem { needs_ident: true, ..torch(1000) },
            BorgItem { aware: false, ..torch(1000) },
            BorgItem { cursed: true, ..torch(1000) },
            inscribed,
            lantern(1000),
        ] {
            assert_eq!(drop(&worn, &[kept], GOAL), None);
        }
    }

    #[test]
    fn a_worn_light_that_is_cursed_out_or_running_out_is_not_better() {
        let pack = [torch(2000)];
        for worn in [
            blank_item(),
            BorgItem { cursed: true, ..everburning() },
            lantern(0),
            lantern(3),
            brightness(3),
        ] {
            assert_eq!(drop(&worn, &pack, 1), None);
        }
    }
}

#[cfg(test)]
mod spare_lantern_tests {
    use super::*;
    use crate::borg_item::blank_item;
    use crate::headers::list_object_flags_h::OF_LIGHT_2;

    const OIL: i32 = 1;
    /// object.txt / constants.txt: the most fuel a lamp holds.
    const CAPACITY: i64 = 15_000;

    fn lantern(timeout: i16) -> BorgItem {
        let mut item = blank_item();
        item.iqty = 1;
        item.tval = TV_LIGHT as u8;
        item.sval = 2;
        item.aware = true;
        item.timeout = timeout;
        for flag in [OF_TAKES_FUEL, OF_LIGHT_2] {
            let offset = (flag as i32 - engine::FLAG_START) as usize;
            item.flags[offset / 8] |= 1 << (offset % 8);
        }
        item
    }

    fn torch_item() -> BorgItem {
        let mut item = blank_item();
        item.iqty = 1;
        item.tval = TV_LIGHT as u8;
        item
    }

    fn oil(quantity: u8) -> BorgItem {
        let mut item = blank_item();
        item.iqty = quantity.into();
        item.tval = TV_FLASK as u8;
        item.sval = OIL as u8;
        item.aware = true;
        item.pval = 7500;
        item
    }

    #[test]
    fn a_plain_empty_shell_goes_while_a_fuelled_lantern_is_worn() {
        let worn = lantern(4824);
        let full = BorgItem { iqty: 2, ..lantern(7500) };
        let shell = lantern(0);
        // The Druid of #1413: two full lanterns, the shell and a flask.
        assert_eq!(empty_lantern_shell(&worn, &[full, shell, oil(1)]), Some(1));
        // Full spares are fuel; they never count as a shell.
        assert_eq!(empty_lantern_shell(&worn, &[full, oil(1)]), None);
    }

    #[test]
    fn the_shell_stays_when_it_could_be_the_only_lantern_or_is_special() {
        let shell = lantern(0);
        // An empty, cursed or non-lantern light worn: the shell may still be wanted.
        assert_eq!(empty_lantern_shell(&lantern(0), &[shell]), None);
        assert_eq!(empty_lantern_shell(&BorgItem { cursed: true, ..lantern(500) }, &[shell]), None);
        assert_eq!(empty_lantern_shell(&blank_item(), &[shell]), None);
        let torch = BorgItem { timeout: 500, ..torch_item() };
        assert_eq!(empty_lantern_shell(&torch, &[shell]), None);
        // Only a plain, known, clean shell no brighter than the worn lantern goes.
        let worn = lantern(500);
        let not_plain = [
            BorgItem { cursed: true, ..shell },
            BorgItem { ego_idx: 3, ..shell },
            BorgItem { art_idx: 3, ..shell },
            BorgItem { aware: false, ..shell },
            BorgItem { needs_ident: true, ..shell },
            BorgItem { iqty: 0, ..shell },
        ];
        for item in not_plain {
            assert_eq!(empty_lantern_shell(&worn, &[item]), None);
        }
        let mut inscribed = shell;
        inscribed.desc[0] = b'{' as core::ffi::c_char;
        assert_eq!(empty_lantern_shell(&worn, &[inscribed]), None);
        let mut curses = shell;
        curses.curses[1] = true;
        assert_eq!(empty_lantern_shell(&worn, &[curses]), None);
        let mut bright = shell;
        bright.modifiers[OBJ_MOD_LIGHT as usize] = 1;
        assert_eq!(empty_lantern_shell(&worn, &[bright]), None);
    }

    #[test]
    fn fuel_on_hand_is_the_worn_lantern_the_spare_lanterns_and_the_oil() {
        let worn = lantern(4824);
        let full = BorgItem { iqty: 2, ..lantern(7500) };
        // The listed stock of #1413: 4,824 worn, 15,000 in spares, 7,500 of oil.
        assert_eq!(lantern_fuel_on_hand(&worn, &[full, lantern(0), oil(1)], OIL, CAPACITY, LightSuit::Any), Some(27_324));
        // Cursed lanterns, another kind of flask and torches are no fuel for it.
        let cursed = BorgItem { cursed: true, ..lantern(7500) };
        let mut other_flask = oil(3);
        other_flask.sval = 9;
        let torch = BorgItem { timeout: 5000, ..torch_item() };
        assert_eq!(lantern_fuel_on_hand(&worn, &[cursed, other_flask, torch], OIL, CAPACITY, LightSuit::Any), Some(4_824));
        // A worn torch or empty slot has no lantern fuel to count.
        assert_eq!(lantern_fuel_on_hand(&torch, &[full], OIL, CAPACITY, LightSuit::Any), None);
        assert_eq!(lantern_fuel_on_hand(&blank_item(), &[full], OIL, CAPACITY, LightSuit::Any), None);
    }

    #[test]
    fn fuel_lost_at_the_lamps_capacity_is_not_counted() {
        // Review of #1415: 900 turns worn and two full 15,000-turn donors is
        // 30,900 turns if every donor turn counts. The Borg refuels at 999,
        // the lamp holds 15,000 and the donor is emptied, so each pour adds
        // 14,001 and the total is 28,902: under a 30,000-turn goal.
        let worn = lantern(900);
        let donors = BorgItem { iqty: 2, ..lantern(15_000) };
        assert_eq!(lantern_fuel_on_hand(&worn, &[donors], OIL, CAPACITY, LightSuit::Any), Some(28_902));
        assert!(28_902 < scaled_goal(20_000, 150));
        // Ordinary 7,500-turn donors and flasks lose nothing.
        let full = BorgItem { iqty: 2, ..lantern(7500) };
        assert_eq!(lantern_fuel_on_hand(&worn, &[full, oil(2)], OIL, CAPACITY, LightSuit::Any), Some(900 + 15_000 + 15_000));
    }

    #[test]
    fn full_spares_are_wanted_below_the_light_goal_and_skipped_at_it() {
        let worn = lantern(4824);
        let full = BorgItem { iqty: 2, ..lantern(7500) };
        let fuel = lantern_fuel_on_hand(&worn, &[full, oil(1)], OIL, CAPACITY, LightSuit::Any).unwrap();
        // The goal is the larger of the trip's turns and the reserve, scaled
        // while breadth-first exploration applies (20,000 at 150 percent).
        assert!(fuel >= scaled_goal(20_000, 100), "off: the reserve is met");
        assert!(fuel < scaled_goal(20_000, 150), "at 150 percent a third spare is still wanted");
        // A character that has burned most of its fuel takes every lantern.
        let low = lantern_fuel_on_hand(&lantern(900), &[oil(1)], OIL, CAPACITY, LightSuit::Any).unwrap();
        assert!(low < scaled_goal(20_000, 100));
    }
}

#[cfg(test)]
mod hallway_beam_tests {
    use super::*;
    use crate::headers::list_terrain_h::FEAT_FLOOR;

    #[test]
    fn unchanged_hallway_yields_and_a_changed_ray_can_be_lit() {
        let mut st = BorgState::default();
        (st.borg.c.x, st.borg.c.y) = (117, 22);
        let north = std::cell::Cell::new(FEAT_NONE as u8);
        let try_beam = |st: &mut BorgState, simulation, queue: fn(&mut BorgState, i32) -> bool| {
            try_hallway_beam(st, simulation, 1, false, true, |_, _, dy, _| {
                Some(vec![if dy == -1 { north.get() } else { FEAT_NONE as u8 }])
            }, queue)
        };
        let queue_north = |_: &mut BorgState, dir| {
            assert_eq!(dir, 8);
            true
        };
        let unexpected = |_: &mut BorgState, _| panic!("queued an unexpected beam");

        assert!(try_beam(&mut st, true, unexpected));
        assert!(!try_beam(&mut st, false, |_, _| false));
        assert!(try_beam(&mut st, false, queue_north));
        assert!(!try_beam(&mut st, true, unexpected));
        assert!(!try_beam(&mut st, false, unexpected));

        north.set(FEAT_FLOOR as u8);
        assert!(try_beam(&mut st, false, queue_north));
        assert!(!try_beam(&mut st, false, unexpected));
    }
}

#[cfg(test)]
mod light_only_tests {
    use super::{light_only_light, BorgItem};
    use crate::borg_item::blank_item;
    use crate::headers::list_object_flags_h::{OF_LIGHT_2, OF_LIGHT_3, OF_PROT_BLIND, OF_SEE_INVIS, OF_TAKES_FUEL};
    use crate::headers::list_object_modifiers_h::{OBJ_MOD_LIGHT, OBJ_MOD_STEALTH};
    use crate::headers::list_tvals_h::TV_LIGHT;
    use crate::engine;

    fn set(item: &mut BorgItem, flag: u32) {
        let bit = (flag as i32 - engine::FLAG_START) as usize;
        item.flags[bit / 8] |= 1 << (bit % 8);
    }

    /// `& Lantern~` (object.txt: `TAKES_FUEL | LIGHT_3`), known, clean.
    fn lantern() -> BorgItem {
        let mut item = blank_item();
        item.tval = TV_LIGHT as u8;
        item.iqty = 1;
        item.aware = true;
        item.ident = true;
        item.weight = 50;
        set(&mut item, OF_TAKES_FUEL);
        set(&mut item, OF_LIGHT_3);
        item
    }

    /// #1540: a plain lantern, a Torch and a Lantern of Brightness
    /// (ego_item.txt: `values:LIGHT[1]`, nothing else) are light and nothing
    /// else; so is an Everburning one.
    #[test]
    fn a_light_with_only_light_properties_is_light_only() {
        let plain = lantern();
        assert!(light_only_light(&plain));
        let mut brightness = lantern();
        brightness.ego_idx = 1;
        brightness.modifiers[OBJ_MOD_LIGHT as usize] = 1;
        assert!(light_only_light(&brightness));
        let mut torch = blank_item();
        torch.tval = TV_LIGHT as u8;
        torch.iqty = 1;
        torch.aware = true;
        torch.ident = true;
        set(&mut torch, OF_LIGHT_2);
        assert!(light_only_light(&torch));
        let mut everburning = lantern();
        set(&mut everburning, crate::headers::list_object_flags_h::OF_NO_FUEL);
        assert!(light_only_light(&everburning));
    }

    /// #1540: every property beyond light, and every doubt about the item,
    /// keeps it: a Lantern of Shadows (stealth, a resistance), of True Sight
    /// (see invisible, blindness protection), an activation, an artifact, a
    /// curse, a rune still to learn, an inscription, and another tval.
    #[test]
    fn anything_beyond_light_or_still_unknown_is_not_light_only() {
        let mut shadows = lantern();
        shadows.modifiers[OBJ_MOD_STEALTH as usize] = 2;
        assert!(!light_only_light(&shadows));
        let mut resist = lantern();
        resist.el_info[3].res_level = 1;
        assert!(!light_only_light(&resist));
        let mut true_sight = lantern();
        set(&mut true_sight, OF_SEE_INVIS);
        set(&mut true_sight, OF_PROT_BLIND);
        assert!(!light_only_light(&true_sight));
        let mut flagged = lantern();
        set(&mut flagged, OF_SEE_INVIS);
        assert!(!light_only_light(&flagged));
        let mut activation = lantern();
        activation.activ_idx = 1;
        assert!(!light_only_light(&activation));
        let mut artifact = lantern();
        artifact.art_idx = 1;
        assert!(!light_only_light(&artifact));
        let mut cursed = lantern();
        cursed.cursed = true;
        assert!(!light_only_light(&cursed));
        let mut curse_rune = lantern();
        curse_rune.curses[0] = true;
        assert!(!light_only_light(&curse_rune));
        let mut unassessed = lantern();
        unassessed.ident = false;
        assert!(!light_only_light(&unassessed));
        let mut needs_id = lantern();
        needs_id.needs_ident = true;
        assert!(!light_only_light(&needs_id));
        let mut unknown_rune = lantern();
        for (dest, &src) in unknown_rune.desc.iter_mut().zip(b"Lantern (7500 turns) {??}") {
            *dest = src as core::ffi::c_char;
        }
        assert!(!light_only_light(&unknown_rune));
        let mut unaware = lantern();
        unaware.aware = false;
        assert!(!light_only_light(&unaware));
        let mut empty = lantern();
        empty.iqty = 0;
        assert!(!light_only_light(&empty));
        let mut flask = lantern();
        flask.tval = crate::headers::list_tvals_h::TV_FLASK as u8;
        assert!(!light_only_light(&flask));
    }
}

/// borg-reborn-rs (#1589): the light a class can use. The numbers are the
/// engine's: a Lantern of Shadows is `TAKES_FUEL | LIGHT_3` with
/// `STEALTH[d2] | RES_LIGHT[1] | LIGHT[-4]` (ego_item.txt:136-143), so it
/// adds -1 to `cur_light` (player-calcs.c:calc_light), and an Unlight
/// character sees `2 + level / 6 - cur_light` squares when `cur_light` is at
/// most 1 (cave-view.c:update_view_one).
#[cfg(test)]
mod class_vision_tests {
    use super::*;
    use crate::borg_item::blank_item;
    use crate::headers::list_object_modifiers_h::OBJ_MOD_STEALTH;

    const TORCH: i32 = 1;
    const LANTERN: i32 = 2;

    fn set(item: &mut BorgItem, flag: u32) {
        let bit = (flag as i32 - engine::FLAG_START) as usize;
        item.flags[bit / 8] |= 1 << (bit % 8);
    }

    fn light(sval: i32, timeout: i16, flags: &[u32]) -> BorgItem {
        let mut item = blank_item();
        item.iqty = 1;
        item.tval = TV_LIGHT as u8;
        item.sval = sval as u8;
        item.timeout = timeout;
        item.aware = true;
        item.ident = true;
        for &flag in flags {
            set(&mut item, flag);
        }
        item
    }

    fn lantern(timeout: i16) -> BorgItem {
        light(LANTERN, timeout, &[OF_TAKES_FUEL, OF_LIGHT_3])
    }

    fn brightness(timeout: i16) -> BorgItem {
        let mut item = lantern(timeout);
        item.modifiers[OBJ_MOD_LIGHT as usize] = 1;
        item
    }

    fn shadows(timeout: i16) -> BorgItem {
        let mut item = lantern(timeout);
        item.modifiers[OBJ_MOD_LIGHT as usize] = -4;
        item.modifiers[OBJ_MOD_STEALTH as usize] = 2;
        item
    }

    fn everburning() -> BorgItem {
        light(LANTERN, 0, &[OF_LIGHT_3, OF_NO_FUEL])
    }

    fn torch(timeout: i16) -> BorgItem {
        light(TORCH, timeout, &[OF_BURNS_OUT, OF_LIGHT_2])
    }

    /// `2 + level / 6 - cur_light` while `cur_light` is at most 1, the engine's
    /// unlight radius; 0 when the light is too bright for it.
    fn unlight_sight(cur_light: i32, level: i32) -> i32 {
        if cur_light <= 1 { 2 + level / 6 - cur_light } else { 0 }
    }

    #[test]
    fn the_lantern_of_shadows_adds_minus_one_and_nothing_without_fuel() {
        assert_eq!(engine_light(&shadows(7500), false), -1);
        assert_eq!(engine_light(&shadows(7500), true), -1, "a negative modifier is not adjusted");
        assert_eq!(engine_light(&shadows(0), true), 0, "a lantern with no fuel gives no light");
        assert_eq!(engine_light(&lantern(7500), true), 3);
        assert_eq!(engine_light(&lantern(0), false), 0);
        assert_eq!(engine_light(&everburning(), true), 3, "no fuel is needed");
        assert_eq!(engine_light(&torch(5000), false), 2);
        // player-calcs.c:1631-1634: an Unlight class's +1 gear gives one less.
        assert_eq!(engine_light(&brightness(7500), false), 4);
        assert_eq!(engine_light(&brightness(7500), true), 3);
        assert_eq!(engine_light(&blank_item(), true), 0, "an empty slot");
    }

    #[test]
    fn the_lantern_of_shadows_extends_unlight_sight_and_a_plain_lantern_ends_it() {
        let level = 24;
        let empty = kit_light(&[blank_item()], true);
        let dark = kit_light(&[shadows(7500)], true);
        let lit = kit_light(&[lantern(7500)], true);
        assert_eq!((empty, dark, lit), (0, -1, 3));
        assert_eq!(unlight_sight(empty, level), 6);
        assert_eq!(unlight_sight(dark, level), 7, "one square more than an empty slot");
        assert_eq!(unlight_sight(lit, level), 0, "lit: the special radius is gone");
        // Other worn light adds in: the Shadows lantern cancels a +1 amulet.
        let mut amulet = blank_item();
        amulet.iqty = 1;
        amulet.modifiers[OBJ_MOD_LIGHT as usize] = 1;
        assert_eq!(kit_light(&[amulet, shadows(7500)], true), -1, "the amulet's +1 gives 0 here");
        assert_eq!(kit_light(&[amulet], true), 0);
    }

    #[test]
    fn a_lit_class_wants_a_light_that_gives_light() {
        let lit = LightSuit::Lit;
        assert!(lit.serves(&lantern(7500)));
        assert!(lit.serves(&torch(5000)));
        assert!(lit.serves(&everburning()));
        assert!(lit.serves(&brightness(7500)));
        assert!(!lit.serves(&shadows(7500)), "LIGHT[-4] cancels the lantern's +3");
        assert!(LightSuit::Any.serves(&shadows(7500)), "the earlier play");
    }

    #[test]
    fn the_necromancer_wants_a_light_that_lowers_the_kit_s_light() {
        let unlit = LightSuit::Unlit;
        assert!(unlit.serves(&shadows(7500)));
        assert!(!unlit.serves(&lantern(7500)));
        assert!(!unlit.serves(&torch(5000)));
        assert!(!unlit.serves(&everburning()));
        assert!(!unlit.serves(&brightness(7500)), "3 + 1 - 1: still a lit lantern");
    }

    #[test]
    fn a_ranger_does_not_take_a_lantern_of_shadows_for_a_light() {
        // The recorded Ranger wore an Everburning Lantern and carried a Lantern
        // of Shadows (#1589). Other worn gear lighting 3 squares made the spare
        // "leave a positive radius" (3 - 1 = 2); a Ranger who lost the
        // Everburning one is no better lit by it.
        let pack = [shadows(7500)];
        let burnt_out = blank_item();
        assert_eq!(best_light(&pack, 3, light_powered, None, LightSuit::Any), Some(0));
        assert_eq!(best_light(&pack, 3, light_powered, None, LightSuit::Lit), None);
        assert_eq!(uncursed_light_replacement(&burnt_out, &pack, 3, None, LightSuit::Lit), None);
        assert!(!has_clean_spare(&burnt_out, &pack, 3, LightSuit::Lit), "no illumination backup");
        assert!(has_clean_spare(&burnt_out, &pack, 3, LightSuit::Any));
        assert_eq!(light_action(&burnt_out, &pack, 1, 3, None, LightSuit::Lit), None);
        assert_eq!(
            light_maintenance(&burnt_out, &pack, TORCH, LANTERN, 1, None, LightSuit::Lit),
            LightMaintenance::UnmetNeed,
        );
        // A working light still goes first, and a Ranger's torch is still worn.
        let pack = [shadows(7500), torch(2000), lantern(7500)];
        assert_eq!(best_light(&pack, 0, light_powered, None, LightSuit::Lit), Some(2));
        assert_eq!(best_light(&pack[..2], 0, light_powered, None, LightSuit::Lit), Some(1));
    }

    #[test]
    fn the_necromancer_picks_the_lantern_of_shadows_and_leaves_the_plain_ones() {
        let unlit = LightSuit::Unlit;
        let pack = [lantern(7500), shadows(7500), torch(5000)];
        assert_eq!(best_light(&pack, 0, light_powered, None, unlit), Some(1));
        assert_eq!(best_light(&[pack[0], pack[2]], 0, light_powered, None, unlit), None);
        // The wear radius test does not apply: its light is below 1.
        assert_eq!(best_light(&[shadows(7500)], 0, light_powered, None, unlit), Some(0));
        // No fuel, no light: it is not a lantern to wear.
        assert_eq!(best_light(&[shadows(0)], 0, light_powered, None, unlit), None);
    }

    #[test]
    fn a_spare_lantern_of_shadows_is_unsuitable_for_a_lit_class_only() {
        let lit = LightSuit::Lit;
        assert!(unsuitable_for(lit, &shadows(7500)));
        assert!(!unsuitable_for(lit, &lantern(7500)), "a working light is a backup");
        assert!(!unsuitable_for(lit, &torch(5000)));
        assert!(!unsuitable_for(LightSuit::Unlit, &shadows(7500)), "the Necromancer wears it");
        assert!(!unsuitable_for(LightSuit::Any, &shadows(7500)), "the earlier play");
        // Pieces with their own paths are left to them.
        let mut unknown = shadows(7500);
        unknown.needs_ident = true;
        assert!(!unsuitable_for(lit, &unknown), "unknown runes: the town identifies it");
        let mut cursed = shadows(7500);
        cursed.cursed = true;
        assert!(!unsuitable_for(lit, &cursed));
        let mut artifact = shadows(7500);
        artifact.art_idx = 1;
        assert!(!unsuitable_for(lit, &artifact));
        let mut unaware = shadows(7500);
        unaware.aware = false;
        assert!(!unsuitable_for(lit, &unaware));
    }

    #[test]
    fn the_towns_light_counting_leaves_out_a_light_that_gives_no_light() {
        // Review of #1594: the carried-light count, the urgent Light need and
        // the light reserve ask `counts_for`.
        assert!(!counts_for(LightSuit::Lit, &shadows(7500)), "not a light source for a Ranger");
        assert!(counts_for(LightSuit::Lit, &lantern(7500)));
        assert!(counts_for(LightSuit::Lit, &torch(5000)));
        assert!(counts_for(LightSuit::Unlit, &lantern(7500)), "the Necromancer's counting is unchanged");
        assert!(counts_for(LightSuit::Any, &shadows(7500)), "the earlier play");
    }

    #[test]
    fn a_cursed_lantern_s_fuel_does_not_go_into_a_worn_lantern_of_shadows() {
        // Re-review of #1594: other worn gear leaves a positive radius, the
        // worn Shadows lantern is partly fuelled and a cursed lantern is the
        // only donor.
        let worn = shadows(1200);
        let mut donor = lantern(7500);
        donor.cursed = true;
        let pack = [donor];
        assert!(can_use_cursed_lantern_fuel(&worn, &pack, 0, 1, 3, 15000, LightSuit::Any), "the earlier play");
        assert!(!can_use_cursed_lantern_fuel(&worn, &pack, 0, 1, 3, 15000, LightSuit::Lit));
        assert!(can_use_cursed_lantern_fuel(&lantern(1200), &pack, 0, 1, 3, 15000, LightSuit::Lit),
            "a plain worn lantern is still refuelled");
    }

    #[test]
    fn a_carried_lantern_of_shadows_is_no_reserve_for_a_rangers_torch() {
        // Re-review of #1594: a worn torch with 4,000 turns and a fuelled
        // Lantern of Shadows in the pack. For a goal of 10,000 turns the
        // reserve is short for a Ranger; it was not (4,000 + 7,500).
        let worn = torch(4000);
        let pack = [shadows(7500)];
        assert_eq!(torch_reserve_turns(&worn, &pack, LightSuit::Any), 11500, "the earlier play");
        assert_eq!(torch_reserve_turns(&worn, &pack, LightSuit::Lit), 4000);
        // A working lantern and torch still count.
        let pack = [lantern(7500), torch(1000)];
        assert_eq!(torch_reserve_turns(&worn, &pack, LightSuit::Lit), 4000 + 7500 + 1000);
    }

    #[test]
    fn a_worn_lantern_of_shadows_is_no_receiver_for_oil_or_a_floor_lantern() {
        // Re-review of #1594: a Ranger wearing a Lantern of Shadows with oil
        // in the pack. The oil does not light it, so a working floor lantern
        // is still worth the walk and the oil is no kept reserve.
        let mut flask = blank_item();
        flask.iqty = 3;
        flask.tval = TV_FLASK as u8;
        flask.sval = 1;
        flask.pval = 7500;
        let pack = [flask];
        let worn = shadows(500);
        assert!(skips_floor_lantern(LightSuit::Any, &worn, &pack, 1, 15000, 20000), "the earlier play");
        assert!(!skips_floor_lantern(LightSuit::Lit, &worn, &pack, 1, 15000, 20000));
        assert!(skips_floor_lantern(LightSuit::Lit, &lantern(500), &pack, 1, 15000, 20000),
            "a worn lantern that lights is still refuelled from the oil");
        assert_eq!(fuel_without(&worn, &pack, 0, 1, LightSuit::Any), Some(500));
        assert_eq!(fuel_without(&worn, &pack, 0, 1, LightSuit::Lit), None, "the oil is no reserve to keep");
        assert_eq!(fuel_without(&lantern(500), &pack, 0, 1, LightSuit::Lit), Some(500));
        // A carried Lantern of Shadows is no fuel donor's stack to keep either.
        let spare = [shadows(7500), lantern(3000)];
        assert_eq!(fuel_without(&torch(500), &spare, 0, 1, LightSuit::Lit), None);
        assert_eq!(fuel_without(&torch(500), &spare, 1, 1, LightSuit::Lit), Some(500));
    }

    #[test]
    fn a_carried_lantern_of_shadows_is_no_fuel_donor_for_the_pickup_or_torch_reserve() {
        // Second re-review of #1594: a Ranger wears a plain lantern and carries
        // a fuelled Lantern of Shadows. It can pour its fuel in, but
        // `surplus_light` releases it, so the floor-lantern skip and the
        // torch drop must not count it.
        let worn = lantern(500);
        let pack = [shadows(7500)];
        assert_eq!(lantern_fuel_on_hand(&worn, &pack, 1, 15000, LightSuit::Any), Some(500 + 7500), "the earlier play");
        assert_eq!(lantern_fuel_on_hand(&worn, &pack, 1, 15000, LightSuit::Lit), Some(500));
        assert!(skips_floor_lantern(LightSuit::Any, &worn, &pack, 1, 15000, 6000));
        assert!(!skips_floor_lantern(LightSuit::Lit, &worn, &pack, 1, 15000, 6000), "pick the floor lantern up");
        // A usable donor still counts, and so does a Shadows lantern whose runes are unknown
        // (the cleanup leaves it for the town to identify).
        assert_eq!(lantern_fuel_on_hand(&worn, &[lantern(7500)], 1, 15000, LightSuit::Lit), Some(500 + 7500));
        let mut unknown = shadows(7500);
        unknown.needs_ident = true;
        assert_eq!(lantern_fuel_on_hand(&worn, &[unknown], 1, 15000, LightSuit::Lit), Some(500 + 7500));
        // The torch drop counts the same way: with a Shadows donor the worn plain
        // lantern's reserve is its own fuel.
        let pack = [shadows(7500), torch(1000)];
        let kept = droppable_partial_torches(&worn, &pack, TORCH, 1, 5000, 15000, 7000, LightSuit::Lit);
        let dropped = droppable_partial_torches(&worn, &pack, TORCH, 1, 5000, 15000, 7000, LightSuit::Any);
        assert!(kept.is_empty() && dropped == [1], "{kept:?} {dropped:?}");
    }

    #[test]
    fn recovery_lights_the_torch_instead_of_refuelling_a_lantern_that_gives_no_light() {
        // Review of #1594: a worn drained Lantern of Shadows, a Flask of Oil and
        // a working torch. Refuelling the lantern costs the oil and a turn and
        // leaves the Ranger in the dark.
        let worn = shadows(0);
        let mut flask = blank_item();
        flask.iqty = 1;
        flask.tval = TV_FLASK as u8;
        flask.sval = 1;
        let pack = [flask, torch(2000)];
        assert_eq!(light_action(&worn, &pack, 1, 0, None, LightSuit::Lit), Some(LightAction::Wear(1)));
        assert_eq!(light_action(&worn, &pack, 1, 0, None, LightSuit::Any), Some(LightAction::Refuel(0)),
            "the earlier play");
        // A plain drained lantern is still refuelled, and a Necromancer's Shadows lantern too.
        assert_eq!(light_action(&lantern(0), &pack, 1, 0, None, LightSuit::Lit), Some(LightAction::Refuel(0)));
        assert_eq!(light_action(&worn, &pack, 1, 0, None, LightSuit::Unlit), Some(LightAction::Refuel(0)));
        // The departure maintenance does not top up a low lantern of Shadows either.
        assert_eq!(light_maintenance(&shadows(500), &pack, TORCH, LANTERN, 1, None, LightSuit::Lit),
            LightMaintenance::NoNeed);
        assert_eq!(light_maintenance(&lantern(500), &pack, TORCH, LANTERN, 1, None, LightSuit::Lit),
            LightMaintenance::RefuelLantern);
    }
}
