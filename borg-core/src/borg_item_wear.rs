//! Port of `borg-item-wear.c`: wearing, swapping and removing equipment.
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
//!
//! The "what if" evaluations change `st.items.items` in place, call
//! `borg_notice` / `borg_power` / `borg_danger`, and restore the slots
//! from `safe_items` exactly as C does. Struct copies copy the `note`
//! reference (`borg_item::NoteRef`), so a copied item's note reads the
//! *live origin's* current `desc`, as C's copied pointer does: e.g. the
//! pack hole holding the old equipment reads the candidate's `desc` while
//! the candidate is worn (review of 4c06cec08, finding 1).

// borg-reborn-rs (#433): neutral M13 inventory policy parameters.
use crate::params::{value as param, Param};
use crate::borg::BorgBest;
use crate::borg_danger::borg_danger;
use crate::borg_inventory::{borg_first_empty_inventory_slot, borg_item_worth_id, borg_wield_slot};
use crate::borg_io::{borg_keypress, borg_note, borg_note_bytes, ESCAPE, KC_ENTER};
use crate::borg_item::{inven_wield, quiver_end, quiver_start};
use crate::borg_item_analyze::borg_ego_has_random_power;
use crate::borg_item_id::borg_item_note_needs_id;
use crate::borg_light::{burning_torch, light_contribution, shorter_torch};
use crate::borg_magic::{borg_spell, borg_spell_legal};
use crate::borg_power::borg_power;
use crate::borg_store::{borg_home_full, borg_inventory_full, BORG_HOME, SHOP_MENU_ITEMS};
use crate::borg_flow_misc;
use crate::engine;
use crate::borg_headers::borg_h::BORG_VERBOSE;
use crate::borg_headers::borg_item_h::borg_item;
use crate::borg_headers::borg_magic_h::IDENTIFY_RUNE;
use crate::borg_headers::borg_trait_h::{
    BI_CDEPTH, BI_CURSP, BI_FRACT, BI_ISENCUMB, BI_ISHUNGRY, BI_ISWEAK, BI_MAXDEPTH,
    BI_QUIVER_SLOTS, BI_RBLIND, BI_RCONF, BI_RDARK, BI_RLITE, BI_SAV,
};
use crate::headers::list_options_h::OPT_birth_randarts;
use crate::headers::list_stats_h::OBJ_MOD_STR;
use crate::headers::list_tvals_h::*;
use crate::headers::ui_event_h::keycode_t;
use crate::state::BorgState;

/// borg-item-wear.c globals: the artifacts worn recently, to avoid
/// wear/take-off loops.
#[derive(Default)]
pub struct WearState {
    /// `track_worn_num`
    pub track_worn_num: i16,
    /// `track_worn_size`
    pub track_worn_size: i16,
    /// `track_worn_name1`: `track_worn_size` artifact indexes (empty = NULL).
    pub track_worn_name1: Vec<u8>,
    /// `track_worn_time` (an `int16_t`: `borg.time.now` is truncated).
    pub track_worn_time: i16,
}

/// `INVEN_RIGHT`
fn inven_right() -> i32 {
    inven_wield() + 2
}

/// `INVEN_LEFT`
fn inven_left() -> i32 {
    inven_wield() + 3
}

/// `PACK_SLOTS`: the pack slots not taken by the quiver.
fn pack_slots(st: &BorgState) -> i32 {
    i32::from(engine::z_info().pack_size) - st.borg.tr(BI_QUIVER_SLOTS)
}

/// `borg_timer(t)`: the turns since `t`.
fn borg_timer(st: &BorgState, t: i32) -> i32 {
    st.borg.time.now - t
}

/// `all_letters_nohjkl[i]` as a key (a C `char` widened to `keycode_t`).
fn letter(i: i32) -> keycode_t {
    engine::all_letters_nohjkl(i) as i8 as keycode_t
}

/// `all_letters_nohjkl[swap]` in `borg_backup_swap`, where `swap` can be
/// -1 (an armour swap with no weapon swap, see docs/c-bugs.md). C then
/// reads the byte before the array: in both the C and the Rust build that
/// is alignment padding (0; checked with `objdump` on the harness
/// binaries), so the key is 0 and `borg_keypress` refuses it with its
/// "BAD KEY" note.
fn swap_letter(swap: i32) -> keycode_t {
    if swap == -1 {
        return 0;
    }
    letter(swap)
}

/// The bytes of a C `desc` buffer, up to its NUL (`%s`).
fn desc(item: &borg_item) -> Vec<u8> {
    item.desc.iter().take_while(|&&c| c != 0).map(|&c| c as u8).collect()
}

/// `borg_note(format(fmt, desc))` with one `%s` (written as `{}`).
fn note_desc(st: &mut BorgState, before: &str, item: &borg_item, after: &str) {
    let mut s = before.as_bytes().to_vec();
    s.extend_from_slice(&desc(item));
    s.extend_from_slice(after.as_bytes());
    borg_note_bytes(st, &s);
}

/// `OPT(player, birth_randarts)`
fn randarts() -> bool {
    engine::player_opt(OPT_birth_randarts)
}

/// `borg_danger(borg.c.y, borg.c.x, 1, true, false)`: the danger here.
fn danger_here(st: &mut BorgState) -> i32 {
    let (y, x) = (st.borg.c.y, st.borg.c.x);
    borg_danger(st, y, x, 1, true, false)
}

/// `memcpy(&borg_items[to], &safe_items[from], sizeof(borg_item))`
fn from_safe(st: &mut BorgState, to: i32, from: i32) {
    st.items.items[to as usize] = st.items.safe_items[from as usize];
}

/// `borg_items[i].iqty--` / `++` (an `uint8_t`).
fn add_iqty(st: &mut BorgState, i: i32, d: i8) {
    let q = &mut st.items.items[i as usize].iqty;
    *q = q.wrapping_add_signed(d);
}

/// `borg.antibounce_count++` (an `int16_t`).
fn antibounce(st: &mut BorgState) {
    st.borg.antibounce_count = st.borg.antibounce_count.wrapping_add(1);
}

/// `long` arithmetic stored back into an `int`: `(int)(a + b)`.
fn add_long(a: i32, b: i64) -> i32 {
    (i64::from(a) + b) as i32
}

/// Identify items if possible (`borg_test_stuff`).
///
/// Note that "borg_parse()" will "cancel" the identification if it
/// detects a "You failed..." message.  This is VERY important!!!
/// Otherwise the "identify" might induce bizarre actions by sending
/// the "index" of an item as a command.
///
/// We instantly identify items known to be "good" (or "terrible"), and
/// most un-aware and un-known items as soon as possible.
pub fn borg_test_stuff(st: &mut BorgState) -> bool {
    let mut b_i: i32 = -1;
    let mut b_v: i32 = -1;
    let mut inv_item_needs_id = false;
    let free_id = borg_spell_legal(st, IDENTIFY_RUNE);

    /* don't ID stuff when you can't recover spent spell point immediately */
    if st.borg.tr(BI_CURSP) < param(Param::wear_identify_min_sp) && borg_spell_legal(st, IDENTIFY_RUNE) && {
        let (y, x) = (st.borg.c.y, st.borg.c.x);
        !borg_flow_misc::borg_check_rest(st, y, x)
    } {
        return false;
    }

    /* No ID if in danger */
    if danger_here(st) > param(Param::wear_identify_max_danger) {
        return false;
    }

    /* Look for an item to identify (equipment) */
    for i in inven_wield()..quiver_end() {
        let mut v: i32 = 0;
        let item = &st.items.items[i as usize];

        /* Skip empty items */
        if item.iqty == 0 {
            continue;
        }
        if !item.needs_ident {
            continue;
        }

        /* Preferentially ID egos and artifacts */
        if item.art_idx != 0 {
            v = add_long(item.value, i64::from(param(Param::wear_identify_artifact_bonus)));
        }

        if borg_ego_has_random_power(usize::from(item.ego_idx)) {
            v = add_long(item.value, i64::from(param(Param::wear_identify_ego_bonus)));
        }

        /* Prioritize the ID */
        if borg_item_note_needs_id(st, item) {
            v = add_long(item.value, i64::from(param(Param::wear_identify_magic_bonus)));
        }

        /* Ignore */
        if v == 0 {
            continue;
        }

        /* Track the best */
        if v <= b_v {
            continue;
        }

        /* Track it */
        b_i = i;
        b_v = v;
    }

    /* Look for an item to identify  */
    for i in 0..quiver_end() {
        let mut v: i32 = 0;
        let item = st.items.items[i as usize];

        /* Skip empty and ID'd items */
        if item.iqty == 0 {
            continue;
        }
        if !item.needs_ident {
            continue;
        }

        if i < inven_wield() {
            inv_item_needs_id = true;
        }

        /* Preferentially ID artifacts */
        if item.art_idx != 0 {
            v = add_long(item.value, i64::from(param(Param::wear_identify_artifact_bonus)));
        }

        /* Identify "good" items */
        if borg_item_note_needs_id(st, &item) {
            v = add_long(item.value, i64::from(param(Param::wear_identify_magic_bonus)));
        } else if free_id || borg_item_worth_id(st, &item) {
            v = item.value;
        }

        /* Reward "unaware" items */
        if !item.aware {
            let maxdepth = i64::from(st.borg.tr(BI_MAXDEPTH));
            /* Analyze the type */
            match u32::from(item.tval) {
                TV_RING | TV_AMULET => v = add_long(v, maxdepth * i64::from(param(Param::wear_identify_jewelry_depth_weight))),
                TV_ROD => v = add_long(v, maxdepth * i64::from(param(Param::wear_identify_rod_depth_weight))),
                TV_WAND | TV_STAFF => v = add_long(v, maxdepth * i64::from(param(Param::wear_identify_device_depth_weight))),
                TV_POTION | TV_SCROLL => {
                    /* Boring levels */
                    if maxdepth >= i64::from(param(Param::wear_identify_consumable_min_depth)) {
                        /* Reward depth */
                        v = add_long(v, maxdepth * i64::from(param(Param::wear_identify_consumable_depth_weight)));
                    }
                }
                TV_FOOD => v = add_long(v, maxdepth * i64::from(param(Param::wear_identify_food_depth_weight))),
                _ => {}
            }
        }

        /* Ignore */
        if v == 0 {
            continue;
        }

        /* Track the best */
        if v <= b_v {
            continue;
        }

        /* Track it */
        b_i = i;
        b_v = v;
    }

    /* Found something */
    if b_i >= 0 {
        /* Use an item to identify */
        let sv = st.item_val.sv_scroll_identify;
        if borg_spell(st, IDENTIFY_RUNE) || crate::borg_item_use::borg_read_scroll(st, sv) {
            /* Log -- may be cancelled */
            let item = st.items.items[b_i as usize];
            note_desc(st, "# Identifying ", &item, ".");

            if b_i >= inven_wield() && b_i < quiver_start() {
                /* Equipment */
                if inv_item_needs_id {
                    borg_keypress(st, keycode_t::from(b'/'));
                }

                /* Select the item */
                borg_keypress(st, letter(b_i - inven_wield()));
            } else if b_i >= quiver_start() {
                /* Select quiver */
                borg_keypress(st, keycode_t::from(b'|'));

                /* Select the item (I2D) */
                borg_keypress(st, (b_i - quiver_start() + i32::from(b'0')) as keycode_t);
            } else {
                /* Inventory: select the item */
                borg_keypress(st, letter(b_i));
            }

            borg_keypress(st, ESCAPE);

            return true;
        }
    }

    /* Nothing to do */
    false
}

