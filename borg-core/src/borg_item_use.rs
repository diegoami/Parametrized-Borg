//! Port of `borg-item-use.c`: use potions, scrolls, rods, wands, staffs
//! and rings.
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

// borg-reborn-rs (#242): named item_use policy; default operations unchanged.
use crate::params::{value as param, Param};
use crate::borg::BorgTime;
use crate::borg_inventory::{borg_slot, borg_slot_charged, borg_slot_in_pack};
use crate::borg_item_val::ItemValState;
use crate::borg_io::{borg_keypress, borg_note_bytes, ESCAPE, KC_ENTER};
use crate::borg_item::inven_wield;
use crate::borg_item_analyze::borg_obj_has_effect;
use crate::borg_magic::{borg_spell, borg_spell_fail, borg_spell_okay_fail};
use crate::engine;
use crate::borg_headers::borg_item_h::borg_item;
use crate::borg_headers::borg_magic_h::{
    HERBAL_CURING, RECHARGING, REMEMBRANCE, REMOVE_HUNGER, REVITALIZE, UNHOLY_REPRIEVE,
};
use crate::borg_headers::borg_trait_h::{
    BI_ACCW, BI_CDEPTH, BI_CLEVEL, BI_CURHP, BI_DEV, BI_FRACT, BI_ISBLIND, BI_ISCONFUSED, BI_ISFIXCON,
    BI_ISFIXDEX, BI_ISFIXEXP, BI_ISFIXINT, BI_ISFIXSTR, BI_ISFIXWIS, BI_ISFORGET, BI_ISHUNGRY,
    BI_ISIMAGE, BI_MAXHP, BI_RBLIND, BI_RCONF,
};
use crate::borg_town_capability::HUNGRY_PERCENT;
use crate::headers::list_effects_h::{EF_CRUNCH, EF_NOURISH};
use crate::headers::list_tvals_h::{
    TV_DRAG_ARMOR, TV_FOOD, TV_MUSHROOM, TV_POTION, TV_RING, TV_ROD, TV_SCROLL, TV_STAFF, TV_WAND,
};
use crate::headers::ui_event_h::keycode_t;
use crate::state::BorgState;

/// borg-item-use.c function statics.
#[derive(Default)]
pub struct ItemUseState {
    /// `when_last_quaff` (static in `borg_quaff_crit`).
    pub when_last_quaff: BorgTime,
}

/// `all_letters_nohjkl[i]` as a key (a C `char`, sign-extended to
/// `keycode_t`).
fn letter(i: i32) -> keycode_t {
    engine::all_letters_nohjkl(i) as i8 as keycode_t
}

/// A key for a character literal.
fn key(c: u8) -> keycode_t {
    keycode_t::from(c)
}

/// Do an action without repeats, just one time (patched carry 0152, official
/// Angband `9e4fdff`, Adam Goodman's `borg_no_repeat_action`): the game
/// repeats a failed device use up to 99 times unless it is given a repeat
/// count, and the Borg decides one action per game turn, so the key is
/// preceded by the count `0`, `1`, Enter. The vanilla build keeps the stock
/// keys, which have no count.
/// Whether the repeat-count carry is in play: not in the vanilla build, and
/// `item_use_no_repeat` (compiled and shipped 1) not set to 0.
pub(crate) fn no_repeat() -> bool {
    !cfg!(feature = "vanilla-angband") && crate::params::value(crate::params::Param::item_use_no_repeat) != 0
}

fn borg_no_repeat_action(st: &mut BorgState, command: keycode_t) {
    if no_repeat() {
        borg_keypress(st, key(b'0'));
        borg_keypress(st, key(b'1'));
        borg_keypress(st, KC_ENTER);
    }

    /* Perform the action */
    borg_keypress(st, command);
}

/// The item description up to its NUL (`%s` of `item->desc`).
fn desc(item: &borg_item) -> Vec<u8> {
    item.desc.iter().take_while(|&&c| c != 0).map(|&c| c as u8).collect()
}

/// `borg_note(format("<pre>%s<post>", item->desc))`.
fn note_desc(st: &mut BorgState, pre: &[u8], item_idx: usize, post: &[u8]) {
    let mut note = pre.to_vec();
    note.extend_from_slice(&desc(&st.items.items[item_idx]));
    note.extend_from_slice(post);
    borg_note_bytes(st, &note);
}

/// `borg.goal.shop = borg.goal.ware = borg.goal.item = -1;`
fn clear_shop_goals(st: &mut BorgState) {
    st.borg.goal.item = -1;
    st.borg.goal.ware = st.borg.goal.item;
    st.borg.goal.shop = st.borg.goal.ware;
}

/// `skill = BI_DEV`, cut by confusion: the device skill used for the
/// fail checks.
fn device_skill(st: &BorgState) -> i32 {
    /* Base chance of success */
    let mut skill = st.borg.tr(BI_DEV);

    /* Confusion hurts skill */
    if st.borg.tr(BI_ISCONFUSED) != 0 {
        skill = skill * 75 / 100;
    }
    skill
}

/// `100 * ((skill - lev) - (141 - 1)) / ((lev - skill) - (100 - 10))`.
/// The divisor is 0 when `lev - skill == 90` (C bug 20: a division by
/// zero, a crash in C and a panic here).
fn device_fail(skill: i32, lev: i32) -> i32 {
    100 * ((skill - lev) - (141 - 1)) / ((lev - skill) - (100 - 10))
}

/// Failure gates used by known attack devices, without rolling or using a charge.
pub(crate) fn ranged_device_reliable(st: &BorgState, item: &borg_item) -> bool {
    let limit = match u32::from(item.tval) {
        TV_WAND => param(Param::attack_unknown_wand_max_failure),
        TV_ROD => param(Param::attack_rod_max_failure)
            .min(param(Param::item_use_rod_equip_max_failure))
            .min(param(Param::item_use_rod_use_max_failure)),
        TV_STAFF => param(Param::item_use_staff_equip_max_failure),
        _ => return false,
    };
    let skill = device_skill(st);
    let level = i32::from(item.level);
    // Outside the usable domain of the inherited device approximation.
    level - skill < 90 && device_fail(skill, level) <= limit
}

/// borg-reborn-rs (#1556, re-review of 6870cb44, P2): whether the Borg's own use
/// routines would use this device stack now, by the signals they read: a charge
/// (`pval`: the inventory analysis sets a rod stack's to 1 while one rod of it is
/// ready, `borg_item_analyze`), and the failure limit of `borg_zap_rod` (Recall
/// exempt) or `borg_use_staff_fail` (Teleportation exempt); a wand by the attack
/// limit of `ranged_device_reliable`. Outside the failure formula's domain, no.
pub(crate) fn device_ready_now(st: &BorgState, item: &borg_item) -> bool {
    if item.pval <= 0 { return false; }
    let skill = device_skill(st);
    let level = i32::from(item.level);
    if level - skill >= 90 { return false; }
    let fail = device_fail(skill, level);
    let sval = i32::from(item.sval);
    match u32::from(item.tval) {
        TV_ROD => sval == st.item_val.sv_rod_recall || fail <= param(Param::item_use_rod_use_max_failure),
        TV_STAFF => sval == st.item_val.sv_staff_teleportation || fail <= param(Param::item_use_staff_use_max_failure),
        TV_WAND => fail <= param(Param::attack_unknown_wand_max_failure),
        _ => true,
    }
}

/// Quaff a potion of cure critical wounds. This is a special case
/// for several reasons.
///   1) it is usually the only healing potion we have on us
///   2) we should try to conserve a couple for when we really need them
///   3) if we are burning through them fast we should probably teleport out
///      of the fight.
///   4) When it is the only/best way out of danger, drink away
pub fn borg_quaff_crit(st: &mut BorgState, no_check: bool) -> bool {
    if no_check {
        if borg_quaff_potion(st, st.item_val.sv_potion_cure_critical) {
            st.item_use.when_last_quaff = st.borg.time.now;
            return true;
        }
        return false;
    }

    /* Avoid drinking CCW twice in a row. */
    let last = st.item_use.when_last_quaff;
    let elapsed = st.borg.time.now - last;
    if last != 0 && elapsed <= param(Param::item_use_ccw_recent_window) && elapsed > 0 && (engine::randint0(100) + 1 < param(Param::item_use_ccw_recent_skip_chance)) {
        return false;
    }

    /* Save the last two for when we really need them */
    if st.borg.tr(BI_ACCW) < param(Param::item_use_ccw_min_stock) {
        return false;
    }

    if borg_quaff_potion(st, st.item_val.sv_potion_cure_critical) {
        st.item_use.when_last_quaff = st.borg.time.now;
        return true;
    }
    false
}

/// Attempt to quaff the given potion (by sval).
pub fn borg_quaff_potion(st: &mut BorgState, sval: i32) -> bool {
    /* Look for that potion */
    let i = borg_slot(st, TV_POTION as i32, sval);

    /* None available */
    if i < 0 {
        return false;
    }

    /* Log the message */
    note_desc(st, b"# Quaffing ", i as usize, b".");

    /* The session object log: what the Borg uses. */
    crate::borg_object_log::log_use(st, "quaff", &st.items.items[i as usize]);
    crate::borg_blind::expect_heal(st, TV_POTION, sval); // borg-reborn-rs (#1714)

    /* Perform the action */
    borg_keypress(st, key(b'q'));
    borg_keypress(st, letter(i));

    /* Clear "shop" goals. Inventory changed so goals need to be redone. */
    clear_shop_goals(st);

    /* Success */
    true
}

