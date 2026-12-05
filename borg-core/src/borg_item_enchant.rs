//! Port of `borg-item-enchant.c`: enchant weapons and armor.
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
//! `borg_enchant_to_h` and `borg_enchant_to_d` are copies of each other in
//! C (bonus, traits and scroll differ); here they are one function,
//! `enchant_weapon`, with the same tests in the same order.

use crate::borg_io::borg_keypress;
use crate::borg_item::{inven_wield, quiver_end, quiver_start};
use crate::borg_item_decurse::{borg_decurse_any, borg_decurse_armour, borg_decurse_weapon};
use crate::borg_item_use::{borg_activate_item, borg_read_scroll};
use crate::borg_magic::{borg_spell_fail, borg_spell_okay_fail};
use crate::engine;
use crate::borg_headers::borg_h::BORG_ENCHANT_LIMIT;
use crate::borg_headers::borg_item_h::borg_item;
use crate::borg_headers::borg_magic_h::{
    BRAND_AMMUNITION, ENCHANT_ARMOUR, ENCHANT_WEAPON,
};
use crate::borg_headers::borg_trait_h::{
    BI_ABRAND, BI_AENCH_ARM, BI_AENCH_SARM, BI_AENCH_SWEP, BI_AENCH_TOD, BI_AENCH_TOH,
    BI_AMMO_POWER, BI_AMMO_TVAL, BI_CDEPTH, BI_ISBLIND, BI_ISCONFUSED, BI_ISFORGET, BI_NEED_BRAND_WEAPON,
    BI_NEED_ENCHANT_TO_A, BI_NEED_ENCHANT_TO_D, BI_NEED_ENCHANT_TO_H,
};
use crate::headers::list_tvals_h::{
    TV_BOOTS, TV_BOW, TV_CLOAK, TV_CROWN, TV_DIGGING, TV_DRAG_ARMOR, TV_GLOVES, TV_HAFTED,
    TV_HARD_ARMOR, TV_HELM, TV_POLEARM, TV_SCROLL, TV_SHIELD, TV_SOFT_ARMOR, TV_SWORD,
};
use crate::headers::ui_event_h::keycode_t;
use crate::state::BorgState;
// borg-reborn-rs (#680): neutral policy extraction; preserve C order and widths.
use crate::params::{value as param, Param};

/// `all_letters_nohjkl[i]` as a key (a C `char`, sign-extended to
/// `keycode_t`). `i` is never negative here.
fn letter(i: i32) -> keycode_t {
    engine::all_letters_nohjkl(i) as i8 as keycode_t
}

/// A key for a character literal.
fn key(c: u8) -> keycode_t {
    keycode_t::from(c)
}

/// `INVEN_BOW`
fn inven_bow() -> i32 {
    inven_wield() + 1
}

/// `INVEN_BODY`
fn inven_body() -> i32 {
    inven_wield() + 6
}

/// `INVEN_TOTAL`
fn inven_total() -> i32 {
    inven_wield() + 12
}

/// `borg_timer(t)`: the turns since `t`.
fn borg_timer(st: &BorgState, t: i32) -> i32 {
    st.borg.time.now - t
}

/// Is there a pack item (`iqty` set) with one of these tvals? (The
/// `found` scans of `borg_pick_armor` / `borg_pick_weapon`.)
fn pack_has(st: &BorgState, tvals: &[u32]) -> bool {
    let pack = i32::from(engine::z_info().pack_size);
    (0..pack).any(|e| {
        let it = &st.items.items[e as usize];
        it.iqty != 0 && tvals.contains(&u32::from(it.tval))
    })
}

/// The "Skip boring items" test: with an acceptable spell or a
/// "*enchant*" scroll (`star_trait`) an item is done at `limit`, else the
/// plain-scroll target (default 8).
/// `borg_spell_okay_fail` is tested first, as in C (it has no side
/// effects).
/// borg-reborn-rs (#1572, #1579): the spell test (`spell_ok`, C's
/// `borg_spell_okay_fail` of the enchant spell) is asked once by the caller,
/// so the searches ask it once and a test needs no engine.
fn enchanted_with(st: &BorgState, spell_ok: bool, star_trait: u32, a: i32, limit: i32) -> bool {
    if spell_ok || st.borg.tr(star_trait) >= 1 {
        a >= limit
    } else {
        a >= param(Param::enchant_plain_target)
    }
}