/// Make sure that, if possible, the "best" ring is on the "right" (tight)
/// finger (`borg_swap_rings`), so that the other functions can assume the
/// right ring is "good for us" and should never be removed.
pub fn borg_swap_rings(st: &mut BorgState) -> bool {
    let hole = borg_first_empty_inventory_slot(st);
    let left = inven_left();
    let right = inven_right();

    /*** Check conditions ***/

    /* Require two empty slots */
    if hole == -1 {
        return false;
    }

    if (hole + 1) >= pack_slots(st) {
        return false;
    }

    /* Forbid if been sitting on level forever */
    /*    Just come back and work through the loop later */
    if borg_timer(st, st.borg.time.level) > param(Param::wear_ring_reorder_max_turns) {
        return false;
    }
    if st.borg.tr(BI_CDEPTH) != 0 {
        return false;
    }

    /*** Remove naked "loose" rings ***/

    /* Remove any naked loose ring */
    {
        let items = &st.items.items;
        if items[left as usize].iqty != 0
            && items[right as usize].iqty == 0
            && !items[left as usize].one_ring
        {
            /* Log */
            borg_note(st, "# Taking off naked loose ring.");

            /* Remove it */
            borg_keypress(st, keycode_t::from(b't'));
            borg_keypress(st, letter(left - inven_wield()));

            /* Success */
            return true;
        }
    }

    /*** Check conditions ***/

    /* Require "tight" ring */
    if st.items.items[right as usize].iqty == 0 {
        return false;
    }

    /* Cannot remove the One Ring */
    if st.items.items[right as usize].one_ring {
        return false;
    }

    /*** Remove nasty "tight" rings ***/

    let v1: i32 = if st.items.items[left as usize].iqty == 0 {
        /* Take off the ring */
        st.items.items[hole as usize] = st.items.items[left as usize];

        /* Erase left ring */
        st.items.items[left as usize].iqty = 0;

        /* Examine the inventory */
        crate::borg_trait::borg_notice(st, true);

        /* Evaluate the inventory */
        let v1 = borg_power(st);

        /* Restore the ring */
        from_safe(st, left, left);

        /* Restore the hole */
        st.items.items[hole as usize].iqty = 0;
        v1
    } else {
        st.borg.power
    };

    /*** Consider taking off the "right" ring ***/

    /* Take off the ring */
    st.items.items[hole as usize] = st.items.items[right as usize];

    /* Erase the ring */
    st.items.items[right as usize].iqty = 0;

    /* Examine the inventory */
    crate::borg_trait::borg_notice(st, false);

    /* Evaluate the inventory */
    let v2 = borg_power(st);

    /* Restore the ring */
    from_safe(st, right, right);

    /* Restore the hole */
    st.items.items[hole as usize].iqty = 0;

    /*** Swap rings if necessary ***/

    /* Remove "useless" ring */
    if v2 > v1 {
        /* Log */
        borg_note(st, "# Taking off less valuable right ring.");

        /* Take it off */
        if st.items.items[right as usize].iqty != 0 {
            borg_keypress(st, keycode_t::from(b't'));
            borg_keypress(st, letter(right - inven_wield()));
        }

        /* make sure one is on the left */
        if st.items.items[left as usize].iqty != 0 {
            borg_note(st, "# Taking off more valuable left ring.");
            borg_keypress(st, keycode_t::from(b't'));
            borg_keypress(st, letter(left - inven_wield()));
        }

        /* Success */
        return true;
    }

    /* fix the inventory */
    crate::borg_trait::borg_notice(st, true);

    /* Nope */
    false
}

/// Place our "best" ring on the "tight" finger if needed
/// (`borg_wear_rings`): each ring is tried on the left hand and the one
/// that gives the most "power" is worn. Only used when both ring fingers
/// are empty.
pub fn borg_wear_rings(st: &mut BorgState) -> bool {
    let hole = borg_first_empty_inventory_slot(st);
    let left = inven_left() as usize;

    let mut b_p: i32 = 0;
    let mut b_i: i32 = -1;

    let mut fix = false;

    if hole == -1 {
        return false;
    }

    /* Require no rings */
    if st.items.items[left].iqty != 0 {
        return false;
    }
    if st.items.items[inven_right() as usize].iqty != 0 {
        return false;
    }

    /* Require two empty slots */
    if hole + 1 >= pack_slots(st) {
        return false;
    }
    if st.items.items[(hole + 1) as usize].iqty != 0 {
        return false;
    }

    /* hack prevent the swap till you drop loop */
    if st.borg.tr(BI_ISHUNGRY) != 0 || st.borg.tr(BI_ISWEAK) != 0 {
        return false;
    }

    /* Forbid if been sitting on level forever */
    /*    Just come back and work through the loop later */
    if borg_timer(st, st.borg.time.level) > param(Param::wear_ring_select_max_turns) {
        return false;
    }

    /* Scan inventory */
    for i in 0..inven_wield() {
        let item = &st.items.items[i as usize];

        /* Skip empty items */
        if item.iqty == 0 {
            continue;
        }

        /* Require aware */
        if !item.aware {
            continue;
        }

        /* Ignore "worthless" items */
        if item.value == 0 {
            continue;
        }

        /* skip artifact rings not star id'd  */
        if randarts() && !item.ident && item.art_idx != 0 {
            continue;
        }

        /* Only process "rings" */
        if u32::from(item.tval) != TV_RING {
            continue;
        }

        /* Wear new item */
        st.items.items[left] = st.items.items[i as usize];

        /* Only a single item */
        st.items.items[left].iqty = 1;

        /* Reduce the inventory quantity by one */
        add_iqty(st, i, -1);

        /* Fix later */
        fix = true;

        /* Examine the inventory */
        crate::borg_trait::borg_notice(st, true);

        /* Evaluate the inventory */
        let mut p = borg_power(st);

        /* the One Ring would be awesome */
        if st.items.items[i as usize].one_ring {
            p = st.borg.power.wrapping_mul(param(Param::wear_one_ring_power_multiplier));
        }

        /* Restore the old item (empty) */
        st.items.items[left].iqty = 0;

        /* Restore the item in inventory */
        add_iqty(st, i, 1);

        /* Ignore "bad" swaps */
        if (b_i >= 0) && (p < b_p) {
            continue;
        }

        /* Maintain the "best" */
        b_i = i;
        b_p = p;
    }

    /* Restore bonuses */
    if fix {
        crate::borg_trait::borg_notice(st, true);
    }

    /* No item */
    if (b_i >= 0) && (b_p > st.borg.power) {
        /* Get the item */
        let item = st.items.items[b_i as usize];

        /* Log */
        borg_note(st, "# Putting on best tight ring.");

        /* Log */
        note_desc(st, "# Wearing ", &item, ".");

        /* Wear it */
        borg_keypress(st, keycode_t::from(b'w'));
        borg_keypress(st, letter(b_i));

        /* Did something */
        antibounce(st);
        return true;
    }

    /* Nope */
    false
}

/// Try one backup item in its slot (`borg_backup_swap`'s per-item block,
/// up to the evaluation): wear `safe_items[i]` there, examine with
/// `borg_notice(false)` and return its slots and danger, or `None` when the
/// item cannot be worn. The caller restores the slots.
fn backup_try(st: &mut BorgState, i: i32) -> Option<(i32, Option<i32>, i32)> {
    /* Where does it go */
    let slot = borg_wield_slot(&st.items.items[i as usize]);

    /* safety check in case slot = -1 */
    if slot < 0 {
        return None;
    }

    /* Wear new item */
    from_safe(st, slot, i);

    /* Only a single item */
    st.items.items[slot as usize].iqty = 1;

    let mut hole = None;
    if !cfg!(feature = "vanilla-angband") && st.items.items[i as usize].iqty == 1 {
        from_safe(st, i, slot);
    } else {
        add_iqty(st, i, -1);
        if !cfg!(feature = "vanilla-angband") && st.items.safe_items[slot as usize].iqty != 0 {
            let empty = borg_first_empty_inventory_slot(st);
            if empty >= 0 {
                from_safe(st, empty, slot);
                hole = Some(empty);
            }
        }
    }

    /* Examine the benefits of the swap item */
    crate::borg_trait::borg_notice(st, false);

    /* Evaluate the power with the new item worn */
    Some((slot, hole, danger_here(st)))
}