pub(crate) fn can_read_now(st: &BorgState) -> bool {
    can_read_with(
        engine::no_light(),
        st.borg.tr(BI_ISBLIND) != 0,
        st.borg.tr(BI_ISCONFUSED) != 0,
        st.borg.tr(BI_ISFORGET) != 0,
    )
}

/// `can_read_now` on the four conditions: a scroll is read in the light, not
/// blind, not confused and not amnesiac.
pub(crate) fn can_read_with(no_light: bool, blind: bool, confused: bool, forget: bool) -> bool {
    !no_light && !blind && !confused && !forget
}

/// Attempt to read the given scroll (by sval).
pub fn borg_read_scroll(st: &mut BorgState, sval: i32) -> bool {
    if !can_read_now(st) {
        return false;
    }

    /* borg-reborn-rs (#829): not a teleport under a teleport curse */
    if crate::borg_escape::teleport_scroll_blocked(st, sval) {
        return false;
    }

    /* Look for that scroll */
    let i = borg_slot(st, TV_SCROLL as i32, sval);

    /* None available */
    if i < 0 {
        return false;
    }

    read_scroll_at(st, i);
    true
}

fn read_scroll_at(st: &mut BorgState, i: i32) {
    /* Log the message */
    note_desc(st, b"# Reading ", i as usize, b".");

    /* The session object log: what the Borg uses. */
    crate::borg_object_log::log_use(st, "read", &st.items.items[i as usize]);

    /* Perform the action */
    borg_keypress(st, ESCAPE);
    borg_keypress(st, ESCAPE);
    borg_keypress(st, key(b'r'));
    borg_keypress(st, letter(i));

    /* borg-reborn-rs (#1062): the cause of the next jump */
    crate::borg_leash::own_scroll(st, i32::from(st.items.items[i as usize].sval));

    /* Clear "shop" goals */
    clear_shop_goals(st);
}

/// Attempt to eat the given food or mushroom.
pub fn borg_eat(st: &mut BorgState, tval: i32, sval: i32) -> bool {
    eat_in_current_shape(st, tval, sval, engine::player_is_shapechanged())
}

#[inline]
fn eat_in_current_shape(st: &mut BorgState, tval: i32, sval: i32, shapechanged: bool) -> bool {
    // cmd-obj.c:do_cmd_eat_food has no change-back prompt, and
    // cmd-core.c:cmd_get_item hides the pack while shapechanged. As in
    // borg_deinscribe, stop before an item key can escape into the command
    // prompt. The junk callers can then fall through to dropping the item.
    if shapechanged {
        return false;
    }

    let i = borg_slot(st, tval, sval);
    eat_from_slot(st, i)
}

fn eat_from_slot(st: &mut BorgState, i: i32) -> bool {
    /* None available */
    if i < 0 {
        return false;
    }

    eat_at(st, i);
    true
}

fn eat_at(st: &mut BorgState, i: i32) {
    /* Log the message */
    note_desc(st, b"# Eating ", i as usize, b".");

    /* Perform the action */
    borg_keypress(st, key(b'E'));
    borg_keypress(st, letter(i));

    /* Clear "shop" goals */
    clear_shop_goals(st);
}

/// Hunger spells keep their existing priority in the town plan's emergency path.
pub(crate) fn borg_try_planned_hunger_spells(st: &mut BorgState) -> bool {
    st.cfg(crate::borg_headers::borg_h::BORG_TOWN_PLAN) == 1
        && st.borg.tr(BI_ISBLIND) == 0
        && st.borg.tr(BI_ISCONFUSED) == 0
        && st.borg.tr(BI_ISFORGET) == 0
        && (borg_spell(st, REMOVE_HUNGER) || borg_spell(st, HERBAL_CURING))
}

/// Score known food and readable Remove Hunger scrolls by the nourishment
/// eaten before their pack slot frees (all uses but the last), then by uses. Use the same Hungry threshold as the town
/// planner for INC_TO (object.txt and effect_handler_NOURISH at 574b618c).
fn neutral_food_slot(
    pack: &[borg_item],
    hunger_scroll: Option<i32>,
    can_eat: bool,
    effects: impl Fn(usize) -> Vec<(u16, i32, i64)>,
) -> Option<usize> {
    pack.iter()
        .enumerate()
        .filter_map(|(slot, item)| {
            if !item.aware || item.iqty == 0 {
                return None;
            }
            match u32::from(item.tval) {
                TV_FOOD if can_eat => {}
                TV_SCROLL if hunger_scroll == Some(i32::from(item.sval)) => {}
                _ => return None,
            }

            let mut nutrition = 0;
            for (effect, subtype, amount) in effects(item.kind as usize) {
                // effects.c:effect_subtype:191-201 at 574b618c.
                match (u32::from(effect), subtype) {
                    (EF_NOURISH, 0) => nutrition += amount.max(0), // INC_BY
                    (EF_NOURISH, 3) => nutrition += (amount - HUNGRY_PERCENT).max(0), // INC_TO
                    (EF_CRUNCH, _) => {} // Message only.
                    _ => return None,
                }
            }
            // borg-reborn-rs (#1564, owner: "use the stack that is going to be
            // consumed first"; re-review of 136956df, P2): the slot frees at the
            // stack's last use, so only the uses before it delay that.
            (nutrition > 0).then_some((slot, nutrition * (i64::from(item.iqty) - 1), item.iqty))
        })
        .min_by_key(|&(_, before_last, quantity)| (before_last, quantity))
        .map(|(slot, _, _)| slot)
}

fn borg_consume_neutral_food(st: &mut BorgState) -> bool {
    let allow_scroll = st.cfg(crate::borg_headers::borg_h::BORG_TOWN_PLAN) == 1;
    consume_neutral_food_stack(st, allow_scroll)
}

/// Recovery can use a readable Remove Hunger scroll under either town policy.
pub(crate) fn borg_recover_hunger(st: &mut BorgState) -> bool {
    consume_neutral_food_stack(st, true) || borg_activate_item(st, st.act.satisfy)
}

fn consume_neutral_food_stack(st: &mut BorgState, allow_scroll: bool) -> bool {
    let hunger_scroll = (allow_scroll && can_read_now(st))
        .then_some(st.item_val.sv_scroll_satisfy_hunger);
    let pack_size = usize::from(engine::z_info().pack_size);
    let can_eat = !engine::player_is_shapechanged();
    let slot = neutral_food_slot(&st.items.items[..pack_size], hunger_scroll, can_eat, |kind| {
        engine::kind_effect_values(kind, st.borg.tr(BI_CLEVEL))
    });
    let Some(slot) = slot else {
        return false;
    };
    if u32::from(st.items.items[slot].tval) == TV_SCROLL {
        read_scroll_at(st, slot as i32);
    } else {
        eat_at(st, slot as i32);
    }
    true
}

/// Prevent starvation by any means possible.
pub fn borg_eat_food_any(st: &mut BorgState) -> bool {
    if borg_consume_neutral_food(st) {
        return true;
    }
    let pack_size = usize::from(engine::z_info().pack_size);

    /* Scan the inventory for "normal" food */
    for i in 0..pack_size {
        let item = &st.items.items[i];

        /* Skip empty items */
        if item.iqty == 0 {
            continue;
        }

        /* Skip unknown food */
        if !item.aware {
            continue;
        }

        /* Skip non-food */
        if u32::from(item.tval) != TV_FOOD {
            continue;
        }

        /* Eat something of that type */
        let (tval, sval) = (i32::from(item.tval), i32::from(item.sval));
        if borg_eat(st, tval, sval) {
            return true;
        }
    }

    /* Scan the inventory for "okay" food */
    for i in 0..pack_size {
        let item = &st.items.items[i];

        /* Skip empty items */
        if item.iqty == 0 {
            continue;
        }

        /* Skip unknown food */
        if !item.aware {
            continue;
        }

        /* Skip non-food */
        if u32::from(item.tval) != TV_FOOD && u32::from(item.tval) != TV_MUSHROOM {
            continue;
        }

        /* Skip non-food */
        if !borg_obj_has_effect(item.kind, EF_NOURISH as i32, 0)
            && !borg_obj_has_effect(item.kind, EF_NOURISH as i32, 2)
            && !borg_obj_has_effect(item.kind, EF_NOURISH as i32, 3)
        {
            continue;
        }

        /* Eat something of that type */
        let (tval, sval) = (i32::from(item.tval), i32::from(item.sval));
        if borg_eat(st, tval, sval) {
            return true;
        }
    }

    /*
     * Try potions that can provide nutrition.  First try ones that are
     * pure nutrition without additional effects.
     */
    if borg_quaff_potion(st, st.item_val.sv_potion_slime_mold) {
        return true;
    }
    /*
     * Then try those that, besides the nourishment, only have negative
     * effects.  But only try if there's protection against the negative effect.
     */
    if (st.borg.tr(BI_FRACT) != 0
        && (borg_quaff_potion(st, st.item_val.sv_potion_sleep)
            || borg_quaff_potion(st, st.item_val.sv_potion_slowness)))
        || (st.borg.tr(BI_RBLIND) != 0 && borg_quaff_potion(st, st.item_val.sv_potion_blindness))
        || (st.borg.tr(BI_RCONF) != 0 && borg_quaff_potion(st, st.item_val.sv_potion_confusion))
    {
        return true;
    }
    /* Consume in order, when hurting */
    if (st.borg.tr(BI_CURHP) < param(Param::item_use_food_heal_critical_hp) || st.borg.tr(BI_CURHP) < st.borg.tr(BI_MAXHP))
        && (borg_quaff_potion(st, st.item_val.sv_potion_cure_light)
            || borg_quaff_potion(st, st.item_val.sv_potion_cure_serious)
            || borg_quaff_potion(st, st.item_val.sv_potion_cure_critical)
            || borg_quaff_potion(st, st.item_val.sv_potion_healing))
    {
        return true;
    }

    /* Nothing */
    false
}