/// select the given armor
fn borg_pick_armor(st: &mut BorgState, i: i32) {
    /* Choose from equipment */
    if i >= inven_wield() {
        /* if there is armor in inventory, you have to press */
        /* '/' to get to equipment */
        /* (C tests TV_HELM twice) */
        let found = pack_has(
            st,
            &[
                TV_BOOTS,
                TV_GLOVES,
                TV_CLOAK,
                TV_CROWN,
                TV_HELM,
                TV_SHIELD,
                TV_HELM,
                TV_SOFT_ARMOR,
                TV_HARD_ARMOR,
                TV_DRAG_ARMOR,
            ],
        );
        if found {
            borg_keypress(st, key(b'/'));
        }

        /* Choose that item */
        borg_keypress(st, letter(i - inven_wield()));
    } else {
        /* Choose that item */
        borg_keypress(st, letter(i));
    }
}

/// select the given weapon
fn borg_pick_weapon(st: &mut BorgState, i: i32) {
    /* Choose from equipment */
    if i < inven_wield() {
        borg_keypress(st, letter(i));
    } else {
        /* if there is a weapon in inventory, you have to press */
        /* '/' to get to equipment or '|' to go to quiver */
        let found = pack_has(st, &[TV_BOW, TV_DIGGING, TV_HAFTED, TV_POLEARM, TV_SWORD]);

        if i < quiver_start() {
            if found {
                borg_keypress(st, key(b'/'));
            }

            borg_keypress(st, letter(i - inven_wield()));
        } else {
            /* Quiver Slot */
            if found
                || st.items.items[inven_wield() as usize].iqty != 0
                || st.items.items[inven_bow() as usize].iqty != 0
            {
                borg_keypress(st, key(b'|'));
            }
            borg_keypress(st, (i32::from(b'0') + (i - quiver_start())) as keycode_t);
        }
    }
}

/// borg-reborn-rs (#1579): is there worn armour that `borg_enchant_to_a`
/// would enchant now, if it had the scroll? With `star`, for a *Enchant
/// Armour* (object.txt: `ENCHANT:TOAC`, read first, to `borg_enchant_limit`)
/// as if one were held; without, for a plain Enchant Armour. Like
/// `weapon_enchant_target`, the ability and the reading gates are left out.
pub(crate) fn armour_enchant_target(st: &BorgState, star: bool) -> bool {
    let spell_ok = borg_spell_okay_fail(st, ENCHANT_ARMOUR, param(Param::enchant_spell_fail));
    armour_target_in(st, spell_ok, star, inven_body(), inven_total()) >= 0
}

/// borg-reborn-rs (#1579): `borg_enchant_to_a`'s need gate and search, lifted
/// out unchanged, with the spell test and the armour slots given (no engine in
/// a test). With `held_star` the search reads as with `BI_AENCH_SARM` >= 1 and
/// the gate also passes on the need that would count then
/// (`star_raises_armour_need`).
fn armour_target_in(st: &BorgState, spell_ok: bool, held_star: bool, body: i32, total: i32) -> i32 {
    let mut b_i = -1;
    let mut b_a = 99;
    let raised = spell_ok || held_star;

    let limit = st.cfg(BORG_ENCHANT_LIMIT);

    /* Nothing to enchant */
    if st.borg.tr(BI_NEED_ENCHANT_TO_A) == 0 && !(held_star && star_raises_armour_need(st, body, total, limit)) {
        return -1;
    }

    /* Look for armor that needs enchanting */
    for i in body..total {
        let item = &st.items.items[i as usize];

        /* Skip empty items */
        if item.iqty == 0 {
            continue;
        }

        /* Skip non-identified items */
        if !item.ident {
            continue;
        }

        /* Obtain the bonus */
        let a = i32::from(item.to_a);

        /* Skip "boring" items */
        if enchanted_with(st, raised, BI_AENCH_SARM, a, limit) {
            continue;
        }

        /* Find the least enchanted item */
        if b_i >= 0 && b_a < a {
            continue;
        }

        /* Save the info */
        b_i = i;
        b_a = a;
    }

    b_i
}

/// borg-reborn-rs (#1579): what `BI_NEED_ENCHANT_TO_A` would count with a
/// *Enchant Armour* held (`borg_trait.rs`: worn armour below
/// `borg_enchant_limit`, known, not a cursed non-artifact). The trait itself
/// cannot: the equipment is noticed before the inventory sets
/// `BI_AENCH_SARM` (`borg_notice`), so it stays at the plain target.
fn star_raises_armour_need(st: &BorgState, body: i32, total: i32, limit: i32) -> bool {
    (body..total).any(|i| {
        let item = &st.items.items[i as usize];
        item.iqty != 0 && item.ident && !(item.art_idx == 0 && !item.uncursable && item.cursed)
            && i32::from(item.to_a) < limit
    })
}