/// The resists that must not be swapped out
/// (`borg_backup_swap`'s "critical skills" tests).
fn lost_critical(st: &BorgState, save_rconf: i32, save_rblind: i32, save_fract: i32) -> [bool; 3] {
    let t = |i| st.borg.tr(i);
    [
        save_rconf != 0 && t(BI_RCONF) == 0,
        save_rblind != 0
            && (t(BI_RBLIND) == 0 && t(BI_RLITE) == 0 && t(BI_RDARK) == 0 && t(BI_SAV) < 100),
        save_fract != 0 && (t(BI_FRACT) == 0 && t(BI_SAV) < 100),
    ]
}

/// The swap item may not be used: an un-*ID*'d random artifact, a
/// curse that cannot be removed or a known harmful curse.
fn backup_forbidden(st: &BorgState, i: i32) -> [bool; 2] {
    let item = &st.items.items[i as usize];
    // borg-reborn-rs (#830): an emergency swap never wears a known harmful curse
    [
        randarts() && item.art_idx != 0 && !item.ident,
        (item.cursed && !item.uncursable) || crate::borg_cursed::harmful_curse(item).is_some(),
    ]
}

/// The emergency-swap choice (`borg_backup_swap`).
///
/// The candidate with the lower danger is worn; the weapon wins a tie. A
/// candidate that does not exist keeps the 9999 sentinel, so it can only be
/// chosen in a 9999 tie, where the acceptance threshold rejects the swap
/// anyway.
fn backup_swap_choice(armour_swap: i32, weapon_swap: i32, b_p1: i32, b_p2: i32) -> (i32, i32) {
    if b_p2 <= b_p1 {
        (b_p2, weapon_swap - 1)
    } else {
        (b_p1, armour_swap - 1)
    }
}

/// Place our "swap" if needed (`borg_backup_swap`). Both the armour and
/// the weapon swap are evaluated and the one with the lower danger (but
/// see docs/c-bugs.md) is worn when it lowers the danger `p` enough.
/// The borg is forbidden to swap out certain resistances.
pub fn borg_backup_swap(st: &mut BorgState, p: i32) -> bool {
    let mut b_p1: i32 = 9999;
    let mut b_p2: i32 = 9999;

    let mut save_rconf: i32 = 0;
    let mut save_rblind: i32 = 0;
    let mut save_fract: i32 = 0;

    let mut fix = false;

    /* hack prevent the swap till you drop loop */
    if st.borg.tr(BI_ISHUNGRY) != 0 || st.borg.tr(BI_ISWEAK) != 0 {
        return false;
    }

    /* Forbid if been sitting on level forever */
    /*    Just come back and work through the loop later */
    if st.borg.antibounce_count > (param(Param::wear_backup_max_bounces) as i16) {
        return false;
    }

    /* (`armour_swap` / `weapon_swap` are read where C reads them:
     * `borg_notice(true)` recomputes them) */

    if st.trait_swap.armour_swap != 0 {
        /* Save our normal condition */
        save_rconf = st.borg.tr(BI_RCONF);
        save_rblind = st.borg.tr(BI_RBLIND);
        save_fract = st.borg.tr(BI_FRACT);

        /* Check the items, first armour then weapon */
        let mut i = st.trait_swap.armour_swap - 1;

        /* make sure it is not a -1 */
        if i == -1 {
            i = 0;
        }

        let Some((slot, hole, d)) = backup_try(st, i) else {
            return false;
        };
        fix = true;
        b_p1 = d;

        /* Restore the old item */
        from_safe(st, slot, slot);

        /* Restore the new item */
        from_safe(st, i, i);
        if let Some(hole) = hole {
            from_safe(st, hole, hole);
        }

        /* Examine the critical skills */
        let lost = lost_critical(st, save_rconf, save_rblind, save_fract);
        for l in lost {
            if l {
                b_p1 = 9999;
            }
        }

        /* Restore bonuses */
        if fix {
            crate::borg_trait::borg_notice(st, true);
        }

        /*  skip random artifact not star id'd  */
        /* skip it if it has not been decursed */
        for f in backup_forbidden(st, i) {
            if f {
                b_p1 = 9999;
            }
        }
    }

    /* Now we check the weapon */
    if st.trait_swap.weapon_swap != 0 {
        /* get the item */
        let mut i = st.trait_swap.weapon_swap - 1;

        /* make sure it is not a -1 */
        if i == -1 {
            i = 0;
        }

        let Some((slot, hole, d)) = backup_try(st, i) else {
            return false;
        };
        fix = true;
        b_p2 = d;

        /* Examine the critical skills */
        let lost = lost_critical(st, save_rconf, save_rblind, save_fract);
        for l in lost {
            if l {
                b_p2 = 9999;
            }
        }

        /* Restore the old item (empty) */
        from_safe(st, slot, slot);

        /* Restore the new item */
        from_safe(st, i, i);
        if let Some(hole) = hole {
            from_safe(st, hole, hole);
        }

        /* Restore bonuses */
        if fix {
            crate::borg_trait::borg_notice(st, true);
        }

        /*  skip random artifact not star id'd  */
        /* skip it if it has not been decursed */
        for f in backup_forbidden(st, i) {
            if f {
                b_p2 = 9999;
            }
        }
    }

    /* Pass on the swap which yields the best result */
    let (b_p, swap) = backup_swap_choice(
        st.trait_swap.armour_swap,
        st.trait_swap.weapon_swap,
        b_p1,
        b_p2,
    );

    /* good swap.  Make sure it helps a significant amount */
    let avoidance = i32::from(st.borg.avoidance);
    let limit = if st.borg.near.unique != 0 { (avoidance * param(Param::wear_backup_unique_danger_numerator)) / param(Param::wear_backup_unique_danger_divisor) } else { avoidance / param(Param::wear_backup_danger_divisor) };
    if p > b_p && b_p <= limit {
        /* Log */
        borg_note(st, &format!("# Swapping backup.  ({} < {}).", b_p, p));

        /* Wear it */
        borg_keypress(st, keycode_t::from(b'w'));
        borg_keypress(st, swap_letter(swap));
        let left = inven_left();
        let right = inven_right();
        // The equipment prompt only appears when both rings are occupied.
        if st.items.items.get(swap as usize).is_some_and(|item| u32::from(item.tval) == TV_RING)
            && st.items.items[left as usize].iqty != 0
            && st.items.items[right as usize].iqty != 0
        {
            borg_keypress(st, letter(left - inven_wield()));
        }

        /* Did something */
        return true;
    }

    /* Nope */
    false
}

/// Wear `safe_items[i]` in `slot` (the old item goes to `hole`), evaluate
/// power and danger, then restore (`borg_wear_stuff`'s trial block).
fn wear_trial(st: &mut BorgState, hole: i32, slot: i32, i: i32) -> (i32, i32) {
    let ranged = crate::borg_ranged::wear_coverage(st, slot as usize, &st.items.items[i as usize]);
    let previous_danger = ranged.map(|_| danger_here(st));
    let (mut p, d, worn) = trial_power(st, hole, slot, i, ranged.is_some());
    if previous_danger.is_some_and(|old| d >= old)
        && ranged.zip(worn).is_some_and(|(old, new)| crate::borg_ranged::worsens(old, new))
    {
        p = i32::MIN / 2;
    }
    (p, d)
}

/// The power and danger of the whole kit with `safe_items[i]` worn in `slot`
/// and the old item in `hole` (`borg_wear_stuff`'s trial block, as in C), and
/// with `coverage` the ranged coverage measured while it is worn, before the
/// old item is put back (review of #1506).
fn trial_power(st: &mut BorgState, hole: i32, slot: i32, i: i32, coverage: bool) -> (i32, i32, Option<crate::borg_ranged::Coverage>) {
    /* Take off old item */
    from_safe(st, hole, slot);

    /* Wear new item */
    from_safe(st, slot, i);

    /* Only a single item */
    st.items.items[slot as usize].iqty = 1;

    /* Reduce the inventory quantity by one */
    add_iqty(st, i, -1);

    /* Examine the inventory */
    crate::borg_trait::borg_notice(st, true);

    /* Evaluate the inventory */
    let p = borg_power(st);

    /* Evaluate local danger */
    let d = danger_here(st);

    /* The ranged coverage of the kit as worn */
    let worn = coverage.then(|| crate::borg_ranged::coverage_here(st));

    /* Restore the old item */
    from_safe(st, slot, slot);

    /* Restore the new item */
    from_safe(st, i, i);

    /* Restore the hole */
    st.items.items[hole as usize].iqty = 0;

    (p, d, worn)
}

// borg-reborn-rs (#1235): fuel can break a tie between eligible pack
// upgrades. With no accepted upgrade, the usual power gain is required.
fn prefer_wear_candidate(
    power: i32,
    best_power: i32,
    min_gain: i32,
    candidate: &borg_item,
    best: Option<&borg_item>,
) -> bool {
    power > best_power + min_gain
        || (power == best_power && best.is_some_and(|item| shorter_torch(candidate, item)))
}

pub(crate) fn ranked_wear_fits(st: &BorgState, source: usize, target: usize) -> bool {
    let item = &st.items.items[source];
    let old = &st.items.items[target];
    if !allows_ranked_wear(item, old) { return false; }
    let slot = borg_wield_slot(item);
    let ring = slot == inven_left();
    let both_rings = st.items.items[inven_left() as usize].iqty > 0 && st.items.items[inven_right() as usize].iqty > 0;
    (if ring {
        (inven_right()..=inven_left()).contains(&(target as i32)) && (old.iqty == 0 || both_rings)
    } else { slot == target as i32 })
        && (old.iqty == 0 || item.iqty == 1 || engine::pack_slots_free() > 0)
}

pub(crate) fn allows_ranked_wear(item: &borg_item, old: &borg_item) -> bool {
    let marked = |gear: &borg_item| gear.desc.contains(&(b'!' as core::ffi::c_char));
    item.iqty > 0 && !old.one_ring
        && !engine::flag_has(&old.flags, crate::headers::list_object_flags_h::OF_STICKY as i32)
        && !marked(old) && !marked(item)
}