/// Checks rod (by sval) and make a fail check on it.
pub fn borg_equips_rod(st: &mut BorgState, sval: i32) -> bool {
    /* Look for that rod (a stack that is charged, #1475) */
    let i = borg_slot_charged(st, TV_ROD as i32, sval);

    /* None available */
    if i < 0 {
        return false;
    }

    /* No charges */
    if st.items.items[i as usize].pval == 0 {
        return false;
    }

    /* Extract the item level */
    let lev = i32::from(st.items.items[i as usize].level);

    /* Base chance of success, confusion hurts skill */
    let skill = device_skill(st);

    /* High level objects are harder */
    let fail = device_fail(skill, lev);

    /* Roll for usage (at least 1/2 chance of success. */
    if fail > param(Param::item_use_rod_equip_max_failure) {
        return false;
    }

    /* Yep we got one */
    true
}

/// Attempt to zap the given (charged) rod (by sval).
pub fn borg_zap_rod(st: &mut BorgState, sval: i32) -> bool {
    /* Look for that rod (a stack that is charged, #1475) */
    let i = borg_slot_charged(st, TV_ROD as i32, sval);

    /* None available */
    if i < 0 {
        return false;
    }

    /* Still charging */
    if st.items.items[i as usize].pval == 0 {
        return false;
    }

    /* Extract the item level */
    let lev = i32::from(st.items.items[i as usize].level);

    /* Base chance of success, confusion hurts skill */
    let skill = device_skill(st);

    /* High level objects are harder */
    let fail = device_fail(skill, lev);

    /* Roll for usage */
    if sval != st.item_val.sv_rod_recall && fail > param(Param::item_use_rod_use_max_failure) {
        return false;
    }

    /* Log the message */
    note_desc(st, b"# Zapping ", i as usize, b".");

    /* The session object log: what the Borg uses. */
    crate::borg_object_log::log_use(st, "zap", &st.items.items[i as usize]);
    crate::borg_blind::expect_heal(st, TV_ROD, sval); // borg-reborn-rs (#1714)

    /* Perform the action */
    borg_no_repeat_action(st, key(b'z'));
    borg_keypress(st, letter(i));

    /* Success */
    true
}

/// borg-reborn-rs (#1140, re-review of #1146): whether `borg_zap_rod` (a rod)
/// or `borg_use_staff_fail` (a staff) of `sval` would use the device now:
/// their slot, charge and `*_use_max_failure` tests, without a key. The
/// `borg_equips_*` probes read the `*_equip_max_failure` limits, which may
/// differ, so a device could count as a cure and then refuse to fire.
pub(crate) fn device_would_fire(st: &mut BorgState, tval: u32, sval: i32) -> bool {
    let staff = tval == TV_STAFF;
    if staff && crate::borg_escape::teleport_staff_blocked(st, sval) {
        return false;
    }
    let i = borg_slot_charged(st, tval as i32, sval);
    if i < 0 || st.items.items[i as usize].pval == 0 {
        return false;
    }
    let fail = device_fail(device_skill(st), i32::from(st.items.items[i as usize].level));
    fail <= param(if staff { Param::item_use_staff_use_max_failure } else { Param::item_use_rod_use_max_failure })
}

/// borg-reborn-rs (#1450): whether the ordinary staff use accepts a staff of
/// this item level: the failure test of `borg_use_staff_fail` for a sighted,
/// unconfused Borg (its desperation attempt at a Staff of Teleportation is a
/// last resort, not a counted escape), without a key.
pub(crate) fn staff_use_ok(st: &BorgState, level: i32, max_failure: i32) -> bool {
    device_fail(device_skill(st), level) <= max_failure
}

/// borg-reborn-rs (#1510, `item_use_cure_light_staff`): use a Staff of Cure
/// Light Wounds (HEAL_HP 20, CURE:BLIND, TIMED_DEC:CUT 20, TIMED_DEC:CONFUSED
/// 20) with the failure check. False, and no key, with the switch off.
pub(crate) fn borg_use_cure_light_staff(st: &mut BorgState) -> bool {
    param(Param::item_use_cure_light_staff) != 0
        && borg_use_staff_fail(st, st.item_val.sv_staff_cure_light)
}

/// borg-reborn-rs (#1508, `item_use_restoration_rod`): zap a Rod of
/// Restoration (RESTORE_STAT for the five stats, RESTORE_EXP). False, and no
/// key, with the switch off.
pub(crate) fn borg_zap_restoration_rod(st: &mut BorgState) -> bool {
    param(Param::item_use_restoration_rod) != 0 && borg_zap_rod(st, st.item_val.sv_rod_restoration)
}

/// borg-reborn-rs (#1510, `item_use_cure_light_cut_max`): whether a cut of this
/// many game turns is small enough for the Staff of Cure Light Wounds
/// (`TIMED_DEC:CUT` 20, object.txt): a nasty or worse cut is left to the full
/// cures, as a staff charge per 20 turns would not keep up.
pub(crate) fn cure_light_cut_ok(cut: i32) -> bool {
    cut <= param(Param::item_use_cure_light_cut_max)
}

/// borg-reborn-rs (#1509, `item_use_emergency_mushroom`): the switch.
pub(crate) fn emergency_mushroom_on() -> bool {
    param(Param::item_use_emergency_mushroom) != 0
}

/// borg-reborn-rs (#1558, `item_use_consumables_first`): where a potion or
/// mushroom and a staff or rod both meet the need of one decision (a cure of
/// the same affliction, the out-of-danger heal of `borg_recover`), the
/// consumable is tried first and the device stays the fallback (a consumable
/// that is absent or cannot be used returns false and the chain goes on).
pub(crate) fn consumables_first() -> bool {
    param(Param::item_use_consumables_first) != 0
}

/// borg-reborn-rs (#1558): what one option of a cure chain spends.
#[derive(Clone, Copy)]
pub(crate) enum UseKind<'a> {
    /// A potion, mushroom or scroll, used up.
    Consumable,
    /// A staff or rod: a charge or a recharge, the item stays. The probe says,
    /// without a key or a random draw, whether the option's own action would
    /// use the device now (re-review of #1569): its gates, the slot, the
    /// charge and the failure limit (`device_would_fire`, `staff_charged`,
    /// `rod_charged`).
    Device(&'a dyn Fn(&mut BorgState) -> bool),
    /// Anything else (a spell, an activation): never moved.
    Other,
}

/// `UseKind` without its probe, for `use_order`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum UseTag {
    Consumable,
    Device,
    Other,
}

/// borg-reborn-rs (#1558): the order a chain's options are tried in. With
/// `first` false, as written. With it true, each consumable takes the place of
/// the first **ready** device (`ready[i]`, its probe) written before it: it
/// is tried just before that device, the consumables keeping their order.
/// Devices, spells and activations keep their order among themselves (Recall
/// with no usable scroll falls back to the rod before the activation and the
/// spell, as written). A device that would not fire is no place to take
/// (re-review of #1569): with none ready before a consumable, the chain keeps
/// its written order there, so a spell written before the consumable keeps its
/// priority.
pub(crate) fn use_order(tags: &[UseTag], ready: &[bool], first: bool) -> Vec<usize> {
    let mut order: Vec<usize> = (0..tags.len()).collect();
    if !first { return order; }
    let Some(device) = (0..tags.len()).find(|&i| tags[i] == UseTag::Device && ready[i]) else { return order };
    // (slot, before the slot's own option, written index)
    order.sort_by_key(|&i| match tags[i] {
        UseTag::Consumable if i > device => (device, 0, i),
        _ => (i, 1, i),
    });
    order
}

/// borg-reborn-rs (#1558): try a cure chain's options in `use_order` under
/// `item_use_consumables_first`, stopping at the first that acts (as the `||`
/// chain it replaces). The device probes run only with the switch on. A
/// consumable that is absent or cannot be used returns false, so the device
/// after it stays the fallback.
pub(crate) fn try_in_order(st: &mut BorgState, uses: &[(UseKind, &dyn Fn(&mut BorgState) -> bool)]) -> bool {
    let first = consumables_first();
    let tags: Vec<UseTag> = uses.iter().map(|(k, _)| match k {
        UseKind::Consumable => UseTag::Consumable,
        UseKind::Device(_) => UseTag::Device,
        UseKind::Other => UseTag::Other,
    }).collect();
    let ready: Vec<bool> = uses.iter().map(|(k, _)| match k {
        UseKind::Device(probe) if first => probe(st),
        _ => false,
    }).collect();
    use_order(&tags, &ready, first).into_iter().any(|i| (uses[i].1)(st))
}

/// borg-reborn-rs (#1558, re-review of #1569): whether `borg_use_staff_fail`
/// would use the staff now.
pub(crate) fn staff_fires(st: &mut BorgState, sval: i32) -> bool {
    device_would_fire(st, TV_STAFF, sval)
}

/// borg-reborn-rs (#1558, re-review of #1569): whether `borg_zap_rod` would
/// zap the rod now (the Rod of Recall has no failure limit there).
pub(crate) fn rod_fires(st: &mut BorgState, sval: i32) -> bool {
    if sval == st.item_val.sv_rod_recall { return rod_charged(st, sval); }
    device_would_fire(st, TV_ROD, sval)
}

/// borg-reborn-rs (#1558): a charged rod of `sval` is carried.
fn rod_charged(st: &BorgState, sval: i32) -> bool {
    let i = borg_slot_charged(st, TV_ROD as i32, sval);
    i >= 0 && st.items.items[i as usize].pval != 0
}