/// borg-reborn-rs (#1579): under `town_weapon_enchant_targets`, does the pack
/// hold a scroll of this kind? The read then judges its target as the
/// planner did before buying it (the star scrolls' raised need).
fn holds_scroll(st: &BorgState, sval: i32) -> bool {
    param(Param::town_weapon_enchant_targets) != 0
        && sval >= 0
        && crate::borg_inventory::borg_slot(st, TV_SCROLL as i32, sval) >= 0
}

/// Enchant armor, not including my swap armour
/// borg-reborn-rs (#1579): the target is `armour_target_in`'s, the ability
/// tested first (C tests it after the need gate; neither has side effects).
fn borg_enchant_to_a(st: &mut BorgState) -> bool {
    /* Need "enchantment" ability */
    if st.borg.tr(BI_AENCH_ARM) == 0 && st.borg.tr(BI_AENCH_SARM) == 0 {
        return false;
    }

    let spell_ok = borg_spell_okay_fail(st, ENCHANT_ARMOUR, param(Param::enchant_spell_fail));
    let held_star = holds_scroll(st, st.item_val.sv_scroll_star_enchant_armor);
    let b_i = armour_target_in(st, spell_ok, held_star, inven_body(), inven_total());

    /* Nothing */
    if b_i < 0 {
        return false;
    }

    /* Enchant it */
    let sv_star = st.item_val.sv_scroll_star_enchant_armor;
    let sv_plain = st.item_val.sv_scroll_enchant_armor;
    if borg_read_scroll(st, sv_star)
        || borg_read_scroll(st, sv_plain)
        || borg_spell_fail(st, ENCHANT_ARMOUR, param(Param::enchant_spell_fail))
    {
        borg_pick_armor(st, b_i);

        /* Success */
        return true;
    }

    /* Nothing to do */
    false
}

/// Which weapon bonus `enchant_weapon` works on.
#[derive(Clone, Copy)]
enum Bonus {
    /// `borg_enchant_to_h`
    ToHit,
    /// `borg_enchant_to_d`
    ToDam,
}

impl Bonus {
    fn of(self, item: &borg_item) -> i32 {
        match self {
            Bonus::ToHit => i32::from(item.to_h),
            Bonus::ToDam => i32::from(item.to_d),
        }
    }
}

/// borg-reborn-rs (#1572): is there a weapon, launcher, swap weapon or
/// ammo stack that `enchant_weapon` would enchant to hit (`to_hit`) or to
/// dam now, if it had the scroll? The same selection the read uses, without
/// the "enchantment ability" gate and the reading gates (blindness,
/// confusion, the level timer, light), so the town planner buys, keeps and
/// disposes of a plain Enchant Weapon scroll by the rule that reads it.
pub(crate) fn weapon_enchant_target(st: &BorgState, to_hit: bool) -> bool {
    weapon_target(st, if to_hit { Bonus::ToHit } else { Bonus::ToDam }, false) >= 0
}

/// borg-reborn-rs (#1572, review of #1575): is there a target for a
/// *Enchant Weapon* scroll (object.txt: `ENCHANT:TOBOTH`), to hit or to dam?
/// Judged as if one were held, in the pack or not: the read stops at
/// `borg_enchant_limit` instead of the plain-scroll target (`enchanted`),
/// and the need traits it would raise count (`star_raises_need`).
pub(crate) fn star_weapon_enchant_target(st: &BorgState) -> bool {
    weapon_target(st, Bonus::ToHit, true) >= 0 || weapon_target(st, Bonus::ToDam, true) >= 0
}

/// borg-reborn-rs (#1572): the slot `enchant_weapon` enchants, or -1: its
/// "Nothing to enchant" gate and its search, lifted unchanged out of it.
/// `held_star`: as if a *Enchant Weapon* scroll were in the pack.
fn weapon_target(st: &BorgState, bonus: Bonus, held_star: bool) -> i32 {
    let spell_ok = borg_spell_okay_fail(st, ENCHANT_WEAPON, param(Param::enchant_spell_fail));
    weapon_target_in(st, bonus, spell_ok, held_star, inven_wield(), (quiver_start(), quiver_end()))
}