pub(crate) fn wear_ranked_upgrade(st: &mut BorgState, source: usize, target: usize) -> bool {
    if !ranked_wear_fits(st, source, target) || !ranked_wear_safe(st) { return false; }
    let item = st.items.items[source];
    note_desc(st, "# Wearing ", &item, ".");
    borg_keypress(st, keycode_t::from(b'w'));
    borg_keypress(st, letter(source as i32));
    if u32::from(item.tval) == TV_RING && st.items.items[target].iqty > 0 {
        // cmd-obj.c:do_cmd_wield asks which equipped ring to replace
        // when there is no open finger.
        borg_keypress(st, letter(target as i32 - inven_wield()));
    }
    antibounce(st);
    true
}

/// #1361: `item` is a digger and `worn`, in its slot, a combat weapon it
/// must not replace outside tunnelling.
fn digger_waits_for_tunnelling(item: &borg_item, worn: &borg_item) -> bool {
    param(Param::wear_digger_keeps_weapon) != 0
        && u32::from(item.tval) == TV_DIGGING
        && worn.iqty > 0
        && u32::from(worn.tval) != TV_DIGGING
}

/// #1361: `item`, worn in `slot`, is an uncursed digger in the weapon slot,
/// which the remove trial leaves in place.
pub(crate) fn keeps_wielded_digger(slot: i32, item: &borg_item) -> bool {
    param(Param::wear_digger_keeps_weapon) != 0
        && slot == inven_wield()
        && u32::from(item.tval) == TV_DIGGING
        && !item.cursed
}

/// #1505 (`wear_ranked_power_check`): the ranked plan weighs a candidate
/// without the weapon it displaces and without its own pack copy
/// (`borg_spare_gear::gear_plan`), so it can wear a piece whose real load
/// slows the character. The routine trial in this function weighs the whole
/// kit, the displaced piece in the pack, and then wields the other piece
/// back, one wield per turn (a recorded High-Elf Paladin: 976 wields between
/// 'Narthanc' and a War Hammer <+1 STR>, at a load of 1,329 against a speed
/// threshold of 1,320 that only 'Narthanc' crosses). The plan's upgrade is
/// declined while the whole-kit trial says it lowers the power the Borg
/// measures now, so the two never disagree on the same swap. The rule that a
/// combat weapon replaces a worn digger whatever the power (#1361) is policy,
/// not a power choice, and stays.
pub(crate) fn ranked_upgrade_lowers_power(st: &mut BorgState, source: usize, target: usize) -> bool {
    if param(Param::wear_ranked_power_check) == 0 || !ranked_wear_fits(st, source, target) {
        return false;
    }
    /* A combat weapon replaces a worn digger whatever the power (#1361). */
    if param(Param::wear_digger_keeps_weapon) != 0 && u32::from(st.items.items[target].tval) == TV_DIGGING
        && u32::from(st.items.items[source].tval) != TV_DIGGING
    {
        return false;
    }
    /* The trial needs a hole to take the old item. */
    let hole = borg_first_empty_inventory_slot(st);
    if hole == -1 {
        return false;
    }
    let before = st.borg.power;
    let (p, _, _) = trial_power(st, hole, target as i32, source as i32, false);
    /* Restore bonuses */
    crate::borg_trait::borg_notice(st, true);
    if p < before {
        let item = st.items.items[source];
        note_desc(st, "# Not wearing ", &item, ": the whole kit would be weaker.");
        return true;
    }
    false
}

pub(crate) fn ranked_wear_safe(st: &mut BorgState) -> bool {
    !engine::player_is_shapechanged() && danger_here(st) == 0
}

/// Wear useful equipment (`borg_wear_stuff`).
///
/// Look through the inventory for equipment that is better than the
/// current equipment, and take one step towards the world with the most
/// "power". With both hands full, a ring is now and then (or always, the
/// One Ring) tried on each hand.
pub fn borg_wear_stuff(st: &mut BorgState) -> bool {
    let left = inven_left();
    let right = inven_right();

    let mut b_i: i32 = -1;
    let mut b_ii: i32 = -1;

    let mut fix = false;

    /* Start with current power */
    let mut b_p: i32 = st.borg.power;

    /*  hack to prevent the swap till you drop loop */
    if st.borg.tr(BI_ISHUNGRY) != 0 || st.borg.tr(BI_ISWEAK) != 0 {
        return false;
    }

    /* Forbid if been sitting on level forever */
    /*    Just come back and work through the loop later */
    if borg_timer(st, st.borg.time.level) > param(Param::wear_best_max_turns) {
        return false;
    }
    if st.borg.antibounce_count > (param(Param::wear_best_max_bounces) as i16) {
        return false;
    }

    let ranked = crate::borg_town_live::gear_home_backups();
    let mut vetoed: Vec<usize> = Vec::new();
    if ranked && !st.borg.in_shop
        && !crate::borg_town_live::preparing_loadout(st) && ranked_wear_safe(st)
    {
        use crate::borg_spare_gear::{gear_plan, planned_slot, GearLocation};
        let groups: std::collections::BTreeSet<_> = st.items.items[..inven_wield() as usize]
            .iter().filter_map(planned_slot).collect();
        for group in groups {
            if let Some((GearLocation::Pack(source), target)) = gear_plan(st, group, false).upgrade {
                // Review of #1506: the plan names one candidate per slot. When
                // the whole kit says it is weaker, the group goes to the trial
                // below, which tries every candidate of it on the whole kit.
                if ranked_upgrade_lowers_power(st, source, target) {
                    vetoed.push(group);
                    continue;
                }
                if wear_ranked_upgrade(st, source, target) { return true; }
            }
        }
    }
    // borg-reborn-rs (#1464, review of #1467): a carried digger that digs
    // better replaces the wielded one, whatever the power model says; the
    // weaker one then goes as a spare.
    if param(Param::digger_keep_best) != 0 && !st.borg.in_shop
        && !crate::borg_town_live::preparing_loadout(st) && ranked_wear_safe(st)
    {
        if let Some(source) = crate::borg_spare_gear::better_digger_than_wielded(st) {
            if wear_ranked_upgrade(st, source, inven_wield() as usize) { return true; }
        }
    }
    /* The legacy trial needs a hole to simulate taking off equipment. */
    let hole = borg_first_empty_inventory_slot(st);
    if hole == -1 { return false; }

    /* Scan inventory */
    for i in 0..inven_wield() {
        let item = &st.items.items[i as usize];

        /* reset this item marker */
        let mut recently_worn = false;

        /* Skip empty items */
        if item.iqty == 0 {
            continue;
        }
        if ranked && crate::borg_spare_gear::planned_slot(item).is_some_and(|group| !vetoed.contains(&group)) { continue; }
        // Review of #1506: a piece the plan owns reaches this trial only
        // because its group was declined; it keeps the plan's eligibility of
        // the piece it replaces (not sticky, not the One Ring, not marked).
        let fallback = ranked && crate::borg_spare_gear::planned_slot(item).is_some();

        /* Require aware */
        if !item.aware {
            continue;
        }

        /* Ignore "worthless" items */
        if item.value == 0 {
            continue;
        }

        /* do not wear not *idd* artifacts */
        if randarts() && item.art_idx != 0 && !item.ident {
            continue;
        }

        // borg-reborn-rs (#1235): a replacement torch must be clean and fueled.
        if u32::from(item.tval) == TV_LIGHT && i32::from(item.sval) == st.item_val.sv_light_torch
            && !burning_torch(item)
        {
            continue;
        }

        // borg-reborn-rs (#1546): the worn torch, then the partial ones, burn first.
        if crate::borg_light::torch_waits(st, item) {
            continue;
        }

        /* Do not consider wearing this item if I worn it already this level,
         * I might be stuck in a loop.
         */
        let wear = &st.wear;
        for o in 0..i32::from(wear.track_worn_num) {
            /* Examine the worn list */
            if wear.track_worn_num >= 1
                && wear.track_worn_name1[o as usize] == item.art_idx
                && borg_timer(st, i32::from(wear.track_worn_time)) > param(Param::wear_repeat_cooldown_turns)
            {
                /* Recently worn item */
                recently_worn = true;
            }
        }

        /* Note and fail out */
        if recently_worn {
            let item = *item;
            note_desc(st, "# Not considering a ", &item, "; it was recently worn.");
            continue;
        }

        /* Where does it go */
        let slot = borg_wield_slot(item);

        /* Cannot wear this item */
        if slot < 0 {
            continue;
        }

        // borg-reborn-rs (#1361, `wear_digger_keeps_weapon`): under the
        // ranked gear plan a digger in the weapon slot is only for
        // tunnelling (borg_spare_gear::inferior), and the plan, which skips
        // diggers, restores the combat weapon. This trial, on the whole
        // kit's power, could prefer the digger again, one wield per turn.
        // The engine wields a carried digger for each tunnelling turn by
        // itself (cmd-cave.c:534-583). A digger is still worn when the
        // weapon slot is empty or holds another digger.
        if ranked && digger_waits_for_tunnelling(item, &st.items.items[slot as usize]) {
            continue;
        }

        // borg-reborn-rs (#1464, `digger_keep_best`): one digger replaces
        // another only through `better_digger_than_wielded`, by the
        // digging skill; this trial, on the whole kit's power, could wield
        // the weaker one back and forth.
        if param(Param::digger_keep_best) != 0 && u32::from(item.tval) == TV_DIGGING
            && u32::from(st.items.items[slot as usize].tval) == TV_DIGGING
            && st.items.items[slot as usize].iqty > 0
        {
            continue;
        }

        /* Do not wear certain items if I am over weight limit.  It induces
         * loops */
        if st.borg.tr(BI_ISENCUMB) != 0 {
            /* Compare Str bonuses */
            let m = OBJ_MOD_STR as usize;
            if st.items.items[slot as usize].modifiers[m] > item.modifiers[m] {
                continue;
            }
        }

        /* Obtain danger */
        let danger = danger_here(st);

        /* If this is a ring and both hands are full, then check each hand
         * and compare the two.  If needed the tight ring can be removed then
         * the better ring placed there on.
         */

        /*** Process regular items and non full rings ***/

        /* Non ring, non full hands */
        if slot != left
            || (st.items.items[left as usize].iqty == 0 || st.items.items[right as usize].iqty == 0)
        {
            if fallback && slot != left
                && !allows_ranked_wear(&st.items.items[i as usize], &st.items.items[slot as usize])
            {
                continue;
            }
            /* Fix later */
            fix = true;
            let (mut p, d) = wear_trial(st, hole, slot, i);

            /* Need to be careful not to put the One Ring onto
             * the Left Hand
             */
            if st.items.items[i as usize].one_ring && st.items.items[left as usize].tval == 0 {
                p = -99999;
            }

            /* Ignore if more dangerous */
            if danger < d {
                continue;
            }

            /* XXX XXX XXX Consider if slot is empty */

            let best = usize::try_from(b_i).ok().map(|slot| &st.items.items[slot]);
            if !prefer_wear_candidate(
                p, b_p, param(Param::wear_min_power_gain), &st.items.items[i as usize], best,
            ) {
                continue;
            }

            /* Maintain the "best" */
            b_i = i;
            b_p = p;
        } /* non-rings, non full */

        if engine::randint0(param(Param::wear_full_ring_trial_rng_bound) as u32) == 10 || st.items.items[i as usize].one_ring {
            /* ring, full hands */
            if slot == left
                && st.items.items[left as usize].iqty != 0
                && st.items.items[right as usize].iqty != 0
            {
                for ii in right..=left {
                    /* Review of #1506: a sticky ring cannot be taken off. */
                    if fallback && !allows_ranked_wear(&st.items.items[i as usize], &st.items.items[ii as usize]) {
                        continue;
                    }
                    /* Does One Ring need to be handled here? */
                    fix = true;
                    let (mut p, d) = wear_trial(st, hole, ii, i);

                    /* Need to be careful not to put the One Ring onto
                     * the Left Hand
                     */
                    if ii == left && st.items.items[i as usize].one_ring {
                        p = -99999;
                    }

                    /* Ignore "bad" swaps */
                    if p < b_p {
                        continue;
                    }

                    /* no swapping into more danger */
                    if danger <= d && danger != 0 {
                        continue;
                    }

                    /* Maintain the "best" */
                    b_i = i;
                    b_p = p;
                    b_ii = ii;
                }
            } /* ring, looking at replacing each ring */
        } /* Random ring check */
    } /* end scanning inventory */

    /* Restore bonuses */
    if fix {
        crate::borg_trait::borg_notice(st, true);
    }

    /* item */
    if (b_i >= 0) && (b_p > st.borg.power) {
        /* Get the item */
        let item = st.items.items[b_i as usize];

        /* (C copies the desc into an unused `target_ring_desc` here) */

        /* Remove old ring to make room for good one */
        if b_ii >= right && u32::from(item.tval) == TV_RING {
            /* Log */
            let mut s = b"# Removing ".to_vec();
            s.extend_from_slice(&desc(&st.items.items[b_ii as usize]));
            s.extend_from_slice(b" to make room for ");
            s.extend_from_slice(&desc(&item));
            s.push(b'.');
            borg_note_bytes(st, &s);

            /* Make room */
            borg_keypress(st, keycode_t::from(b't'));
            borg_keypress(st, letter(b_ii - inven_wield()));

            /* Did something */
            antibounce(st);
            return true;
        }

        /* Log */
        note_desc(st, "# Wearing ", &item, ".");

        /* Wear it */
        borg_keypress(st, keycode_t::from(b'w'));
        borg_keypress(st, letter(b_i));
        antibounce(st);

        /* Track the newly worn artifact item to avoid loops */
        if item.art_idx != 0 && (st.wear.track_worn_num < st.wear.track_worn_size) {
            borg_note(st, "# Noting the wearing of artifact.");
            let w = &mut st.wear;
            w.track_worn_name1[w.track_worn_num as usize] = item.art_idx;
            w.track_worn_time = st.borg.time.now as i16;
            w.track_worn_num += 1;
        }
        return true;
    }

    /* Nope */
    false
}