/// borg-reborn-rs (#1558, re-review of #1569): whether `borg_use_staff` (no
/// failure test) would use the staff now.
pub(crate) fn staff_charged(st: &mut BorgState, sval: i32) -> bool {
    if crate::borg_escape::teleport_staff_blocked(st, sval) { return false; }
    let i = borg_slot_charged(st, TV_STAFF as i32, sval);
    i >= 0 && st.items.items[i as usize].pval != 0
}

/// borg-reborn-rs (#1558, re-review of #1569): whether
/// `borg_use_cure_light_staff` would use the staff now.
pub(crate) fn cure_light_staff_fires(st: &mut BorgState) -> bool {
    param(Param::item_use_cure_light_staff) != 0 && { let s = st.item_val.sv_staff_cure_light; staff_fires(st, s) }
}

/// borg-reborn-rs (#1509, `item_use_second_sight`): eat a Second Sight
/// mushroom (CURE:BLIND, then telepathy). False, and no key, with the switch off.
pub(crate) fn borg_eat_second_sight(st: &mut BorgState) -> bool {
    param(Param::item_use_second_sight) != 0
        && borg_eat(st, TV_MUSHROOM as i32, st.item_val.sv_mush_second_sight)
}

/// Attempt to use the given (charged) staff (by sval).
pub fn borg_use_staff(st: &mut BorgState, sval: i32) -> bool {
    /* borg-reborn-rs (#829): not a teleport under a teleport curse */
    if crate::borg_escape::teleport_staff_blocked(st, sval) {
        return false;
    }

    /* Look for that staff (a stack with a charge, #1450) */
    let i = borg_slot_charged(st, TV_STAFF as i32, sval);

    /* None available */
    if i < 0 {
        return false;
    }

    /* No charges */
    if st.items.items[i as usize].pval == 0 {
        return false;
    }

    /* Log the message */
    note_desc(st, b"# Using ", i as usize, b".");

    /* The session object log: what the Borg uses. */
    crate::borg_object_log::log_use(st, "use", &st.items.items[i as usize]);
    crate::borg_blind::expect_heal(st, TV_STAFF, sval); // borg-reborn-rs (#1714)

    /* Perform the action */
    borg_no_repeat_action(st, key(b'u'));
    borg_keypress(st, letter(i));

    /* borg-reborn-rs (#1062): the cause of the next jump */
    crate::borg_leash::own_staff(st, sval);

    /* Success */
    true
}

/// Attempt to use the given (charged) staff (by sval) and make a fail
/// check on it.
pub fn borg_use_staff_fail(st: &mut BorgState, sval: i32) -> bool {
    /* borg-reborn-rs (#829): not a teleport under a teleport curse */
    if crate::borg_escape::teleport_staff_blocked(st, sval) {
        return false;
    }

    /* Look for that staff (a stack with a charge, #1450) */
    let i = borg_slot_charged(st, TV_STAFF as i32, sval);

    /* None available */
    if i < 0 {
        return false;
    }

    /* No charges */
    if st.items.items[i as usize].pval == 0 {
        return false;
    }

    /* Extract the item level */
    let lev = i32::from(st.items.items[i as usize].level);

    /* Base chance of success, confusion hurts skill */
    let skill = device_skill(st);

    /* High level objects are harder */
    let fail = device_fail(skill, lev);

    /* Roll for usage, but if its a Teleport be generous. */
    if fail > param(Param::item_use_staff_use_max_failure) {
        if sval != st.item_val.sv_staff_teleportation {
            return false;
        }

        /* We need to give some "desperation attempt to teleport staff" */
        if st.borg.tr(BI_ISCONFUSED) == 0 && st.borg.tr(BI_ISBLIND) == 0 {
            /* We really have no chance, return false, attempt the scroll
             * (C tests `fail > 500` again here; it is true) */
            return false;
        }
        /* We might have a slight chance, or we cannot not read */
    }

    /* Log the message */
    note_desc(st, b"# Using ", i as usize, b".");

    /* The session object log: what the Borg uses. */
    crate::borg_object_log::log_use(st, "use", &st.items.items[i as usize]);
    crate::borg_blind::expect_heal(st, TV_STAFF, sval); // borg-reborn-rs (#1714)

    /* Perform the action */
    borg_no_repeat_action(st, key(b'u'));
    borg_keypress(st, letter(i));

    /* borg-reborn-rs (#1062): the cause of the next jump */
    crate::borg_leash::own_staff(st, sval);

    /* Success */
    true
}

/// Checks staff (by sval) and make a fail check on it.
pub fn borg_equips_staff_fail(st: &mut BorgState, sval: i32) -> bool {
    /* Look for that staff (a stack with a charge, #1450) */
    let i = borg_slot_charged(st, TV_STAFF as i32, sval);

    /* None available */
    if i < 0 {
        return false;
    }

    /* No charges */
    if st.items.items[i as usize].pval == 0 {
        return false;
    }

    /* Extract the item level */
    let lev = i32::from(st.items.items[i as usize].level);

    /* Base chance of success, confusion hurts skill */
    let skill = device_skill(st);

    /* High level objects are harder */
    let fail = device_fail(skill, lev);

    /* If its a Destruction, we only use it in emergencies, attempt it */
    if sval == st.item_val.sv_staff_destruction {
        return true;
    }

    /* Roll for usage, but if its a Teleport be generous. */
    if fail > param(Param::item_use_staff_equip_max_failure) {
        /* No real chance of success on other types of staffs */
        if sval != st.item_val.sv_staff_teleportation {
            return false;
        }

        /* We need to give some "desperation attempt to teleport staff" */
        if sval == st.item_val.sv_staff_teleportation && st.borg.tr(BI_ISCONFUSED) == 0 {
            /* We really have no chance, return false, attempt the scroll */
            if fail < param(Param::item_use_staff_teleport_max_failure) {
                return false;
            }
        }

        /* We might have a slight chance (or its a Destruction), continue on */
    }

    /* Yep we got one */
    true
}

/// Attempt to aim the given (charged) wand (by sval).
pub fn borg_aim_wand(st: &mut BorgState, sval: i32) -> bool {
    /* Look for that wand (a stack with a charge, #1475) */
    let i = borg_slot_charged(st, TV_WAND as i32, sval);

    /* None available */
    if i < 0 {
        return false;
    }

    /* No charges */
    if st.items.items[i as usize].pval == 0 {
        return false;
    }

    /* Log the message */
    note_desc(st, b"# Aiming ", i as usize, b".");

    /* The session object log: what the Borg uses. */
    crate::borg_object_log::log_use(st, "aim", &st.items.items[i as usize]);

    /* Perform the action */
    borg_no_repeat_action(st, key(b'a'));
    borg_keypress(st, letter(i));

    /* Success */
    true
}

/// `INVEN_RIGHT`
fn inven_right() -> i32 {
    inven_wield() + 2
}

/// `INVEN_LEFT`
fn inven_left() -> i32 {
    inven_wield() + 3
}

/// `INVEN_BODY`
fn inven_body() -> i32 {
    inven_wield() + 6
}

/// `INVEN_TOTAL`: `INVEN_WIELD + 12` (the c2rust constant).
fn inven_total() -> i32 {
    inven_wield() + 12
}

/// Check and see if borg is wielding a ring and if he will pass a fail
/// check.
pub fn borg_equips_ring(st: &mut BorgState, ring_sval: i32) -> bool {
    for i in inven_right()..=inven_left() {
        let item = &st.items.items[i as usize];

        if item.iqty == 0 || !item.aware {
            continue;
        }

        /* Skip incorrect armors */
        if u32::from(item.tval) != TV_RING {
            continue;
        }
        if i32::from(item.sval) != ring_sval {
            continue;
        }

        /* Check charge */
        if item.timeout != 0 {
            continue;
        }

        /*  Make Sure is IDed */
        if !item.ident {
            continue;
        }

        /* check on fail rate */

        /* Extract the item level */
        let lev = i32::from(item.level);

        /* Base chance of success, confusion hurts skill */
        let skill = device_skill(st);

        /* High level objects are harder */
        let fail = device_fail(skill, lev);

        /* Roll for usage, but if its a Teleport be generous. */
        if fail > param(Param::item_use_ring_equip_max_failure) {
            continue;
        }

        /* Success */
        return true;
    }

    false
}

/// Attempt to use the given ring.
pub fn borg_activate_ring(st: &mut BorgState, ring_sval: i32) -> bool {
    /* Check the equipment */
    for i in inven_right()..=inven_left() {
        let item = &st.items.items[i as usize];

        /*  Make Sure item is IDed */
        if !item.aware {
            continue;
        }

        /* Skip incorrect mails */
        if u32::from(item.tval) != TV_RING {
            continue;
        }
        if i32::from(item.sval) != ring_sval {
            continue;
        }

        /* Check charge */
        if item.timeout != 0 {
            continue;
        }

        /*  Make Sure item is IDed */
        if !item.ident {
            continue;
        }

        /* Log the message */
        note_desc(st, b"# Activating ring ", i as usize, b".");

        /* The session object log: what the Borg uses. */
        crate::borg_object_log::log_use(st, "activate", &st.items.items[i as usize]);

        /* Perform the action */
        borg_no_repeat_action(st, key(b'A'));
        borg_keypress(st, letter(i - inven_wield()));

        /* Success */
        return true;
    }

    false
}