/// borg-reborn-rs (#1572): `weapon_target` with the Enchant Weapon spell
/// test (`enchanted`'s, asked once: nothing in the search changes it) and the
/// slot layout (`INVEN_WIELD`, the quiver's slots) given, so a test needs no
/// engine. With `held_star` the search reads as with `BI_AENCH_SWEP` >= 1,
/// and the gate also passes on what the need traits would count then.
fn weapon_target_in(
    st: &BorgState, bonus: Bonus, spell_ok: bool, held_star: bool, wield: i32, quiver: (i32, i32),
) -> i32 {
    let bow = wield + 1;
    let mut b_i = -1;
    let mut b_a = 99;
    // borg-reborn-rs (#1572): a held *Enchant Weapon* raises the target as
    // an acceptable spell does (`enchanted`).
    let raised = spell_ok || held_star;

    let (need, swap_needs) = match bonus {
        Bonus::ToHit => (BI_NEED_ENCHANT_TO_H, st.trait_swap.enchant_weapon_swap_to_h),
        Bonus::ToDam => (BI_NEED_ENCHANT_TO_D, st.trait_swap.enchant_weapon_swap_to_d),
    };

    let limit = st.cfg(BORG_ENCHANT_LIMIT);

    /* Nothing to enchant */
    if st.borg.tr(need) == 0 && swap_needs == 0
        && !(held_star && star_raises_need(st, bonus, wield, limit))
    {
        return -1;
    }

    /* Look for a weapon that needs enchanting */
    for i in wield..=bow {
        let item = &st.items.items[i as usize];

        /* Skip empty items */
        if item.iqty == 0 {
            continue;
        }

        /* Skip non-identified items */
        if !item.ident {
            continue;
        }

        /* Skip my swap digger */
        if u32::from(item.tval) == TV_DIGGING {
            continue;
        }

        /* Obtain the bonus */
        let a = bonus.of(item);

        /* Skip "boring" items */
        if enchanted_with(st, raised, BI_AENCH_SWEP, a, limit) {
            continue;
        }

        /* Most classes store the enchants until they get a 3x shooter
         * (like a long bow); skip a plain x2 shooter (see the C comment). */
        if i == bow /* bow */
            && st.borg.tr(BI_AMMO_POWER) < param(Param::enchant_min_shooter_power) /* 3x shooter */
            && (item.art_idx == 0 && item.ego_idx == 0)
        /* Not artifact or ego */
        {
            continue;
        }

        /* Find the least enchanted item */
        if b_i >= 0 && b_a < a {
            continue;
        }

        /* Save the info */
        b_i = i;
        b_a = a;
    }
    let weapon_swap = st.trait_swap.weapon_swap;
    if weapon_swap != 0 {
        let mut skip = false;
        let item = &st.items.items[(weapon_swap - 1) as usize];

        /* Skip my swap digger and anything unid'd */
        if item.ident && u32::from(item.tval) != TV_DIGGING {
            /* Obtain the bonus */
            let s_a = bonus.of(item);

            /* Skip items that are already enchanted */
            if enchanted_with(st, raised, BI_AENCH_SWEP, s_a, limit) {
                skip = true;
            }

            /* Find the least enchanted item */
            if b_a > s_a && !skip {
                /* Save the info */
                b_i = weapon_swap - 1;
                b_a = s_a;
            }
        }
    }
    /* Nothing, check ammo */
    if b_i < 0 {
        /* look through inventory for ammo */
        for i in quiver.0..quiver.1 {
            /* Only enchant ammo if we have a good shooter,
             * otherwise, store the enchants in the home.
             * (borg_enchant_to_d tests BI_AMMO_POWER < 3 a second time:
             * no effect.) */
            let launcher = &st.items.items[bow as usize];
            if st.borg.tr(BI_AMMO_POWER) < param(Param::enchant_min_shooter_power) || (launcher.art_idx == 0 && launcher.ego_idx == 0) {
                continue;
            }

            let item = &st.items.items[i as usize];

            /* Only enchant if qty >= 5 */
            if i32::from(item.iqty) < param(Param::enchant_ammo_min_quantity) {
                continue;
            }

            /* Skip non-identified items  */
            if !item.ident {
                continue;
            }

            /* Make sure it is the right type if missile */
            if i32::from(item.tval) != st.borg.tr(BI_AMMO_TVAL) {
                continue;
            }

            /* Obtain the bonus  */
            let a = bonus.of(item);

            /* Skip items that are already enchanted */
            if enchanted_with(st, raised, BI_AENCH_SWEP, a, param(Param::enchant_ammo_target)) {
                continue;
            }

            /* Find the least enchanted item */
            if b_i >= 0 && b_a < a {
                continue;
            }

            /* Save the info  */
            b_i = i;
            b_a = a;
        }
    }

    b_i
}