/// `UINT16_MAX`: "no slot" in `borg_best_stuff_order` and the test lists.
const NO_SLOT: u16 = u16::MAX;

/// Order of the slots (`borg_best_stuff_order`).
fn borg_best_stuff_order(n: i32) -> u16 {
    let w = inven_wield();
    let slot = match n {
        0 => w + 1,  // INVEN_BOW
        1 => w,      // INVEN_WIELD
        2 => w + 6,  // INVEN_BODY
        3 => w + 7,  // INVEN_OUTER
        4 => w + 8,  // INVEN_ARM
        5 => w + 9,  // INVEN_HEAD
        6 => w + 10, // INVEN_HANDS
        7 => w + 11, // INVEN_FEET
        8 => w + 3,  // INVEN_LEFT
        9 => w + 2,  // INVEN_RIGHT
        10 => w + 5, // INVEN_LIGHT
        11 => w + 4, // INVEN_NECK
        _ => return NO_SLOT,
    };
    slot as u16
}

/// `z_info->equip_slots_max`
fn equip_slots_max() -> usize {
    usize::from(engine::z_info().equip_slots_max)
}

// borg-reborn-rs (#1235): recover the original radius and pick the shortest clean match.
fn planned_wear_slot(want: BorgBest, items: &[borg_item]) -> Option<usize> {
    let matches = |item: &borg_item| {
        item.pval == want.pval && item.tval == want.tval && item.sval == want.sval
    };
    if let Some(radius) = want.torch_radius {
        items.iter().enumerate()
            .filter(|(_, item)| matches(item) && burning_torch(item) && light_contribution(item) == radius)
            .min_by_key(|(slot, item)| (item.timeout, *slot))
            .map(|(slot, _)| slot)
    } else {
        items.iter().position(matches)
    }
}

/// Take one step in wearing the optimized equipment
/// (`borg_one_step_wearing_best`). The `skipping` counter is set once,
/// before the loop (better-borg-c milestone7 patch 0075).
fn borg_one_step_wearing_best(st: &mut BorgState, skip: i32) -> bool {
    let mut item_num: usize = 0;

    if st.borg.goal.best_item.is_empty() {
        return false;
    }

    /* skip some if there are issues with full inventory */
    let mut skipping = skip;

    /* find a change */
    loop {
        let b = st.borg.goal.best_item[item_num];
        if b.tval != 0 || b.pval != 0 || b.sval != 0 {
            if skipping != 0 {
                item_num += 1;
                skipping -= 1;

                /* skipping the last item means we need to make room */
                /* before continuing */
                if item_num >= equip_slots_max() {
                    return false;
                }

                continue;
            }

            break;
        }

        item_num += 1;
        if item_num >= equip_slots_max() {
            borg_clear_best(st);

            /* If we aren't skipping we have done our best optimization.  */
            /* if we are skipping and got to the end, we probably need */
            /*  to start over */
            if skip == 0 {
                st.borg.goal.do_best = false;
            }

            return false;
        }
    }

    /* Extract the slot */
    let slot = i32::from(borg_best_stuff_order(item_num as i32));
    let want = st.borg.goal.best_item[item_num];

    /* if the item is a home item to be worn, */
    /*  * drop any item you already have in the slot */
    /*  * if the slot is empty, pick up the item and mark */
    /*    as not in the home */
    /* if the item is not a home item to be worn, */
    /*      it is an inventory item.  */
    /*  * take off any item you already have in the slot */
    /*  * if the slot is empty, wear the item */
    /* NOTE that items need to be found again because they could have */
    /*   moved slots since other objects are being taken off and dropped */
    /*   into inventory and the home*/
    if want.home {
        /* if wearing an item in that slot, drop it */
        if st.items.items[slot as usize].iqty != 0 {
            /* if we can't drop an item into the home try the next change */
            if borg_home_full(st) {
                return borg_one_step_wearing_best(st, skip + 1);
            }

            borg_keypress(st, keycode_t::from(b'd'));
            borg_keypress(st, keycode_t::from(b'/'));
            borg_keypress(st, letter(slot - inven_wield()));
            return true;
        }

        /* if we can't get an item from the home, try the next change */
        if borg_inventory_full(st) {
            return borg_one_step_wearing_best(st, skip + 1);
        }

        let n = usize::from(engine::z_info().store_inven_max).min(SHOP_MENU_ITEMS.len());
        let home = &st.store.shops[BORG_HOME].ware[..n];
        if let Some(i) = planned_wear_slot(want, home) {
            let qty = home[i].iqty;

            /* "Buy" the desired item from the home */
            borg_keypress(st, SHOP_MENU_ITEMS[i] as i8 as keycode_t);
            borg_keypress(st, keycode_t::from(b'p'));
            if qty > 1 {
                borg_keypress(st, KC_ENTER);
            }

            st.borg.goal.best_item[item_num].home = false;
            return true;
        }
        crate::borg_think::borg_oops(st, "unable to find item in home");
    } else {
        /* if wearing an item in that slot, take it off */
        if st.items.items[slot as usize].iqty != 0 {
            /* take off an item because there is no room, try next */
            if borg_inventory_full(st) {
                return borg_one_step_wearing_best(st, skip + 1);
            }

            borg_keypress(st, keycode_t::from(b't'));
            borg_keypress(st, letter(slot - inven_wield()));
            return true;
        }
        // borg-reborn-rs (#1235): the torch must be in the pack to wield it.
        let end = if want.torch_radius.is_some() { inven_wield() } else { quiver_start() };
        if let Some(i) = planned_wear_slot(want, &st.items.items[..end as usize]) {
            borg_keypress(st, keycode_t::from(b'w'));
            borg_keypress(st, letter(i as i32));

            st.borg.goal.best_item[item_num] = BorgBest::default();
            return true;
        }
        crate::borg_think::borg_oops(st, "unable to find item in inventory");
    }

    false
}