/// The checks shared by `borg_equips_dragon` and `borg_activate_dragon`:
/// is the body armour an aware, identified, charged dragon armour of
/// this sval?
fn dragon_ready(item: &borg_item, drag_sval: i32) -> bool {
    if item.iqty == 0 || !item.aware {
        return false;
    }

    /* Skip incorrect armours */
    if u32::from(item.tval) != TV_DRAG_ARMOR {
        return false;
    }
    if i32::from(item.sval) != drag_sval {
        return false;
    }

    /* Check charge */
    if item.timeout != 0 {
        return false;
    }

    /*  Make Sure Mail is IDed */
    if !item.ident {
        return false;
    }
    true
}

/// Check and see if borg is wielding a dragon armor and if he will pass a
/// fail check.
pub fn borg_equips_dragon(st: &mut BorgState, drag_sval: i32) -> bool {
    /* Check the equipment */
    let item = &st.items.items[inven_body() as usize];

    if !dragon_ready(item, drag_sval) {
        return false;
    }

    /* check on fail rate
     * The fail check is automatic for dragon armor.  It is an attack
     * item.  He should not sit around failing 5 or 6 times in a row.
     * he should attempt to activate it, and if he is likely to fail, then
     * eh should look at a different attack option.  We are assuming
     * that the fail rate is about 50%.  So He may still try to activate it
     * and fail.  But he will not even try if he has negative chance or
     * less than twice the USE_DEVICE variable
     */
    /* Extract the item level */
    let lev = i32::from(item.level);

    /* Base chance of success, confusion hurts skill */
    let skill = device_skill(st);

    /* High level objects are harder */
    let numerator = (skill - lev) - (141 - 1);
    let mut denominator = (lev - skill) - (100 - 10);

    /* Make sure that we don't divide by zero */
    if denominator == 0 {
        denominator = if numerator > 0 { 1 } else { -1 };
    }

    let fail = (100 * numerator) / denominator;

    /* Roll for usage, but if its a Teleport be generous. */
    if fail > param(Param::item_use_dragon_equip_max_failure) {
        return false;
    }

    /* Success */
    true
}

/// Attempt to use the given dragon armour.
pub fn borg_activate_dragon(st: &mut BorgState, drag_sval: i32) -> bool {
    /* Check the equipment */
    let body = inven_body();
    if !dragon_ready(&st.items.items[body as usize], drag_sval) {
        return false;
    }

    /* Log the message */
    note_desc(st, b"# Activating dragon scale ", body as usize, b".");

    /* The session object log: what the Borg uses. */
    crate::borg_object_log::log_use(st, "activate", &st.items.items[body as usize]);

    /* Perform the action */
    borg_no_repeat_action(st, key(b'A'));
    borg_keypress(st, letter(body - inven_wield()));

    /* Success */
    true
}

/// Attempt to use the given artifact.
pub fn borg_activate_item(st: &mut BorgState, activation: i32) -> bool {
    /* borg-reborn-rs (#829): not a teleport under a teleport curse */
    if crate::borg_escape::teleport_activation_blocked(st, activation) {
        return false;
    }

    /* a quick check of the array */
    if st.borg.activation[activation as usize] == 0 {
        return false;
    }

    /* Check the equipment */
    for i in inven_wield()..inven_total() {
        let item = &st.items.items[i as usize];

        if item.iqty == 0 {
            continue;
        }

        /* Skip wrong activation*/
        if item.activ_idx != activation {
            continue;
        }

        /* Check charge */
        if item.timeout != 0 {
            continue;
        }

        /* Log the message */
        note_desc(st, b"# Activating item ", i as usize, b".");

        /* The session object log: what the Borg uses. */
        crate::borg_object_log::log_use(st, "activate", &st.items.items[i as usize]);

        /* Perform the action */
        borg_no_repeat_action(st, key(b'A'));
        borg_keypress(st, letter(i - inven_wield()));

        /* borg-reborn-rs (#1062): the cause of the next jump */
        crate::borg_leash::own_activation(st, activation);

        /* Success */
        return true;
    }

    /* Oops */
    false
}

/// Check and see if borg is wielding an item with this activation.
pub fn borg_equips_item(st: &BorgState, activation: i32, check_charge: bool) -> bool {
    /* a quick check of the array */
    if st.borg.activation[activation as usize] == 0 {
        return false;
    } else if !check_charge {
        return true;
    }

    /* Check the equipment */
    for i in inven_wield()..inven_total() {
        let item = &st.items.items[i as usize];

        if item.iqty == 0 {
            continue;
        }

        /* Skip wrong activation */
        if item.activ_idx != activation {
            continue;
        }

        /* Check charge.  */
        if check_charge && item.timeout >= 1 {
            continue;
        }

        /* Success */
        return true;
    }

    /* I do not have it or it is not charged */
    false
}

/// Return the relative chance for failure to activate an item.
/// The lower the number, the better the chance of success
/// 200 is 80% of success
/// 600 is 40% chance of success
pub fn borg_activate_failure(st: &mut BorgState, tval: i32, sval: i32) -> i32 {
    /* Look for that item (a staff, wand or rod: a stack with a charge, #1450, #1475) */
    let i = borg_slot_charged(st, tval, sval);

    /* None available */
    if i < 0 {
        return 100;
    }

    let item = &st.items.items[i as usize];

    /* No charges */
    if item.pval == 0 {
        return 100;
    }

    /* no known activation */
    if item.activ_idx == 0 {
        return 100;
    }

    /* Extract the item level */
    let lev = i32::from(item.level);

    /* Base chance of success, confusion hurts skill */
    let skill = device_skill(st);

    /* High level objects are harder */
    device_fail(skill, lev)
}

/// Whether the known stack is the single-purpose RESTORE_EXP potion.
pub(crate) fn is_restore_life(item: &crate::borg_headers::borg_item_h::borg_item, sval: i32) -> bool {
    item.iqty > 0 && item.aware && u32::from(item.tval) == TV_POTION && i32::from(item.sval) == sval
}

/// borg-reborn-rs (#1371): under town_stat_trade_policy, quaff the first
/// carried gain-one/lose-one potion whose trade the character accepts,
/// when the danger here is at most a tenth of the current HP (the quiet turn
/// of `borg_discard_town_consumable`). The potion takes a turn and its loss
/// is permanent, so it waits for a turn with nothing to fight.
fn drink_wanted_second_stat_potion(st: &mut BorgState) -> bool {
    use crate::borg_town_capability::{second_stat_kind, second_stat_potion_wanted, stat_trade_policy};
    if !stat_trade_policy() || st.borg.tr(BI_ISBLIND) != 0 || st.borg.tr(BI_ISCONFUSED) != 0 {
        return false;
    }
    let pack = usize::from(engine::z_info().pack_size);
    let Some(sval) = st.items.items.iter().take(pack).find_map(|item| {
        let sval = i32::from(item.sval);
        (item.iqty > 0 && item.aware && u32::from(item.tval) == TV_POTION)
            .then(|| second_stat_kind(st, sval)).flatten()
            .filter(|&stat| second_stat_potion_wanted(st, stat))
            .map(|_| sval)
    }) else {
        return false;
    };
    if !quiet_for_a_drink(st) {
        return false;
    }
    borg_quaff_potion(st, sval)
}

/// borg-reborn-rs (#1371, #1373): the danger here is at most a tenth of the
/// current HP (the quiet turn of `borg_discard_town_consumable`). A potion
/// drunk on purpose takes a turn, and `borg_use_things` also runs in the
/// hungry path, before the caution checks.
fn quiet_for_a_drink(st: &mut BorgState) -> bool {
    let (y, x) = (st.borg.c.y, st.borg.c.x);
    crate::borg_danger::borg_danger(st, y, x, 1, true, false) <= st.borg.tr(BI_CURHP) / 10
}

/// borg-reborn-rs (#1373, #1374): quaff a known Potion of Experience
/// (`item_use_drink_experience`; `object.txt`: `GAIN_EXP` 200000, no
/// downside) and a known Potion of *Enlightenment*
/// (`item_use_star_enlightenment`), on a quiet turn (`quiet_for_a_drink`: the
/// pure stat gains above take none, but they sit first, and this runs in the
/// hungry path too).
///
/// - Experience is drunk while the engine would grant it: `GAIN_EXP` does
///   nothing at `PY_MAX_EXP` (`effect_handler_GAIN_EXP`).
/// - *Enlightenment* restores and gains Intelligence and Wisdom and maps and
///   detects the level (`object.txt`). It is drunk wherever a stat can gain or
///   is drained (`star_enlightenment_gains`), and otherwise saved for a
///   dungeon level, where the mapping is of use: in town it would be wasted.
fn drink_permanent_gain(st: &mut BorgState) -> bool {
    use crate::borg_town_capability::{experience_potion_useful, star_enlightenment_gains, star_enlightenment_sval};
    let exp = param(Param::item_use_drink_experience) != 0
        && st.items.items.iter().take(usize::from(engine::z_info().pack_size))
            .any(|item| item.iqty > 0 && item.aware && i32::from(item.sval) == st.item_val.sv_potion_inc_exp
                && u32::from(item.tval) == TV_POTION)
        && experience_potion_useful();
    let sval = star_enlightenment_sval();
    let star = param(Param::item_use_star_enlightenment) != 0 && sval >= 0
        && crate::borg_inventory::borg_slot(st, TV_POTION as i32, sval) >= 0
        && (star_enlightenment_gains() || st.borg.tr(BI_CDEPTH) != 0);
    if !(exp || star) || !quiet_for_a_drink(st) {
        return false;
    }
    (exp && borg_quaff_potion(st, st.item_val.sv_potion_inc_exp)) || (star && borg_quaff_potion(st, sval))
}