/// borg-reborn-rs (#1572, review of #1575): what `BI_NEED_ENCHANT_TO_*` and
/// the swap's need would count once a *Enchant Weapon* is held
/// (`borg_trait.rs`'s "Count needed enchantment": the wielded weapon and the
/// launcher below `borg_enchant_limit`, known, not a cursed non-artifact, not
/// a plain launcher below x3; `borg_trait_swap.rs`: the swap weapon below 10,
/// not a digger). The ammo need does not depend on the scroll.
/// borg-reborn-rs (#1579): read whether or not a copy is held: the traits
/// never count it, since the equipment is noticed before the inventory sets
/// `BI_AENCH_SWEP` (`borg_notice`).
fn star_raises_need(st: &BorgState, bonus: Bonus, wield: i32, limit: i32) -> bool {
    let bow = wield + 1;
    let gear = (wield..=bow).any(|i| {
        let item = &st.items.items[i as usize];
        item.iqty != 0 && item.ident
            && !(item.art_idx == 0 && !item.uncursable && item.cursed)
            && !(i == bow && st.borg.tr(BI_AMMO_POWER) < 3 && item.art_idx == 0 && item.ego_idx == 0)
            && bonus.of(item) < limit
    });
    let swap = st.trait_swap.weapon_swap;
    gear || (swap != 0 && {
        let item = &st.items.items[(swap - 1) as usize];
        u32::from(item.tval) != TV_DIGGING && bonus.of(item) < 10
    })
}

/// `borg_enchant_to_h` / `borg_enchant_to_d`: enchant weapons to hit or
/// to dam (the swap weapon and, failing that, the ammo too).
/// borg-reborn-rs (#1572): the target is `weapon_target`'s; C tests the
/// ability between its need gate and its search, all three without side
/// effects, so the order is immaterial.
fn enchant_weapon(st: &mut BorgState, bonus: Bonus) -> bool {
    let (ability, sv_scroll) = match bonus {
        Bonus::ToHit => (BI_AENCH_TOH, st.item_val.sv_scroll_enchant_weapon_to_hit),
        Bonus::ToDam => (BI_AENCH_TOD, st.item_val.sv_scroll_enchant_weapon_to_dam),
    };

    /* Need "enchantment" ability */
    if st.borg.tr(ability) == 0 && st.borg.tr(BI_AENCH_SWEP) == 0 {
        return false;
    }

    // borg-reborn-rs (#1579): a held *Enchant Weapon* is read on the target
    // the planner bought it for.
    let held_star = holds_scroll(st, st.item_val.sv_scroll_star_enchant_weapon);
    let b_i = weapon_target(st, bonus, held_star);

    /* Nothing */
    if b_i < 0 {
        return false;
    }

    /* Enchant it */
    let sv_star = st.item_val.sv_scroll_star_enchant_weapon;
    if borg_read_scroll(st, sv_star)
        || borg_read_scroll(st, sv_scroll)
        || borg_spell_fail(st, ENCHANT_WEAPON, param(Param::enchant_spell_fail))
    {
        borg_pick_weapon(st, b_i);

        /* Success */
        return true;
    }

    /* Nothing to do */
    false
}

/// Brand Bolts
fn borg_brand_weapon(st: &mut BorgState) -> bool {
    let mut b_i = -1;
    let mut b_a = 0;

    /* Nothing to brand */
    if st.borg.tr(BI_NEED_BRAND_WEAPON) == 0 {
        return false;
    }

    /* Need "brand" ability */
    if st.borg.tr(BI_ABRAND) == 0 {
        return false;
    }

    /* look through inventory for ammo */
    for i in quiver_start()..quiver_end() {
        let item = &st.items.items[i as usize];

        /* Only enchant if qty >= 20 */
        if i32::from(item.iqty) < param(Param::enchant_brand_min_quantity) {
            continue;
        }

        /* Skip non-identified items  */
        if !item.ident {
            continue;
        }

        /* Make sure it is the right type if missile */
        if i32::from(item.tval) != st.borg.tr(BI_AMMO_TVAL) {
            continue;
        }

        /* Obtain the bonus  */
        let a = i32::from(item.to_h);

        /* Skip branded items */
        if item.ego_idx != 0 {
            continue;
        }

        /* Find the most enchanted item */
        if b_i >= 0 && b_a > a {
            continue;
        }

        /* Save the info  */
        b_i = i;
        b_a = a;
    }

    /* Nothing to Brand */
    if b_i == -1 {
        return false;
    }

    /* Enchant it */
    let act = st.act.firebrand;
    if borg_activate_item(st, act) || borg_spell_fail(st, BRAND_AMMUNITION, param(Param::enchant_brand_spell_fail)) {
        borg_pick_weapon(st, b_i);

        /* Success */
        return true;
    }

    /* Nothing to do */
    false
}