/// Helper of `borg_best_stuff` (`borg_best_stuff_aux`): try every usable
/// pack and home item in slot `n` of the order, then recurse.
fn borg_best_stuff_aux(st: &mut BorgState, n: i32, test: &mut [u16], best: &mut [u16], vp: &mut i32) {
    /* Extract the slot */
    let order = borg_best_stuff_order(n);

    /* All done */
    if order == NO_SLOT {
        /* Examine */
        crate::borg_trait::borg_notice(st, true);

        /* Evaluate */
        let p = borg_power(st);

        /* Track best */
        if p > *vp {
            /* Save the results */
            let k = equip_slots_max();
            best[..k].copy_from_slice(&test[..k]);

            /* Use it */
            *vp = p;
        }

        /* Success */
        return;
    }
    let slot = i32::from(order);
    let nu = n as usize;

    /* Note the attempt */
    test[nu] = order;

    /* Evaluate the default item */
    borg_best_stuff_aux(st, n + 1, test, best, vp);

    let pack_size = i32::from(engine::z_info().pack_size);
    let total = pack_size + i32::from(engine::z_info().store_inven_max);

    /* Try other possible object combination */
    for i in 0..total {
        let in_pack = i < pack_size;
        /* the test list entry: pack index, or home index + 100 */
        let mark = if in_pack { i } else { (i - pack_size) + 100 };
        {
            let item = if in_pack {
                &st.items.items[i as usize]
            } else {
                &st.store.shops[BORG_HOME].ware[(i - pack_size) as usize]
            };

            /* Skip empty items */
            if item.iqty == 0 {
                continue;
            }
            if crate::borg_town_live::gear_home_backups() && crate::borg_spare_gear::planned_slot(item).is_some() {
                continue;
            }

            /* Require aware */
            if !item.aware {
                continue;
            }

            // borg-reborn-rs (#1239): reconsider reserved upgrades with the
            // departing kit's carry allowance and Home transaction preflight.
            if !in_pack && crate::borg_town_live::retained_home_gear(st, (i - pack_size) as usize) {
                continue;
            }

            /* Ignore "worthless" items */
            if item.value == 0 {
                continue;
            }

            // borg-reborn-rs (#1235): torch upgrades require clean fuel even
            // when the town plan can decurse other equipment.
            if u32::from(item.tval) == TV_LIGHT && i32::from(item.sval) == st.item_val.sv_light_torch
                && !burning_torch(item)
            {
                continue;
            }

            // borg-reborn-rs (#1546): the worn torch, then the partial ones, burn first.
            if crate::borg_light::torch_waits(st, item) {
                continue;
            }

            /* Skip it if it is not decursable */
            if item.cursed && !item.uncursable {
                continue;
            }

            /* Do not wear not *idd* artifacts */
            if randarts() && item.art_idx != 0 && !item.ident {
                continue;
            }

            /* Make sure it goes in this slot, special consideration for checking
             * rings */
            let ws = borg_wield_slot(item);
            if !((slot == ws) || (slot == inven_right() && ws == inven_left())) {
                continue;
            }
        }

        /* don't test the same item in both ring slots; the left ring is
         * chosen first, so only the right ring needs the check */
        if slot == inven_right() && i32::from(test[nu - 1]) == mark {
            continue;
        }

        /* Make sure that slot does not have an item that can't be removed */
        if st.items.items[slot as usize].one_ring {
            continue;
        }

        /* Wear the new item */
        st.items.items[slot as usize] = if in_pack {
            st.items.items[i as usize]
        } else {
            st.store.shops[BORG_HOME].ware[(i - pack_size) as usize]
        };

        /* Note the attempt */
        /* if in home, note by adding 100 to item number. */
        test[nu] = mark as u16;

        /* Use recursion to test other slot changes */
        borg_best_stuff_aux(st, n + 1, test, best, vp);

        /* Restore equipment */
        from_safe(st, slot, slot);
    }
}

/// Attempt to instantiate the *best* possible equipment
/// (`borg_best_stuff`): out of everything worn, in the pack and in the
/// home. Only at home, once per trip to town; the changes are then made
/// one step at a time.
pub fn borg_best_stuff(st: &mut BorgState) -> bool {
    /* only do this at home */
    if i32::from(st.think.shop_num) != BORG_HOME as i32 {
        return false;
    }

    /* if we don't need to do "best", check if we need to process the list */
    if !st.borg.goal.do_best {
        return borg_one_step_wearing_best(st, 0);
    }

    /* must have a free inventory slot and a free home slot */
    if borg_home_full(st) || borg_inventory_full(st) {
        return false;
    }

    /* only do this once per trip to town */
    if !st.borg.goal.do_best {
        return false;
    }

    let esm = equip_slots_max();
    let mut best = vec![NO_SLOT; esm];
    let mut test = vec![NO_SLOT; esm];

    /* Evaluate the inventory */
    let mut value = st.borg.power;

    /* Determine the best possible equipment */
    borg_best_stuff_aux(st, 0, &mut test, &mut best, &mut value);

    /* Restore bonuses */
    crate::borg_trait::borg_notice(st, true);

    /* convert the list into a list of items we can find even if they */
    /* change locations due to picking up and dropping items */
    /* Make first change. */
    st.borg.goal.best_item = vec![BorgBest::default(); esm];
    let mut found = false;
    for (k, &i) in best.iter().enumerate() {
        /* Get choice: i */

        /* Ignore non-changes */
        if i == borg_best_stuff_order(k as i32) || NO_SLOT == i {
            continue;
        }

        found = true;
        let item = if i < 100 {
            &st.items.items[usize::from(i)]
        } else {
            st.borg.goal.best_item[k].home = true;
            &st.store.shops[BORG_HOME].ware[usize::from(i - 100)]
        };

        /* hopefully this is enough to get a unique item */
        let (tval, pval, sval) = (item.tval, item.pval, item.sval);
        let b = &mut st.borg.goal.best_item[k];
        b.tval = tval;
        b.pval = pval;
        b.sval = sval;
        b.torch_radius = burning_torch(item).then(|| light_contribution(item));
    }
    /* if we didn't change anything, clear out the changes */
    if !found {
        borg_clear_best(st);
    }

    /* we have done our best optimization.  */
    st.borg.goal.do_best = false;

    /* if we are being super chatty, spit out the new list of best */
    if st.cfg(BORG_VERBOSE) != 0 {
        if found {
            for &b in &best {
                let item = if b >= 100 {
                    st.store.shops[BORG_HOME].ware[usize::from(b - 100)]
                } else {
                    st.items.items[usize::from(b)]
                };
                note_desc(st, "new best: ", &item, "");
            }
        } else {
            borg_note(st, "new best: no changes");
        }
    }

    borg_one_step_wearing_best(st, 0)
}

/// Clear out the "best" swap list and trigger to do another
/// (`borg_clear_best`).
pub fn borg_clear_best(st: &mut BorgState) {
    st.borg.goal.best_item = Vec::new();
    st.borg.goal.do_best = true;
}

/// Scan the item list and recharge items before leaving the level
/// (`borg_wear_recharge`). Rods are not recharged from this, except rods
/// of recall.
pub fn borg_wear_recharge(st: &mut BorgState) -> bool {
    let mut b_i: i32 = -1;
    let mut b_slot: i32 = -1;

    /* No resting in danger */
    let (y, x) = (st.borg.c.y, st.borg.c.x);
    if !borg_flow_misc::borg_check_rest(st, y, x) {
        return false;
    }

    /* Not if hungry */
    if st.borg.tr(BI_ISWEAK) != 0 {
        return false;
    }

    /* Look for an (wearable- non rod) item to recharge */
    /* (INVEN_TOTAL: the pack and the equipment) */
    for i in 0..quiver_start() {
        let item = &st.items.items[i as usize];

        /* Skip empty items */
        if item.iqty == 0 {
            continue;
        }

        /* skip items that are charged */
        if item.timeout == 0 {
            continue;
        }

        /* Where can it be worn? */
        let slot = borg_wield_slot(item);

        /* if this is a rod, only count it if it is a rod of recall */
        /* and we are in town.  This is to prevent walking down when */
        /* the borg has a perfectly serviceable rod */
        if u32::from(item.tval) == TV_ROD
            && i32::from(item.sval) != st.item_val.sv_rod_recall
            && st.borg.tr(BI_CDEPTH) == 0
        {
            continue;
        }

        /* skip non-ego lights, No need to rest to recharge a torch, which uses
         * fuels turns in o_ptr->timeout */
        if u32::from(item.tval) == TV_LIGHT
            && (i32::from(item.sval) == st.item_val.sv_light_torch
                || i32::from(item.sval) == st.item_val.sv_light_lantern)
        {
            continue;
        }

        /* note this one */
        b_i = i;
        b_slot = slot;
    }

    /* nothing found */
    if b_i == -1 {
        return false;
    }

    let rest = |st: &mut BorgState| {
        borg_keypress(st, keycode_t::from(b'R'));
        borg_keypress(st, keycode_t::from(b'7'));
        borg_keypress(st, keycode_t::from(b'5'));
        borg_keypress(st, KC_ENTER);
    };

    if b_i >= inven_wield() || u32::from(st.items.items[b_i as usize].tval) == TV_ROD {
        /* Item is worn, no swap is nec. */
        let item = st.items.items[b_i as usize];
        note_desc(st, "# Waiting for '", &item, "' to Recharge.");

        /* Rest for a while */
        rest(st);

        /* done */
        return true;
    }
    /* Item must be worn to be recharged
     */
    if b_slot >= inven_wield() {
        /* wear the item */
        borg_note(st, "# Swapping Item for Recharge.");
        borg_keypress(st, ESCAPE);
        borg_keypress(st, keycode_t::from(b'w'));
        borg_keypress(st, letter(b_i));

        /* rest for a while */
        rest(st);

        /* done */
        return true;
    }

    /* nothing to recharge */
    false
}