/// borg-reborn-rs (#1508): the item steps that restore experience: with
/// `rod` a ready Rod of Restoration, which a charging rod does not offer, and
/// then the Restore Life Levels potion. A ready rod keeps the potion.
pub(crate) fn restore_experience_items(st: &mut BorgState, rod: bool) -> bool {
    let (rod_sval, potion_sval) = (st.item_val.sv_rod_restoration, st.item_val.sv_potion_restore_life);
    restore_experience_with(rod, |st| borg_zap_rod(st, rod_sval), |st| borg_quaff_potion(st, potion_sval), st)
}

/// `restore_experience_items`' order: the rod (only with `rod`), then the
/// potion, each step only if the one before did nothing.
fn restore_experience_with<S>(
    rod: bool,
    zap: impl FnOnce(&mut S) -> bool,
    quaff: impl FnOnce(&mut S) -> bool,
    st: &mut S,
) -> bool {
    (rod && zap(st)) || quaff(st)
}

/// Use things in a useful, but non-essential, manner.
pub fn borg_use_things(st: &mut BorgState) -> bool {
    /* Quaff experience restoration potion */
    if st.borg.tr(BI_ISFIXEXP) != 0
        && (borg_spell(st, REVITALIZE)
            || borg_spell(st, REMEMBRANCE)
            || (st.borg.tr(BI_CURHP) > param(Param::item_use_unholy_min_hp) && borg_spell(st, UNHOLY_REPRIEVE))
            || borg_activate_item(st, st.act.restore_exp)
            || borg_activate_item(st, st.act.restore_st_lev)
            || borg_activate_item(st, st.act.restore_life)
            || restore_experience_items(st, param(Param::item_use_restoration_rod) != 0))
    {
        return true;
    }

    /* just drink the stat gains, at this dlevel we won't need cash */
    if borg_quaff_potion(st, st.item_val.sv_potion_inc_str)
        || borg_quaff_potion(st, st.item_val.sv_potion_inc_int)
        || borg_quaff_potion(st, st.item_val.sv_potion_inc_wis)
        || borg_quaff_potion(st, st.item_val.sv_potion_inc_dex)
        || borg_quaff_potion(st, st.item_val.sv_potion_inc_con)
    {
        return true;
    }

    // borg-reborn-rs (#1373, #1374): a Potion of Experience and a Potion of
    // *Enlightenment* have no harmful effect and their benefit is the drink
    // (`GAIN_EXP`; `GAIN_STAT` for Intelligence and Wisdom). Carrying one is
    // the defect #1371 fixed for Nimbleness.
    if drink_permanent_gain(st) {
        return true;
    }

    // borg-reborn-rs (#1371): drink a gain-one/lose-one potion the town's rule
    // accepts (`second_stat_potion_wanted`), on a quiet turn, instead of
    // carrying it until a pack cleanup happens to pick it.
    if drink_wanted_second_stat_potion(st) {
        return true;
    }

    let mush = TV_MUSHROOM as i32;

    /* Quaff potions of "restore" stat if needed */
    if (st.borg.tr(BI_ISFIXSTR) != 0
        && (borg_quaff_potion(st, st.item_val.sv_potion_inc_str)
            || borg_eat(st, mush, st.item_val.sv_mush_purging)
            || borg_activate_item(st, st.act.shroom_purging)
            || borg_activate_item(st, st.act.restore_str)
            || borg_activate_item(st, st.act.restore_all)
            || borg_eat(st, mush, st.item_val.sv_mush_restoring)))
        || (st.borg.tr(BI_ISFIXINT) != 0
            && (borg_quaff_potion(st, st.item_val.sv_potion_inc_int)
                || borg_activate_item(st, st.act.restore_int)
                || borg_activate_item(st, st.act.restore_all)
                || borg_eat(st, mush, st.item_val.sv_mush_restoring)))
        || (st.borg.tr(BI_ISFIXWIS) != 0
            && (borg_quaff_potion(st, st.item_val.sv_potion_inc_wis)
                || borg_activate_item(st, st.act.restore_wis)
                || borg_activate_item(st, st.act.restore_all)
                || borg_eat(st, mush, st.item_val.sv_mush_restoring)))
        || (st.borg.tr(BI_ISFIXDEX) != 0
            && (borg_quaff_potion(st, st.item_val.sv_potion_inc_dex)
                || borg_activate_item(st, st.act.restore_dex)
                || borg_activate_item(st, st.act.restore_all)
                || borg_eat(st, mush, st.item_val.sv_mush_restoring)))
        || (st.borg.tr(BI_ISFIXCON) != 0
            && (borg_quaff_potion(st, st.item_val.sv_potion_inc_con)
                || borg_activate_item(st, st.act.restore_con)
                || borg_activate_item(st, st.act.restore_all)
                || borg_eat(st, mush, st.item_val.sv_mush_purging)
                || borg_activate_item(st, st.act.shroom_purging)
                || borg_eat(st, mush, st.item_val.sv_mush_restoring)))
    {
        return true;
    }

    /* Use some items right away */
    for i in 0..usize::from(engine::z_info().pack_size) {
        let item = &st.items.items[i];

        /* Skip empty items */
        if item.iqty == 0 || !item.aware {
            continue;
        }

        let sval = i32::from(item.sval);

        /* Process "force" items */
        match u32::from(item.tval) {
            TV_POTION => {
                /* Check the potion */
                if sval == st.item_val.sv_potion_enlightenment {
                    /* Never quaff these in town */
                    if st.borg.tr(BI_CDEPTH) != 0 && borg_quaff_potion(st, sval) {
                        return true;
                    }
                } else if sval == st.item_val.sv_potion_inc_all {
                    /* Try quaffing the potion */
                    if borg_quaff_potion(st, sval) {
                        return true;
                    }
                }
            }
            TV_SCROLL => {
                /* Check Blind/Confused */
                if st.borg.tr(BI_ISBLIND) != 0 || st.borg.tr(BI_ISCONFUSED) != 0 {
                    continue;
                }

                /* XXX XXX XXX Dark */

                /* Check the scroll */
                if (sval == st.item_val.sv_scroll_mapping && !idle_use_enabled())
                    || sval == st.item_val.sv_scroll_acquirement
                    || sval == st.item_val.sv_scroll_star_acquirement
                {
                    /* Never read these in town */
                    if st.borg.tr(BI_CDEPTH) == 0 {
                        continue;
                    }

                    /* Try reading the scroll */
                    if borg_read_scroll(st, sval) {
                        return true;
                    }
                }
            }
            _ => {}
        }
    }

    st.borg.tr(BI_ISHUNGRY) != 0 && borg_eat_when_hungry(st)
}

/// Satisfy hunger using known supplies without using unrelated items.
pub(crate) fn borg_eat_when_hungry(st: &mut BorgState) -> bool {
    let food = TV_FOOD as i32;
    borg_spell(st, REMOVE_HUNGER)
        || borg_spell(st, HERBAL_CURING)
        || borg_consume_neutral_food(st)
        || borg_quaff_potion(st, st.item_val.sv_potion_slime_mold)
        || borg_eat(st, food, st.item_val.sv_food_pint)
        || borg_eat(st, food, st.item_val.sv_food_waybread)
        || borg_eat(st, food, st.item_val.sv_food_draught)
        || borg_activate_item(st, st.act.food_waybread)
}

/// Recharge things.
///
/// XXX XXX XXX Prioritize available items
pub fn borg_recharging(st: &mut BorgState) -> bool {
    /* Forbid blind/confused */
    if st.borg.tr(BI_ISBLIND) != 0 || st.borg.tr(BI_ISCONFUSED) != 0 {
        return false;
    }

    /* XXX XXX XXX Dark */

    /* Look for an item to recharge */
    for i in 0..i32::from(engine::z_info().pack_size) {
        let item = st.items.items[i as usize];

        /* Skip empty items */
        if item.iqty == 0 {
            continue;
        }

        /* Skip non-identified items */
        if !item.ident || !item.aware {
            continue;
        }

        /* assume we can't charge it. */
        let mut charge = false;

        let tval = u32::from(item.tval);
        let sval = i32::from(item.sval);
        let pval = i32::from(item.pval);

        /* Wands with no charges can be charged */
        if tval == TV_WAND && pval <= param(Param::item_use_recharge_wand_max_charges) {
            charge = true;
        }

        /* recharge staves sometimes */
        if tval == TV_STAFF {
            /* Allow staves to be recharged at 2 charges if
             * the borg has the big recharge spell. And its not a *Dest*
             */
            if pval < param(Param::item_use_recharge_low_charges)
                && borg_spell_okay_fail(st, RECHARGING, param(Param::item_use_recharge_fail))
                && sval < st.item_val.sv_staff_power
            {
                charge = true;
            }

            /* recharge any staff at 0 charges */
            if pval <= param(Param::item_use_recharge_staff_max_charges) {
                charge = true;
            }

            /* Staves of teleport get recharged at 2 charges in town */
            if sval == st.item_val.sv_staff_teleportation && pval < param(Param::item_use_teleport_staff_min_charges) && st.borg.tr(BI_CDEPTH) == 0
            {
                charge = true;
            }

            /* They stack.  If quantity is 4 and pval is 1, then there are 4
             * charges. */
            if i32::from(item.iqty) + pval >= param(Param::item_use_recharge_min_total_stock) && pval >= param(Param::item_use_recharge_stacked_min_charges) {
                charge = false;
            }
        }

        /* get the next item if we are not to charge this one */
        if !charge {
            continue;
        }

        /* Attempt to recharge */
        let by_item = borg_read_scroll(st, st.item_val.sv_scroll_recharging)
            || borg_spell_fail(st, RECHARGING, param(Param::item_use_recharge_fail));
        let by_activation = !by_item && borg_activate_item(st, st.act.recharge);
        if by_item || by_activation {
            /* Message (the item is unchanged by the calls above) */
            let mut note = b"Recharging ".to_vec();
            note.extend_from_slice(&desc(&st.items.items[i as usize]));
            note.extend_from_slice(
                format!(" with current charge of {}", st.items.items[i as usize].pval).as_bytes(),
            );
            borg_note_bytes(st, &note);

            /* Recharge the item */
            borg_keypress(st, letter(i));

            /* borg-reborn-rs (#939): the engine repeats an activation after
             * a failed roll (cmd-core.c:105) and flushes the key queued
             * for the prompt; the prompt is answered from here. Only an
             * activation repeats, so only it keeps an answer. */
            if by_activation {
                crate::borg_io::borg_queue_item(st, letter(i));
            }

            /* Success */
            return true;
        } else {
            /* if we fail once, no need to try again. */
            break;
        }
    }

    /* Nope */
    false
}