/// borg-reborn-rs (#1151, review of #1155): whether town enchanting would
/// read a scroll now: `borg_enchanting`'s gates in town (not blind or
/// confused, its town timer not run out) and `borg_read_scroll`'s (light,
/// not amnesiac). The town plan waives a Remove Curse scroll's weight only
/// then; the plan record keeps it (`spells` bit 1, schema 20).
pub(crate) fn reads_scroll_in_town(st: &BorgState) -> bool {
    let level = st.borg.time.level;
    st.borg.tr(BI_ISBLIND) == 0 && st.borg.tr(BI_ISCONFUSED) == 0 && st.borg.tr(BI_ISFORGET) == 0
        && !(st.borg.tr(BI_CDEPTH) == 0 && borg_timer(st, level) > param(Param::enchant_town_max_turns))
        && !engine::no_light()
}

/// Enchant things
pub fn borg_enchanting(st: &mut BorgState) -> bool {
    /* Forbid blind/confused */
    if st.borg.tr(BI_ISBLIND) != 0 || st.borg.tr(BI_ISCONFUSED) != 0 {
        return false;
    }

    /* Forbid if been sitting on level forever */
    /*    Just come back and finish the job later */
    let level = st.borg.time.level;
    if (borg_timer(st, level) > param(Param::enchant_dungeon_max_turns) && st.borg.tr(BI_CDEPTH) >= 1)
        || (borg_timer(st, level) > param(Param::enchant_town_max_turns) && st.borg.tr(BI_CDEPTH) == 0)
    {
        return false;
    }

    /* Remove Curses */
    if borg_decurse_armour(st) {
        return true;
    }
    if borg_decurse_weapon(st) {
        return true;
    }
    if borg_decurse_any(st) {
        return true;
    }

    /* Only in town */
    if st.borg.tr(BI_CDEPTH) != 0 {
        return false;
    }

    /* Enchant things */
    if borg_brand_weapon(st) {
        return true;
    }
    if enchant_weapon(st, Bonus::ToHit) {
        return true;
    }
    if enchant_weapon(st, Bonus::ToDam) {
        return true;
    }
    if borg_enchant_to_a(st) {
        return true;
    }

    /* Nope */
    false
}

#[cfg(test)]
mod tests {
    //! borg-reborn-rs (#1572): the weapon-enchant target, without the engine
    //! (an explicit slot layout, no spells, the compiled parameter defaults).
    use super::{armour_target_in, weapon_target_in, Bonus};
    use crate::borg_headers::borg_trait_h::{
        BI_AENCH_SARM, BI_AENCH_SWEP, BI_AMMO_POWER, BI_AMMO_TVAL, BI_MAX, BI_NEED_ENCHANT_TO_A,
        BI_NEED_ENCHANT_TO_D, BI_NEED_ENCHANT_TO_H,
    };
    use crate::borg_init::BORG_SETTINGS;
    use crate::borg_item::blank_item;
    use crate::headers::list_tvals_h::{TV_ARROW, TV_BOW, TV_SHIELD, TV_SOFT_ARMOR, TV_SWORD};
    use crate::state::BorgState;

    const WIELD: i32 = 23;
    const BOW: usize = WIELD as usize + 1;
    const QUIVER: (i32, i32) = (WIELD + 12, WIELD + 12 + 5);

    fn state() -> BorgState {
        let mut st = BorgState::default();
        st.core.cfg = BORG_SETTINGS.iter().map(|s| s.default_value).collect();
        st.borg.trait_ = vec![0; BI_MAX as usize];
        st.items.items = vec![blank_item(); QUIVER.1 as usize];
        st
    }

    fn set(st: &mut BorgState, slot: usize, tval: u32, to_h: i16, to_d: i16) {
        let it = &mut st.items.items[slot];
        (it.tval, it.iqty, it.ident, it.to_h, it.to_d) = (tval as u8, 1, true, to_h, to_d);
    }

    /// The need traits as borg_trait.rs computes them for a wielded weapon
    /// and a launcher, without a spell or *Enchant Weapon* (target 8).
    fn notice(st: &mut BorgState) {
        let (mut h, mut d) = (0, 0);
        for slot in [WIELD as usize, BOW] {
            let it = &st.items.items[slot];
            if it.iqty == 0 { continue; }
            h += (8 - i32::from(it.to_h)).max(0);
            d += (8 - i32::from(it.to_d)).max(0);
        }
        st.borg.trait_[BI_NEED_ENCHANT_TO_H as usize] = h;
        st.borg.trait_[BI_NEED_ENCHANT_TO_D as usize] = d;
    }

    fn targets(st: &BorgState) -> (i32, i32) {
        targets_with(st, false)
    }