/// Check an item for being ammo (`borg_is_ammo`).
pub fn borg_is_ammo(tval: i32) -> bool {
    matches!(tval as u32, TV_SHOT | TV_ARROW | TV_BOLT)
}

/// `borg_init_item_wear`
pub fn borg_init_item_wear(st: &mut BorgState) {
    borg_free_item_wear(st);

    /* Track the worn items to avoid loops */
    let w = &mut st.wear;
    w.track_worn_num = 0;
    w.track_worn_size = 10;
    w.track_worn_time = 0;
    w.track_worn_name1 = vec![0; w.track_worn_size as usize];

    let z = engine::z_info();
    if i32::from(z.equip_slots_max) + i32::from(z.pack_size) >= 100 {
        engine::msg(st, b"pack size plus equipment slots exceeds 100.  Need a rewrite of best_item code");
        st.init.init_failure = true;
    }
}

/// `borg_free_item_wear`
pub fn borg_free_item_wear(st: &mut BorgState) {
    st.wear.track_worn_name1 = Vec::new();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn full_torch_stack() -> borg_item {
        use crate::headers::list_object_flags_h::{OF_BURNS_OUT, OF_LIGHT_2};

        let mut full = crate::borg_item::blank_item();
        full.tval = TV_LIGHT as u8;
        full.sval = 1;
        full.iqty = 4;
        full.timeout = 5000;
        for flag in [OF_BURNS_OUT, OF_LIGHT_2] {
            let offset = (flag as i32 - engine::FLAG_START) as usize;
            full.flags[offset / 8] |= 1 << (offset % 8);
        }
        full
    }

    #[test]
    fn a_ranked_wear_never_replaces_a_sticky_one_ring_or_marked_piece() {
        use crate::headers::list_object_flags_h::OF_STICKY;

        let mut ring = crate::borg_item::blank_item();
        ring.tval = TV_RING as u8;
        ring.iqty = 1;
        let mut sticky = ring;
        let offset = (OF_STICKY as i32 - engine::FLAG_START) as usize;
        sticky.flags[offset / 8] |= 1 << (offset % 8);
        let one = borg_item { one_ring: true, ..ring };
        let mut marked = ring;
        marked.desc[0] = b'!' as core::ffi::c_char;
        // Review of #1506: the whole-kit fallback asks the same question of
        // each finger before it scores a removal.
        assert!(allows_ranked_wear(&ring, &ring));
        assert!(!allows_ranked_wear(&ring, &sticky));
        assert!(!allows_ranked_wear(&ring, &one));
        assert!(!allows_ranked_wear(&ring, &marked));
        assert!(!allows_ranked_wear(&marked, &ring));
    }

    #[test]
    fn equipment_plan_finds_the_shortest_torch_at_the_chosen_brightness() {
        use crate::headers::list_object_modifiers_h::OBJ_MOD_LIGHT;

        let full = full_torch_stack();
        let short = borg_item { iqty: 1, timeout: 73, ..full };
        let spent = borg_item { timeout: 0, ..short };
        let cursed = borg_item { timeout: 1, cursed: true, ..short };
        let mut bright = full;
        bright.modifiers[OBJ_MOD_LIGHT as usize] = 1;
        let items = [full, bright, spent, cursed, short];
        let mut want = BorgBest { tval: full.tval, sval: full.sval, ..BorgBest::default() };
        want.torch_radius = Some(light_contribution(&full));
        assert_eq!(planned_wear_slot(want, &items), Some(4));
        want.torch_radius = Some(light_contribution(&bright));
        assert_eq!(planned_wear_slot(want, &items), Some(1));
    }

    #[test]
    fn torch_fuel_breaks_a_tie_only_after_accepting_a_pack_upgrade() {
        let full = full_torch_stack();
        let short = borg_item { iqty: 1, timeout: 73, ..full };
        let lightless_power = 100;
        let lit_power = 200;
        let min_gain = 5;

        assert!(!prefer_wear_candidate(lit_power, lit_power, min_gain, &short, None));
        assert!(prefer_wear_candidate(lit_power, lightless_power, min_gain, &full, None));
        assert!(prefer_wear_candidate(lit_power, lit_power, min_gain, &short, Some(&full)));
        assert!(!prefer_wear_candidate(lit_power, lit_power, min_gain, &full, Some(&short)));
    }

    #[test]
    fn ammo_tvals() {
        for tval in -2..300 {
            let want = tval == TV_SHOT as i32 || tval == TV_ARROW as i32 || tval == TV_BOLT as i32;
            assert_eq!(borg_is_ammo(tval), want, "tval {}", tval);
        }
    }

    /// v12R: the upstream emergency-swap rule. The lower danger wins and the
    /// weapon wins a tie; an absent candidate keeps the 9999 sentinel.
    #[test]
    fn emergency_swap_chooses_the_lower_danger() {
        // armour only: the armour is worn
        assert_eq!(backup_swap_choice(3, 0, 40, 9999), (40, 2));
        // weapon only: the weapon is worn
        assert_eq!(backup_swap_choice(0, 5, 9999, 30), (30, 4));
        // both: the lower danger wins
        assert_eq!(backup_swap_choice(3, 5, 40, 30), (30, 4));
        assert_eq!(backup_swap_choice(3, 5, 30, 40), (30, 2));
        // a tie goes to the weapon
        assert_eq!(backup_swap_choice(3, 5, 40, 40), (40, 4));
        // neither candidate: the sentinel is returned, and the acceptance
        // threshold rejects it, so no key is queued from it
        assert_eq!(backup_swap_choice(0, 0, 9999, 9999), (9999, -1));
    }
}

/// borg-reborn-rs (#1361): the recorded Dwarf Priest's weapons, played live
/// on a dungeon level. `digger-swap-loop` wields 'Narthanc' with a Shovel of
/// Earthquakes in the pack, as on the recorded save, where the routine wear
/// trial wielded the shovel and the ranked gear plan put the dagger back,
/// one wield per turn. The Borg must keep the dagger and leave the square it
/// started on. `digger-only` carries the shovel with nothing wielded: the
/// Borg must wield it and keep it until a plain Dagger, far weaker, enters
/// the pack at think `DAGGER_AT`; then it must wield the dagger and keep it.
/// `digger-dig-gate` checks the dig gate with the dagger kept (`dig_gate`).
#[cfg(feature = "test-stair-handoff")]
pub(crate) mod digger_fixture {
    use super::*;
    use crate::borg_headers::borg_trait_h::BI_CDEPTH;
    use std::cell::Cell;

    thread_local! {
        static START: Cell<Option<(i32, i32, i32)>> = const { Cell::new(None) };
        static THINKS: Cell<u32> = const { Cell::new(0) };
        static WIELDS: Cell<u32> = const { Cell::new(0) };
        static WORN: Cell<u8> = const { Cell::new(0) };
    }

    /// Thinks watched after the setup: the recorded loop wields on every
    /// eligible think, so a loop shows within a few of them.
    const WATCH: u32 = 60;
    /// `digger-only`: the think at which the dagger enters the pack. With
    /// the flag at 0 the remove trial took the lone shovel off at thinks
    /// 57 and 239 (review of #1361: the lone-shovel phase must cover them).
    const DAGGER_AT: u32 = 260;

    /// Review of #1361 (`digger-dig-gate`, a Human Priest): with the dagger
    /// kept, the worn kit's digging skill is below granite's threshold
    /// (borg_flow.rs:BORG_DIG_HARD, 40), and the carried shovel the engine
    /// wields for each tunnelling turn lifts it above. borg_can_dig must
    /// count the shovel: at the shipped settings it allows granite, at
    /// `wear_digger_keeps_weapon` 0 it refuses, as before.
    ///
    /// Re-review: a missing carried digger is no skill of 0. At 20 twitches
    /// magma's threshold falls from 10 to 0 (borg_can_dig). The engine
    /// gives a skill of 5 no chance at magma (player-calcs.c:1656), so
    /// with the shovel dropped, or at 0, magma must stay refused.
    fn dig_gate(st: &mut BorgState) -> ! {
        use crate::borg_headers::borg_trait_h::BI_DIG;
        use crate::headers::list_terrain_h::{FEAT_GRANITE, FEAT_MAGMA};
        let worn = st.borg.tr(BI_DIG);
        st.prepared.set_readiness([3, 4, 2, 7]);
        let carried = crate::borg_flow::carried_digger_skill(st);
        assert_eq!(st.prepared.readiness(), [3, 4, 2, 7],
            "the trial restores the teleport readiness, the staff's charges too (#1450)");
        let on = param(Param::wear_digger_keeps_weapon) != 0;
        let digs = crate::borg_flow::borg_can_dig(st, false, FEAT_GRANITE as u8);
        println!("digger-dig-gate: worn skill {worn}, carried {carried:?}, granite {digs}");
        assert!(worn < 40, "the worn kit alone must not dig granite");
        assert_eq!(st.borg.tr(BI_DIG), worn, "the trial restores the kit");
        assert_eq!(u32::from(st.items.items[inven_wield() as usize].tval), TV_SWORD, "the dagger stays wielded");
        if on {
            assert!(carried.is_some_and(|skill| skill >= 40), "the shovel lifts the skill to granite's threshold");
            assert!(digs, "granite is dug with the carried shovel");
        } else {
            assert_eq!(carried, None);
            assert!(!digs, "at 0 the inherited check judges the worn kit only");
        }
        // Second re-review: a present but weak tool. In the Borg's view the
        // shovel loses its ego's STR and tunnelling, a plain Shovel. At
        // twenty twitches granite's threshold falls from 40 to 30, and
        // the plain shovel's skill reaches it, but the engine gives a
        // skill of 40 or less no chance at granite (player-calcs.c:1658).
        use crate::headers::list_object_modifiers_h::OBJ_MOD_TUNNEL;
        use crate::headers::list_stats_h::OBJ_MOD_STR;
        let wield = inven_wield() as usize;
        for item in &mut st.items.items[..wield] {
            if u32::from(item.tval) == TV_DIGGING {
                item.modifiers[OBJ_MOD_STR as usize] = 0;
                item.modifiers[OBJ_MOD_TUNNEL as usize] = 0;
            }
        }
        st.borg.times_twitch = 20;
        st.borg.time.now += 1; // a new turn for the carried-digger cache
        let weak = crate::borg_flow::carried_digger_skill(st);
        println!("digger-dig-gate: plain shovel {weak:?}");
        if on {
            assert!(weak.is_some_and(|skill| (30..=40).contains(&skill)),
                "the plain shovel reaches the lowered threshold, not the engine's");
        }
        assert!(!crate::borg_flow::borg_can_dig(st, false, FEAT_GRANITE as u8),
            "a carried tool with no engine chance must not dig granite");

        // Twenty twitches, the shovel gone from the Borg's view (or the
        // flag at 0): no carried digger, and magma at threshold 0.
        assert!(worn < 10, "the worn kit alone is below magma's threshold");
        for item in &mut st.items.items[..wield] {
            if u32::from(item.tval) == TV_DIGGING { item.iqty = 0; }
        }
        st.trait_swap.weapon_swap = 0; // nor is a digger the weapon swap
        st.borg.time.now += 1; // a new turn for the carried-digger cache
        assert_eq!(crate::borg_flow::carried_digger_skill(st), None);
        assert!(!crate::borg_flow::borg_can_dig(st, false, FEAT_MAGMA as u8),
            "with no carried digger the twitch allowance must not allow magma at skill {worn}");
        println!("digger-dig-gate passed (#1361): {}", if on { "on" } else { "off" });
        std::process::exit(0);
    }