#[derive(Clone, Copy)]
struct IdleUse {
    tval: u32,
    sval: fn(&ItemValState) -> i32,
    min_depth: i32,
}

/// The first eligible dungeon level is set independently for each item (#1250).
const IDLE_USE: &[IdleUse] = &[
    IdleUse { tval: TV_SCROLL, sval: |v| v.sv_scroll_holy_chant, min_depth: 1 },
    IdleUse { tval: TV_POTION, sval: |v| v.sv_potion_heroism, min_depth: 1 },
    IdleUse { tval: TV_POTION, sval: |v| v.sv_potion_berserk, min_depth: 1 },
    IdleUse { tval: TV_SCROLL, sval: |v| v.sv_scroll_monster_confusion, min_depth: 1 },
    IdleUse { tval: TV_POTION, sval: |v| v.sv_potion_boldness, min_depth: 1 },
    IdleUse { tval: TV_SCROLL, sval: |v| v.sv_scroll_mapping, min_depth: 1 },
    IdleUse { tval: TV_SCROLL, sval: |v| v.sv_scroll_blessing, min_depth: 1 },
    IdleUse { tval: TV_POTION, sval: |v| v.sv_potion_slime_mold, min_depth: 1 },
    IdleUse { tval: TV_SCROLL, sval: |v| v.sv_scroll_treasure_detection, min_depth: 1 },
];

fn idle_use_slot(
    policy: &[IdleUse],
    pack: &[borg_item],
    values: &ItemValState,
    depth: i32,
    can_read: bool,
) -> Option<usize> {
    policy.iter()
        .filter(|entry| depth >= entry.min_depth && (entry.tval != TV_SCROLL || can_read))
        .filter_map(|entry| {
            let sval = (entry.sval)(values);
            if sval <= 0 {
                return None;
            }
            usize::try_from(borg_slot_in_pack(pack, entry.tval as i32, sval)).ok()
        })
        .min_by_key(|&slot| pack[slot].iqty)
}

fn idle_use_enabled() -> bool {
    param(Param::item_use_idle) != 0
}

// borg-reborn-rs (#1273): shared by the idle Light scroll policy.
pub(crate) fn idle_use_safe(st: &BorgState) -> bool {
    !st.update.monster_in_sight
        && st.borg.tr(BI_ISIMAGE) == 0
        && !st.borg.unseen_mode
        && !st.borg.goal.fleeing
        && !st.borg.goal.leaving
        && st.borg.goal.recalling == 0
}

/// Use one cheap consumable, picking the stack closest to freeing a slot.
pub(crate) fn borg_use_idle(st: &mut BorgState) -> bool {
    if !idle_use_enabled() || !idle_use_safe(st) || engine::player_is_shapechanged() {
        return false;
    }

    let pack = &st.items.items[..usize::from(engine::z_info().pack_size)];
    let Some(slot) = idle_use_slot(IDLE_USE, pack, &st.item_val, st.borg.tr(BI_CDEPTH), can_read_now(st)) else {
        return false;
    };
    let item = &pack[slot];
    let sval = i32::from(item.sval);
    if u32::from(item.tval) == TV_SCROLL {
        borg_read_scroll(st, sval)
    } else {
        borg_quaff_potion(st, sval)
    }
}

// borg-reborn-rs (#451)
#[cfg(test)]
mod tests {
    use super::*;
    use crate::borg_item::blank_item;

    /// #1558: the chains as `borg_recover` and `borg_caution` write them.
    #[test]
    fn consumables_first_orders_the_cure_chains() {
        use UseTag::{Consumable as C, Device as D, Other as O};
        let all = |n: usize| vec![true; n];
        // Off: as written.
        assert_eq!(use_order(&[D, D, D, C], &all(4), false), [0, 1, 2, 3]);
        // Stun: Cure Critical Wounds before the Staff of Curing and both rods.
        assert_eq!(use_order(&[D, D, D, C], &all(4), true), [3, 0, 1, 2]);
        // Blindness (borg_recover): Fast Recovery, Second Sight, CLW, the CLW
        // staff, CSW, CCW, Staff and Rod of Curing: the staff after CCW.
        assert_eq!(use_order(&[C, C, C, D, C, C, D, D], &all(8), true), [0, 1, 2, 4, 5, 3, 6, 7]);
        // Blindness (borg_caution, review of #1569): the Potion of Healing is a
        // consumable too, so both staffs follow it.
        assert_eq!(use_order(&[C, C, C, D, C, C, D, D, C], &all(9), true), [0, 1, 2, 4, 5, 8, 3, 6, 7]);
        // Confusion (borg_caution): the CLW staff after the Potion of Healing.
        assert_eq!(use_order(&[C, C, C, C, D, C, D, O, D], &all(9), true), [0, 1, 2, 3, 5, 4, 6, 7, 8]);
        // Recall (reviews of #1569): rod, activation, spell, scroll: the
        // scroll first; without one, the rod before the activation and spell.
        assert_eq!(use_order(&[D, O, O, C], &all(4), true), [3, 0, 1, 2]);
        // Danger Level 2.1: the Teleportation scroll before the staff; the
        // staff's later retry at a higher fail stays last.
        assert_eq!(use_order(&[O, O, O, O, D, O, C, O, O, O, O, D], &all(12), true),
            [0, 1, 2, 3, 6, 4, 5, 7, 8, 9, 10, 11]);
        // Healing Level 7 (re-review of #1569): staff, Holy Word, Healing,
        // the rods, the potion: the potion takes the staff's place.
        assert_eq!(use_order(&[D, O, O, D, D, C], &all(6), true), [5, 0, 1, 2, 3, 4]);
        // Level 8: Holy Word, rod, Healing, staff, potion, activations.
        assert_eq!(use_order(&[O, D, O, D, C, O, O], &all(7), true), [0, 4, 1, 2, 3, 5, 6]);
        // Level 9: Holy Word, Healing, staff, rod, potion, activations, and the
        // unique's reserve potions (Other: their own gate) last.
        assert_eq!(use_order(&[O, O, D, D, C, O, O], &all(7), true), [0, 1, 4, 2, 3, 5, 6]);
        // Danger Level 3: the scroll before the staff, the phase activation after.
        assert_eq!(use_order(&[O, O, O, O, O, D, C, O], &all(8), true), [0, 1, 2, 3, 4, 6, 5, 7]);
        // Heal damage, the second effect: CSW and CCW before the Rod of
        // Healing, the activation after.
        assert_eq!(use_order(&[D, C, C, O], &all(4), true), [1, 2, 0, 3]);
        // Cuts: CCW takes the CLW staff's place; the rest as written.
        assert_eq!(use_order(&[D, D, D, D, O, O, C], &all(7), true), [6, 0, 1, 2, 3, 4, 5]);
        // Poison (borg_caution): the mushrooms and CCW take the Staff of
        // Curing's place; spells and activations keep their order.
        assert_eq!(use_order(&[O, O, C, O, D, C, C, O, C, O, O, D], &all(12), true),
            [0, 1, 2, 3, 5, 6, 8, 4, 7, 9, 10, 11]);
        // Re-review of #1569: a device that would not fire is no place to take.
        // Level 7 with neither the staff nor a rod usable: as written, so Holy
        // Word and the Healing spell keep their turn before the potion.
        assert_eq!(use_order(&[D, O, O, D, D, C], &[false; 6], true), [0, 1, 2, 3, 4, 5]);
        // Only the plain rod ready: the potion takes its place, after the spells.
        assert_eq!(use_order(&[D, O, O, D, D, C], &[false, false, false, false, true, false], true),
            [0, 1, 2, 3, 5, 4]);
        // Recall without a charged rod: the activation, the spell, the scroll.
        assert_eq!(use_order(&[D, O, O, C], &[false; 4], true), [0, 1, 2, 3]);
        // No consumable in the chain: nothing moves.
        assert_eq!(use_order(&[D, O, D], &all(3), true), [0, 1, 2]);
    }

    /// #1558: the device is the fallback when no consumable acts.
    #[test]
    fn consumables_first_keeps_the_device_fallback() {
        use UseTag::{Consumable as C, Device as D};
        let tried = |acts: [bool; 3]| {
            let kinds = [D, C, C];
            use_order(&kinds, &[true; 3], true).into_iter().find(|&i| acts[i])
        };
        assert_eq!(tried([true, true, false]), Some(1), "a usable consumable is chosen over the staff");
        assert_eq!(tried([true, false, false]), Some(0), "no usable consumable: the staff");
        assert_eq!(tried([false, false, false]), None);
    }