    /// With `held_star`: as if a *Enchant Weapon* were held.
    fn targets_with(st: &BorgState, held_star: bool) -> (i32, i32) {
        (
            weapon_target_in(st, Bonus::ToHit, false, held_star, WIELD, QUIVER),
            weapon_target_in(st, Bonus::ToDam, false, held_star, WIELD, QUIVER),
        )
    }

    /// Borg261129235441 (the issue): a rapier at (+8,+17) and an ego long
    /// bow at (+15,+9), x3: nothing to read either scroll on.
    #[test]
    fn the_recorded_mage_kit_has_no_target() {
        let mut st = state();
        st.borg.trait_[BI_AMMO_POWER as usize] = 3;
        set(&mut st, WIELD as usize, TV_SWORD, 8, 17);
        set(&mut st, BOW, TV_BOW, 15, 9);
        st.items.items[BOW].ego_idx = 1;
        notice(&mut st);
        assert_eq!(targets(&st), (-1, -1));
    }

    /// One bonus below the target: only its scroll has a target, and the
    /// read that brings it to the target releases the rest.
    #[test]
    fn each_bonus_has_its_own_target_until_it_is_reached() {
        let mut st = state();
        set(&mut st, WIELD as usize, TV_SWORD, 5, 10);
        notice(&mut st);
        assert_eq!(targets(&st), (WIELD, -1), "to-hit below 8, to-dam above");

        set(&mut st, WIELD as usize, TV_SWORD, 10, 3);
        notice(&mut st);
        assert_eq!(targets(&st), (-1, WIELD), "to-dam below 8, to-hit above");

        set(&mut st, WIELD as usize, TV_SWORD, 10, 8);
        notice(&mut st);
        assert_eq!(targets(&st), (-1, -1), "the last read took to-dam to 8");
    }

    /// A plain x2 launcher stores its enchants (the C rule), and a need
    /// trait raised by something the search does not take (armour, or an
    /// unidentified weapon) is not a target.
    #[test]
    fn a_plain_x2_launcher_or_an_unknown_weapon_is_not_a_target() {
        let mut st = state();
        st.borg.trait_[BI_AMMO_POWER as usize] = 2;
        set(&mut st, BOW, TV_BOW, 0, 0);
        st.borg.trait_[BI_NEED_ENCHANT_TO_H as usize] = 8;
        st.borg.trait_[BI_NEED_ENCHANT_TO_D as usize] = 8;
        assert_eq!(targets(&st), (-1, -1), "x2 launcher, neither ego nor artifact");

        set(&mut st, WIELD as usize, TV_SWORD, 0, 0);
        st.items.items[WIELD as usize].ident = false;
        assert_eq!(targets(&st), (-1, -1), "unidentified weapon");
        st.items.items[WIELD as usize].ident = true;
        assert_eq!(targets(&st), (WIELD, WIELD));
    }

    /// Ammo is a target only behind a good ego launcher, in a stack of at
    /// least five of the launcher's kind (and only when a need trait asks:
    /// borg_trait.rs counts ammo above CL35).
    #[test]
    fn ammo_is_a_target_behind_a_good_launcher_only() {
        let mut st = state();
        st.borg.trait_[BI_AMMO_POWER as usize] = 3;
        st.borg.trait_[BI_AMMO_TVAL as usize] = TV_ARROW as i32;
        set(&mut st, BOW, TV_BOW, 10, 10);
        set(&mut st, QUIVER.0 as usize, TV_ARROW, 2, 2);
        st.items.items[QUIVER.0 as usize].iqty = 20;
        assert_eq!(targets(&st), (-1, -1), "no need trait (CL35 or below)");

        st.borg.trait_[BI_NEED_ENCHANT_TO_H as usize] = 8;
        assert_eq!(targets(&st).0, -1, "a plain launcher stores the enchants");
        st.items.items[BOW].ego_idx = 1;
        assert_eq!(targets(&st), (QUIVER.0, -1), "an ego launcher: to-hit only, as asked");
        st.items.items[QUIVER.0 as usize].iqty = 4;
        assert_eq!(targets(&st).0, -1, "fewer than five");
    }

    /// Review of #1575, finding 1: a swap weapon below the target is a target
    /// although the wielded weapon and the launcher are not.
    #[test]
    fn a_swap_weapon_alone_is_a_target() {
        let mut st = state();
        st.borg.trait_[BI_AMMO_POWER as usize] = 3;
        set(&mut st, WIELD as usize, TV_SWORD, 8, 9);
        set(&mut st, BOW, TV_BOW, 9, 8);
        notice(&mut st);
        set(&mut st, 3, TV_SWORD, 5, 8);
        st.trait_swap.weapon_swap = 4;
        st.trait_swap.enchant_weapon_swap_to_h = 3;
        assert_eq!(targets(&st), (3, -1), "to-hit from the swap's need, to-dam at 8");
        st.trait_swap.enchant_weapon_swap_to_h = 0;
        st.items.items[3].to_h = 8;
        assert_eq!(targets(&st), (-1, -1));
    }