    pub(crate) fn step(st: &mut BorgState, case: &str) {
        let weapon = case != "digger-only";
        let wield = inven_wield() as usize;
        // main-borgh.c:borgh_key checks the synthetic start (max depth
        // included) at the first key, so the kit replaces the gear after it.
        if THINKS.get() == 0 && START.get().is_none() {
            THINKS.set(u32::MAX);
            return;
        }
        if START.get().is_none() {
            THINKS.set(0);
            assert_eq!(st.borg.tr(BI_CDEPTH), 5, "the fixture starts on DL5");
            engine::setup_test_digger_kit(st, weapon);
            crate::borg_item::borg_find_all_items(st);
            crate::borg_trait::borg_notice(st, true);
            let worn = st.items.items[wield];
            assert_eq!(worn.tval as u32, if weapon { TV_SWORD } else { 0 });
            if case == "digger-dig-gate" { dig_gate(st); }
            START.set(Some((st.borg.tr(BI_CDEPTH), st.borg.c.x, st.borg.c.y)));
            WORN.set(worn.tval);
            return;
        }
        let worn = st.items.items[wield].tval;
        let think = THINKS.get();
        if worn != WORN.replace(worn) {
            WIELDS.set(WIELDS.get() + 1);
            println!("{case}: think {think} wields tval {worn}");
            if !weapon {
                // Before the dagger, only the shovel; after it, only the dagger.
                let want = if think < DAGGER_AT { TV_DIGGING } else { TV_SWORD };
                assert_eq!(u32::from(worn), want, "{case}: think {think} wields the wrong weapon");
            }
        }
        let limit = if weapon { 0 } else if think < DAGGER_AT { 1 } else { 2 };
        assert!(WIELDS.get() <= limit, "{case}: {} weapon changes in {think} thinks", WIELDS.get());
        if !weapon && think == DAGGER_AT {
            assert_eq!((u32::from(worn), WIELDS.get()), (TV_DIGGING, 1), "{case}: the lone shovel is wielded and kept");
            engine::carry_test_dagger(st);
            crate::borg_item::borg_find_all_items(st);
            crate::borg_trait::borg_notice(st, true);
        }
        THINKS.set(think + 1);
        let watch = if weapon { WATCH } else { DAGGER_AT + 30 };
        if THINKS.get() < watch { return; }
        let start = START.get().unwrap();
        let moved = start != (st.borg.tr(BI_CDEPTH), st.borg.c.x, st.borg.c.y);
        assert!(moved, "{case}: still on the starting square after {watch} thinks");
        assert_eq!(u32::from(worn), TV_SWORD, "{case}: the combat weapon is wielded");
        assert_eq!(WIELDS.get(), limit);
        println!("{case} passed (#1361)");
        std::process::exit(0);
    }
}

/// #1505 (`wear_ranked_power_check`): the ranked plan and the routine trial
/// must agree on a swap near a speed threshold of the load.
///
/// `weight-swap-loop`: 'Narthanc' wielded, a War Hammer <+1 STR> with a
/// hidden rune in the pack, and a load half a pound over the point where
/// 'Narthanc' (carry limit 2,200) loses a point of speed and the hammer
/// (2,400) does not (`engine::setup_test_weight_kit`). The trial wields the
/// hammer once, on the whole kit's power. The plan, which weighs 'Narthanc'
/// without the hammer, used to wield it back on every think, one wield per
/// turn. Watched for `WATCH` thinks: at most one wield, the hammer worn at
/// the end, and the Borg must leave its starting square.
///
/// `weight-upgrade`: a plain Dagger wielded, 'Narthanc' in the pack, a
/// light load. A genuine upgrade: the plan wields 'Narthanc' once, and keeps it.
#[cfg(feature = "test-stair-handoff")]
pub(crate) mod weight_fixture {
    use super::*;
    use crate::borg_headers::borg_trait_h::{BI_CARRY, BI_CDEPTH, BI_SPEED, BI_WEIGHT};
    use crate::headers::list_tvals_h::TV_HAFTED;
    use std::cell::Cell;

    thread_local! {
        static START: Cell<Option<(i32, i32, i32)>> = const { Cell::new(None) };
        static THINKS: Cell<u32> = const { Cell::new(0) };
        static WIELDS: Cell<u32> = const { Cell::new(0) };
        static WORN: Cell<u16> = const { Cell::new(0) };
    }

    /// Thinks watched after the setup: the recorded loop wields on every
    /// eligible think, so a loop shows within a few of them.
    const WATCH: u32 = 60;

    /// The wielded weapon: the artifact's index and its damage bonus.
    fn weapon_key(item: &borg_item) -> u16 {
        (u16::from(item.art_idx) << 8) | (item.to_d as u16 & 0xff)
    }

    pub(crate) fn step(st: &mut BorgState, case: &str) {
        let upgrade = case == "weight-upgrade";
        let third = case == "weight-third-weapon";
        let ranged = case == "weight-swap-ranged";
        let wield = inven_wield() as usize;
        // main-borgh.c:borgh_key checks the synthetic start (max depth
        // included) at the first key, so the kit replaces the gear after it.
        if THINKS.get() == 0 && START.get().is_none() {
            THINKS.set(u32::MAX);
            return;
        }
        if START.get().is_none() {
            THINKS.set(0);
            assert_eq!(st.borg.tr(BI_CDEPTH), 5, "the fixture starts on DL5");
            engine::setup_test_weight_kit(st, case);
            crate::borg_item::borg_find_all_items(st);
            crate::borg_trait::borg_notice(st, true);
            let worn = st.items.items[wield];
            println!("{case}: wielded art {} weight {} carry {} speed {}", worn.art_idx,
                st.borg.tr(BI_WEIGHT), st.borg.tr(BI_CARRY), st.borg.tr(BI_SPEED));
            if upgrade {
                assert_eq!(worn.art_idx, 0, "the plain Dagger is wielded");
            } else if third {
                assert_eq!((worn.art_idx, worn.to_d), (0, 5), "the hidden-rune hammer is wielded");
            } else {
                assert!(worn.art_idx != 0, "'Narthanc' is wielded");
                assert_eq!(st.borg.tr(BI_SPEED), 109, "the load slows the character with 'Narthanc'");
                let hammer = st.items.items[..wield].iter().find(|item| item.iqty > 0 && u32::from(item.tval) == TV_HAFTED);
                assert!(hammer.is_some_and(|item| item.needs_ident), "the War Hammer is a {{??}} item");
            }
            START.set(Some((st.borg.tr(BI_CDEPTH), st.borg.c.x, st.borg.c.y)));
            WORN.set(weapon_key(&worn));
            return;
        }
        let think = THINKS.get();
        let worn = st.items.items[wield];
        if weapon_key(&worn) != WORN.replace(weapon_key(&worn)) {
            WIELDS.set(WIELDS.get() + 1);
            println!("{case}: think {think} wields {}", if worn.art_idx != 0 { "Narthanc" } else { "a hammer" });
        }
        let limit = u32::from(!ranged);
        assert!(WIELDS.get() <= limit, "{case}: {} weapon changes in {think} thinks", WIELDS.get());
        THINKS.set(think + 1);
        if THINKS.get() < WATCH { return; }
        let start = START.get().unwrap();
        let moved = start != (st.borg.tr(BI_CDEPTH), st.borg.c.x, st.borg.c.y);
        assert!(moved, "{case}: still on the starting square after {WATCH} thinks");
        if upgrade {
            assert!(worn.art_idx != 0 && WIELDS.get() == 1, "{case}: 'Narthanc' is wielded once");
        } else if ranged {
            assert!(worn.art_idx != 0 && WIELDS.get() == 0, "{case}: 'Narthanc' keeps its Fire Bolt");
        } else if third {
            assert!(worn.art_idx == 0 && worn.to_d == 6 && WIELDS.get() == 1, "{case}: the better hammer is wielded once and kept");
        } else {
            assert!(worn.art_idx == 0 && WIELDS.get() == 1, "{case}: the hammer is wielded once and kept");
        }
        println!("{case} passed (#1505)");
        std::process::exit(0);
    }
}