    #[test]
    fn idle_use_starts_at_depth_one_and_picks_the_smallest_usable_stack() {
        let values = ItemValState {
            sv_scroll_holy_chant: 7,
            sv_scroll_mapping: 9,
            sv_potion_heroism: 7,
            ..ItemValState::default()
        };
        let item = |tval, sval, iqty, aware| borg_item {
            tval, sval, iqty, aware, ..blank_item()
        };
        let mut pack = [
            item(TV_POTION as u8, 7, 5, true),
            item(TV_SCROLL as u8, 7, 2, true),
            item(TV_SCROLL as u8, 9, 1, true),
            item(TV_POTION as u8, 7, 1, false),
        ];

        assert_eq!(idle_use_slot(IDLE_USE, &pack, &values, 0, true), None);
        assert_eq!(idle_use_slot(IDLE_USE, &pack, &values, 1, true), Some(2));
        assert_eq!(idle_use_slot(IDLE_USE, &pack, &values, 1, false), Some(0));

        pack[2].iqty = 0;
        assert_eq!(idle_use_slot(IDLE_USE, &pack, &values, 1, true), Some(1));

        pack[3].aware = true;
        assert_eq!(idle_use_slot(IDLE_USE, &pack, &values, 1, true), Some(3));

        let later_heroism = [
            IdleUse { min_depth: 5, ..IDLE_USE[1] },
            IDLE_USE[0],
        ];
        assert_eq!(idle_use_slot(&later_heroism, &pack, &values, 4, true), Some(1));
        assert_eq!(idle_use_slot(&later_heroism, &pack, &values, 5, true), Some(3));
    }

    #[test]
    fn idle_use_skips_visible_monsters_and_urgent_states() {
        let mut st = BorgState::default();
        st.borg.trait_ = vec![0; crate::borg_headers::borg_trait_h::BI_MAX as usize];
        assert!(idle_use_safe(&st));
        st.update.monster_in_sight = true;
        assert!(!idle_use_safe(&st));
        st.update.monster_in_sight = false;
        st.borg.unseen_mode = true;
        assert!(!idle_use_safe(&st));
        st.borg.unseen_mode = false;
        st.borg.goal.fleeing = true;
        assert!(!idle_use_safe(&st));
        st.borg.goal.fleeing = false;
        st.borg.goal.leaving = true;
        assert!(!idle_use_safe(&st));
        st.borg.goal.leaving = false;
        st.borg.goal.recalling = 1;
        assert!(!idle_use_safe(&st));
        st.borg.goal.recalling = 0;
        st.borg.trait_[BI_ISIMAGE as usize] = 1;
        assert!(!idle_use_safe(&st));
    }

    #[test]
    fn eating_from_a_full_pack_in_fox_form_queues_nothing() {
        let mut st = BorgState::default();
        let mut item = blank_item();
        item.iqty = 1;
        st.items.items = vec![item; 23];

        let food = &mut st.items.items[2];
        food.iqty = 6;
        food.tval = TV_FOOD as u8;
        food.sval = 1;
        food.aware = true;

        let juice = &mut st.items.items[22];
        juice.iqty = 4;
        juice.tval = TV_POTION as u8;
        juice.sval = 1;
        juice.aware = true;

        assert!(!eat_in_current_shape(&mut st, TV_FOOD as i32, 1, true));
        assert!(st.io.queued_keys().is_empty());

        st.items.items[2].tval = TV_MUSHROOM as u8;
        assert!(!eat_in_current_shape(&mut st, TV_MUSHROOM as i32, 1, true));
        assert!(st.io.queued_keys().is_empty());
    }

    /// #1369, ranked since #1564 by the nourishment eaten before the slot frees
    /// (all uses but the last), then by uses: Biscuits 10, a Ration 30, Remove
    /// Hunger 35 (read Hungry).
    #[test]
    fn neutral_food_ranks_stacks_by_nutrition_before_the_last_use() {
        let food = |kind, iqty| borg_item {
            kind,
            iqty,
            tval: TV_FOOD as u8,
            aware: true,
            ..crate::borg_item::blank_item()
        };
        let mut pack = [
            food(0, 4),
            food(1, 1),
            borg_item { tval: TV_SCROLL as u8, sval: 7, ..food(2, 1) },
            food(3, 1),
            borg_item { aware: false, ..food(0, 1) },
            food(0, 0),
        ];
        let nourish = EF_NOURISH as u16;
        let effects = |kind| match kind {
            0 => vec![(nourish, 0, 10), (EF_CRUNCH as u16, 0, 0)], // Biscuit
            1 => vec![(nourish, 0, 30)], // Ration
            2 => vec![(nourish, 3, 50)], // Remove Hunger
            3 => vec![(nourish, 0, 3), (crate::headers::list_effects_h::EF_TIMED_INC as u16, 0, 1)],
            _ => unreachable!(),
        };

        assert_eq!(neutral_food_slot(&pack, Some(7), true, effects), Some(1));
        assert_eq!(neutral_food_slot(&pack, Some(7), false, effects), Some(2));
        assert_eq!(neutral_food_slot(&pack, None, false, effects), None);
        pack[1].iqty = 2;
        assert_eq!(neutral_food_slot(&pack, Some(7), true, effects), Some(2), "one scroll: 0 before its last use");
        // Two Rations and four Biscuits both free after 30; the Rations in two uses.
        assert_eq!(neutral_food_slot(&pack, None, true, effects), Some(1));
        pack[2].iqty = 0;
        assert_eq!(neutral_food_slot(&pack, Some(7), true, effects), Some(1), "an empty stack is skipped");
        pack[2].iqty = 1;
        pack[0].iqty = 3;
        pack[1].iqty = 3;
        // Three Biscuits free after 20, three Rations after 60, one scroll at once.
        assert_eq!(neutral_food_slot(&pack, Some(7), true, effects), Some(2));
        assert_eq!(neutral_food_slot(&pack, None, true, effects), Some(0));
        pack[4].aware = true;
        assert_eq!(neutral_food_slot(&pack, None, true, effects), Some(4), "a known single Biscuit frees at once");
    }

    /// #1564 (owner, 2026-11-29: "do not use remove hunger if we have a food that
    /// we can eat freeing a slot earlier"): each use is taken at Hungry, so the
    /// slot frees after the nourishment of all its uses but the last.
    /// The watched Blackguard (Borg261129211603) carried five Remove Hunger
    /// scrolls (35 each, 175) beside four Handfuls of Dried Fruits (15 each, 60,
    /// object.txt): the fruit is eaten first, the scrolls after it. A food stack
    /// with more nourishment than the scrolls (ten Rations, 300) keeps its slot
    /// longer, so the scrolls go first; unreadable, the food is eaten.
    #[test]
    fn remove_hunger_waits_for_food_that_frees_its_slot_earlier() {
        let item = |kind, tval: u32, sval, iqty| borg_item {
            kind,
            iqty,
            tval: tval as u8,
            sval,
            aware: true,
            ..crate::borg_item::blank_item()
        };
        let nourish = EF_NOURISH as u16;
        let effects = |kind| match kind {
            0 => vec![(nourish, 3, 50)], // Remove Hunger
            1 => vec![(nourish, 0, 15)], // Handful of Dried Fruits
            2 => vec![(nourish, 0, 30)], // Ration of Food
            _ => unreachable!(),
        };
        let mut pack = [item(0, TV_SCROLL, 7, 5), item(1, TV_FOOD, 1, 4)];
        assert_eq!(neutral_food_slot(&pack, Some(7), true, effects), Some(1), "the fruit frees its slot first");
        pack[1] = item(2, TV_FOOD, 2, 10);
        assert_eq!(neutral_food_slot(&pack, Some(7), true, effects), Some(0), "ten rations outlast five scrolls");
        assert_eq!(neutral_food_slot(&pack, None, true, effects), Some(1), "unreadable: the food");
        // Re-review of 136956df, P2: four Honey-cakes (INC_TO 60: 45 each read
        // Hungry, 180 in all) against five scrolls (175). The fourth cake frees
        // its slot after 135, the fifth scroll after 140: the cakes go first.
        let effects = |kind| match kind {
            0 => vec![(nourish, 3, 50)],
            3 => vec![(nourish, 3, 60)], // Honey-cake
            k => effects(k),
        };
        let pack = [item(0, TV_SCROLL, 7, 5), item(3, TV_FOOD, 3, 4)];
        assert_eq!(neutral_food_slot(&pack, Some(7), true, effects), Some(1), "the cakes free their slot first");
    }
}

#[cfg(test)]
mod restore_experience_tests {
    use super::restore_experience_with;

    /// #1508 (review of #1519): a ready rod keeps the potion; a charging rod
    /// (`borg_zap_rod` declines a rod with no charge) lets the potion go; with
    /// the switch off the rod is never tried.
    #[test]
    fn a_ready_rod_keeps_the_potion_and_a_charging_rod_allows_it() {
        let run = |rod: bool, ready: bool, potion: bool| {
            let mut calls: Vec<&str> = Vec::new();
            let used = restore_experience_with(
                rod,
                |c: &mut Vec<&str>| { c.push("zap"); ready },
                |c: &mut Vec<&str>| { c.push("quaff"); potion },
                &mut calls,
            );
            (used, calls)
        };
        assert_eq!(run(true, true, true), (true, vec!["zap"]), "a ready rod: the potion is kept");
        assert_eq!(run(true, false, true), (true, vec!["zap", "quaff"]), "a charging rod: the potion");
        assert_eq!(run(false, true, true), (true, vec!["quaff"]), "switch off: the potion, as before");
        assert_eq!(run(true, false, false), (false, vec!["zap", "quaff"]), "neither");
    }
}