    /// Review of #1575, finding 2: *Enchant Weapon* is judged at the limit it
    /// grants (`borg_enchant_limit`, 12 by default): a weapon between the
    /// plain-scroll target and the limit is its target and not a plain
    /// scroll's, and with every weapon at the limit it has none (the armour
    /// need of an under-enchanted shield is not a weapon target).
    #[test]
    fn star_enchant_weapon_is_judged_at_the_limit_it_grants() {
        let mut st = state();
        let limit = st.cfg(crate::borg_headers::borg_h::BORG_ENCHANT_LIMIT);
        assert!(limit > 9, "the default limit is above the plain-scroll target");
        set(&mut st, WIELD as usize, TV_SWORD, 9, 9);
        notice(&mut st);
        assert_eq!(targets(&st), (-1, -1), "past the plain-scroll target");
        assert_eq!(targets_with(&st, true), (WIELD, WIELD), "below the limit the star scroll raises");

        let lim = limit as i16;
        set(&mut st, WIELD as usize, TV_SWORD, lim, lim);
        notice(&mut st);
        st.borg.trait_[crate::borg_headers::borg_trait_h::BI_NEED_ENCHANT_TO_A as usize] = 5;
        assert_eq!(targets_with(&st, true), (-1, -1), "every weapon at the limit, a shield below its own");
    }

    /// #1579 (re-review of #1575, finding 1): a *Enchant Weapon* bought for
    /// a +9 weapon keeps its target once it is in the pack. The inventory
    /// notice sets BI_AENCH_SWEP after the equipment notice has left the
    /// need traits at the plain target (0 here), so only the raised need,
    /// read whether held or not, keeps the gate open.
    #[test]
    fn star_enchant_weapon_keeps_its_target_once_held() {
        let mut st = state();
        set(&mut st, WIELD as usize, TV_SWORD, 9, 9);
        notice(&mut st);
        assert_eq!(targets_with(&st, true), (WIELD, WIELD), "a shop or Home copy");
        st.borg.trait_[BI_AENCH_SWEP as usize] = 1;
        assert_eq!(targets_with(&st, true), (WIELD, WIELD), "the carried copy, as the read judges it");
        assert_eq!(targets(&st), (-1, -1), "the plain scrolls' gate is the need traits at 8");
    }

    const BODY: i32 = WIELD + 6;
    const TOTAL: i32 = WIELD + 12;

    fn armour_target(st: &BorgState, held_star: bool) -> i32 {
        armour_target_in(st, false, held_star, BODY, TOTAL)
    }

    /// #1579 (finding 2): armour scrolls follow the armour enchanter's own
    /// target: none when every worn armour is at the plain target (a weapon
    /// target does not count), the least enchanted piece below it, and
    /// *Enchant Armour* up to the limit, before and after it is held.
    #[test]
    fn armour_scrolls_follow_the_armour_target() {
        let mut st = state();
        set(&mut st, WIELD as usize, TV_SWORD, 9, 9);
        set(&mut st, BODY as usize, TV_SOFT_ARMOR, 0, 0);
        st.items.items[BODY as usize].to_a = 8;
        set(&mut st, BODY as usize + 1, TV_SHIELD, 0, 0);
        st.items.items[BODY as usize + 1].to_a = 10;
        notice(&mut st);
        assert_eq!(armour_target(&st, false), -1, "every armour at 8: no plain target");
        assert_eq!(armour_target(&st, true), BODY, "the star scroll reaches the body armour first");
        st.borg.trait_[BI_AENCH_SARM as usize] = 1;
        assert_eq!(armour_target(&st, true), BODY, "and keeps it once held");

        st.borg.trait_[BI_AENCH_SARM as usize] = 0;
        st.items.items[BODY as usize + 1].to_a = 3;
        st.borg.trait_[BI_NEED_ENCHANT_TO_A as usize] = 5;
        assert_eq!(armour_target(&st, false), BODY + 1, "a shield below 8 is the plain target");

        let lim = st.cfg(crate::borg_headers::borg_h::BORG_ENCHANT_LIMIT) as i16;
        for slot in [BODY, BODY + 1] { st.items.items[slot as usize].to_a = lim; }
        st.borg.trait_[BI_NEED_ENCHANT_TO_A as usize] = 0;
        assert_eq!((armour_target(&st, false), armour_target(&st, true)), (-1, -1), "all at the limit");
    }
}
