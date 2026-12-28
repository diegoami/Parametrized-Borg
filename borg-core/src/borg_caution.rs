//! Port of `borg-caution.c`: try to be careful and not die when things are
//! dangerous.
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

// borg-reborn-rs (#219): named caution thresholds; arithmetic/order unchanged.
use crate::borg::{Borg, BorgTime};
use crate::borg_cave::{BorgGrid, AUTO_MAX_X, AUTO_MAX_Y};
use crate::borg_cave_util::{borg_cave_floor_bold, borg_cave_floor_grid};
use crate::borg_danger::borg_danger;
use crate::borg_escape::{
    borg_escape, borg_freedom, borg_surrounded,
};
use crate::borg_fight_defend::borg_defend_with;
use crate::borg_flow_stairs::{
    borg_flow_stair_less, borg_flow_stair_more, borg_prep_leave_level_spells, more_refused,
};
use crate::borg_headers::borg_h::BORG_PLAYS_RISKY;
use crate::borg_headers::borg_magic_h::{
    BERSERK_STRENGTH, BLESS, CURE_POISON, HASTE_SELF, HEALING, HERBAL_CURING, HEROISM, HOLY_WORD, MINOR_HEALING,
    PHASE_DOOR, PORTAL, REMOVE_HUNGER, TELEPORT_LEVEL,
};
use crate::borg_headers::borg_trait_h::{
    BI_ACCW, BI_ACUREPOIS, BI_AESCAPE, BI_AEZHEAL, BI_AFUEL, BI_AHEAL, BI_ALIFE, BI_AMISSILES,
    BI_APHASE, BI_ATELEPORT, BI_ATELEPORTLVL, BI_CDEPTH, BI_CLASS, BI_CLEVEL, BI_CRSFEAR, BI_CURHP,
    BI_CURSP, BI_DAM_RED, BI_ESP, BI_FOOD, BI_FRACT, BI_GOLD, BI_IFIRE, BI_ISAFRAID, BI_ISBLIND, BI_ISCONFUSED,
    BI_ISCUT, BI_ISFIXCON, BI_ISFIXDEX, BI_ISFIXINT, BI_ISFIXSTR, BI_ISFIXWIS, BI_ISHEAVYSTUN,
    BI_ISHUNGRY, BI_ISIMAGE, BI_ISPOISONED, BI_ISSTUN, BI_ISWEAK, BI_KING, BI_LIGHT, BI_MAXCLEVEL,
    BI_MAXDEPTH, BI_MAXHP, BI_MAXSP, BI_RBLIND, BI_RCONF, BI_RECALL, BI_RFEAR, BI_RPOIS, BI_SPEED,
};
use crate::borg_inventory::borg_slot;
use crate::borg_io::{borg_keypress, borg_note, borg_note_bytes, KC_ENTER};
use crate::borg_item_use::{
    borg_activate_failure, borg_activate_item, borg_eat, try_in_order, UseKind::{Consumable, Device, Other}, borg_eat_food_any, borg_try_planned_hunger_spells,
    borg_equips_staff_fail, borg_quaff_crit, borg_quaff_potion, borg_read_scroll, borg_use_staff, borg_use_staff_fail, borg_zap_rod,
};
use crate::borg_item_val::borg_lookup_kind;
use crate::borg_item_wear::borg_backup_swap;
use crate::borg_light::{borg_maintain_light, BorgNeed};
use crate::borg_magic::{borg_heroism_level, borg_spell, borg_spell_fail, borg_spell_legal};
use crate::borg_store_sell::borg_count_sell;
use crate::engine;
use crate::headers::list_mon_race_flags_h::{RF_MULTIPLY, RF_NEVER_MOVE, RF_NO_CONF, RF_UNIQUE};
use crate::headers::list_options_h::OPT_birth_force_descend;
use crate::headers::list_player_timed_h::{TMD_ATT_CONF, TMD_OPP_ACID};
use crate::headers::list_terrain_h::{FEAT_CLOSED, FEAT_LAVA, FEAT_LESS, FEAT_MORE, FEAT_NONE, FEAT_RUBBLE};
use crate::headers::list_tvals_h::{TV_MUSHROOM, TV_POTION, TV_ROD, TV_STAFF};
use crate::headers::ui_event_h::keycode_t;
use crate::headers::z_type_h::loc;
use crate::params::{value as p, Param};
use crate::state::BorgState;

const CLASS_WARRIOR: i32 = 0;
const CLASS_MAGE: i32 = 1;
const CLASS_DRUID: i32 = 2;
const CLASS_PRIEST: i32 = 3;
const CLASS_NECROMANCER: i32 = 4;
const CLASS_PALADIN: i32 = 5;

/// `GOAL_FLEE` (borg-flow.h): flee the level.
const GOAL_FLEE: i32 = 7;
const GOAL_BORE: i32 = 6;
use crate::borg_flow_take::GOAL_TAKE;

/// A literal key (`borg_keypress('R')` etc.).
fn key(c: u8) -> keycode_t {
    keycode_t::from(c)
}

/// `I2D(dir)`: the key of a direction.
fn i2d(dir: i32) -> keycode_t {
    (dir + i32::from(b'0')) as keycode_t
}

/// `borg_timer(t)`: game turns since `t`.
fn borg_timer(st: &BorgState, t: BorgTime) -> BorgTime {
    st.borg.time.now.wrapping_sub(t)
}

/// `INVEN_LIGHT` (`z_info->pack_size + 5`, the light slot of `borg_items`).
fn inven_light() -> usize {
    usize::from(engine::z_info().pack_size) + 5
}

/// `borg.trait[BI_CURSP] = v` (the "pretend to have full mana" hacks).
fn set_cursp(st: &mut BorgState, v: i32) {
    st.borg.trait_[BI_CURSP as usize] = v;
}

/// The "am I bouncing between two grids" test of the retreat and back-away
/// scans: healthy, and (x, y) is where the Borg was two steps ago while it
/// was here three steps ago; or the anti-bounce counter is high.
fn bouncing(st: &BorgState, y: i32, x: i32) -> bool {
    let ts = &st.flow.track_step;
    (st.borg.tr(BI_CURHP) >= st.borg.tr(BI_MAXHP) * p(Param::caution_bounce_healthy_tenths) / 10
        && (ts.num > 2 && {
            let n2 = (ts.num - 2) as usize;
            let n3 = (ts.num - 3) as usize;
            ts.y[n2] == y && ts.x[n2] == x && ts.y[n3] == st.borg.c.y && ts.x[n3] == st.borg.c.x
        }))
        || i32::from(st.borg.antibounce_count) >= p(Param::caution_bounce_limit)
}

/// `!borg.trait[BI_ATELEPORT] && !borg.trait[BI_AESCAPE]) || rod_good`: may
/// the Borg use its healing rod (it is kept for when it cannot escape)?
fn rod_ok(st: &BorgState, rod_good: bool) -> bool {
    (st.borg.tr(BI_ATELEPORT) == 0 && st.borg.tr(BI_AESCAPE) == 0) || rod_good
}

/// `borg.goal.leaving = true` with its note, if not leaving yet.
pub(crate) fn start_leaving(st: &mut BorgState, why: &str) {
    if !st.borg.goal.leaving {
        borg_note(st, why);
        st.borg.goal.leaving = true;
    }
}

/// Poison alone is handled by poison triage. This test needs local danger.
fn excessive_danger(danger: i32, hp: i32, pending: i32, multiplier: i32) -> bool {
    danger > (hp - pending).max(0) * multiplier
}

/// `borg.goal.fleeing = true` with its note, if not fleeing yet.
fn start_fleeing(st: &mut BorgState, why: &str) {
    if !st.borg.goal.fleeing {
        borg_note(st, why);
        st.borg.goal.fleeing = true;
    }
}

/// borg-reborn-rs (#1509): the HP an Emergency mushroom heals (object.txt:
/// `HEAL_HP` dice 200).
const EMERGENCY_HEAL: i32 = 200;

/// borg-reborn-rs (#1509, `item_use_emergency_mushroom`): whether the
/// Emergency mushroom is eaten as step one of `borg_heal`: the switch is on,
/// the Borg is not already hallucinating (the mushroom adds `TIMED_INC:IMAGE`
/// for 25+5d5 turns) and the danger is below the HP the Borg can reach: the
/// HP it has plus the 200 it heals, at most its maximum (review of #1519: at
/// 60 of 100 HP, danger 150 is not outlived by a heal that stops at 100).
fn emergency_mushroom_wanted(on: bool, hallucinating: bool, danger: i32, curhp: i32, maxhp: i32) -> bool {
    on && !hallucinating && danger < maxhp.min(curhp + EMERGENCY_HEAL)
}

/// `*_heal = (hp_down * pct / 100)`, at least `min`.
fn heal_amount(hp_down: i32, pct: i32, min: i32) -> i32 {
    let v = hp_down * pct / 100;
    if v < min {
        min
    } else {
        v
    }
}

/// How many stat drains are worth a Life potion against Morgoth
/// (`stats_needing_fix`).
fn stats_needing_fix(st: &BorgState) -> i32 {
    let tr = |i| st.borg.tr(i);
    let mut n = 0;
    for f in [
        BI_ISFIXSTR,
        BI_ISFIXINT,
        BI_ISFIXWIS,
        BI_ISFIXDEX,
        BI_ISFIXCON,
    ] {
        if tr(f) != 0 {
            n += 1;
        }
    }

    // Special cases get a second vote
    let class = tr(BI_CLASS);
    if class == CLASS_MAGE && tr(BI_ISFIXINT) != 0 {
        n += p(Param::caution_caster_stat_vote);
    }
    if class == CLASS_PRIEST && tr(BI_ISFIXWIS) != 0 {
        n += p(Param::caution_priest_stat_vote);
    }
    if class == CLASS_DRUID && tr(BI_ISFIXWIS) != 0 {
        n += p(Param::caution_druid_stat_vote);
    }
    if class == CLASS_NECROMANCER && tr(BI_ISFIXINT) != 0 {
        n += p(Param::caution_necromancer_stat_vote);
    }
    if class == CLASS_WARRIOR && tr(BI_ISFIXCON) != 0 {
        n += p(Param::caution_warrior_stat_vote);
    }
    if tr(BI_MAXHP) <= p(Param::caution_stat_fix_hp_high) && tr(BI_ISFIXCON) != 0 {
        n += p(Param::caution_stat_fix_vote_high);
    }
    if tr(BI_MAXHP) <= p(Param::caution_stat_fix_hp_low) && tr(BI_ISFIXCON) != 0 {
        n += p(Param::caution_stat_fix_vote_low);
    }
    if class == CLASS_PRIEST
        && tr(BI_MAXSP) < p(Param::caution_priest_stat_fix_sp)
        && tr(BI_ISFIXWIS) != 0
    {
        n += p(Param::caution_priest_stat_fix_votes);
    }
    if class == CLASS_MAGE
        && tr(BI_MAXSP) < p(Param::caution_mage_stat_fix_sp)
        && tr(BI_ISFIXINT) != 0
    {
        n += p(Param::caution_mage_stat_fix_votes);
    }
    n
}

/// borg-reborn-rs (#457): the outmatched-healing test, apart from the
/// engine so it can be unit tested. True when the flag is on, the Borg is
/// hurt by at least `min_loss` percent of its maximum HP, and the danger
/// estimate plus any charged poison reaches its current HP.
fn outmatched_heal_applies(
    enabled: i32,
    curhp: i32,
    maxhp: i32,
    danger: i32,
    min_loss: i32,
    pending: i32,
) -> bool {
    enabled != 0
        && maxhp > 0
        && curhp < maxhp
        && (maxhp - curhp) * 100 / maxhp >= min_loss
        && danger + pending >= curhp
}

/// borg-reborn-rs (#457): the last stop before `borg_attack`. Reached only
/// at the end of `borg_caution`, after every escape, stair, retreat and
/// back-away option declined, a hurt Borg whose danger estimate reaches its
/// HP drinks the weakest cure potion it holds (CLW, CSW, CCW) instead of
/// attacking, even if the potion cannot "cover" the danger. The danger
/// estimate is a pessimistic worst case; the potion buys a turn.
/// Off (`caution_heal_when_outmatched` = 0) it does nothing.
fn borg_heal_outmatched(st: &mut BorgState, danger: i32) -> bool {
    if crate::borg_combat_heal::enabled(st) {
        return crate::borg_combat_heal::quaff(st);
    }
    if !outmatched_heal_applies(
        p(Param::caution_heal_when_outmatched),
        st.borg.tr(BI_CURHP),
        st.borg.tr(BI_MAXHP),
        danger,
        p(Param::caution_heal_outmatched_min_loss),
        crate::borg_poison::decision_pending_hp(st),
    ) {
        return false;
    }
    // borg-reborn-rs (#842): no cure in contact with a fast-fragile monster.
    if crate::borg_fast_fragile::heal_banned(st) {
        return false;
    }
    if borg_quaff_potion(st, st.item_val.sv_potion_cure_light)
        || borg_quaff_potion(st, st.item_val.sv_potion_cure_serious)
        || borg_quaff_potion(st, st.item_val.sv_potion_cure_critical)
    {
        borg_note(st, "# Healing (outmatched).");
        return true;
    }
    false
}

/// Whether `caution_blind_true_seeing` lets the Borg drink a Potion of True
/// Seeing to cure blindness. 0 keeps today's play.
fn true_seeing_cures_blind(flag: i32) -> bool {
    flag != 0
}

/// borg-reborn-rs (#1498): a Potion of True Seeing cures blindness
/// (`object.txt`: `effect:CURE:BLIND`), though the Borg used it only as
/// Detect Invisible; a Warrior died blind holding three. Behind
/// `caution_blind_true_seeing` it is the last item of the blind-cure chain of
/// `borg_heal`: `borg_caution` asks it after the stair logic, only in a think
/// where that chain ran (the `caution_blind_cure_chance` roll passed, no
/// extreme-danger Teleportation staff, no ESP Warrior) and used no cure
/// (`blind_cures_dry`). The potion restores no HP, so a staircase the stair
/// logic takes is taken first (review of #1499; that logic needs flags it
/// sets itself, so no copy of it is kept here).
fn borg_true_seeing_cure(st: &mut BorgState) -> bool {
    if !true_seeing_cures_blind(p(Param::caution_blind_true_seeing))
        || st.borg.tr(BI_ISBLIND) == 0
        || st.borg.blind_cures_dry != Some(st.borg.time.now)
    {
        return false;
    }
    if borg_quaff_potion(st, st.item_val.sv_potion_detect_invis) {
        borg_note(st, "# Fixing Blindness (True Seeing).");
        return true;
    }
    false
}

/// borg-reborn-rs (#1712): `caution_blind_rod_curing`.
pub(crate) fn rod_curing_place() -> i32 {
    p(Param::caution_blind_rod_curing)
}

/// borg-reborn-rs (#1712, `caution_blind_rod_curing`): zap the Rod of Curing
/// (CURE:BLIND, CUT, POISONED, STUN, CONFUSED; time 100, object.txt) when the
/// setting puts it at `place` (1: before the potions of the blindness and
/// confusion cures, outside `try_in_order` so `item_use_consumables_first`
/// cannot move the potions ahead of it; 2: after every option) and it would
/// fire. 0: never (today's play). At place 1 the rod takes a potion's place,
/// and a cure potion also heals, so the rod goes first only when the Borg
/// outlasts the next round without that heal (`danger`, against the HP:
/// `borg_blind::rod_survives`; review of #1716, finding 2). Also read by
/// `borg_recover`'s costly blindness and confusion cures.
pub(crate) fn rod_of_curing(st: &mut BorgState, place: i32, danger: i32) -> bool {
    rod_curing_place() == place
        && (place != 1 || crate::borg_blind::rod_survives(crate::borg_blind::rod_danger(st, danger), st.borg.tr(BI_CURHP)))
        && crate::borg_item_use::rod_fires(st, st.item_val.sv_rod_curing)
        && borg_zap_rod(st, st.item_val.sv_rod_curing)
}

/// Try healing.
///
/// This function tries to heal the borg before trying to flee.
/// The ez_heal items (*Heal* and Life) are reserved for Morgoth.
/// In severe emergencies the borg can drink an ez_heal item but that is
/// checked in borg_caution().  He should bail out of the fight before
/// using an ez_heal.
///
/// Divides by `BI_MAXHP` like C (0 panics where C would trap).
fn borg_heal(st: &mut BorgState, danger: i32) -> bool {
    // borg-reborn-rs (#1714, `blind_heal_rounds`): blind, with at most that
    // many rounds of the observed damage left, heal (a cure that also cures
    // the blindness) or escape first.
    if crate::borg_blind::blind_heal(st) {
        return true;
    }
    // borg-reborn-rs (#1714, review of #1716, finding 4): blind, the rest of
    // `borg_heal` (its confusion and blindness cures and its Healing Levels)
    // reads the observed damage, not the fear sum the unseen monsters pin at
    // `danger_maximum`.
    let danger = crate::borg_blind::heal_level_danger(st, danger);
    let allow_fail = p(Param::caution_heal_spell_fail);
    let avoidance = |st: &BorgState| i32::from(st.borg.avoidance);

    let hp_down = st.borg.tr(BI_MAXHP) - st.borg.tr(BI_CURHP);
    let pct_down = (st.borg.tr(BI_MAXHP) - st.borg.tr(BI_CURHP)) * 100 / st.borg.tr(BI_MAXHP);
    let clw_heal = heal_amount(
        hp_down,
        p(Param::caution_clw_estimate_percent),
        p(Param::caution_clw_estimate_min),
    );
    let csw_heal = heal_amount(
        hp_down,
        p(Param::caution_csw_estimate_percent),
        p(Param::caution_csw_estimate_min),
    );
    let ccw_heal = heal_amount(
        hp_down,
        p(Param::caution_ccw_estimate_percent),
        p(Param::caution_ccw_estimate_min),
    );
    // cmw_heal (30%, at least 50) is computed in C but never used.
    let heal_heal = heal_amount(
        hp_down,
        p(Param::caution_heal_estimate_percent),
        p(Param::caution_heal_estimate_min),
    );

    // Quick check for rod success (used later on)
    let mut rod_good = false;
    if borg_slot(st, TV_ROD as i32, st.item_val.sv_rod_healing) != -1 {
        // Reasonable chance of success
        if borg_activate_failure(st, TV_ROD as i32, st.item_val.sv_rod_healing)
            < p(Param::caution_healing_rod_fail)
        {
            rod_good = true;
        }
    }

    // when fighting Morgoth, we want the borg to use Life potion to fix his
    // stats.  So we need to add up the ones that are dropped.
    let stats_needing_fix = stats_needing_fix(st);

    // Heal when confused. This is deadly.
    // This is checked twice, once, here, to see if he is in low danger
    // and again at the end of borg_caution, when all other avenues have
    // failed
    let hold_cure = cure_held_for_attack(st);
    if hold_cure {
        borg_note(st, "# Not fixing Confusion next to an immobile confuser: attacking first (#867)");
    }
    if st.borg.tr(BI_ISCONFUSED) != 0 && !hold_cure {
        if pct_down >= p(Param::caution_confused_heal_loss)
            && danger - heal_heal < st.borg.tr(BI_CURHP)
            && borg_quaff_potion(st, st.item_val.sv_potion_healing)
        {
            borg_note(st, "# Fixing Confusion. Level 1");
            return true;
        }
        if pct_down >= p(Param::caution_confused_star_loss)
            && danger >= st.borg.tr(BI_CURHP) * p(Param::caution_confused_star_danger_multiplier)
            && (borg_quaff_potion(st, st.item_val.sv_potion_star_healing)
                || borg_quaff_potion(st, st.item_val.sv_potion_life))
        {
            borg_note(st, "# Fixing Confusion. Level 1.a");
            return true;
        }
        if danger < st.borg.tr(BI_CURHP) + csw_heal && rod_of_curing(st, 1, danger) {
            borg_note(st, "# Fixing Confusion. Level 2 (Rod of Curing, #1712)");
            return true;
        }
        if danger < st.borg.tr(BI_CURHP) + csw_heal
            // borg-reborn-rs (#1558): the Potion of Healing before the staffs.
            && try_in_order(st, &[
                (Consumable, &|st| borg_eat(st, TV_MUSHROOM as i32, st.item_val.sv_mush_cure_mind)),
                (Consumable, &|st| borg_quaff_potion(st, st.item_val.sv_potion_cure_serious)),
                (Consumable, &|st| borg_quaff_crit(st, false)),
                (Consumable, &|st| confusion_clw_cure() && borg_quaff_potion(st, st.item_val.sv_potion_cure_light)),
                // borg-reborn-rs (#1510): the Staff of Cure Light Wounds takes
                // off the same 20 turns of confusion as the potion.
                (Device(&|st| confusion_clw_cure() && crate::borg_item_use::cure_light_staff_fires(st)), &|st| confusion_clw_cure() && crate::borg_item_use::borg_use_cure_light_staff(st)),
                (Consumable, &|st| borg_quaff_potion(st, st.item_val.sv_potion_healing)),
                (Device(&|st| crate::borg_item_use::staff_fires(st, st.item_val.sv_staff_healing)), &|st| borg_use_staff_fail(st, st.item_val.sv_staff_healing)),
                (Other, &|st| borg_activate_item(st, st.act.cure_confusion)),
                (Device(&|st| crate::borg_item_use::staff_fires(st, st.item_val.sv_staff_curing)), &|st| borg_use_staff_fail(st, st.item_val.sv_staff_curing)),
            ])
        {
            borg_note(st, "# Fixing Confusion. Level 2");
            return true;
        }
        if danger < st.borg.tr(BI_CURHP) + csw_heal && rod_of_curing(st, 2, danger) {
            borg_note(st, "# Fixing Confusion. Level 2 (Rod of Curing, #1712)");
            return true;
        }

        // If my ability to use a teleport staff is really
        // bad, then I should heal up then use the staff.
        // Check for a charged teleport staff
        if borg_equips_staff_fail(st, st.item_val.sv_staff_teleportation) {
            // check my skill, drink a potion
            if borg_activate_failure(st, TV_STAFF as i32, st.item_val.sv_staff_teleportation)
                > p(Param::caution_confused_staff_fail)
                && danger
                    < (avoidance(st) + ccw_heal) * p(Param::caution_confused_cure_danger_tenths)
                        / 10
                && (borg_quaff_crit(st, true)
                    || borg_quaff_potion(st, st.item_val.sv_potion_healing))
            {
                borg_note(st, "# Fixing Confusion. Level 3");
                return true;
            }
            // However, if I am in really big trouble and there is no way
            // I am going to be able to survive another round, take my
            // chances on the staff.
            else if danger > avoidance(st) * p(Param::caution_confused_escape_danger_multiplier) {
                borg_note(st, "# Too scary to fix Confusion. Level 4");
                return false;
            }
        } else {
            // If I do not have a staff to teleport, take the potion
            // and try to fix the confusion
            // borg-reborn-rs (#1712, review of #1716, finding 5): the Rod of
            // Curing first or last, as in Level 2.
            if rod_of_curing(st, 1, danger) {
                borg_note(st, "# Fixing Confusion. Level 5 (Rod of Curing, #1712)");
                return true;
            }
            if borg_quaff_crit(st, true)
                || borg_quaff_potion(st, st.item_val.sv_potion_cure_serious)
                || (confusion_clw_cure() && borg_quaff_potion(st, st.item_val.sv_potion_cure_light))
                || borg_quaff_potion(st, st.item_val.sv_potion_healing)
            {
                borg_note(st, "# Fixing Confusion. Level 5");
                return true;
            }
            if rod_of_curing(st, 2, danger) {
                borg_note(st, "# Fixing Confusion. Level 5 (Rod of Curing, #1712)");
                return true;
            }
        }
    }
    // Heal when blind. This is deadly.
    if st.borg.tr(BI_ISBLIND) != 0 && engine::randint0(100) < p(Param::caution_blind_cure_chance) {
        // if in extreme danger, use teleport then fix the
        // blindness later.
        // Check for a charged teleport staff
        if danger > avoidance(st) * p(Param::caution_blind_escape_danger_tenths) / 10
            && borg_equips_staff_fail(st, st.item_val.sv_staff_teleportation)
        {
            return false;
        }
        if hp_down >= p(Param::caution_blind_heal_loss)
            && borg_quaff_potion(st, st.item_val.sv_potion_healing)
        {
            return true;
        }
        // Warriors with ESP won't need it so quickly
        let esp_warrior = st.borg.tr(BI_CLASS) == CLASS_WARRIOR
            && st.borg.tr(BI_CURHP)
                > st.borg.tr(BI_MAXHP) / p(Param::caution_blind_warrior_hp_divisor)
            && st.borg.tr(BI_ESP) != 0;
        // borg-reborn-rs (#1712, `caution_blind_rod_curing` 1): the Rod of
        // Curing (CURE:BLIND, time 100, object.txt) before the potions.
        if !esp_warrior && rod_of_curing(st, 1, danger) {
            borg_note(st, "# Fixing Blindness (Rod of Curing, #1712).");
            return true;
        }
        // borg-reborn-rs (#1558, review of #1569): the Potion of Healing heals
        // and cures blindness as the Staff of Healing does, so it is a
        // consumable like the others and comes before the staffs.
        if !esp_warrior
            && try_in_order(st, &[
                (Consumable, &|st| borg_eat(st, TV_MUSHROOM as i32, st.item_val.sv_mush_fast_recovery)),
                // borg-reborn-rs (#1509): CURE:BLIND, then telepathy.
                (Consumable, &|st| crate::borg_item_use::borg_eat_second_sight(st)),
                (Consumable, &|st| borg_quaff_potion(st, st.item_val.sv_potion_cure_light)),
                // borg-reborn-rs (#1510): CURE:BLIND, as the potion's.
                (Device(&|st| crate::borg_item_use::cure_light_staff_fires(st)), &|st| crate::borg_item_use::borg_use_cure_light_staff(st)),
                (Consumable, &|st| borg_quaff_potion(st, st.item_val.sv_potion_cure_serious)),
                (Consumable, &|st| borg_quaff_crit(st, true)),
                (Device(&|st| crate::borg_item_use::staff_fires(st, st.item_val.sv_staff_healing)), &|st| borg_use_staff_fail(st, st.item_val.sv_staff_healing)),
                (Device(&|st| crate::borg_item_use::staff_fires(st, st.item_val.sv_staff_curing)), &|st| borg_use_staff_fail(st, st.item_val.sv_staff_curing)),
                (Consumable, &|st| borg_quaff_potion(st, st.item_val.sv_potion_healing)),
            ])
        {
            borg_note(st, "# Fixing Blindness.");
            return true;
        }
        // borg-reborn-rs (#1712, `caution_blind_rod_curing` 2): the rod as
        // the fallback, after every potion and staff.
        if !esp_warrior && rod_of_curing(st, 2, danger) {
            borg_note(st, "# Fixing Blindness (Rod of Curing, #1712).");
            return true;
        }
        // borg-reborn-rs (#1498): the chain ran and had no cure; `borg_caution`
        // asks True Seeing next, after the stair logic.
        if !esp_warrior {
            st.borg.blind_cures_dry = Some(st.borg.time.now);
        }
    }

    // We generally try to conserve ez-heal pots
    if (st.borg.tr(BI_ISBLIND) != 0 || st.borg.tr(BI_ISCONFUSED) != 0)
        && (hp_down >= p(Param::caution_blind_confused_star_loss)
            || (danger > st.borg.tr(BI_CURHP) * p(Param::caution_blind_confused_danger_multiplier)
                && hp_down > p(Param::caution_blind_confused_min_loss)))
        && borg_quaff_potion(st, st.item_val.sv_potion_star_healing)
    {
        borg_note(st, "# Fixing Confusion/Blind.");
        return true;
    }

    // Healing and fighting Morgoth.
    if st.borg.near.unique >= 10
        && st.borg.tr(BI_CURHP) <= p(Param::caution_questor_heal_hp)
        && ((st.borg.tr(BI_CURHP) > p(Param::caution_questor_holy_word_hp) && borg_spell_fail(st, HOLY_WORD, p(Param::caution_questor_holy_word_fail)))
            // Choose Life over *Healing* to fix stats
            || (stats_needing_fix >= p(Param::caution_questor_life_stat_votes) && borg_quaff_potion(st, st.item_val.sv_potion_life))
            // Choose Life over Healing if way down on pts
            || (hp_down > p(Param::caution_questor_life_loss)
                && {
                    let sv = st.item_val.sv_potion_star_healing;
                    let k = borg_lookup_kind(st, TV_POTION as i32, sv);
                    st.borg.has[k as usize]
                } <= 0
                && borg_quaff_potion(st, st.item_val.sv_potion_life))
            || borg_quaff_potion(st, st.item_val.sv_potion_star_healing)
            || borg_quaff_potion(st, st.item_val.sv_potion_healing)
            || borg_activate_item(st, st.act.heal1)
            || borg_activate_item(st, st.act.heal2)
            || borg_activate_item(st, st.act.heal3)
            || (st.borg.tr(BI_CURHP) < p(Param::caution_questor_emergency_holy_hp) && borg_spell_fail(st, HOLY_WORD, p(Param::caution_questor_emergency_holy_fail)))
            || (st.borg.tr(BI_CURHP) > p(Param::caution_questor_safe_holy_hp) && borg_spell_fail(st, HOLY_WORD, p(Param::caution_questor_safe_holy_fail)))
            || borg_spell_fail(st, HEALING, p(Param::caution_questor_healing_fail))
            || borg_quaff_potion(st, st.item_val.sv_potion_life)
            || borg_zap_rod(st, st.item_val.sv_rod_healing))
    {
        borg_note(st, "# Healing in Questor Combat.");
        return true;
    }

    // restore Mana
    // note, blow the staff charges easy because the staff will not last.
    if st.borg.tr(BI_CURSP) < st.borg.tr(BI_MAXSP) / p(Param::caution_magi_sp_divisor)
        && engine::randint0(100) < p(Param::caution_magi_chance)
        && (borg_use_staff_fail(st, st.item_val.sv_staff_the_magi)
            || borg_activate_item(st, st.act.staff_magi))
    {
        borg_note(st, "# Use Magi Staff");
        return true;
    }
    // blowing potions is harder
    // NOTE: must have enough mana to keep up or do a HEAL
    if (st.borg.tr(BI_CURSP) < st.borg.tr(BI_MAXSP) / p(Param::caution_restore_mana_sp_divisor)
        || (st.borg.tr(BI_CURSP) < p(Param::caution_restore_mana_sp) && st.borg.tr(BI_MAXSP) > p(Param::caution_restore_mana_maxsp)))
        // use the potion if battling a unique and not too dangerous
        && (st.borg.near.unique >= 10
            || (st.borg.near.unique != 0 && danger < avoidance(st) * p(Param::caution_restore_mana_danger_multiplier))
            || (st.borg.tr(BI_ATELEPORT) + st.borg.tr(BI_AESCAPE) == 0
                && danger > avoidance(st)))
        && (borg_use_staff_fail(st, st.item_val.sv_staff_the_magi)
            || borg_quaff_potion(st, st.item_val.sv_potion_restore_mana)
            || borg_activate_item(st, st.act.restore_mana)
            || borg_activate_item(st, st.act.staff_magi))
    {
        borg_note(st, "# Restored My Mana");
        return true;
    }

    // if unhurt no healing needed
    if hp_down == 0 {
        return false;
    }

    // #1194: decide wound potions against the monster reply, including
    // during Recall. Known pull exposure can matter even at a safe grid.
    let legacy_wound_potions = if st.borg.near.unique < 10 {
        match crate::borg_combat_heal::quaff_in_combat(st) {
            Some(true) => return true,
            Some(false) => false,
            None => true,
        }
    } else {
        true
    };

    // Don't bother healing if not in danger
    if danger == 0 && st.borg.tr(BI_ISPOISONED) == 0 && st.borg.tr(BI_ISCUT) == 0 {
        return false;
    }

    // Restoring while fighting Morgoth
    if stats_needing_fix >= p(Param::caution_restore_stat_votes)
        && st.borg.near.unique >= 10
        && st.borg.tr(BI_CURHP) > p(Param::caution_restore_stat_hp)
        && (borg_eat(st, TV_MUSHROOM as i32, st.item_val.sv_mush_restoring)
            || borg_activate_item(st, st.act.restore_all))
    {
        borg_note(st, "# Trying to fix stats in combat.");
        return true;
    }

    // No further Healing considerations if fighting Questors
    if st.borg.near.unique >= 10 {
        // No further healing considerations right now
        return false;
    }

    // borg-reborn-rs (#842): no cure in contact with a fast-fragile monster.
    if crate::borg_fast_fragile::heal_banned(st) {
        return false;
    }

    // borg-reborn-rs (#1140, `deal_with_poison`): poisoned and safe, the
    // held Cure Light Wounds is drunk at the line.
    if legacy_wound_potions && crate::borg_poison::late_drink(st, danger) {
        return true;
    }

    // Heal when wounded a percent of the time
    let mut chance = engine::randint0(100);

    // if we are fighting a unique increase the odds of healing
    if st.borg.near.unique != 0 {
        chance += p(Param::caution_heal_unique_chance_bonus);
    }

    // if danger is close to the hp and healing will help, do it
    if danger >= st.borg.tr(BI_CURHP) && danger < st.borg.tr(BI_MAXHP) {
        chance += p(Param::caution_heal_lethal_chance_bonus);
    } else if st.borg.tr(BI_CLASS) != CLASS_PRIEST && st.borg.tr(BI_CLASS) != CLASS_PALADIN {
        chance -= p(Param::caution_heal_nonpriest_chance_penalty);
    }

    // Risky Borgs are less likely to heal in the fight
    if st.cfg(BORG_PLAYS_RISKY) != 0 {
        chance -= p(Param::caution_heal_risky_chance_penalty);
    }

    if ((pct_down <= p(Param::caution_heal_band1_max_loss)
        && chance < p(Param::caution_heal_band1_skip_chance))
        || ((p(Param::caution_heal_band2_min_loss)..=p(Param::caution_heal_band2_max_loss))
            .contains(&pct_down)
            && chance < p(Param::caution_heal_band2_skip_chance))
        || ((p(Param::caution_heal_band3_min_loss)..=p(Param::caution_heal_band3_max_loss))
            .contains(&pct_down)
            && chance < p(Param::caution_heal_band3_skip_chance))
        || ((p(Param::caution_heal_band4_min_loss)..=p(Param::caution_heal_band4_max_loss))
            .contains(&pct_down)
            && chance < p(Param::caution_heal_band4_skip_chance))
        || ((p(Param::caution_heal_band5_min_loss)..=p(Param::caution_heal_band5_max_loss))
            .contains(&pct_down)
            && chance < p(Param::caution_heal_band5_skip_chance))
        || (pct_down >= p(Param::caution_heal_band6_min_loss)
            && chance < p(Param::caution_heal_band6_skip_chance)))
        && (st.borg.tr(BI_ISHEAVYSTUN) == 0
            && st.borg.tr(BI_ISSTUN) == 0
            && st.borg.tr(BI_ISPOISONED) == 0
            && st.borg.tr(BI_ISCUT) == 0)
    {
        return false;
    }

    // Cure light Wounds (20)
    if pct_down >= p(Param::caution_clw_min_loss)
        && (pct_down <= p(Param::caution_clw_max_loss) || st.borg.tr(BI_CLEVEL) < p(Param::caution_clw_max_level))
        && danger < st.borg.tr(BI_CURHP) + clw_heal
        && clw_heal > danger / p(Param::caution_clw_danger_divisor) // No rope-a-doping
        // borg-reborn-rs (#1140, `deal_with_poison`): poisoned and safe, late.
        && !crate::borg_poison::late_drink_holds(st, danger, crate::borg_poison::CLW_HEAL)
        && (borg_spell_fail(st, MINOR_HEALING, allow_fail)
            || (legacy_wound_potions && borg_quaff_potion(st, st.item_val.sv_potion_cure_light))
            || borg_activate_item(st, st.act.cure_light))
    {
        borg_note(st, "# Healing Level 1.");
        return true;
    }
    // Cure Serious Wounds (40)
    if pct_down >= p(Param::caution_csw_min_loss)
        && (pct_down <= p(Param::caution_csw_max_loss) || st.borg.tr(BI_CLEVEL) < p(Param::caution_csw_max_level))
        && danger < st.borg.tr(BI_CURHP) + csw_heal
        && csw_heal > danger / p(Param::caution_csw_danger_divisor) // No rope-a-doping
        // borg-reborn-rs (#1140, `deal_with_poison`): poisoned and safe, late.
        && !crate::borg_poison::late_drink_holds(st, danger, crate::borg_poison::CSW_HEAL)
        && ((legacy_wound_potions && borg_quaff_potion(st, st.item_val.sv_potion_cure_serious))
            || borg_activate_item(st, st.act.cure_serious))
    {
        borg_note(st, "# Healing Level 2.");
        return true;
    }

    // Cure Critical Wounds (60)
    if (p(Param::caution_ccw_min_loss)..=p(Param::caution_ccw_max_loss)).contains(&pct_down)
        && danger < st.borg.tr(BI_CURHP) + ccw_heal
        && ccw_heal > danger / p(Param::caution_ccw_danger_divisor) // No rope-a-doping
        && (borg_activate_item(st, st.act.cure_critical)
            || (legacy_wound_potions && borg_quaff_crit(st, false)))
    {
        borg_note(st, "# Healing Level 3.");
        return true;
    }

    // If in danger try  one more Cure Critical if it will help
    if legacy_wound_potions && danger >= st.borg.tr(BI_CURHP)
        && danger < st.borg.tr(BI_MAXHP)
        && st.borg.tr(BI_CURHP) < p(Param::caution_emergency_ccw_hp)
        && danger < ccw_heal
        && borg_quaff_crit(st, true)
    {
        borg_note(st, "# Healing Level 5.");
        return true;
    }

    // if deep, and low on HP, but in a zero danger spot, drink some CCW to
    // add a few HP before resting
    if legacy_wound_potions && st.borg.tr(BI_CDEPTH) >= p(Param::caution_deep_ccw_depth)
        && danger < p(Param::caution_deep_ccw_danger)
        && pct_down >= p(Param::caution_deep_ccw_loss)
        && borg_quaff_potion(st, st.item_val.sv_potion_cure_critical)
    {
        borg_note(st, "# Healing Level 5B.");
        return true;
    }

    // Generally continue to heal.  But if we are preparing for the end
    // game uniques, then bail out (below, after Level 6) in order to save our
    // heal pots. (unless morgoth is dead)
    // Priests won't need to bail, they have good heal spells.
    let conserve_heal_pots = st.borg.tr(BI_MAXDEPTH) >= p(Param::caution_conserve_heal_depth)
        && st.borg.tr(BI_KING) == 0
        && st.borg.near.unique == 0
        && st.borg.tr(BI_CLASS) != CLASS_PRIEST;
    // borg-reborn-rs (#1558, review of #1569): the Potion of Healing is the
    // Staff of Healing's equal (object.txt: HEAL_HP 300+m35 and the same six
    // cures), so under `item_use_consumables_first` Level 6 drinks it before
    // the staff, when Level 7 could: its loss gate
    // (`caution_heal_potion_min_loss`) and the reserve above. The Rod of
    // Healing (HEAL_HP 500, only CUT and STUN) and the 200-HP Emergency
    // mushroom (#1509) are not its equals and keep their places.
    let potion_before_staff = level6_potion_eligible(crate::borg_item_use::consumables_first(),
        conserve_heal_pots, pct_down, p(Param::caution_heal_potion_min_loss));

    // Heal step one (200hp)
    if pct_down >= p(Param::caution_heal_device_min_loss)
        && danger < st.borg.tr(BI_CURHP) + heal_heal
        && ((rod_ok(st, rod_good) && borg_zap_rod(st, st.item_val.sv_rod_healing))
            || borg_activate_item(st, st.act.cure_full)
            || borg_activate_item(st, st.act.cure_full2)
            || borg_activate_item(st, st.act.cure_nonorlybig)
            || borg_activate_item(st, st.act.heal1)
            || borg_activate_item(st, st.act.heal2)
            || borg_activate_item(st, st.act.heal3)
            // Re-review of #1569: only when the staff would fire too (carried,
            // charged, within its failure limit), so a potion is never spent
            // early in place of the Healing spell that would have acted.
            || (level6_potion_before_staff(potion_before_staff,
                    crate::borg_item_use::device_would_fire(st, TV_STAFF, st.item_val.sv_staff_healing))
                && borg_quaff_potion(st, st.item_val.sv_potion_healing))
            || borg_use_staff_fail(st, st.item_val.sv_staff_healing)
            || borg_spell_fail(st, HEALING, allow_fail)
            // borg-reborn-rs (#1509): a 200-HP mushroom, after the rest.
            || (emergency_mushroom_wanted(
                    crate::borg_item_use::emergency_mushroom_on(),
                    st.borg.tr(BI_ISIMAGE) != 0,
                    danger,
                    st.borg.tr(BI_CURHP),
                    st.borg.tr(BI_MAXHP),
                )
                && borg_eat(st, TV_MUSHROOM as i32, st.item_val.sv_mush_emergency)))
    {
        borg_note(st, "# Healing Level 6.");
        return true;
    }

    // Bail out here to save the heal pots (`conserve_heal_pots`, above).
    if conserve_heal_pots
    {
        // Bail out to save the heal pots for Morgoth
        return false;
    }

    // Heal step two (300hp)
    if pct_down > p(Param::caution_heal_potion_min_loss)
        && danger < st.borg.tr(BI_CURHP) + heal_heal
        // borg-reborn-rs (#1558, re-review of #1569): the Potion of Healing
        // takes the Staff of Healing's place under `item_use_consumables_first`.
        && try_in_order(st, &[
            (Device(&|st| crate::borg_item_use::staff_fires(st, st.item_val.sv_staff_healing)), &|st| borg_use_staff_fail(st, st.item_val.sv_staff_healing)),
            (Other, &|st| st.borg.near.evil_unique && borg_spell_fail(st, HOLY_WORD, allow_fail)),
            (Other, &|st| borg_spell_fail(st, HEALING, allow_fail)),
            (Device(&|st| rod_ok(st, rod_good) && crate::borg_item_use::rod_fires(st, st.item_val.sv_rod_healing)), &|st| rod_ok(st, rod_good) && borg_zap_rod(st, st.item_val.sv_rod_healing)),
            (Device(&|st| crate::borg_item_use::rod_fires(st, st.item_val.sv_rod_healing)), &|st| borg_zap_rod(st, st.item_val.sv_rod_healing)),
            (Consumable, &|st| borg_quaff_potion(st, st.item_val.sv_potion_healing)),
        ])
    {
        borg_note(st, "# Healing Level 7.");
        return true;
    }

    // Healing step three (300hp).
    if pct_down > p(Param::caution_heal_all_min_loss)
        && danger < st.borg.tr(BI_CURHP) + heal_heal
        // borg-reborn-rs (#1558, re-review of #1569): the potion takes the
        // rod's place.
        && try_in_order(st, &[
            (Other, &|st| st.borg.near.evil_unique && borg_spell_fail(st, HOLY_WORD, allow_fail)),
            (Device(&|st| rod_ok(st, rod_good) && crate::borg_item_use::rod_fires(st, st.item_val.sv_rod_healing)), &|st| rod_ok(st, rod_good) && borg_zap_rod(st, st.item_val.sv_rod_healing)),
            (Other, &|st| borg_spell_fail(st, HEALING, allow_fail)),
            (Device(&|st| crate::borg_item_use::staff_fires(st, st.item_val.sv_staff_healing)), &|st| borg_use_staff_fail(st, st.item_val.sv_staff_healing)),
            (Consumable, &|st| borg_quaff_potion(st, st.item_val.sv_potion_healing)),
            (Other, &|st| borg_activate_item(st, st.act.cure_full)),
            (Other, &|st| borg_activate_item(st, st.act.cure_full2)),
            (Other, &|st| borg_activate_item(st, st.act.cure_nonorlybig)),
            (Other, &|st| borg_activate_item(st, st.act.heal1)),
            (Other, &|st| borg_activate_item(st, st.act.heal2)),
            (Other, &|st| borg_activate_item(st, st.act.heal3)),
        ])
    {
        borg_note(st, "# Healing Level 8.");
        return true;
    }

    // Healing.  First use of EZ_Heals
    if pct_down > p(Param::caution_heal_unique_reserve_min_loss)
        && danger < st.borg.tr(BI_CURHP) + heal_heal
        // borg-reborn-rs (#1558, re-review of #1569): the potion takes the
        // staff's place; the unique's reserve potions keep their own gate,
        // last (`Other`).
        && try_in_order(st, &[
            (Other, &|st| st.borg.near.evil_unique && borg_spell_fail(st, HOLY_WORD, allow_fail)),
            (Other, &|st| borg_spell_fail(st, HEALING, allow_fail)),
            (Device(&|st| crate::borg_item_use::staff_fires(st, st.item_val.sv_staff_healing)), &|st| borg_use_staff_fail(st, st.item_val.sv_staff_healing)),
            (Device(&|st| rod_ok(st, rod_good) && crate::borg_item_use::rod_fires(st, st.item_val.sv_rod_healing)), &|st| rod_ok(st, rod_good) && borg_zap_rod(st, st.item_val.sv_rod_healing)),
            (Consumable, &|st| borg_quaff_potion(st, st.item_val.sv_potion_healing)),
            (Other, &|st| borg_activate_item(st, st.act.cure_full)),
            (Other, &|st| borg_activate_item(st, st.act.cure_full2)),
            (Other, &|st| borg_activate_item(st, st.act.cure_nonorlybig)),
            (Other, &|st| borg_activate_item(st, st.act.heal1)),
            (Other, &|st| borg_activate_item(st, st.act.heal2)),
            (Other, &|st| borg_activate_item(st, st.act.heal3)),
            (Other, &|st| st.borg.near.unique != 0
                && (borg_quaff_potion(st, st.item_val.sv_potion_star_healing)
                    || borg_quaff_potion(st, st.item_val.sv_potion_healing)
                    || borg_quaff_potion(st, st.item_val.sv_potion_life))),
        ])
    {
        borg_note(st, "# Healing Level 9.");
        return true;
    }

    // Healing final check.  Note that *heal* and Life potions are not
    // wasted.  They are saved for Morgoth and emergencies.  The
    // Emergency check is at the end of borg_caution() which is after the
    // borg_escape() routine.
    if pct_down > p(Param::caution_heal_last_resort_loss)
        && danger > st.borg.tr(BI_CURHP)
        && st.borg.tr(BI_ATELEPORT) + st.borg.tr(BI_AESCAPE) <= 0
        && (borg_quaff_potion(st, st.item_val.sv_potion_healing)
            || borg_quaff_potion(st, st.item_val.sv_potion_star_healing)
            || borg_quaff_potion(st, st.item_val.sv_potion_life))
    {
        borg_note(st, "# Healing Level 10.");
        return true;
    }

    /*** Cures ***/

    // Dont do these in the middle of a fight, teleport out then try it
    if danger > avoidance(st) * p(Param::caution_cure_safe_danger_tenths) / 10 {
        return false;
    }

    // Cure poison when poisoned
    // This was moved from borg_caution.
    if st.borg.tr(BI_ISPOISONED) != 0
        && st.borg.tr(BI_CURHP) < st.borg.tr(BI_MAXHP) / p(Param::caution_poison_cure_hp_divisor)
    {
        // borg-reborn-rs (#1558): spells and activations are `Other`: they
        // keep their places; the Staff of Curing moves behind the mushrooms
        // and the CCW under `item_use_consumables_first`.
        if try_in_order(st, &[
            (Other, &|st| borg_spell_fail(st, CURE_POISON, p(Param::caution_poison_cure_fail))),
            (Other, &|st| borg_spell_fail(st, HERBAL_CURING, p(Param::caution_poison_herbal_fail))),
            (Consumable, &|st| borg_quaff_potion(st, st.item_val.sv_potion_cure_poison)),
            (Other, &|st| borg_activate_item(st, st.act.cure_body)),
            (Other, &|st| borg_activate_item(st, st.act.cure_critical)),
            (Other, &|st| borg_activate_item(st, st.act.cure_temp)),
            (Other, &|st| borg_activate_item(st, st.act.rem_fear_pois)),
            (Other, &|st| borg_activate_item(st, st.act.cure_full)),
            (Other, &|st| borg_activate_item(st, st.act.cure_full2)),
            (Other, &|st| borg_activate_item(st, st.act.cure_nonorlybig)),
            (Device(&|st| crate::borg_item_use::staff_charged(st, st.item_val.sv_staff_curing)), &|st| borg_use_staff(st, st.item_val.sv_staff_curing)),
            (Consumable, &|st| borg_eat(st, TV_MUSHROOM as i32, st.item_val.sv_mush_fast_recovery)),
            (Consumable, &|st| borg_eat(st, TV_MUSHROOM as i32, st.item_val.sv_mush_purging)),
            (Other, &|st| borg_activate_item(st, st.act.shroom_purging)),
            // buy time
            (Consumable, &|st| borg_quaff_crit(st, true)),
            (Other, &|st| borg_spell_fail(st, HEALING, p(Param::caution_poison_healing_fail))),
            (Other, &|st| borg_spell_fail(st, HOLY_WORD, p(Param::caution_poison_holy_fail))),
            (Device(&|st| crate::borg_item_use::staff_fires(st, st.item_val.sv_staff_healing)), &|st| borg_use_staff_fail(st, st.item_val.sv_staff_healing)),
        ])
        {
            borg_note(st, "# Curing.");
            return true;
        }

        // attempt to fix mana then poison on next round
        if (borg_spell_legal(st, CURE_POISON) || borg_spell_legal(st, HERBAL_CURING))
            && (borg_quaff_potion(st, st.item_val.sv_potion_restore_mana)
                || borg_activate_item(st, st.act.restore_mana))
        {
            borg_note(st, "# Curing next round.");
            return true;
        }
    }

    // Cure poison when poisoned CRITICAL CHECK
    if st.borg.tr(BI_ISPOISONED) != 0
        && (st.borg.tr(BI_CURHP) < p(Param::caution_poison_critical_hp)
            || st.borg.tr(BI_CURHP)
                < st.borg.tr(BI_MAXHP) / p(Param::caution_poison_critical_hp_divisor))
    {
        let sv_mana = st.borg.tr(BI_CURSP);

        set_cursp(st, st.borg.tr(BI_MAXSP));

        if borg_spell(st, CURE_POISON)
            || borg_spell(st, HERBAL_CURING)
            || borg_spell(st, HOLY_WORD)
            || borg_spell(st, HEALING)
        {
            // verify use of spell
            // borg_keypress('y');

            // Flee!
            borg_note(st, "# Emergency Cure Poison! Gasp!!!....");

            return true;
        }
        set_cursp(st, sv_mana);

        // Quaff healing pots to buy some time- in this emergency.
        if borg_quaff_potion(st, st.item_val.sv_potion_cure_light)
            || borg_quaff_potion(st, st.item_val.sv_potion_cure_serious)
        {
            return true;
        }

        // Try to Restore Mana
        if borg_quaff_potion(st, st.item_val.sv_potion_restore_mana)
            || borg_activate_item(st, st.act.restore_mana)
        {
            return true;
        }

        // Emergency check on healing.  Borg_heal has already been checked
        // but we did not use our ez_heal potions.  All other attempts to
        // save ourself have failed.  Use the ez_heal if I have it.
        if st.borg.tr(BI_CURHP) < st.borg.tr(BI_MAXHP) / p(Param::caution_poison_reserve_hp_divisor)
            && (borg_quaff_potion(st, st.item_val.sv_potion_star_healing)
                || borg_quaff_potion(st, st.item_val.sv_potion_life)
                || borg_quaff_potion(st, st.item_val.sv_potion_healing))
        {
            borg_note(st, "# Healing. Curing section.");
            return true;
        }

        // borg-reborn-rs (#470): no unknown potion, mushroom or staff in
        // this emergency; an unidentified item is never used.
    }

    // Cure wounds when bleeding, also critical check
    if st.borg.tr(BI_ISCUT) != 0
        && (st.borg.tr(BI_CURHP) < st.borg.tr(BI_MAXHP) / p(Param::caution_cut_cure_hp_divisor)
            || engine::randint0(100) < p(Param::caution_cut_cure_chance))
        && (borg_quaff_potion(st, st.item_val.sv_potion_cure_serious)
            || borg_quaff_potion(st, st.item_val.sv_potion_cure_light)
            || borg_quaff_crit(
                st,
                st.borg.tr(BI_CURHP) < p(Param::caution_cut_critical_ccw_hp),
            )
            || borg_spell(st, MINOR_HEALING)
            || borg_quaff_potion(st, st.item_val.sv_potion_cure_critical))
    {
        return true;
    }
    // bleeding and about to die CRITICAL CHECK
    if st.borg.tr(BI_ISCUT) != 0
        && (st.borg.tr(BI_CURHP) < p(Param::caution_cut_critical_hp)
            || st.borg.tr(BI_CURHP)
                < st.borg.tr(BI_MAXHP) / p(Param::caution_cut_critical_hp_divisor))
    {
        let sv_mana = st.borg.tr(BI_CURSP);

        set_cursp(st, st.borg.tr(BI_MAXSP));

        // Quaff healing pots to buy some time- in this emergency.
        if borg_quaff_potion(st, st.item_val.sv_potion_cure_light)
            || borg_quaff_potion(st, st.item_val.sv_potion_cure_serious)
        {
            return true;
        }

        // Try to Restore Mana
        if borg_quaff_potion(st, st.item_val.sv_potion_restore_mana)
            || borg_activate_item(st, st.act.restore_mana)
        {
            return true;
        }

        // Emergency check on healing.  Borg_heal has already been checked
        // but we did not use our ez_heal potions.  All other attempts to
        // save ourselves have failed.  Use the ez_heal if I have it.
        if st.borg.tr(BI_CURHP) < st.borg.tr(BI_MAXHP) / p(Param::caution_cut_reserve_hp_divisor)
            && (borg_quaff_potion(st, st.item_val.sv_potion_healing)
                || borg_quaff_potion(st, st.item_val.sv_potion_star_healing)
                || borg_quaff_potion(st, st.item_val.sv_potion_life))
        {
            borg_note(st, "# Healing.  Bleeding.");
            return true;
        }

        // Cast a spell, go into negative mana
        if borg_spell(st, MINOR_HEALING) {
            // verify use of spell
            // borg_keypress('y');

            // Flee!
            borg_note(st, "# Emergency Wound Patch! Gasp!!!....");

            return true;
        }
        set_cursp(st, sv_mana);

        // borg-reborn-rs (#470): no unknown potion, mushroom or staff in
        // this emergency; an unidentified item is never used.
    }

    // nothing to do
    false
}

/// Notes on where the Borg stands: on a glyph, on stairs. Returns
/// `(on_upstair, on_dnstair)`, which C sets to `false` when the Borg stands
/// on such stairs (and leaves `false` otherwise).
fn note_standing(st: &mut BorgState) -> (bool, bool) {
    // borg-reborn-rs (#1176): C declares these `false` and only ever
    // assigns `false` — even standing on the tracked staircase leaves them
    // false (borg-caution.c:805, 983, 996), so the danger+standing-on-stair
    // trigger and the `|| on_*stair` disjuncts of the standing stair takes
    // are dead code. caution_note_standing_on_stairs restores the flags'
    // evident intent (true when the Borg stands on the tracked staircase);
    // 0 keeps C.
    let standing_flag = p(Param::caution_note_standing_on_stairs) != 0;
    let mut on_upstair = false;
    let mut on_dnstair = false;

    // Comment on glyph
    let mut i = 0;
    while i < i32::from(st.glyph.track.num) {
        let iu = i as usize;
        if st.glyph.track.y[iu] == st.borg.c.y && st.glyph.track.x[iu] == st.borg.c.x {
            // if standing on one
            borg_note(st, "# Standing on Glyph");
        }
        i += 1;
    }
    // Comment on stair
    let mut i = 0;
    while i < i32::from(st.stairs.less.num) {
        let iu = i as usize;
        if st.stairs.less.y[iu] == st.borg.c.y && st.stairs.less.x[iu] == st.borg.c.x {
            // if standing on one
            borg_note(st, "# Standing on up-stairs");
            on_upstair = standing_flag;
        }
        i += 1;
    }
    // Comment on stair
    let mut i = 0;
    while i < i32::from(st.stairs.more.num) {
        let iu = i as usize;
        if st.stairs.more.y[iu] == st.borg.c.y && st.stairs.more.x[iu] == st.borg.c.x {
            // if standing on one
            borg_note(st, "# Standing on dn-stairs");
            on_dnstair = standing_flag;
        }
        i += 1;
    }
    (on_upstair, on_dnstair)
}

/// The distance of the nearest stair of `track` without a monster on it,
/// or -1.
fn nearest_free_stair(st: &BorgState, up: bool) -> i32 {
    let track = if up { &st.stairs.less } else { &st.stairs.more };
    let mut best = -1;
    for i in 0..track.num.max(0) as usize {
        let x = track.x[i];
        let y = track.y[i];

        // How far is the nearest stair
        let j = engine::distance(st.borg.c, loc { x, y });

        // Skip stairs if a monster is on the stair
        if st.cave.grid(x, y).kill != 0 || unseen_bump_blocked(st, x, y) {
            continue;
        }

        // skip the farther ones
        if best <= j && best != -1 {
            continue;
        }

        // track it
        best = j;
    }
    best
}

/// borg-reborn-rs (#743): whether every flight to the stairs needs a clean
/// path (`caution_stairs_clean_path_flee`, read here as the registry asks
/// of a caution parameter; the check is `borg_flow_stairs::commit_and_step`).
pub(crate) fn stairs_clean_path_flee_on() -> bool {
    p(Param::caution_stairs_clean_path_flee) != 0
}

/// An awake known monster next to the Borg (#751's ranged-first test).
fn awake_monster_adjacent(st: &BorgState) -> bool {
    (1..st.kills.nxt.max(0) as usize).any(|i| {
        let kill = &st.kills.kills[i];
        kill.r_idx != 0 && kill.awake && engine::distance(st.borg.c, kill.pos) <= 1
    })
}

/// `borg_flow_stair_less/more(GOAL_FLEE, ...)` with `borg.status.desperate`
/// set around the call; notes `why` when it worked.
fn desperate_flow(
    st: &mut BorgState, up: bool, range: DesperateStairRange, why: &str,
    budget: Option<&mut DesperateWalkBudget>,
) -> bool {
    crate::borg_flow::with_retreat_avoidance(st, GOAL_FLEE, |st| {
        desperate_flow_with_route_guard(st, up, range, why, budget)
    })
}

fn desperate_flow_with_route_guard(
    st: &mut BorgState, up: bool, range: DesperateStairRange, why: &str,
    budget: Option<&mut DesperateWalkBudget>,
) -> bool {
    let weight = stair_flight_weight(GOAL_FLEE, false);
    // borg-reborn-rs (#736, owner): stairs whose path a dangerous monster is
    // on, or next to, are not reachable: the escapes and the attack decide
    // instead (`caution_stairs_clean_path`; 0 = C).
    if p(Param::caution_stairs_clean_path) != 0 && weight == 0 {
        let percent = p(Param::caution_stairs_block_danger_percent);
        if let Some(k) = crate::borg_flow_stairs::stair_path_blocker(st, up, percent) {
            let name = crate::borg_flow_kill::borg_race_name(i32::from(st.kills.kills[k].r_idx)).to_bytes();
            borg_note(st, &format!("# Stairs not reachable: {} in the way ({})", String::from_utf8_lossy(&name), why.trim_start_matches("# ")));
            return false;
        }
    }
    // borg-reborn-rs (#751, owner on 247597266: "he starts moving towards the
    // cutpurse even if it has much better options, such as flask of oil,
    // magic missile"): with a ranged attack and nothing adjacent, the walk
    // does not head toward a dangerous monster within
    // caution_desperate_ranged_first_reach grids of its path; the attack at
    // range decides (0 = C).
    let reach = p(Param::caution_desperate_ranged_first_reach);
    let ranged_reach = if reach > 0 && !awake_monster_adjacent(st) && crate::borg_fight_attack::ranged_means(st) {
        reach
    } else {
        0
    };
    if weight == 0 && ranged_reach > 0 {
        let percent = p(Param::caution_stairs_block_danger_percent);
        if let Some(k) = crate::borg_flow_stairs::stair_path_ahead(st, up, percent, reach) {
            let name = crate::borg_flow_kill::borg_race_name(i32::from(st.kills.kills[k].r_idx)).to_bytes();
            borg_note(st, &format!("# Stairs not reachable: {} ahead, fighting at range ({})", String::from_utf8_lossy(&name), why.trim_start_matches("# ")));
            return false;
        }
    }
    st.borg.status.desperate = true;
    let ok = if weight > 0 || matches!(range, DesperateStairRange::Remaining(_)) || budget.is_some() {
        // A stair that is close across the map may be far away on foot.
        // Keep the proximity limit on the route, including any detour.
        crate::borg_flow_stairs::bounded_desperate_flight(st, up, range.moves(), ranged_reach, budget)
    } else if up {
        borg_flow_stair_less(st, GOAL_FLEE, false)
    } else {
        borg_flow_stair_more(st, GOAL_FLEE, false, false)
    };
    if ok {
        // Note
        borg_note(st, why);

        if !cfg!(feature = "vanilla-angband") {
            let now = st.borg.time.now;
            if up {
                st.borg.time.flee_less = now;
            } else {
                st.borg.time.flee_more = now;
            }
        }
        st.borg.status.desperate = false;
        return true;
    }
    st.borg.status.desperate = false;
    false
}

fn just_fled(st: &BorgState, when: BorgTime) -> bool {
    !cfg!(feature = "vanilla-angband")
        && when != 0
        && st.borg.time.now >= when
        && st.borg.time.now.saturating_sub(when) < 5
}

/// Desperation: head for stairs (the "Flee on foot" block of
/// `borg_caution`). If you are low level and near the stairs and you can
/// hop onto them in very few steps, try to head to them out of
/// desperation.
pub(crate) fn desperate_for_stairs(st: &mut BorgState, pos_danger: i32) -> bool {
    // borg-reborn-rs (#837, owner): "while confused, don't start a Desperate
    // for Stairs walk": 75% of its steps go astray (`player_confuse_dir`,
    // `player-util.c:1353`; the walk into the wall of the Necromancer's last
    // turns). With a cure in the pack the cures at the end of `borg_caution`
    // come first. The #867 hold can still give the turn to an attack.
    // At 2, no confused walk at all, cure or not.
    let walk_mode = p(Param::caution_confused_cure_before_walk);
    if walk_mode != 0
        && st.borg.tr(BI_ISCONFUSED) != 0
        && (walk_mode >= 2 || confusion_cure_carried(st))
    {
        borg_note(st, "# Confused: no walk to the stairs (#837)");
        return false;
    }
    // Check for an existing "up stairs"
    let b_j = nearest_free_stair(st, true);

    // Check for an existing "down stairs"
    let b_m = nearest_free_stair(st, false);

    // If you are within a few (3) steps of the stairs
    // and you can take some damage to get there
    // go for it
    let near_up = p(Param::caution_desperate_stair_distance) - 1;
    if b_j <= near_up
        && b_j != -1
        && pos_danger < st.borg.tr(BI_CURHP)
        && desperate_flow(st, true, DesperateStairRange::Nearby(near_up), "# Desperate for Stairs (one)", None)
    {
        return true;
    }

    // If you are next to steps of the stairs go for it
    let adjacent_up = p(Param::caution_desperate_adjacent_up_distance);
    if b_j <= adjacent_up
        && b_j != -1
        && desperate_flow(st, true, DesperateStairRange::Nearby(adjacent_up), "# Desperate for Stairs (two)", None)
    {
        return true;
    }

    let mut pursuit = None;
    // Low level guys tend to waste money reading the recall scrolls
    let scary_up = p(Param::caution_desperate_scary_distance) - 1;
    if b_j <= scary_up
        && b_j != -1
        && st.borg.mon.scary
        && st.borg.tr(BI_CLEVEL) < p(Param::caution_desperate_scary_level)
    {
        let mut safe = true;
        let current_speed = p(Param::caution_desperate_fast_haste) != 0;
        let player_speed = if current_speed { engine::player_combat_speed() } else { st.borg.tr(BI_SPEED) };

        // do not attempt it if an adjacent monster is faster than me
        for i in 0..8 {
            let x = st.borg.c.x + i32::from(engine::ddx_ddd(i));
            let y = st.borg.c.y + i32::from(engine::ddy_ddd(i));

            // check for bounds
            if !engine::square_in_bounds(x, y) {
                continue;
            }

            // Monster there ?
            let kill = st.cave.grid(x, y).kill;
            if kill == 0 {
                continue;
            }

            // Access the monster and check it's speed
            // borg-reborn-rs (#747): with caution_desperate_fast_danger_percent,
            // only a faster monster that is also dangerous (a fruit bat
            // next to the Borg is not a reason to stay).
            if desperate_neighbour_faster(&st.kills.kills[usize::from(kill)], player_speed, current_speed)
                && fast_neighbour_counts(st, usize::from(kill))
            {
                safe = false;
            }
        }

        // Don't run from Grip or Fang
        if (st.borg.tr(BI_CDEPTH) <= p(Param::caution_desperate_unique_depth)
            && st.borg.tr(BI_CDEPTH) != 0
            && st.borg.near.unique != 0)
            || !safe
        {
            // try to take them on, you cant outrun them
        } else {
            pursuit = DesperateWalkBudget::for_contact(st);
            if desperate_flow(
                st, true, DesperateStairRange::Nearby(scary_up),
                "# Desperate for Stairs (three)", pursuit.as_mut(),
            ) {
                return true;
            }
        }
    }

    // #871: keep a viable up-stair flight before trying an adjacent down stair.
    let adjacent_down = p(Param::caution_desperate_adjacent_down_distance);
    if b_m <= adjacent_down
        && b_m != -1
        && ((!pursuit.is_some_and(|budget| budget.refused)
            && crate::borg_flow_stairs::resume_known_up_stair_flight(st, pos_danger))
            || desperate_flow(st, false, DesperateStairRange::Nearby(adjacent_down), "# Desperate for Stairs (four)", None))
    {
        return true;
    }

    // borg-reborn-rs (#544, narrowed in #548): in the dungeon, fleeing with
    // no up staircase known, a known down staircase (an escape: the Borg
    // comes back up when not prepared for the depth). Only when cornered
    // (`caution_flee_known_down_cornered`) and within
    // `caution_flee_known_down_max_cost` grids of flow.
    p(Param::caution_flee_known_down_stairs) != 0
        && st.borg.tr(BI_CDEPTH) > 0
        && (st.borg.goal.fleeing || st.borg.mon.scary)
        && b_j == -1
        && b_m != -1
        && (p(Param::caution_flee_known_down_cornered) == 0 || flee_down_cornered(st, pos_danger))
        && flee_known_down_flow(st, p(Param::caution_flee_known_down_max_cost))
}

/// Strategic retreat to a "happy" grid in view (the first "Retreat" block
/// of `borg_caution`).
fn retreat(st: &mut BorgState, pos_danger: i32, borg_surround: bool) -> bool {
    // borg-reborn-rs (#881): no retreat into a dead end near breeders.
    let exits = RetreatExits::for_think(st);
    let mut b_r = -1;
    let mut b_p = -1;
    let mut p1 = -1;
    let mut b_x = st.borg.c.x;
    let mut b_y = st.borg.c.y;

    // Scan the useful viewable grids
    let mut j = 1;
    while j < i32::from(st.view.view_n) {
        let mut x1 = st.borg.c.x;
        let mut y1 = st.borg.c.y;

        let x2 = i32::from(st.view.view_x[j as usize]);
        let y2 = i32::from(st.view.view_y[j as usize]);
        j += 1;

        // Cant if confused: no way to predict motion
        if st.borg.tr(BI_ISCONFUSED) != 0 {
            continue;
        }

        // Require "floor" grids
        if !borg_cave_floor_bold(st, y2, x2) {
            continue;
        }

        // Try to avoid pillar dancing if at good health
        if bouncing(st, y2, x2) {
            continue;
        }

        // Require "happy" grids (most of the time)
        if !crate::borg_flow_misc::borg_happy_grid_bold(st, y2, x2) {
            continue;
        }

        // borg-reborn-rs (#881): not into a dead end (`caution_retreat_dead_end`)
        if exits.as_ref().is_some_and(|e| e.refuses(x2, y2)) {
            continue;
        }

        // Track "nearest" grid
        if b_r >= 0 {
            let ay = (y2 - y1).abs();
            let ax = (x2 - x1).abs();

            // Ignore "distant" locations
            if ax > b_r || ay > b_r {
                continue;
            }
        }

        // Reset
        let mut r = 0;

        // Simulate movement
        loop {
            // Obtain direction
            let d = crate::borg_flow_misc::borg_goto_dir(st, y1, x1, y2, x2);

            // Verify direction
            if d == 0 || d == 5 {
                break;
            }

            // Track distance
            r += 1;

            // Simulate the step
            y1 += i32::from(engine::ddy(d as usize));
            x1 += i32::from(engine::ddx(d as usize));

            // Lets make one more check that we are not bouncing
            if bouncing(st, y1, x1) {
                break;
            }

            // Require floor
            let ag = *st.cave.grid(x1, y1);
            if !borg_cave_floor_grid(&ag)
                || (u32::from(ag.feat) == FEAT_LAVA && st.borg.tr(BI_IFIRE) == 0)
            {
                break;
            }

            // Require it to be somewhat close
            if r >= p(Param::caution_retreat_max_distance) {
                break;
            }

            // Check danger of that spot
            p1 = borg_danger(
                st,
                y1,
                x1,
                p(Param::caution_retreat_danger_horizon),
                true,
                false,
            );
            if p1 >= pos_danger {
                break;
            }

            // borg-reborn-rs (#881): nor a first step into one.
            if r == 1 && exits.as_ref().is_some_and(|e| e.refuses(x1, y1)) {
                break;
            }

            // make sure it is not dangerous to take the first step; unless
            // surrounded.
            if r == 1 {
                // Not surrounded or surrounded and ignoring
                if !borg_surround || (borg_surround && st.borg.goal.ignoring) {
                    if p1 >= st.borg.tr(BI_CURHP) * p(Param::caution_retreat_step_hp_tenths) / 10 {
                        break;
                    }

                    // Ought to be worth it
                    if p1 > pos_danger * p(Param::caution_retreat_step_danger_tenths) / 10 {
                        break;
                    }
                } else {
                    // Surrounded, try to back-up
                    if st.borg.tr(BI_CLEVEL) >= p(Param::caution_retreat_surrounded_level) {
                        let limit = if b_r <= p(Param::caution_retreat_surrounded_distance) {
                            st.borg.tr(BI_CURHP) * p(Param::caution_retreat_surrounded_hp_tenths)
                                / 10
                        } else {
                            st.borg.tr(BI_CURHP)
                        };
                        if p1 >= limit {
                            break;
                        }
                    } else if p1
                        >= st.borg.tr(BI_CURHP) * p(Param::caution_retreat_low_level_hp_multiplier)
                    {
                        break;
                    }
                }

                // borg-reborn-rs (#1353): borg-rs v15R (5e6cd07) makes the
                // test below act: a faster monster adjacent to the first
                // step can hit us there, so this direction is given up.
                let age = p(Param::caution_retreat_monster_age);
                if !borg_surround
                    && st.kills.kills[1..st.kills.nxt.max(1) as usize].iter().any(|kill| {
                        kill.r_idx != 0
                            && borg_timer(st, kill.when) <= age
                            && engine::distance(kill.pos, loc { x: x1, y: y1 }) <= 1
                            && kill.effective_speed() > st.borg.tr(BI_SPEED)
                    })
                {
                    break;
                }

            }

            let ag = *st.cave.grid(x1, y1);

            // Skip monsters
            if ag.kill != 0 {
                break;
            }

            // Skip traps
            if ag.trap && !ag.glyph {
                break;
            }

            // Safe arrival
            if x1 == x2 && y1 == y2 {
                // Save distance
                b_r = r;
                b_p = p1;

                // Save location
                b_x = x2;
                b_y = y2;

                // Done
                break;
            }
        }
    }

    // Retreat
    if b_r >= 0 {
        // Save direction
        let b_d = crate::borg_flow_misc::borg_goto_dir(st, st.borg.c.y, st.borg.c.x, b_y, b_x);

        // Set goal
        st.borg.goal.g.x = st.borg.c.x + i32::from(engine::ddx(b_d as usize));
        st.borg.goal.g.y = st.borg.c.y + i32::from(engine::ddy(b_d as usize));

        // Note
        let note = format!(
            "# Retreating to {},{} (distance {}) via {},{} ({} > {})",
            b_y, b_x, b_r, st.borg.goal.g.y, st.borg.goal.g.x, pos_danger, b_p
        );
        borg_note(st, &note);

        // Strategic retreat
        crate::borg_flow::remember_flight_retreat(st);
        borg_keypress(st, i2d(b_d));

        // Reset my Movement and Flow Goals
        st.borg.goal.type_0 = 0;

        // Success
        return true;
    }
    false
}

/// borg-reborn-rs (#881): `caution_retreat_dead_end`. Retreat and back-up
/// took the nearest viewable "happy" grid of lower danger, or the adjacent
/// grid of least danger, with no notion of a way out: in a one-exit lattice
/// room every square is happy, and Priest 399497898 went into the dead-end
/// tip 25 times while white worm masses filled the room (47 retreats and
/// 27 back-ups after turn 62900, none of them out).
///
/// With a known breeder within `danger_monster_max_distance` grids of the
/// Borg, the way out is the set of known floor grids at least
/// `caution_retreat_dead_end_distance` grids from every known breeder, and
/// the known staircases. Paths use known floor only (unknown grids are
/// walls; monsters, which move, are ignored).
/// - Mode 1 refuses a dead end: a grid whose every known path out passes
///   through the Borg's own grid, which happens only where the Borg's grid
///   is the only link (a corridor's end, a pocket behind one square). In a
///   lattice room every square has two links: mode 1 refuses nothing there
///   (review of #953, F1).
/// - Mode 2 also refuses a grid farther from the way out (by known path)
///   than the Borg's own grid: in a lattice room, the mode that acts.
/// - Both refuse a grid the Borg sees but has not mapped (FEAT_NONE): it is
///   not known floor, so it has no known path out (F3, #881 part 3).
///
/// Nothing is refused when the Borg itself has no known path out (no
/// information), or when it already stands on the way out.
pub(crate) struct RetreatExits {
    mode: i32,
    borg: (i32, i32),
    map: ExitMap,
}

impl RetreatExits {
    fn for_think(st: &BorgState) -> Option<Self> {
        let mode = p(Param::caution_retreat_dead_end);
        if mode == 0 {
            return None;
        }
        let passable = |x: i32, y: i32| {
            (1..AUTO_MAX_X - 1).contains(&x) && (1..AUTO_MAX_Y - 1).contains(&y) && {
                let ag = st.cave.grid(x, y);
                borg_cave_floor_grid(ag) && u32::from(ag.feat) != FEAT_NONE
            }
        };
        let stair = |x: i32, y: i32| {
            let feat = u32::from(st.cave.grid(x, y).feat);
            feat == FEAT_LESS || feat == FEAT_MORE
        };
        let gates = ExitGates {
            mode,
            depth: st.borg.tr(BI_CDEPTH),
            reach: p(Param::danger_monster_max_distance),
            clear: p(Param::caution_retreat_dead_end_distance),
        };
        Self::build(gates, st.borg.c, &known_breeders(st), &passable, &stair, AUTO_MAX_X, AUTO_MAX_Y)
    }

    /// The rule's gates and its map, from the Borg's knowledge given as
    /// plain data (so the gates are testable without a game): None when the
    /// mode is 0, in town, with no known breeder within `reach` of the Borg,
    /// when the Borg has no known path out, or when it stands on the way out.
    fn build(
        gates: ExitGates,
        borg: loc,
        breeders: &[loc],
        passable: &dyn Fn(i32, i32) -> bool,
        stair: &dyn Fn(i32, i32) -> bool,
        width: i32,
        height: i32,
    ) -> Option<Self> {
        if gates.mode == 0 || gates.depth == 0 {
            return None;
        }
        if !breeders.iter().any(|&b| engine::distance(b, borg) <= gates.reach) {
            return None;
        }
        let mut out = Vec::new();
        for y in 1..height - 1 {
            for x in 1..width - 1 {
                let at = loc { x, y };
                if passable(x, y) && (stair(x, y) || breeders.iter().all(|&b| engine::distance(b, at) >= gates.clear)) {
                    out.push(at);
                }
            }
        }
        let map = exit_map(passable, width, height, &out, borg);
        // No known way out, or on it already: nothing to keep to.
        match map.at(borg.x, borg.y).0 {
            None | Some(0) => None,
            Some(_) => Some(RetreatExits { mode: gates.mode, borg: (borg.x, borg.y), map }),
        }
    }

    fn refuses(&self, x: i32, y: i32) -> bool {
        exit_refuses(&self.map, self.mode, self.borg, (x, y))
    }
}

/// The settings `RetreatExits::build` reads: the mode, the depth, the reach
/// of the breeder gate (`danger_monster_max_distance`) and the way out's
/// distance from the breeders (`caution_retreat_dead_end_distance`).
#[derive(Clone, Copy)]
struct ExitGates {
    mode: i32,
    depth: i32,
    reach: i32,
    clear: i32,
}

/// The known breeders' grids (the kills of an RF_MULTIPLY race). The race
/// bound is the one `breeder_exit` and `slow_crowd_exit` use (review of
/// #953, F5: kept as theirs, not changed here).
fn known_breeders(st: &BorgState) -> Vec<loc> {
    let mut breeders = Vec::new();
    for i in 1..st.kills.nxt.max(0) as usize {
        let kill = &st.kills.kills[i];
        if kill.r_idx == 0 || engine::r_max() == 0 || kill.r_idx as i32 >= engine::r_max() as i32 - 1 {
            continue;
        }
        if engine::race_flag_has(usize::from(kill.r_idx), RF_MULTIPLY) {
            breeders.push(kill.pos);
        }
    }
    breeders
}

/// Two breadth-first searches over `passable` grids (king moves) from the
/// way out (`out`): the distance of every grid, and whether it is reached
/// with the Borg's grid closed.
struct ExitMap {
    width: i32,
    dist: Vec<i32>,
    without_borg: Vec<bool>,
}

impl ExitMap {
    /// (known-path distance to the way out, reached without the Borg's grid)
    fn at(&self, x: i32, y: i32) -> (Option<i32>, bool) {
        let i = (y * self.width + x) as usize;
        let d = self.dist.get(i).copied().unwrap_or(-1);
        ((d >= 0).then_some(d), self.without_borg.get(i).copied().unwrap_or(false))
    }
}

fn exit_map(passable: &dyn Fn(i32, i32) -> bool, width: i32, height: i32, out: &[loc], borg: loc) -> ExitMap {
    let n = (width * height) as usize;
    let index = |x: i32, y: i32| (y * width + x) as usize;
    let search = |closed: Option<loc>| {
        let mut dist = vec![-1; n];
        let mut queue = std::collections::VecDeque::new();
        for &o in out {
            if Some(o) != closed && passable(o.x, o.y) && dist[index(o.x, o.y)] < 0 {
                dist[index(o.x, o.y)] = 0;
                queue.push_back(o);
            }
        }
        while let Some(at) = queue.pop_front() {
            let d = dist[index(at.x, at.y)];
            for (dx, dy) in NEIGHBOURS {
                let (x, y) = (at.x + dx, at.y + dy);
                if x < 0 || y < 0 || x >= width || y >= height || Some(loc { x, y }) == closed || !passable(x, y) {
                    continue;
                }
                if dist[index(x, y)] < 0 {
                    dist[index(x, y)] = d + 1;
                    queue.push_back(loc { x, y });
                }
            }
        }
        dist
    };
    let dist = search(None);
    let without_borg = search(Some(borg)).into_iter().map(|d| d >= 0).collect();
    ExitMap { width, dist, without_borg }
}

/// `caution_retreat_dead_end`'s test of one grid (`at`), the Borg at `borg`.
fn exit_refuses(map: &ExitMap, mode: i32, borg: (i32, i32), at: (i32, i32)) -> bool {
    if at == borg {
        return false;
    }
    let (here, _) = map.at(borg.0, borg.1);
    let (there, out_without_borg) = map.at(at.0, at.1);
    // No known path out without the Borg's grid. This also covers a grid
    // with no known path out at all (`there` None), such as one the Borg
    // sees but has not mapped (FEAT_NONE): it is not known floor.
    if !out_without_borg {
        return true;
    }
    mode >= 2 && matches!((here, there), (Some(h), Some(t)) if t > h)
}

/// Lava burns for 100+1d100 fire damage a turn: a Borg that is not immune to
/// fire must never choose it as a step (borg-reborn-rs#458).
fn lava_forbids_step(st: &BorgState, ag: &BorgGrid) -> bool {
    u32::from(ag.feat) == FEAT_LAVA && st.borg.tr(BI_IFIRE) == 0
}

/// Back away from danger to an adjacent grid (the "Back away" block of
/// `borg_caution`).
fn back_away(st: &mut BorgState, pos_danger: i32, borg_surround: bool) -> bool {
    let mut b_i = -1;
    let mut g_k = 0;
    // Whether the grid being examined is next to a monster (reset per grid)
    let mut adjacent_monster;

    // Current danger
    let mut b_k = pos_danger;

    // Fake the danger down if surrounded so that he can move.
    if borg_surround {
        b_k = b_k * p(Param::caution_back_surrounded_danger_tenths) / 10;
    }

    // Check the freedom
    let mut b_f = borg_freedom(st, st.borg.c.y, st.borg.c.x);

    // borg-reborn-rs (#881): no back-up into a dead end near breeders.
    let exits = RetreatExits::for_think(st);

    // Attempt to find a better grid
    for i in 0..8 {
        let x = st.borg.c.x + i32::from(engine::ddx_ddd(i));
        let y = st.borg.c.y + i32::from(engine::ddy_ddd(i));

        // Cant if confused: no way to predict motion
        if st.borg.tr(BI_ISCONFUSED) != 0 {
            continue;
        }

        // Access the grid
        let ag = *st.cave.grid(x, y);

        // Skip walls/doors
        if !borg_cave_floor_grid(&ag) {
            continue;
        }

        // Skip lava grids unless immune to fire (it does 100+1d100 fire
        // damage per turn: borg-reborn-rs#458)
        if lava_forbids_step(st, &ag) {
            continue;
        }

        // Skip monster grids
        if ag.kill != 0 {
            continue;
        }

        // Mega-Hack -- skip stores XXX XXX XXX
        if engine::feat_is_shop(i32::from(ag.feat)) {
            continue;
        }

        // Mega-Hack -- skip traps XXX XXX XXX
        if ag.trap && !ag.glyph {
            continue;
        }

        // If i was here last round and 3 rounds ago, suggesting a "bounce"
        if bouncing(st, y, x) {
            continue;
        }

        // borg-reborn-rs (#881): not into a dead end (`caution_retreat_dead_end`)
        if exits.as_ref().is_some_and(|e| e.refuses(x, y)) {
            continue;
        }

        // Skip this grid if it is adjacent to a monster.  He will just hit
        // me when I land on that grid.
        adjacent_monster = false;
        for ii in 1..i32::from(st.kills.nxt).max(1) {
            let kill = &st.kills.kills[ii as usize];

            // Skip dead monsters
            if kill.r_idx == 0 {
                continue;
            }

            // Require current knowledge
            if borg_timer(st, kill.when) > p(Param::caution_back_monster_age) {
                continue;
            }

            // Check distance -- 1 grid away
            if engine::distance(kill.pos, loc { x, y }) <= 1 && !borg_surround {
                adjacent_monster = true;
            }

            // Check distance -- 2 grids away and he is faster than me
            if engine::distance(kill.pos, loc { x, y })
                <= p(Param::caution_back_fast_monster_distance)
                && kill.effective_speed() > st.borg.tr(BI_SPEED)
                && !borg_surround
            {
                adjacent_monster = true;
            }
        }

        // Skip this grid consideration because it is next to a monster
        if adjacent_monster {
            continue;
        }

        // Extract the danger there
        let k = borg_danger(st, y, x, p(Param::caution_back_danger_horizon), true, false);

        // Skip this grid if danger is higher than my HP.
        // Take my chances with fighting.
        if k > i32::from(st.borg.avoidance) {
            continue;
        }

        // Skip this grid if it is not really worth backing up.  Look for a
        // 40% reduction in the danger if higher level.  If the danger of
        // the new grid is close to the danger of my current grid, I'll stay
        // and fight.
        if st.borg.tr(BI_MAXCLEVEL) >= p(Param::caution_back_high_level)
            && k > b_k * p(Param::caution_back_high_level_danger_tenths) / 10
        {
            continue;
        }

        // Skip this grid if it is not really worth backing up.  If the
        // danger of the new grid is close to the danger of my current grid,
        // I'll stay and fight unless I am low level and there is an
        // adjacent monster.
        if st.borg.tr(BI_MAXCLEVEL) < p(Param::caution_back_low_level)
            && !adjacent_monster
            && k > b_k * p(Param::caution_back_low_level_danger_tenths) / 10
        {
            continue;
        }

        // Skip higher danger
        //     note: if surrounded, then b_k has been adjusted to a higher
        // number to make his current grid seem more dangerous.  This will
        // encourage him to Back-Up.
        if k > b_k {
            continue;
        }

        // Record the danger of this preferred grid
        g_k = k;

        // Check the freedom there
        let f = borg_freedom(st, y, x);

        // Danger is the same, so look at the nature of the grid
        if b_k == k {
            // If I am low level, reward backing-up if safe
            if st.borg.tr(BI_CLEVEL) <= p(Param::caution_back_injured_level)
                && st.borg.tr(BI_CDEPTH) != 0
                && (st.borg.tr(BI_CURHP) < st.borg.tr(BI_MAXHP)
                    || st.borg.tr(BI_CURSP) < st.borg.tr(BI_MAXSP))
            {
                // do consider the retreat
            } else {
                // Freedom of my grid is better than the next grid
                // so stay put and fight.
                if b_f > f || st.borg.tr(BI_CDEPTH) >= p(Param::caution_back_freedom_depth) {
                    continue;
                }
            }
        }

        // Save the info
        b_i = i as i32;
        b_k = k;
        b_f = f;
    }

    // Back away
    if b_i >= 0 {
        let bi = b_i as usize;

        // Set goal
        st.borg.goal.g.x = st.borg.c.x + i32::from(engine::ddx_ddd(bi));
        st.borg.goal.g.y = st.borg.c.y + i32::from(engine::ddy_ddd(bi));

        // Note
        let note = format!(
            "# Backing up to {},{} ({} > {})",
            st.borg.goal.g.x, st.borg.goal.g.y, pos_danger, g_k
        );
        borg_note(st, &note);

        // Back away from danger
        crate::borg_flow::remember_flight_retreat(st);
        borg_keypress(st, i2d(i32::from(engine::ddd(bi))));

        // Reset my Movement and Flow Goals
        st.borg.goal.type_0 = 0;

        // Success
        return true;
    }
    false
}

/// borg-reborn-rs (#646, owner): a known monster that never moves and
/// attacks with its blows (a mushroom patch, a mold, a floating eye;
/// `monster.txt` `NEVER_MOVE` with a blow and without `NEVER_BLOW`).
fn immobile_attacker(r_idx: usize) -> bool {
    use crate::headers::list_mon_race_flags_h::{RF_NEVER_BLOW, RF_NEVER_MOVE};
    // borg-reborn-rs (#726): not the placeholder race past the last one
    // (no blow array), as the rest of the core skips it (`r_max - 1`).
    r_idx != 0
        && engine::r_max() != 0
        && r_idx < usize::from(engine::r_max()) - 1
        && engine::race_flag_has(r_idx, RF_NEVER_MOVE)
        && !engine::race_flag_has(r_idx, RF_NEVER_BLOW)
        && engine::race_blow(r_idx, 0).is_some()
}

/// borg-reborn-rs (#713): a blow effect worse than plain damage: poison,
/// confusion, paralysis, fear, blindness, hallucination, stat or experience
/// drain, theft, disenchantment, elemental damage (`blow_effects.txt`).
fn annoying_effect(name: &[u8]) -> bool {
    name != b"HURT" && name != b"NONE"
}

/// borg-reborn-rs (#852): the trait that protects the character from a blow
/// effect, as `borg_danger_one_kill` reads it (`borg_danger.rs`, the
/// `MONBLOW_POISON`, `BLIND`, `CONFUSE`, `TERRIFY` and `PARALYZE` branches;
/// `blow_effects.txt`, `mon-blow-effects.c`). Any other effect (drains, theft,
/// disenchantment, elements, ...) has none here.
fn effect_protection(name: &[u8]) -> Option<u32> {
    match name {
        b"PARALYZE" => Some(BI_FRACT),
        b"CONFUSE" => Some(BI_RCONF),
        b"POISON" => Some(BI_RPOIS),
        b"BLIND" => Some(BI_RBLIND),
        b"TERRIFY" => Some(BI_RFEAR),
        _ => None,
    }
}

/// borg-reborn-rs (#852): one of `effects` is annoying (`annoying_effect`)
/// and the character (`has`: the trait is set) is not protected from it.
fn unprotected_annoying(effects: &[&[u8]], has: impl Fn(u32) -> bool) -> bool {
    effects.iter().any(|e| annoying_effect(e) && !effect_protection(e).is_some_and(|bi| has(bi)))
}

/// borg-reborn-rs (#852): a monster with `effects` still concerns the
/// ranged-target and step-away rules when it has an unprotected blow effect. Plain damage (`HURT`, `NONE`) does not count when it
/// has another blow; one with only plain-damage blows (or none) still does.
fn not_protected_from_all(effects: &[&[u8]], has: impl Fn(u32) -> bool) -> bool {
    !effects.iter().any(|e| annoying_effect(e)) || unprotected_annoying(effects, has)
}

/// borg-reborn-rs (#852, review of #1126): the character has protection
/// `bi`, as `borg_danger_one_kill` reads it: the trait, or for poison also the
/// temporary resistance (`MONBLOW_POISON` checks `BI_RPOIS`, then
/// `temp.res_pois`; the engine blocks poisoning while `TMD_OPP_POIS` runs).
fn protected(st: &BorgState, bi: u32) -> bool {
    st.borg.tr(bi) != 0 || (bi == BI_RPOIS && st.borg.temp.res_pois)
}

/// The effect names of race `r_idx`'s blows. Every race has its blow array
/// (`mon-init.c:1826`, `finish_parse_monster`); the caller skips race 0 and
/// the placeholder race past the last one (#726).
fn race_blow_effects(r_idx: usize) -> Vec<&'static [u8]> {
    (0..usize::from(engine::z_info().mon_blows_max)).filter_map(|k| engine::race_blow_effect_name(r_idx, k)).collect()
}

/// borg-reborn-rs (#838, owner: "a list of monsters to never melee ... and
/// only attack from afar"): race `r_idx` is on the scary list's `ranged`
/// entries for this character (`caution_ranged_only`), and the character is
/// not protected from all its blows (#852, `not_protected_from_all`). Off: no lookup.
pub(crate) fn listed_ranged(st: &BorgState, r_idx: usize) -> bool {
    p(Param::caution_ranged_only) != 0
        && scary_ranged_entry(st, r_idx)
        && not_protected_from_all(&race_blow_effects(r_idx), |bi| protected(st, bi))
}

/// The lookup of `listed_ranged`, whatever `caution_ranged_only` says
/// (borg-reborn-rs #1147 reads the same entries).
fn scary_ranged_entry(st: &BorgState, r_idx: usize) -> bool {
    if r_idx == 0 || r_idx >= engine::r_max().saturating_sub(1) || st.borg.tr(BI_CDEPTH) == 0 {
        return false;
    }
    let Some(list) = crate::scary_list::selected() else { return false };
    let who = crate::scary_list::Situation {
        clevel: st.borg.tr(BI_CLEVEL),
        class: st.borg.tr(BI_CLASS),
        breeder_count: 0,
        breeder_stand: false,
        levels_less: 0,
    };
    crate::scary_list::ranged_reason(list, r_idx, || engine::race_base_name(r_idx), who).is_some()
}

/// A ranged-only or walk-away target is skipped by melee, hunting and flow steps.
pub(crate) fn kept_at_range(st: &BorgState, r_idx: usize) -> bool {
    listed_ranged(st, r_idx)
        // borg-reborn-rs (#1147): a walk-away monster too, except in the
        // think the Borg is cornered beside it (the last resort is a blow).
        || (walk_away_listed(st, r_idx) && st.borg.mon.walk_away_cornered != Some(st.borg.time.now))
}

/// The first known immobile attacker next to grid (`y`, `x`) that matches
/// the caller's policy, by kill index.
fn immobile_attacker_next_to(
    st: &BorgState,
    y: i32,
    x: i32,
    matches: impl Fn(usize) -> bool,
) -> Option<usize> {
    (1..usize::try_from(st.kills.nxt).unwrap_or(0)).find(|&i| {
        let kill = &st.kills.kills[i];
        matches(usize::from(kill.r_idx))
            && (i32::from(kill.pos.y) - y).abs() <= 1
            && (i32::from(kill.pos.x) - x).abs() <= 1
    })
}

/// borg-reborn-rs (#867): the first known immobile attacker next to grid
/// (`y`, `x`) with a blow that confuses (`CONFUSE`, blow_effects.txt; the
/// grey mushroom patch's `SPORE:CONFUSE`), by kill index. Not a unique
/// (review of #868: Wiruin, the Maelstrom, `ENGULF:CONFUSE:3d6`, is no 2-HP
/// patch to swing at confused, and `mobile_danger` leaves its own blows out).
fn immobile_confuser_next_to(st: &BorgState, y: i32, x: i32) -> Option<usize> {
    (1..usize::try_from(st.kills.nxt).unwrap_or(0)).find(|&i| {
        let kill = &st.kills.kills[i];
        let r_idx = usize::from(kill.r_idx);
        immobile_attacker(r_idx)
            && !engine::race_flag_has(r_idx, RF_UNIQUE)
            && (i32::from(kill.pos.y) - y).abs() <= 1
            && (i32::from(kill.pos.x) - x).abs() <= 1
            && (0..usize::from(engine::z_info().mon_blows_max))
                .any(|k| engine::race_blow_effect_name(r_idx, k) == Some(b"CONFUSE".as_slice()))
    })
}

/// The danger at the Borg's grid from the monsters that can move and are
/// within two grids (they can reach it before a step and a cure are done;
/// review of #659: the whole level's spell danger kept the rule off on a
/// busy level): an immobile one is left by stepping away.
fn mobile_danger(st: &mut BorgState) -> i32 {
    let (y, x) = (st.borg.c.y, st.borg.c.x);
    mobile_danger_at(st, y, x)
}

/// `mobile_danger` for grid (`y`, `x`): what the monsters that move within
/// two grids of it would do there (borg-reborn-rs #837: the ranking of the
/// grids a step away may take).
fn mobile_danger_at(st: &mut BorgState, y: i32, x: i32) -> i32 {
    let mut danger = 0i32;
    for i in 1..i32::from(st.kills.nxt) {
        let kill = &st.kills.kills[i as usize];
        let r_idx = usize::from(kill.r_idx);
        if r_idx == 0 || engine::race_flag_has(r_idx, crate::headers::list_mon_race_flags_h::RF_NEVER_MOVE) {
            continue;
        }
        if (i32::from(kill.pos.y) - y).abs() > 2 || (i32::from(kill.pos.x) - x).abs() > 2 {
            continue;
        }
        danger = danger.saturating_add(crate::borg_danger::borg_danger_one_kill(st, y, x, 1, i, true, true));
    }
    danger
}

/// borg-reborn-rs (#837, owner): `caution_confused_clw_cure`. A Potion of
/// Cure Light Wounds takes 20 turns off confusion (`object.txt`
/// `TIMED_DEC:CONFUSED`), which clears a grey mushroom patch's 3 + 1d(level)
/// turns (`mon-blows.c:1001`); in C it cures blindness only.
fn confusion_clw_cure() -> bool {
    p(Param::caution_confused_clw_cure) != 0
}

/// borg-reborn-rs (#837, review): the Borg carries something the cures at the
/// end of `borg_caution` (the chain `caution_confused_cure_before_walk` hands
/// the turn to; see "# Healing.  Confusion.") would use: Clear Mind, Cure
/// Serious Wounds, Cure Critical Wounds (only above `item_use_ccw_min_stock`,
/// as `borg_quaff_crit` keeps the last ones), Cure Light Wounds with
/// `caution_confused_clw_cure`, a Healing, *Healing* or Life potion, a Staff
/// of Healing with a charge (`borg_use_staff_fail`), a Staff of Cure Light
/// Wounds with a charge under the same switch (#1510). Keep it the same as that
/// chain. A Staff of Curing is not in it (it is in `borg_heal`'s level 2,
/// behind its danger gate), and an equipped activation is not carried in the
/// pack.
pub(crate) fn confusion_cure_carried(st: &mut BorgState) -> bool {
    let mut cures = vec![
        (TV_MUSHROOM as i32, st.item_val.sv_mush_cure_mind),
        (TV_POTION as i32, st.item_val.sv_potion_cure_serious),
        (TV_POTION as i32, st.item_val.sv_potion_healing),
        (TV_POTION as i32, st.item_val.sv_potion_star_healing),
        (TV_POTION as i32, st.item_val.sv_potion_life),
    ];
    if st.borg.tr(BI_ACCW) >= p(Param::item_use_ccw_min_stock) {
        cures.push((TV_POTION as i32, st.item_val.sv_potion_cure_critical));
    }
    if confusion_clw_cure() {
        cures.push((TV_POTION as i32, st.item_val.sv_potion_cure_light));
    }
    if cures.into_iter().any(|(tval, sval)| borg_slot(st, tval, sval) != -1) {
        return true;
    }
    // A staff the chain can use has a charge left (`borg_use_staff_fail`),
    // in the stack it picks (#1450: `borg_slot_charged`, which is `borg_slot`,
    // possibly an empty pile, with `inventory_staff_charged_stack` 0).
    // borg-reborn-rs (#1510): the Staff of Cure Light Wounds is in the chain
    // under the same `caution_confused_clw_cure` switch as the potion.
    confusion_staff_carried(st, confusion_clw_cure() && p(Param::item_use_cure_light_staff) != 0)
}

/// `confusion_cure_carried`'s staves: a charged Staff of Healing, and with
/// `cure_light` a Staff of Cure Light Wounds that `device_would_fire`: a
/// confused Borg's device skill is cut by a quarter, and a staff the chain
/// then declines is no cure to hold the stair walk for (review of #1519).
fn confusion_staff_carried(st: &mut BorgState, cure_light: bool) -> bool {
    let staff = crate::borg_inventory::borg_slot_charged(st, TV_STAFF as i32, st.item_val.sv_staff_healing);
    (staff != -1 && st.items.items[staff as usize].pval != 0)
        || (cure_light
            && crate::borg_item_use::device_would_fire(st, TV_STAFF as u32, st.item_val.sv_staff_cure_light))
}

/// borg-reborn-rs (#867, owner: "I threw flasks at the patch immediately"):
/// with `attack_confused_by_direction`, next to an immobile monster whose
/// blow confuses, the cure waits and the attack goes first: the monster
/// confuses again before a cure is worth anything (a grey mushroom patch
/// has speed +10 and 2 HP, monster.txt), while a confused attack still
/// lands 11/32 of the time. Not while the moving monsters near are as
/// dangerous as the HP left, and only while an attack is open (review of
/// #868: afraid, no blow; hallucinating, no item attack; a magic mushroom
/// patch does both, with `SCARE` and `SPORE:HALLU`, monster.txt).
///
/// borg-reborn-rs (#1064, `attack_kill_on_sight_floor_cure`): not when #969's
/// floor declines the attack on sight of that confuser in this think: the
/// attack does not come first, so the cure must not wait for it (Druid
/// 781905420 neither attacked nor cured, and died with 8 CLW).
fn cure_held_for_attack(st: &mut BorgState) -> bool {
    let confused = st.borg.tr(BI_ISCONFUSED) != 0;
    let by_direction = p(Param::attack_confused_by_direction) != 0;
    attack_hold(
        st,
        confused && by_direction,
        |st| immobile_confuser_next_to(st, st.borg.c.y, st.borg.c.x),
        crate::borg_fight_attack::kill_on_sight_floor_declines,
        |st| mobile_danger(st) < st.borg.tr(BI_CURHP) && confused_attack_open(st),
    )
}

/// `cure_held_for_attack` with its tests given, each asked only when the
/// one before passed (review of #1082, P3: the decision tests call it):
/// confused with direction attacks (`armed`), an immobile confuser next to
/// the Borg, #969's floor not declining it (#1064), then the moving danger
/// and an open attack.
fn attack_hold(
    st: &mut BorgState,
    armed: bool,
    confuser: impl FnOnce(&BorgState) -> Option<usize>,
    floor_declines: impl FnOnce(&mut BorgState, usize) -> bool,
    attack_first: impl FnOnce(&mut BorgState) -> bool,
) -> bool {
    if !armed {
        return false;
    }
    let Some(confuser) = confuser(st) else {
        return false;
    };
    !floor_declines(st, confuser) && attack_first(st)
}

/// borg-reborn-rs (#867, review of #868): whether `borg_attack` has an
/// attack to make now: its estimate has a winner with damage or kills. The
/// kills count too: a 2-HP patch caps the damage at 2, which the confused
/// weight (11/32) truncates to 0. The dry run draws the Borg's random numbers
/// and may clear the waiting flag: both are restored, so the check changes
/// nothing (as `throw_first` does).
fn confused_attack_open(st: &mut BorgState) -> bool {
    let (quick, value) = engine::rand_state();
    let waiting = st.borg.goal.waiting;
    let estimate = crate::borg_fight_attack::borg_attack_estimate(st);
    engine::set_rand_state(quick, value);
    st.borg.goal.waiting = waiting;
    estimate.is_some_and(|damage| damage > 0 || st.fight_attack.est_kills > 0.0)
}

/// Choose a free grid outside the reach of immobile threats for the
/// paralyser (#1125) and poison-fight (#1140) policies. An equally dangerous
/// grid qualifies, including when the adjacent paralyser is asleep.
fn best_step_out_of_immobile_reach(st: &mut BorgState) -> Option<usize> {
    let (cy, cx) = (st.borg.c.y, st.borg.c.x);
    let here = borg_danger(st, cy, cx, 1, true, false);
    // borg-reborn-rs (#736, owner): toward the exit. With
    // `caution_immobile_step_to_exit`, among the grids the step may take, the
    // one with the fewest steps to a staircase wins (then the least danger);
    // 0 = the least danger only.
    let to_exit = p(Param::caution_immobile_step_to_exit) != 0;
    let steps = if to_exit { crate::borg_flow_stairs::stair_steps_around(st) } else { [255; 8] };
    let mobile_first = p(Param::caution_immobile_step_mobile_first) != 0;
    let mut best: Option<(usize, (i32, i32, i32))> = None;
    for i in 0..8 {
        let x = cx + i32::from(engine::ddx_ddd(i));
        let y = cy + i32::from(engine::ddy_ddd(i));
        let ag = *st.cave.grid(x, y);
        if !borg_cave_floor_grid(&ag) || lava_forbids_step(st, &ag) || ag.kill != 0 || (ag.trap && !ag.glyph) {
            continue;
        }
        if engine::feat_is_shop(i32::from(ag.feat)) || immobile_attacker_next_to(st, y, x, |race| {
            immobile_attacker(race) && not_protected_from_all(&race_blow_effects(race), |bi| protected(st, bi))
        }).is_some() {
            continue;
        }
        let k = borg_danger(st, y, x, 1, true, false);
        if k > here {
            continue;
        }
        // #837: with `caution_immobile_step_mobile_first`, the danger from the
        // monsters that move there comes before the stairs.
        let mobile = if mobile_first { mobile_danger_at(st, y, x) } else { 0 };
        let key = (mobile, i32::from(steps[i]), k);
        if best.is_none_or(|(_, b)| key < b) {
            best = Some((i, key));
        }
    }
    best.map(|(i, _)| i)
}

/// The common start of the retreat and back-away tests: some danger and
/// not "nasty", or surrounded; not in a Sea of Runes or an anti-summon
/// corridor, not confused, not in a vault, and not too many HP.
///
/// `retreat` selects the strategic-retreat face: it additionally skips the
/// retreat when a lone adjacent monster would die in one blow
/// (`borg_adjacent_kill_in_one_blow`, consumer improvement unit I-001). The
/// back-away face has no such test, as in the C.
fn may_move_away(
    st: &BorgState,
    danger_test: bool,
    nasty: bool,
    borg_surround: bool,
    pos_danger: i32,
    retreat: bool,
) -> bool {
    // borg-reborn-rs (#503): standing against breeders, danger alone does
    // not move the Borg away (it ping-ponged between two grids while worms
    // bit it); being surrounded still does.
    ((danger_test && !nasty && st.borg.no_retreat == 0 && !breeder_stand_here(st))
        || (borg_surround && pos_danger != 0 && surround_danger_asks(st, pos_danger)))
        && !st.borg.morgoth_position
        && borg_timer(st, st.borg.time.antisummon) >= p(Param::caution_move_antisummon_delay)
        && st.borg.tr(BI_ISCONFUSED) == 0
        && !engine::square_isvault(st.borg.c.x, st.borg.c.y)
        && st.borg.tr(BI_CURHP) < p(Param::caution_move_max_hp)
        && !(retreat && borg_adjacent_kill_in_one_blow(st))
}

/// borg-reborn-rs (#934, review of #968): with
/// `caution_poisoned_no_cure_retreat_hp_percent`, poisoned, with no usable
/// poison cure (`has_poison_cure`) and below that percent of the maximum HP,
/// and an escape actually at hand (a staircase underfoot, or a Phase Door the
/// Borg can read or cast: `borg_fast_fragile::escape_available`), the escapes
/// are tried before the strategic retreat. When they decline, the retreat goes
/// on as usual, so a safe step is never thrown away (seed 829474344: 12 CLW
/// drunk against poison, two Phase Doors never read). The screen shows one
/// grade, "Poisoned" (player_timed.txt:255), so the amount is not used. Off at 0.
fn poisoned_escape_first(st: &mut BorgState, pos_danger: i32) -> bool {
    let (hp, max) = (st.borg.tr(BI_CURHP), st.borg.tr(BI_MAXHP));
    let percent = p(Param::caution_poisoned_no_cure_retreat_hp_percent);
    if percent <= 0 || st.borg.tr(BI_ISPOISONED) == 0 || has_poison_cure(st) {
        return false;
    }
    if !poisoned_below(true, hp, max, percent) || !crate::borg_fast_fragile::escape_available(st) {
        return false;
    }
    borg_note(st, &format!("# Poisoned, no cure, HP {hp} of {max} (danger {pos_danger}): the escape before the retreat (#934)"));
    if borg_escape(st, pos_danger) {
        return true;
    }
    borg_note(st, "# Poisoned, no cure: the escape declined, the retreat decides (#934)");
    false
}

/// borg-reborn-rs (#934, review of #968): a poison cure the Borg can use: a
/// Potion of Neutralize Poison or poison-curing food (`BI_ACUREPOIS`), Cure
/// Critical Wounds (`BI_ACCW`, which counts the spell too), Healing, *Healing*
/// or Life (object.txt: each has `CURE:POISONED`), or a Cure Poison or Herbal
/// Curing spell it can cast now.
fn has_poison_cure(st: &BorgState) -> bool {
    let counts = [BI_ACUREPOIS, BI_ACCW, BI_AHEAL, BI_AEZHEAL, BI_ALIFE].map(|t| st.borg.tr(t));
    cure_at_hand(counts, || {
        crate::borg_magic::borg_spell_okay(st, CURE_POISON) || crate::borg_magic::borg_spell_okay(st, HERBAL_CURING)
    })
}

/// borg-reborn-rs (#934): any of the carried poison cures (Neutralize Poison
/// or food, CCW, Healing, *Healing*, Life), else a castable cure spell. Cure
/// Light and Serious Wounds are not cures (object.txt:3156-3190).
fn cure_at_hand(counts: [i32; 5], spell: impl FnOnce() -> bool) -> bool {
    counts.iter().any(|&n| n > 0) || spell()
}

/// borg-reborn-rs (#934): poisoned without a cure and below `percent` of the
/// maximum HP (never at 0).
fn poisoned_below(poisoned_no_cure: bool, hp: i32, max: i32, percent: i32) -> bool {
    percent > 0 && poisoned_no_cure && hp * 100 < max * percent
}

#[cfg(test)]
mod poisoned_retreat_tests {
    #[test]
    fn below_the_percent_only() {
        assert!(super::poisoned_below(true, 69, 96, 75), "829474344 at 95,380");
        assert!(!super::poisoned_below(true, 72, 96, 75), "exactly 75% is not below");
        assert!(!super::poisoned_below(false, 10, 96, 75), "a cure carried, or not poisoned");
        assert!(!super::poisoned_below(true, 10, 96, 0), "off");
    }

    #[test]
    fn every_poison_cure_counts() {
        use super::cure_at_hand;
        // [Neutralize Poison or food, CCW, Healing, *Healing*, Life]
        assert!(cure_at_hand([0, 1, 0, 0, 0], || false), "CCW only (review of #968)");
        assert!(cure_at_hand([2, 0, 0, 0, 0], || false), "Neutralize Poison");
        assert!(cure_at_hand([0, 0, 0, 0, 0], || true), "a castable Herbal Curing");
        assert!(cure_at_hand([0, 0, 0, 1, 0], || false), "*Healing*");
        assert!(!cure_at_hand([0, 0, 0, 0, 0], || false), "Cure Light Wounds only: no cure");
    }
}

/// borg-reborn-rs (#933, review of #967): with `caution_retreat_immobile_kill_turns`,
/// the strategic retreat is not taken (with a note) when the only known
/// monster next to the Borg is an immobile attacker (it cannot follow), the
/// Borg can melee it (not afraid, cursed with fear neither; the record young
/// enough for both this test and the attack's own, `attack_max_target_age`),
/// its melee (the expected damage without targeting bonuses) kills it within
/// that many turns, and the danger here from every monster over those turns
/// stays below `caution_retreat_immobile_danger_percent` of the HP. The attack
/// decides (seed 829474344: a 25-HP white jelly never attacked in 165 turns).
/// Off at 0.
fn immobile_neighbour_veto(st: &mut BorgState) -> bool {
    let turns = p(Param::caution_retreat_immobile_kill_turns);
    if turns <= 0 || st.borg.tr(BI_ISAFRAID) != 0 || st.borg.tr(BI_CRSFEAR) != 0 {
        return false;
    }
    let age = p(Param::caution_one_blow_monster_age).min(p(Param::attack_max_target_age));
    let mut adjacent = (1..i32::from(st.kills.nxt)).filter(|&i| {
        let kill = &st.kills.kills[i as usize];
        kill.r_idx != 0 && borg_timer(st, kill.when) <= age && engine::distance(st.borg.c, kill.pos) == 1
    });
    let (Some(k), None) = (adjacent.next(), adjacent.next()) else {
        return false;
    };
    let kill = st.kills.kills[k as usize];
    if !immobile_attacker(usize::from(kill.r_idx)) {
        return false;
    }
    let damage = crate::borg_fight_attack::melee_milli_per_turn(st, k as usize);
    let Some(need) = turns_to_kill(i32::from(kill.power) * 1000, damage) else {
        return false;
    };
    let hp = st.borg.tr(BI_CURHP).max(1);
    let (cy, cx) = (st.borg.c.y, st.borg.c.x);
    let danger = borg_danger(st, cy, cx, 1, true, false);
    if fight_affordable(need, turns, danger, hp, p(Param::caution_retreat_immobile_danger_percent)) {
        let name = String::from_utf8_lossy(engine::race_name(usize::from(kill.r_idx))).into_owned();
        borg_note(st, &format!("# No retreat: immobile {name} dies in {need} turns, danger {danger} a turn here (#933)"));
        return true;
    }
    false
}

/// borg-reborn-rs (#933, review of #967): a kill in `need` turns, at most
/// `turns`, with `danger` a turn from every monster here over the whole
/// fight below `percent` of `hp`.
fn fight_affordable(need: i32, turns: i32, danger: i32, hp: i32, percent: i32) -> bool {
    need <= turns && i64::from(danger) * i64::from(need) * 100 < i64::from(hp) * i64::from(percent)
}

/// borg-reborn-rs (#933): melee turns to take `power` HP at `damage` a
/// turn; `None` when the blows do nothing.
fn turns_to_kill(power: i32, damage: i32) -> Option<i32> {
    (damage > 0).then(|| (power.max(1) + damage - 1) / damage)
}

#[cfg(test)]
mod immobile_neighbour_tests {
    #[test]
    fn turns_to_kill_rounds_up() {
        assert_eq!(super::turns_to_kill(25, 9), Some(3), "the 25-HP white jelly of 829474344");
        assert_eq!(super::turns_to_kill(25, 25), Some(1));
        assert_eq!(super::turns_to_kill(0, 5), Some(1));
        assert_eq!(super::turns_to_kill(25, 0), None, "no blow lands");
    }

    #[test]
    fn the_whole_fight_must_be_affordable() {
        // 829474344 at 95,190: two turns, danger 36, HP 95, cap 100%.
        assert!(super::fight_affordable(2, 3, 36, 95, 100));
        // Review of #967: three turns at 40% of the HP a turn exhaust it.
        assert!(!super::fight_affordable(3, 3, 40, 100, 100));
        assert!(!super::fight_affordable(4, 3, 1, 100, 100), "too slow a kill");
        assert!(!super::fight_affordable(1, 3, 60, 100, 50), "the cap");
    }
}


/// borg-reborn-rs (#932, #1023): `caution_retreat_oscillation_limit` moves
/// away in a row were each undone: the Borg landed on the grid it stepped
/// to and then came back to (or next to) the grid it had left, each within
/// `caution_retreat_oscillation_thinks` thinks of the last, on one level
/// (seed 829474344: 74 retreats from a white jelly, each undone by the stair
/// flight; 312081895: by the exploration flow). Steps that keep going away
/// (A to B, B to C) never count (review of #966). The next move away is not
/// taken, with one note per think; the escapes, the outmatched cure and the
/// attack decide. Off at 0.
fn retreat_oscillation_veto(st: &mut BorgState) -> bool {
    let limit = p(Param::caution_retreat_oscillation_limit);
    if limit <= 0 {
        return false;
    }
    let m = &st.borg.mon;
    let undone = run_follows(
        m.retreat_level == st.borg.time.level,
        st.borg.time.now - m.retreat_last,
        p(Param::caution_retreat_oscillation_thinks),
        m.retreat_landed,
        st.borg.c,
        m.retreat_from,
        m.retreat_to,
    );
    let run = m.retreat_run;
    if !(undone && i32::from(run) >= limit) {
        return false;
    }
    if st.borg.mon.retreat_noted != st.borg.time.now {
        st.borg.mon.retreat_noted = st.borg.time.now;
        borg_note(st, &format!("# No retreat: {run} moves away in a row from here were undone (#932)"));
    }
    true
}

/// borg-reborn-rs (#1023, review of #966): with the breaker on, a think that
/// finds the Borg on the grid its last move away stepped to confirms the
/// landing. Called at the start of `borg_caution`, before any move.
fn observe_retreat_landing(st: &mut BorgState) {
    if p(Param::caution_retreat_oscillation_limit) <= 0 {
        return;
    }
    let m = &mut st.borg.mon;
    if m.retreat_level == st.borg.time.level && st.borg.c.x == m.retreat_to.x && st.borg.c.y == m.retreat_to.y {
        m.retreat_landed = true;
    }
}

/// borg-reborn-rs (#932, #1023): count the move away just taken from `from`
/// to the grid it steps to (`goal.g`, set by `retreat` and `back_away`).
fn note_retreat_taken(st: &mut BorgState, from: loc) {
    if p(Param::caution_retreat_oscillation_limit) <= 0 {
        return;
    }
    let (now, level) = (st.borg.time.now, st.borg.time.level);
    let to = loc { x: st.borg.goal.g.x, y: st.borg.goal.g.y };
    let thinks = p(Param::caution_retreat_oscillation_thinks);
    let m = &mut st.borg.mon;
    let follows = run_follows(m.retreat_level == level, now - m.retreat_last, thinks, m.retreat_landed, from, m.retreat_from, m.retreat_to);
    m.retreat_run = next_retreat_run(follows, m.retreat_run);
    m.retreat_last = now;
    m.retreat_level = level;
    m.retreat_from = from;
    m.retreat_to = to;
    m.retreat_landed = false;
}

/// borg-reborn-rs (#1023, review of #966): a move away from `start`
/// continues the run when the last one was on this level within `thinks`
/// thinks, its landing was confirmed, and `start` is back at (or next to)
/// the grid it left but not on the grid it stepped to: the Borg returned,
/// it did not go on.
fn run_follows(same_level: bool, gap: BorgTime, thinks: i32, landed: bool, start: loc, prev_from: loc, prev_to: loc) -> bool {
    same_level
        && gap <= thinks
        && landed
        && !(start.x == prev_to.x && start.y == prev_to.y)
        && king_moves(start, prev_from) <= 1
}

/// borg-reborn-rs (#932): the run of moves away after one more.
fn next_retreat_run(follows: bool, run: u16) -> u16 {
    if follows { run.saturating_add(1) } else { 1 }
}

/// borg-reborn-rs (#932): king-move distance between two grids.
fn king_moves(a: loc, b: loc) -> i32 {
    (a.x - b.x).abs().max((a.y - b.y).abs())
}

#[cfg(test)]
mod retreat_oscillation_tests {
    use super::{next_retreat_run, run_follows};
    use crate::headers::z_type_h::loc;

    const fn g(y: i32, x: i32) -> loc {
        loc { x, y }
    }

    /// Plays a sequence of moves away (from, to) with the landing confirmed
    /// or not, each `gap` thinks after the last; returns the run lengths.
    fn runs(moves: &[(loc, loc, bool)], gap: i32, thinks: i32, same_level: bool) -> Vec<u16> {
        let (mut run, mut prev_from, mut prev_to, mut landed, mut first) = (0u16, g(0, 0), g(0, 0), false, true);
        let mut out = Vec::new();
        for &(from, to, lands) in moves {
            let follows = !first && run_follows(same_level, gap, thinks, landed, from, prev_from, prev_to);
            run = next_retreat_run(follows, run);
            out.push(run);
            (prev_from, prev_to, landed, first) = (from, to, lands, false);
        }
        out
    }

    #[test]
    fn going_and_coming_back_counts() {
        // 829474344: 13,95 -> 13,94, the flow walks back to 13,95, again.
        let a = (g(13, 95), g(13, 94), true);
        assert_eq!(runs(&[a, a, a, a], 2, 3, true), vec![1, 2, 3, 4]);
        // The two grids next to the jelly alternate (13,95 and 14,95).
        let b = (g(14, 95), g(14, 94), true);
        assert_eq!(runs(&[a, b, a, b], 2, 3, true), vec![1, 2, 3, 4]);
    }

    #[test]
    fn going_on_never_counts() {
        // A -> B -> C -> D west along a corridor: real progress.
        let m = [(g(5, 10), g(5, 9), true), (g(5, 9), g(5, 8), true), (g(5, 8), g(5, 7), true), (g(5, 7), g(5, 6), true)];
        assert_eq!(runs(&m, 1, 3, true), vec![1, 1, 1, 1]);
    }

    #[test]
    fn no_landing_no_level_no_window_breaks_the_run() {
        let a = (g(13, 95), g(13, 94), true);
        let not_landed = (g(13, 95), g(13, 94), false);
        assert_eq!(runs(&[not_landed, a, a], 2, 3, true), vec![1, 1, 2], "a key that did not land");
        assert_eq!(runs(&[a, a, a], 2, 3, false), vec![1, 1, 1], "another level");
        assert_eq!(runs(&[a, a, a], 4, 3, true), vec![1, 1, 1], "past the window");
        assert_eq!(runs(&[a, a, a], 3, 3, true), vec![1, 2, 3], "the window is inclusive (312081895)");
    }

    #[test]
    fn the_run_saturates() {
        assert_eq!(next_retreat_run(true, u16::MAX), u16::MAX);
    }
}

/// borg-reborn-rs (#931): `caution_stairs_immobile_reach` (the weighted stair
/// flight keeps out of the reach of immobile attackers).
pub(crate) fn stairs_immobile_reach_on() -> bool {
    p(Param::caution_stairs_immobile_reach) != 0
}

/// borg-reborn-rs (#931, second review of #965): the most extra steps the
/// reach-free route may cost over the ordinary one (0: no limit).
pub(crate) fn stairs_immobile_reach_extra_steps() -> i32 {
    p(Param::caution_stairs_immobile_reach_extra_steps)
}

/// borg-reborn-rs (#931): grid (`y`, `x`) is next to a known immobile
/// attacker (its reach: it hits only its eight neighbours, mon-move.c:1586,
/// 1621-1644).
pub(crate) fn in_immobile_reach(st: &BorgState, y: i32, x: i32) -> bool {
    immobile_attacker_next_to(st, y, x, immobile_attacker).is_some()
}

/// borg-reborn-rs (#931, review of #965): the known immobile attacker whose
/// reach (the squares next to it) grid (`y`, `x`) is in, by kill index.
/// Sleeping ones count (they wake as the Borg comes near: the white jelly of
/// 829474344 woke at the first step beside it), and a record counts until the
/// usual bookkeeping drops it; a route the refusal makes impossible falls back
/// to the ordinary search.
pub(crate) fn immobile_reach_of(st: &BorgState, y: i32, x: i32) -> Option<usize> {
    immobile_attacker_next_to(st, y, x, immobile_attacker)
}

/// borg-reborn-rs (#1125): race `r_idx` has a `PARALYZE` blow (27 races in
/// `monster.txt` at 574b618c, from the floating eye at DL1,
/// `monster.txt:694-708`). Not the placeholder race past the last one (#726).
pub(crate) fn race_paralyses(r_idx: usize) -> bool {
    r_idx != 0
        && engine::r_max() != 0
        && r_idx < usize::from(engine::r_max()) - 1
        && !engine::race_flag_has(r_idx, crate::headers::list_mon_race_flags_h::RF_NEVER_BLOW)
        && (0..usize::from(engine::z_info().mon_blows_max))
            .any(|k| engine::race_blow_effect_name(r_idx, k) == Some(b"PARALYZE".as_slice()))
}

/// borg-reborn-rs (#1125): a paralyser is a lock for this Borg: no Free
/// Action (`BI_FRACT`). `mon-blows.c:1017-1025` (574b618c): a PARALYZE blow
/// sets `TMD_PARALYZED` for 3 + 1d(rlev) turns, failed by `OF_FREE_ACT` or a
/// saving throw ("You resist the effects!"), and does at least 1 damage on a
/// paralysed player; `player_timed.txt:216-222`: `NONSTACKING`, so a
/// paralyser as fast as the Borg strikes again as each paralysis ends.
fn paralysis_locks(st: &BorgState) -> bool {
    st.borg.tr(crate::borg_headers::borg_trait_h::BI_FRACT) == 0
}

/// borg-reborn-rs (#1125, owner: "from paralyzing monsters it is necessary
/// to walk away"): the first known monster with a PARALYZE blow on grid
/// (`y`, `x`) or next to it, by kill index, when the Borg has no Free Action.
/// `awake_only` keeps the sleeping ones out; `never_move_only` keeps only
/// those that never move (`NEVER_MOVE`, for which one step out of reach is a
/// full escape).
fn paralyser_next_to(st: &BorgState, y: i32, x: i32, awake_only: bool, never_move_only: bool) -> Option<usize> {
    let kills = &st.kills.kills[..usize::try_from(st.kills.nxt).unwrap_or(0).min(st.kills.kills.len())];
    paralyser_among(
        kills,
        (y, x),
        !paralysis_locks(st),
        (awake_only, never_move_only),
        |r| race_paralyses(r),
        |r| engine::race_flag_has(r, RF_NEVER_MOVE),
    )
}

/// `paralyser_next_to` with the race facts given (#1125's decision tests):
/// the first record, by index from 1, of a live monster on grid `at`
/// (`y`, `x`) or next to it that `paralyses` (and, with `never_move_only`,
/// `never_moves`; with `awake_only`, is awake). None with Free Action.
fn paralyser_among(
    kills: &[crate::borg_flow_kill::BorgKill],
    at: (i32, i32),
    free_action: bool,
    (awake_only, never_move_only): (bool, bool),
    paralyses: impl Fn(usize) -> bool,
    never_moves: impl Fn(usize) -> bool,
) -> Option<usize> {
    if free_action {
        return None;
    }
    let (y, x) = at;
    (1..kills.len()).find(|&i| {
        let kill = &kills[i];
        let r_idx = usize::from(kill.r_idx);
        r_idx != 0
            && (kill.awake || !awake_only)
            && (i32::from(kill.pos.y) - y).abs() <= 1
            && (i32::from(kill.pos.x) - x).abs() <= 1
            && (!never_move_only || never_moves(r_idx))
            && paralyses(r_idx)
    })
}

/// borg-reborn-rs (#1125, point 1, read by `escape_paralyser_fight_lost`):
/// an awake known paralyser is next to the Borg, in the dungeon, and the Borg
/// has no Free Action: the fight is lost whatever the danger says (the
/// floating eye's gaze has no dice, so the danger without fear is 0,
/// `borg_danger.rs:479`). Returns the paralyser's kill index.
pub(crate) fn awake_paralyser_adjacent(st: &BorgState) -> Option<usize> {
    if st.borg.tr(BI_CDEPTH) == 0 {
        return None;
    }
    paralyser_next_to(st, st.borg.c.y, st.borg.c.x, true, false)
}

/// borg-reborn-rs (#1125, point 3): `caution_paralyser_no_reach`. Grid (`x`,
/// `y`) is the grid of a known paralyser, or next to it, and the Borg has no
/// Free Action: no flow enters it (`spread_blocked`), stair flights included.
/// Sleeping and moving ones count. Off: no scan.
pub(crate) fn in_paralyser_reach(st: &BorgState, x: i32, y: i32) -> bool {
    if p(Param::caution_paralyser_no_reach) == 0 || st.borg.tr(BI_CDEPTH) == 0 {
        return false;
    }
    paralyser_next_to(st, y, x, false, false).is_some()
}

/// borg-reborn-rs (#1125, point 4): `caution_remember_never_move`. A
/// never-moving monster's record is kept on its level through the
/// anti-bounce reset (`borg_check_bounciness`) and the expiry of old records
/// (`expire_kills`), until it is seen dead or gone. Race `r_idx` qualifies.
pub(crate) fn remember_never_move(r_idx: usize) -> bool {
    p(Param::caution_remember_never_move) != 0
        && r_idx != 0
        && engine::r_max() != 0
        && r_idx < usize::from(engine::r_max()) - 1
        && engine::race_flag_has(r_idx, RF_NEVER_MOVE)
}

/// borg-reborn-rs (#1147, review of #1148, finding 3): the record of race
/// `r_idx` survives the anti-bounce reset and the 2,000-turn expiry: with
/// `caution_remember_never_move` (#1125) for every monster that never moves,
/// and with `caution_walk_away_immobile` for every walk-away monster, whose
/// reach stays closed only while its record is kept.
pub(crate) fn remember_record(st: &BorgState, r_idx: usize) -> bool {
    // #1762: not a slow walk-away monster: it moves, so an old record is
    // not where it is.
    remember_never_move(r_idx) || walk_away_immobile(st, r_idx)
}

/// borg-reborn-rs (#1125): the next free index (`kills.nxt`) once the
/// records past the last live one are gone: 1 when none is left.
pub(crate) fn kills_tail(kills: &[crate::borg_flow_kill::BorgKill], nxt: i16) -> i16 {
    let mut n = nxt.clamp(1, i16::try_from(kills.len()).unwrap_or(i16::MAX));
    while n > 1 && kills[(n - 1) as usize].r_idx == 0 {
        n -= 1;
    }
    n
}

/// borg-reborn-rs (#1125, point 2): `caution_paralyser_step_away`. Next to a
/// known paralyser that never moves, without Free Action, the first action
/// is a step to a grid out of its reach (out of every immobile attacker's
/// reach, not more dangerous than this one, whatever the anti-bounce count;
/// toward the nearest staircase with `caution_immobile_step_to_exit`):
/// before an attack, a rest, a cure
/// or a Phase Door (`borg_think_dungeon` asks it before the early fight).
/// One step out of a `NEVER_MOVE` monster's reach ends its threat
/// (`mon-move.c:1586`, `1621-1644`: it hits only its eight neighbours).
/// Sleeping ones count (a floating eye has `sleepiness:10`). No step count:
/// the flows can lead back unless `caution_paralyser_no_reach` closes the
/// reach. Returns whether the Borg acted.
pub(crate) fn paralyser_step_away(st: &mut BorgState) -> bool {
    if p(Param::caution_paralyser_step_away) == 0 || st.borg.tr(BI_CDEPTH) == 0 {
        return false;
    }
    let (cy, cx) = (st.borg.c.y, st.borg.c.x);
    let Some(who) = paralyser_next_to(st, cy, cx, false, true) else {
        return false;
    };
    let name = String::from_utf8_lossy(engine::race_name(usize::from(st.kills.kills[who].r_idx))).into_owned();
    let Some(i) = best_step_out_of_immobile_reach(st) else {
        borg_note(st, &format!("# Next to the paralysing {name} without Free Action: no grid out of its reach (#1125)"));
        return false;
    };
    borg_note(st, &format!("# Stepping out of the reach of the paralysing {name}, no Free Action (#1125)"));
    borg_keypress(st, i2d(i32::from(engine::ddd(i))));
    st.borg.goal.type_0 = 0;
    true
}


/// borg-reborn-rs (#1147, owner: "a list of 'walk_away immobile monster'
/// ... with the eye, the patch and the jelly"): `caution_walk_away_immobile`
/// is on, in the dungeon.
pub(crate) fn walk_away_on(st: &BorgState) -> bool {
    p(Param::caution_walk_away_immobile) != 0 && st.borg.tr(BI_CDEPTH) > 0
}

/// #1147: race `r_idx` is a walk-away monster: it never moves, and it is a
/// `ranged` entry of the scary list for this character (the floating eye,
/// the mushroom patches, the jellies: `harness/scary_monsters.txt`), or it
/// paralyses and the Borg has no Free Action (#1125's paralysers). The
/// Borg never melees it (`kept_at_range`, but see `walk_away_cornered`),
/// never walks to it, no flow enters its reach (`in_walk_away_reach`), and
/// next to it the first action is a step away (`walk_away_step`).
///
/// borg-reborn-rs (#1703, owner: "also any never moving monster we might
/// not know"): with `caution_walk_away_unlisted`, also a monster that never
/// moves, is not on the list, and has a blow worse than plain damage that the
/// Borg is not protected from (`unlisted_walk_away`). A brown mold
/// (`SPORE:CONFUSE:1d4`, 68 HP, `monster.txt:1962`) killed Druid 1954553879:
/// it was on no list, so the Borg stood beside it confused for 500 game turns.
///
/// borg-reborn-rs (#1762, owner, 2026-12-05: "treat slow monsters that are
/// dangerous like the never-moving ones"): with `caution_walk_away_slow`,
/// also a monster that moves but is slower than the Borg
/// (`walk_away_slow`), such as creeping copper coins.
pub(crate) fn walk_away_listed(st: &BorgState, r_idx: usize) -> bool {
    walk_away_immobile(st, r_idx) || walk_away_slow(st, r_idx)
}

/// #1147, #1703: `walk_away_listed`'s class of monsters that never move.
/// Their records are kept across the resets (`remember_record`,
/// `stuck_reset_keeps`): a monster that never moves is still where it was
/// seen, one that moves is not.
fn walk_away_immobile(st: &BorgState, r_idx: usize) -> bool {
    walk_away_on(st)
        && r_idx != 0
        && engine::r_max() != 0
        && r_idx < usize::from(engine::r_max()) - 1
        && engine::race_flag_has(r_idx, RF_NEVER_MOVE)
        && walk_away_class(
            scary_ranged_entry(st, r_idx),
            race_paralyses(r_idx) && paralysis_locks(st),
            p(Param::caution_walk_away_unlisted) != 0,
            immobile_attacker(r_idx),
            &race_blow_effects(r_idx),
            |bi| protected(st, bi),
        )
}

/// `walk_away_listed` for a monster that never moves, with its tests given:
/// `listed` (a `ranged` entry of the scary list), `paralyser_locks` (#1125: a
/// paralyser and no Free Action), `on` (#1703's `caution_walk_away_unlisted`),
/// `attacker` (a monster with blows), its blow `effects` and the Borg's
/// protections `has`.
/// borg-reborn-rs (#1703, reviews of #1704): with the switch on, a listed
/// monster is a walk-away monster only while the Borg is not protected from
/// all its blows that do more than damage (#852's `not_protected_from_all`,
/// as `listed_ranged`): a brown mold, listed, is fought again with confusion
/// resistance. With it off, a list entry is enough, as before #1703.
fn walk_away_class(
    listed: bool,
    paralyser_locks: bool,
    on: bool,
    attacker: bool,
    effects: &[&[u8]],
    has: impl Fn(u32) -> bool,
) -> bool {
    (listed && (!on || not_protected_from_all(effects, &has)))
        || paralyser_locks
        || (on && attacker && unlisted_walk_away(effects, &has))
}

/// #1703: a never-moving monster's blows `effects` make it a walk-away
/// monster without a list entry: one of them is worse than plain damage
/// (`annoying_effect`, #713: confusion, fear, poison, paralysis, blindness,
/// hallucination, drains, theft, disenchantment, the elements) and the Borg
/// is not protected from it (`effect_protection`, #852). A grey or yellow
/// mold (`SPORE:HURT` only) stays a target. A brown mold stops being a
/// walk-away monster once the Borg resists confusion.
fn unlisted_walk_away(effects: &[&[u8]], has: impl Fn(u32) -> bool) -> bool {
    unprotected_annoying(effects, has)
}

/// borg-reborn-rs (#1762, owner, 2026-12-05): `caution_walk_away_slow`. Race
/// `r_idx` is a slow walk-away monster: it moves, is no breeder (the worm
/// masses are left to the breeder policies, #675, #882), has blows, is
/// slower than the Borg by at least `caution_walk_away_slow_margin` (the
/// race's speed against the Borg's current speed, `BI_SPEED`, which counts
/// the weight it carries and its temporary speed), and has a blow worse than
/// plain damage the Borg is not protected from (#1703's test). Creeping
/// copper coins (`monster.txt`: speed 100, `TOUCH:POISON:2d4`) killed Ranger
/// 494434901: the Borg stood beside them for six of their turns, quaffing
/// and shooting, though at speed 110 it had two turns for each of theirs
/// (`extract_energy`, `game-world.c:68`: 5 energy a tick at 100, 10 at 110).
///
/// With the default margin of 6 (owner, 2026-12-05: 10 is too strict, a Borg
/// slowed by its load would lose the rule) a speed-100 monster qualifies
/// against a Borg at 106 or more: 7 energy a tick against 5, 1.4 turns for
/// each of the monster's; 2 at 110. Any ratio above 1 puts at least one Borg
/// turn between two of the monster's: when the monster steps next to it,
/// spending its turn, the Borg's next turn comes first and is the one-square
/// step away (`walk_away_step`), so the monster never gets a blow while a
/// square out of its reach is free. With something
/// to shoot (`ranged_means`), the turn after is a shot (`borg_attack`); with
/// nothing, the step starts the leaving (`walk_away_step`).
pub(crate) fn walk_away_slow(st: &BorgState, r_idx: usize) -> bool {
    walk_away_on(st)
        && p(Param::caution_walk_away_slow) != 0
        && r_idx != 0
        && engine::r_max() != 0
        && r_idx < usize::from(engine::r_max()) - 1
        && slow_walk_away_class(
            engine::race_flag_has(r_idx, RF_NEVER_MOVE),
            engine::race_flag_has(r_idx, RF_MULTIPLY),
            !engine::race_flag_has(r_idx, crate::headers::list_mon_race_flags_h::RF_NEVER_BLOW)
                && engine::race_blow(r_idx, 0).is_some(),
            engine::race(r_idx).speed,
            st.borg.tr(BI_SPEED),
            p(Param::caution_walk_away_slow_margin),
            &race_blow_effects(r_idx),
            |bi| protected(st, bi),
        )
}

/// `walk_away_slow` with its tests given: the race `never_move`s (that class
/// is `walk_away_immobile`'s), is a `breeder`, is an `attacker` (has blows),
/// moves at `monster_speed` against the Borg's `borg_speed` with `margin`,
/// and has the blow `effects`; `has` is the Borg's protections.
#[allow(clippy::too_many_arguments)]
fn slow_walk_away_class(
    never_move: bool,
    breeder: bool,
    attacker: bool,
    monster_speed: i32,
    borg_speed: i32,
    margin: i32,
    effects: &[&[u8]],
    has: impl Fn(u32) -> bool,
) -> bool {
    !never_move
        && !breeder
        && attacker
        && monster_speed.saturating_add(margin) <= borg_speed
        && unprotected_annoying(effects, has)
}

/// #1147: the first known walk-away monster on grid (`y`, `x`) or next to
/// it, by kill index.
fn walk_away_next_to(st: &BorgState, y: i32, x: i32) -> Option<usize> {
    let n = usize::try_from(st.kills.nxt).unwrap_or(0).min(st.kills.kills.len());
    (1..n).find(|&i| {
        let kill = &st.kills.kills[i];
        (i32::from(kill.pos.y) - y).abs() <= 1
            && (i32::from(kill.pos.x) - x).abs() <= 1
            && walk_away_listed(st, usize::from(kill.r_idx))
    })
}

/// #1147: grid (`x`, `y`) is a known walk-away monster's grid or next to it:
/// no flow enters it, stair flights included (as #1125's
/// `caution_paralyser_no_reach`), and no flow destination is seeded there.
/// The Borg's own grid is left open by the callers, so a flow can lead out.
/// Off: no scan.
pub(crate) fn in_walk_away_reach(st: &BorgState, x: i32, y: i32) -> bool {
    walk_away_on(st) && walk_away_next_to(st, y, x).is_some()
}

/// borg-reborn-rs (#1727, `caution_walk_away_no_bypass`): two moves stepped
/// Rogue 997402916 into a floating eye's reach although every flow refused
/// it. The dark flows' direct path (`borg_flow_direct`, dark-1 and dark-2)
/// draws a straight line with its own checks (danger, traps, lava), and the
/// stuck think forgot every monster before `borg_twitchy` stepped at
/// random. With the switch on, grid (`x`, `y`) in a walk-away reach is
/// refused to both.
pub(crate) fn walk_away_bypass_refuses(st: &BorgState, x: i32, y: i32) -> bool {
    p(Param::caution_walk_away_no_bypass) != 0 && in_walk_away_reach(st, x, y)
}

/// #1727: the stuck think's monster reset keeps the record of race `r_idx`
/// (a walk-away monster), as the anti-bounce reset does (`remember_record`),
/// so its reach stays closed to the moves that follow.
pub(crate) fn stuck_reset_keeps(st: &BorgState, r_idx: usize) -> bool {
    // #1762: as `remember_record`, the monsters that never move only.
    p(Param::caution_walk_away_no_bypass) != 0 && walk_away_immobile(st, r_idx)
}

/// #1147: a staircase here the Borg may take: up unless the birth option
/// forces descent, down only to a depth it has already reached and when
/// Recall does not restrict it. Which one, if any.
fn walk_away_stair_here(st: &BorgState, x: i32, y: i32) -> Option<u8> {
    let feat = u32::from(st.cave.grid(x, y).feat);
    if feat == FEAT_LESS && !engine::player_opt(OPT_birth_force_descend) {
        Some(b'<')
    } else if feat == FEAT_MORE && !recall_restricts(st) && st.borg.tr(BI_CDEPTH) < st.borg.tr(BI_MAXDEPTH) {
        Some(b'>')
    } else {
        None
    }
}

/// #1147: one candidate square of the step away, with what the owner's order
/// ranks it by ("pick the best square to (try to) step to - with a clean way
/// to the stairs, if possible, if not something not close to monsters,
/// towards a room exit").
#[derive(Clone, Copy, Debug, PartialEq)]
struct WalkAwaySquare {
    /// Index into the eight directions.
    dir: usize,
    /// Steps to a staircase the Borg may take along known floor that never
    /// enters a walk-away monster's reach or passes next to an awake monster
    /// that moves; None when there is no such way.
    clean: Option<u16>,
    /// Danger from the monsters that move within two grids (`mobile_danger_at`).
    mobile: i32,
    /// Steps to the nearest known room exit (a corridor or doorway grid,
    /// `chokepoint`) along known floor out of every walk-away reach.
    exit: Option<u16>,
    /// Known floor grids next to the square (free space: no dead end).
    open: u8,
    /// `borg_danger` of the square.
    danger: i32,
}

/// #1147: the owner's strict order. First a square with a clean way to the
/// stairs (the fewest steps, then the least danger); otherwise the least
/// danger from monsters that move, then the nearest room exit, then the
/// most free space, then the least danger.
fn walk_away_rank(squares: &[WalkAwaySquare]) -> Option<WalkAwaySquare> {
    let key = |s: &WalkAwaySquare| match s.clean {
        Some(d) => (0, i32::from(d), 0, 0, 0, s.danger),
        None => (1, 0, s.mobile, s.exit.map_or(i32::MAX, i32::from), -i32::from(s.open), s.danger),
    };
    squares.iter().copied().min_by_key(key)
}

/// #1147: a grid a walk-away route may cross: known floor, and not lava the
/// Borg may not walk on (review of #1148, finding 4).
fn route_floor(floor: bool, known: bool, lava_forbidden: bool) -> bool {
    floor && known && !lava_forbidden
}

/// #1147: steps from the nearest source to every grid of a `w` by `h` map
/// (row-major), moving in the eight directions over `passable` grids;
/// `u16::MAX` where none reaches.
fn grid_steps(w: usize, h: usize, passable: &[bool], sources: &[usize]) -> Vec<u16> {
    let mut dist = vec![u16::MAX; w * h];
    let mut queue = std::collections::VecDeque::new();
    for &s in sources {
        if s < dist.len() && passable[s] && dist[s] == u16::MAX {
            dist[s] = 0;
            queue.push_back(s);
        }
    }
    while let Some(c) = queue.pop_front() {
        let (cx, cy) = ((c % w) as i32, (c / w) as i32);
        for (dx, dy) in NEIGHBOURS {
            let (nx, ny) = (cx + dx, cy + dy);
            if nx < 0 || ny < 0 || nx >= w as i32 || ny >= h as i32 {
                continue;
            }
            let n = ny as usize * w + nx as usize;
            if passable[n] && dist[n] == u16::MAX {
                dist[n] = dist[c].saturating_add(1);
                queue.push_back(n);
            }
        }
    }
    dist
}

/// #1147: the square `walk_away_step` steps to, if any, and why. A
/// candidate is a free known floor grid with no trap, not a shop, out of
/// every immobile attacker's and every walk-away monster's reach, and not
/// more dangerous than here (as #1125's step: the bounce count does not
/// apply, one step out of a monster that never moves cannot bounce).
fn walk_away_best_step(st: &mut BorgState) -> Option<(usize, String)> {
    let (cy, cx) = (st.borg.c.y, st.borg.c.x);
    let here = borg_danger(st, cy, cx, 1, true, false);
    let (w, h) = (AUTO_MAX_X as usize, AUTO_MAX_Y as usize);
    // Known floor out of every walk-away reach, and the grids next to an
    // awake monster that moves.
    let mut reach = vec![false; w * h];
    let mut mover = vec![false; w * h];
    let n = usize::try_from(st.kills.nxt).unwrap_or(0).min(st.kills.kills.len());
    for i in 1..n {
        let kill = st.kills.kills[i];
        let r_idx = usize::from(kill.r_idx);
        if r_idx == 0 || engine::r_max() == 0 || r_idx >= usize::from(engine::r_max()) - 1 {
            continue;
        }
        let listed = walk_away_listed(st, r_idx);
        let moving = kill.awake && !engine::race_flag_has(r_idx, RF_NEVER_MOVE);
        if !listed && !moving {
            continue;
        }
        for dy in -1..=1 {
            for dx in -1..=1 {
                let (x, y) = (i32::from(kill.pos.x) + dx, i32::from(kill.pos.y) + dy);
                if x >= 0 && y >= 0 && (x as usize) < w && (y as usize) < h {
                    let g = y as usize * w + x as usize;
                    if listed {
                        reach[g] = true;
                    } else {
                        mover[g] = true;
                    }
                }
            }
        }
    }
    let floor: Vec<bool> = (0..w * h)
        .map(|g| {
            let (x, y) = ((g % w) as i32, (g / w) as i32);
            let ag = st.cave.grid(x, y);
            // Review of #1148, finding 4: lava the Borg may not cross is no
            // way to the stairs (the stair flow and the step refuse it too).
            route_floor(borg_cave_floor_grid(ag), u32::from(ag.feat) != FEAT_NONE, lava_forbids_step(st, ag))
        })
        .collect();
    let open: Vec<bool> = (0..w * h).map(|g| floor[g] && !reach[g]).collect();
    let clean_way: Vec<bool> = (0..w * h).map(|g| open[g] && !mover[g]).collect();
    let stairs: Vec<usize> = (0..w * h)
        .filter(|&g| clean_way[g] && walk_away_stair_here(st, (g % w) as i32, (g / w) as i32).is_some())
        .collect();
    let to_stairs = grid_steps(w, h, &clean_way, &stairs);
    let passable = |x: i32, y: i32| x >= 0 && y >= 0 && (x as usize) < w && (y as usize) < h && floor[y as usize * w + x as usize];
    let exits: Vec<usize> = (0..w * h)
        .filter(|&g| open[g] && chokepoint(&passable, loc { x: (g % w) as i32, y: (g / w) as i32 }))
        .collect();
    let to_exit = grid_steps(w, h, &open, &exits);
    let mut squares = Vec::new();
    for i in 0..8 {
        let x = cx + i32::from(engine::ddx_ddd(i));
        let y = cy + i32::from(engine::ddy_ddd(i));
        if !engine::square_in_bounds_fully(x, y) {
            continue;
        }
        let ag = *st.cave.grid(x, y);
        if !borg_cave_floor_grid(&ag) || lava_forbids_step(st, &ag) || ag.kill != 0 || (ag.trap && !ag.glyph) {
            continue;
        }
        if engine::feat_is_shop(i32::from(ag.feat)) || immobile_attacker_next_to(st, y, x, immobile_attacker).is_some() || walk_away_next_to(st, y, x).is_some() {
            continue;
        }
        let danger = borg_danger(st, y, x, 1, true, false);
        if danger > here {
            continue;
        }
        let g = y as usize * w + x as usize;
        let steps = |d: &[u16]| (d[g] != u16::MAX).then_some(d[g]);
        let free = NEIGHBOURS.iter().filter(|&&(dx, dy)| passable(x + dx, y + dy)).count() as u8;
        let mobile = mobile_danger_at(st, y, x);
        squares.push(WalkAwaySquare { dir: i, clean: steps(&to_stairs), mobile, exit: steps(&to_exit), open: free, danger });
    }
    let best = walk_away_rank(&squares)?;
    let why = match best.clean {
        Some(d) => format!("a clean way to the stairs, {d} steps"),
        None => format!(
            "no clean way to the stairs; danger from movers {}, room exit {}, {} open neighbours",
            best.mobile,
            best.exit.map_or("unknown".to_string(), |e| format!("{e} steps")),
            best.open
        ),
    };
    Some((best.dir, why))
}

/// #1147 (review of #1148, finding 2): a confusion cure for a cornered
/// Borg: a Cure Mind mushroom, Cure Serious or Critical Wounds, else Cure
/// Light Wounds (20 turns of confusion, object.txt).
fn walk_away_confusion_cure(st: &mut BorgState) -> bool {
    borg_eat(st, TV_MUSHROOM as i32, st.item_val.sv_mush_cure_mind)
        || borg_quaff_potion(st, st.item_val.sv_potion_cure_serious)
        // Re-review of #1148, finding 1: the emergency path, so the last
        // Cure Critical Wounds is drunk before a blow is allowed (the
        // ordinary path keeps a stock of two).
        || borg_quaff_crit(st, true)
        || borg_quaff_potion(st, st.item_val.sv_potion_cure_light)
}

/// #1147 (review of #1148, finding 2): Phase Door for a cornered Borg: an
/// activation, a scroll, or the spell. Re-review, finding 2: through the one
/// Phase Door decision (`phase_door`, docs/PHASE-DOOR.md) as its own site,
/// with the danger site's landing test (`escape_phase_tolerance`,
/// `escape_phase_horizon`), so the teleport block, #584's adjacent rule and
/// #1066's never-seen landings apply as everywhere else.
fn walk_away_phase(st: &mut BorgState) -> bool {
    let danger = borg_danger(st, st.borg.c.y, st.borg.c.x, 1, true, false);
    let check = crate::borg_escape::PhaseCheck::Landing {
        tolerance: p(Param::escape_phase_tolerance),
        horizon: p(Param::escape_phase_horizon),
    };
    crate::borg_escape::phase_door(st, crate::borg_escape::PhaseSite::WalkAwayCornered, check, Some(danger), |st| {
        borg_activate_item(st, st.act.tele_phase)
            || borg_read_scroll(st, st.item_val.sv_scroll_phase_door)
            || borg_spell_fail(st, PHASE_DOOR, p(Param::caution_walk_away_phase_fail))
    })
}

/// borg-reborn-rs (#1147): `caution_walk_away_immobile`. Next to a known
/// walk-away monster (`walk_away_listed`), awake or asleep, the first
/// action of the dungeon think (`borg_think_dungeon`, after #1125's
/// paralyser step) is to leave its reach: on a staircase the Borg may take,
/// it takes it (#1139: stepping off the stairs and back killed two Borgs);
/// otherwise a step to the square the owner's order ranks best
/// (`walk_away_rank`). Confused too: a confused step goes astray 75% of the
/// time (`player-util.c:1358`), yet next to a patch three of the eight
/// directions leave its reach, so about half the steps still get out,
/// against a confused blow that misses the patch as often. With no square
/// out of reach, the think is marked cornered (`walk_away_cornered`) and the
/// rest of the think decides (cures, Phase Door, and a blow at the monster
/// as the last resort). Returns whether the Borg acted.
pub(crate) fn walk_away_step(st: &mut BorgState) -> bool {
    // #1762 (owner, 2026-12-05: "not having the normal think is a recipe for
    // disaster"): with `caution_walk_away_slow_first` 0, only the monsters
    // that never move here, first in the think; a slow one's step waits for
    // the think's survival checks (`slow_walk_away_step`). With 1, both here.
    if slow_first() {
        walk_away_act(st, walk_away_listed)
    } else {
        walk_away_act(st, |st, r| walk_away_immobile(st, r))
    }
}

/// #1762: `caution_walk_away_slow_first`: the slow walk-away step comes
/// first in the think (with the never-moving one), not after `borg_caution`.
fn slow_first() -> bool {
    p(Param::caution_walk_away_slow_first) != 0
}

/// borg-reborn-rs (#1762): `walk_away_step` for a slow walk-away monster,
/// asked after `borg_caution` (`borg_think_dungeon`), so the escapes, the
/// heals and Phase Door, with the danger that knows whether the monster can
/// strike before the Borg's next action (`slow_cannot_strike_first`), come
/// first. Then the staircase underfoot, the hit and run, the step back, the
/// cornered path, as for the monsters that never move.
pub(crate) fn slow_walk_away_step(st: &mut BorgState) -> bool {
    !slow_first() && walk_away_act(st, walk_away_slow)
}

/// #1147, #1762: the walk-away action next to a monster of the class `class`.
fn walk_away_act(st: &mut BorgState, class: impl Fn(&BorgState, usize) -> bool) -> bool {
    if !walk_away_on(st) {
        return false;
    }
    let (cy, cx) = (st.borg.c.y, st.borg.c.x);
    let n = usize::try_from(st.kills.nxt).unwrap_or(0).min(st.kills.kills.len());
    let Some(who) = (1..n).find(|&i| {
        let kill = &st.kills.kills[i];
        (i32::from(kill.pos.y) - cy).abs() <= 1
            && (i32::from(kill.pos.x) - cx).abs() <= 1
            && kill.r_idx != 0
            && class(st, usize::from(kill.r_idx))
    }) else {
        return false;
    };
    let name = String::from_utf8_lossy(engine::race_name(usize::from(st.kills.kills[who].r_idx))).into_owned();
    if let Some(stair) = walk_away_stair_here(st, cx, cy) {
        let way = if stair == b'<' { "up" } else { "down" };
        borg_note(st, &format!("# Walk-away: next to the {name} on a staircase, leaving {way} (#1147)"));
        borg_keypress(st, key(stair));
        return true;
    }
    // borg-reborn-rs (#1727): the last-resort melee of a dead end goes on
    // (`walk_away_dead_end`): no step away, the think is cornered, so the
    // attack may strike. A staircase underfoot comes first (review of #1734,
    // finding 2: the approach may land on one).
    if dead_end_melee_holds(st, who) {
        borg_note(st, &format!("# Walk-away: next to the {name} in a dead end with no escape left: the last-resort melee goes on (#1727)"));
        return false;
    }
    // borg-reborn-rs (#1762, `caution_walk_away_slow_hit`): hit and run. A
    // slow monster that has just stepped next to the Borg spent its turn
    // coming in; with two turns to its one the Borg hits it, and its next
    // think steps back before the monster acts again.
    let r_idx = usize::from(st.kills.kills[who].r_idx);
    let slow = walk_away_slow(st, r_idx);
    let hits = slow && slow_hit_able(st, who);
    // Review of #1764, finding 5: the square to step back to is found before
    // the blow. With none, no blow: the cornered path below (cure, Phase
    // Door, the last-resort blow) decides at once.
    let step = walk_away_best_step(st);
    if hits
        && step.is_some()
        && hit_and_run(
            slow_arrived(st, who),
            walk_away_adjacent_count(st, cy, cx) == 1,
            ranger_kites(st),
        )
    {
        let pos = st.kills.kills[who].pos;
        borg_note(st, &format!("# Walk-away: the slow {name} stepped in, a blow before stepping back (#1762)"));
        let dir = crate::borg_flow_misc::borg_extract_dir(cy, cx, pos.y, pos.x);
        borg_keypress(st, key(b'+'));
        borg_keypress(st, i2d(dir));
        st.borg.goal.type_0 = 0;
        return true;
    }
    match step {
        Some((i, why)) => {
            borg_note(st, &format!("# Walk-away step from the {name}: {why} (#1147)"));
            borg_keypress(st, i2d(i32::from(engine::ddd(i))));
            st.borg.goal.type_0 = 0;
            // borg-reborn-rs (#1762): a slow walk-away monster follows. The
            // Borg hits it when it comes in (above), or keeps its distance
            // and shoots (`borg_attack` on the turns between); with neither,
            // it leaves the level, and the slow monster falls behind.
            if slow_leaves(slow, crate::borg_fight_attack::ranged_means(st), hits) {
                start_leaving(st, &format!("# Leaving (walk-away: the slow {name} follows and nothing can shoot it, #1762)"));
            }
            true
        }
        None => {
            // Review of #1148, finding 2: the owner's fallback before the
            // blow. Confused, a confusion cure (a Cure Light Wounds takes 20
            // turns off, object.txt); clear-headed, Phase Door (a confused
            // Borg cannot read, player-util.c:1182). Only then the blow.
            if st.borg.tr(BI_ISCONFUSED) != 0 {
                if walk_away_confusion_cure(st) {
                    borg_note(st, &format!("# Walk-away: cornered next to the {name}, curing the confusion first (#1147)"));
                    return true;
                }
            } else if walk_away_phase(st) {
                borg_note(st, &format!("# Walk-away: cornered next to the {name}, Phase Door (#1147)"));
                return true;
            }
            st.borg.mon.walk_away_cornered = Some(st.borg.time.now);
            borg_note(st, &format!("# Walk-away: next to the {name} with no square out of its reach, no cure and no Phase Door; a blow at it is the last resort (#1147)"));
            false
        }
    }
}

/// #1762: after the step away from a `slow` walk-away monster, the Borg
/// leaves the level when it has no ranged attack (`shoots`) and cannot hit
/// and run (`hits`); otherwise it stays.
fn slow_leaves(slow: bool, shoots: bool, hits: bool) -> bool {
    slow && !shoots && !hits
}

/// borg-reborn-rs (#1762, owner, 2026-12-05: "as a player I would not use
/// projectiles, I would hit, walk back, hit, walk back ... unless I am a
/// ranger"): the blow of the hit and run. Only when the monster `arrived`
/// next to the Borg on its own turn since the Borg's last action (so the
/// Borg's next action, the step back, comes before the monster's next one),
/// it is the only walk-away monster next to the Borg (`alone`), and the Borg
/// is not a Ranger with something to shoot (`ranger_kites`: it keeps its
/// distance and shoots). Otherwise the step back.
fn hit_and_run(arrived: bool, alone: bool, ranger_kites: bool) -> bool {
    arrived && alone && !ranger_kites
}

/// #1762: the switch is on, the Borg can strike (not confused: a confused
/// blow goes astray; not afraid), and it gets two turns for each of the
/// slow monster's (`two_turns`, with `caution_walk_away_slow_hit_speed_bonus`).
/// The class is the race's speed (`walk_away_slow`); the timing is the
/// monster's current speed, with a Haste or Slow seen on it
/// (`current_monster_speed`, review of #1764, finding 1).
fn slow_hit_able(st: &BorgState, who: usize) -> bool {
    p(Param::caution_walk_away_slow_hit) != 0
        && st.borg.tr(BI_ISCONFUSED) == 0
        && st.borg.tr(BI_ISAFRAID) == 0
        && st.borg.tr(BI_CRSFEAR) == 0
        && two_turns(
            energy_at(st.borg.tr(BI_SPEED).saturating_add(p(Param::caution_walk_away_slow_hit_speed_bonus))),
            energy_at(current_monster_speed(&st.kills.kills[who])),
        )
}

/// `extract_energy` (`game-world.c:68`) at `speed`, clamped to the table.
fn energy_at(speed: i32) -> i32 {
    i32::from(engine::extract_energy(speed.clamp(0, 199) as usize))
}

/// #1762 (owner, 2026-12-05: "add 3 to the speed of the borg; a -1 or -2
/// does not change substantially the logic"): the Borg's energy a tick is at
/// least twice the monster's. Each gains its `extract_energy` a game tick
/// and acts at 100 (`game-world.c:1092`, `mon-move.c:1929`), so after the
/// monster's move the Borg acts twice before its next one: the blow, then
/// the step back. The Borg's speed counts `caution_walk_away_slow_hit_speed_bonus`
/// more: a Borg at 107 (7 against 5) hits as at 110, and the monster may
/// now and then strike once before the step back.
///
/// Review of #1764, finding 2, accepted (owner, 2026-12-05: "avoid most
/// hits, not all hits"): energy comes in whole ticks and the monster's is
/// random at birth (`mon-make.c:1164`), so even at exactly 2:1 a rate that
/// does not divide 100 (18 against 9) can let the monster act once before
/// the step back. At the common 10 against 5 it cannot.
fn two_turns(borg_energy: i32, monster_energy: i32) -> bool {
    borg_energy >= monster_energy.saturating_mul(2)
}

/// #1762: a Ranger (`CLASS_RANGER`, class 7) with something to shoot or throw.
fn ranger_kites(st: &BorgState) -> bool {
    st.borg.tr(BI_CLASS) == 7 && crate::borg_fight_attack::ranged_means(st)
}

/// #1762: how many known walk-away monsters stand next to grid (`y`, `x`).
fn walk_away_adjacent_count(st: &BorgState, y: i32, x: i32) -> usize {
    let n = usize::try_from(st.kills.nxt).unwrap_or(0).min(st.kills.kills.len());
    (1..n)
        .filter(|&i| {
            let kill = &st.kills.kills[i];
            (i32::from(kill.pos.y) - y).abs() <= 1
                && (i32::from(kill.pos.x) - x).abs() <= 1
                && walk_away_listed(st, usize::from(kill.r_idx))
        })
        .count()
}

/// #1762: the last look is the Borg's previous action: `delta` game ticks
/// ago, no more than one action's worth at `borg_energy` a tick (100 energy
/// an action, `constants.txt` `move-energy`). An older look may hide a
/// monster that came in several turns ago and is about to strike.
///
/// Review of #1764, finding 6, accepted (owner: "avoid most hits"): this is
/// an upper bound in ticks, not proof that the look is from the previous
/// action. Two cheap actions in the same span, or a speed change between
/// them, can pass it.
fn look_fresh(delta: i32, borg_energy: i32) -> bool {
    borg_energy > 0 && (0..100 + borg_energy).contains(&delta.saturating_mul(borg_energy))
}

/// borg-reborn-rs (#1762): the look of this think, asked at the top of the
/// dungeon think (`borg_think_dungeon`, before `walk_away_step`): which slow
/// walk-away monsters stepped since the Borg's previous action
/// (`slow_arrivals`), kept for this game turn (`slow_arrived`).
pub(crate) fn slow_walk_away_look(st: &mut BorgState) {
    if !walk_away_on(st) || p(Param::caution_walk_away_slow) == 0 {
        st.borg.mon.slow_arrived_len = 0;
        return;
    }
    let arrived = slow_arrivals(st);
    let mut list = [0u16; 16];
    let len = arrived.len().min(list.len());
    for (k, &i) in arrived.iter().take(len).enumerate() {
        list[k] = i as u16;
    }
    st.borg.mon.slow_arrived = list;
    st.borg.mon.slow_arrived_len = len as u8;
    st.borg.mon.slow_arrived_turn = Some(engine::game_turn());
}

/// #1762: kill `i` stepped since the Borg's previous action, by this game
/// turn's look.
fn slow_arrived(st: &BorgState, i: usize) -> bool {
    st.borg.mon.slow_arrived_turn == Some(engine::game_turn())
        && st.borg.mon.slow_arrived[..usize::from(st.borg.mon.slow_arrived_len)].iter().any(|&k| usize::from(k) == i)
}

/// borg-reborn-rs (#1762, owner, 2026-12-05: "having the danger function of
/// a slow monster dependent on whether it is going to hit next round or
/// not"): `caution_walk_away_slow_timing`. Kill `i` (`kill`, on its recorded
/// grid) is a slow walk-away monster that has just stepped, spending its
/// turn, and the Borg gets two turns for each of its own (`two_turns`, with
/// `caution_walk_away_slow_hit_speed_bonus`): it cannot act, strike or cast,
/// before the Borg's next action. `borg_danger` prices it 0 for that action
/// (`c` 1), on any grid; for more actions it prices it as before. Unsure
/// (first contact, an old look, a slower Borg): as before.
pub(crate) fn slow_cannot_strike_first(st: &BorgState, i: i32, kill: &crate::borg_flow_kill::BorgKill) -> bool {
    p(Param::caution_walk_away_slow_timing) != 0
        && i > 0
        && usize::try_from(i).is_ok_and(|i| {
            i < st.kills.kills.len()
                && st.kills.kills[i].pos == kill.pos
                && slow_arrived(st, i)
                && walk_away_slow(st, usize::from(kill.r_idx))
        })
        && two_turns(
            energy_at(st.borg.tr(BI_SPEED).saturating_add(p(Param::caution_walk_away_slow_hit_speed_bonus))),
            energy_at(current_monster_speed(kill)),
        )
}

/// #1762: the kill indices of the slow walk-away monsters that came next to
/// the Borg since the last look, if that look is fresh (`look_fresh`), and
/// the new look: the slow walk-away monsters within three grids, nearest
/// first, so a crowd fills the list from the grids next to the Borg (review
/// of #1764, finding 6). A monster the last look did not have (first
/// contact, a mimic just revealed, a reused record of another race) has not
/// arrived.
fn slow_arrivals(st: &mut BorgState) -> Vec<usize> {
    let turn = engine::game_turn();
    let fresh = st
        .borg
        .mon
        .slow_seen_turn
        .is_some_and(|t| look_fresh(turn.saturating_sub(t), energy_at(st.borg.tr(BI_SPEED))));
    let before: Vec<(u16, u16, i32, i32)> = st.borg.mon.slow_seen[..usize::from(st.borg.mon.slow_seen_len)].to_vec();
    let mut near: Vec<(i32, usize)> = Vec::new();
    if p(Param::caution_walk_away_slow_hit) != 0 || p(Param::caution_walk_away_slow_timing) != 0 {
        let n = usize::try_from(st.kills.nxt).unwrap_or(0).min(st.kills.kills.len());
        for i in 1..n {
            let kill = st.kills.kills[i];
            let d = engine::distance(st.borg.c, kill.pos);
            if d <= 3 && walk_away_slow(st, usize::from(kill.r_idx)) {
                near.push((d, i));
            }
        }
    }
    near.sort_unstable();
    let mut look = [(0u16, 0u16, 0i32, 0i32); 16];
    let mut len = 0usize;
    let mut arrived = Vec::new();
    for &(_, i) in &near {
        let kill = st.kills.kills[i];
        let (x, y) = (i32::from(kill.pos.x), i32::from(kill.pos.y));
        let adjacent = (y - st.borg.c.y).abs() <= 1 && (x - st.borg.c.x).abs() <= 1;
        if fresh && adjacent && moved_since(&before, i, kill.r_idx, x, y) {
            arrived.push(i);
        }
        if len < look.len() {
            look[len] = (i as u16, kill.r_idx, x, y);
            len += 1;
        }
    }
    st.borg.mon.slow_seen = look;
    st.borg.mon.slow_seen_len = len as u8;
    st.borg.mon.slow_seen_turn = Some(turn);
    arrived
}

/// #1762: kill `i` of race `r_idx`, now at (`x`, `y`), was in the last look,
/// with the same race, on another grid.
fn moved_since(before: &[(u16, u16, i32, i32)], i: usize, r_idx: u16, x: i32, y: i32) -> bool {
    before.iter().any(|&(k, r, bx, by)| usize::from(k) == i && r == r_idx && (bx, by) != (x, y))
}

/// #1762 (review of #1764, finding 4): a kill record is forgotten and its
/// slot may go to another monster; the last look and its arrivals end.
pub(crate) fn slow_kill_forgotten(st: &mut BorgState) {
    st.borg.mon.slow_seen_len = 0;
    st.borg.mon.slow_arrived_len = 0;
}

/// #1762 (review of #1764, finding 3): `borg_danger` for a check about the
/// Borg's very next action, the only kind that may price a slow monster
/// that has just stepped in at 0 (`slow_cannot_strike_first`).
fn with_slow_timing<T>(st: &mut BorgState, f: impl FnOnce(&mut BorgState) -> T) -> T {
    let was = st.borg.mon.slow_timing_now;
    st.borg.mon.slow_timing_now = true;
    let out = f(st);
    st.borg.mon.slow_timing_now = was;
    out
}

/// borg-reborn-rs (#1727, owner, 2026-12-03): `caution_walk_away_dead_end` is
/// on, with `caution_walk_away_immobile`, in the dungeon.
fn dead_end_on(st: &BorgState) -> bool {
    walk_away_on(st) && p(Param::caution_walk_away_dead_end) != 0
}

/// #1727: what a grid is to the dead-end test.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PocketCell {
    /// Not walked: a wall, or lava the Borg may not walk on.
    Wall,
    /// Known floor out of every walk-away reach.
    Floor,
    /// A way on that passes no walk-away monster: a staircase, a grid never
    /// seen (a frontier to explore), a closed door or rubble.
    Exit,
    /// A floor grid in a walk-away monster's reach.
    Reach,
    /// A grid in a walk-away monster's reach that is itself a way on: a
    /// staircase, a grid never seen, a closed door or rubble (re-review of
    /// #1734, finding 1: a staircase next to the eye can be the only exit).
    ReachExit,
}

/// #1727: the cell of a grid with terrain `feat`, `walkable` (a floor grid
/// the Borg may step on: `borg_cave_floor_grid`, not forbidden lava) and
/// `in_reach` (on or next to a known walk-away monster).
fn pocket_cell(feat: u32, walkable: bool, in_reach: bool) -> PocketCell {
    let unknown = feat == FEAT_NONE;
    let opening = feat == FEAT_CLOSED || feat == FEAT_RUBBLE;
    let stair = feat == FEAT_LESS || feat == FEAT_MORE;
    if in_reach {
        if unknown || stair || opening {
            PocketCell::ReachExit
        } else if walkable {
            PocketCell::Reach
        } else {
            PocketCell::Wall
        }
    } else if unknown || stair || opening {
        PocketCell::Exit
    } else if walkable {
        PocketCell::Floor
    } else {
        PocketCell::Wall
    }
}

/// #1727, conditions 1 and 2: the dead end around grid `start` of a `w` by
/// `h` map of `cells` (row-major). The pocket is every Floor grid reachable
/// from `start` over Floor grids (in the eight directions); its ways out are
/// the Reach grids next to it from which Reach grids lead on to a grid off
/// the pocket (`leads_on`; review of #1734, finding 4: a reach grid that
/// leads only to walls and the monster is no way out). A dead end is a
/// pocket with no Exit in it or next to it (no staircase, nothing left to
/// explore, no door or rubble to open), with at least one way out: every
/// way off it passes a walk-away monster. Returns the pocket and the ways
/// out, in a fixed order; None when `start` is not Floor or the pocket is no
/// such dead end (a sealed alcove included).
fn dead_end_pocket(w: usize, h: usize, cells: &[PocketCell], start: usize) -> Option<(Vec<usize>, Vec<usize>)> {
    if cells.get(start) != Some(&PocketCell::Floor) {
        return None;
    }
    let mut seen = vec![false; w * h];
    let mut pocket = vec![start];
    let mut ways = Vec::new();
    seen[start] = true;
    let mut i = 0;
    while i < pocket.len() {
        let c = pocket[i];
        i += 1;
        let (cx, cy) = ((c % w) as i32, (c / w) as i32);
        for (dx, dy) in NEIGHBOURS {
            let (nx, ny) = (cx + dx, cy + dy);
            if nx < 0 || ny < 0 || nx >= w as i32 || ny >= h as i32 {
                continue;
            }
            let n = ny as usize * w + nx as usize;
            match cells[n] {
                PocketCell::Exit => return None,
                PocketCell::Floor if !seen[n] => {
                    seen[n] = true;
                    pocket.push(n);
                }
                PocketCell::Reach | PocketCell::ReachExit if !seen[n] => {
                    seen[n] = true;
                    ways.push(n);
                }
                _ => {}
            }
        }
    }
    ways.retain(|&g| leads_on(w, h, cells, &seen, g));
    (!ways.is_empty()).then_some((pocket, ways))
}

/// #1727 (review of #1734, finding 4): from Reach grid `way`, Reach grids
/// (the monster's own grid among them: killing it opens a corridor it
/// fills) lead to an Exit or to a Floor grid off the pocket (`pocket`
/// marks the pocket's grids and the ways already met). A ReachExit, the way
/// itself included, is a way on (re-review, finding 1).
fn leads_on(w: usize, h: usize, cells: &[PocketCell], pocket: &[bool], way: usize) -> bool {
    if cells[way] == PocketCell::ReachExit {
        return true;
    }
    let mut seen = vec![false; w * h];
    let mut queue = vec![way];
    seen[way] = true;
    while let Some(c) = queue.pop() {
        let (cx, cy) = ((c % w) as i32, (c / w) as i32);
        for (dx, dy) in NEIGHBOURS {
            let (nx, ny) = (cx + dx, cy + dy);
            if nx < 0 || ny < 0 || nx >= w as i32 || ny >= h as i32 {
                continue;
            }
            let n = ny as usize * w + nx as usize;
            match cells[n] {
                PocketCell::Exit | PocketCell::ReachExit => return true,
                PocketCell::Floor if !pocket[n] => return true,
                PocketCell::Reach if !seen[n] => {
                    seen[n] = true;
                    queue.push(n);
                }
                _ => {}
            }
        }
    }
    false
}

/// #1727: no attack results from here: `estimate` is
/// `borg_attack_estimate`'s (the winner's damage, every target in view and
/// every attack kind: a launcher with ammunition, a throw, a wand, a rod, a
/// spell, a blow). No line of fire, no ammunition, and #736's
/// `attack_mobile_threat_first` taking the immobile monsters off the list
/// with nothing else to attack all leave no attack. With an attack, the
/// ordinary think shoots before the rule is asked.
fn dead_end_no_attack_here(estimate: Option<i32>) -> bool {
    estimate.is_none_or(|damage| damage <= 0)
}

/// #1727, condition 3 (owner, 2026-12-03: "carries none, or can't shoot from
/// anywhere"): with no attack from here, a carried missile (`carries`) still
/// keeps the escapes back while a grid of the dead end nearer the monster
/// has a line of fire to it (`firing_step`): the Borg walks there. Without a
/// missile, or with no such grid, condition 3 holds.
fn dead_end_no_missile(carries: bool, firing_step: bool) -> bool {
    !carries || !firing_step
}

/// #1727, the order's third step (owner, 2026-12-03: "as soon as escapes run
/// out"): the blow at the blocking monster, only with no escape item left
/// (Phase Door, Word of Recall) and no other monster in view.
fn dead_end_melee_allowed(escapes_left: bool, alone: bool) -> bool {
    !escapes_left && alone
}

/// #1727: the dead end the Borg stands in (`dead_end_pocket` on the known
/// map), with the kill index of the walk-away monster whose reach holds its
/// first way out.
struct DeadEnd {
    pocket: Vec<usize>,
    ways: Vec<usize>,
    blocker: usize,
}

fn dead_end_here(st: &BorgState) -> Option<DeadEnd> {
    let (w, h) = (AUTO_MAX_X as usize, AUTO_MAX_Y as usize);
    let mut reach = vec![false; w * h];
    let n = usize::try_from(st.kills.nxt).unwrap_or(0).min(st.kills.kills.len());
    let mut any = false;
    for i in 1..n {
        let kill = st.kills.kills[i];
        if kill.r_idx == 0 || !walk_away_listed(st, usize::from(kill.r_idx)) {
            continue;
        }
        any = true;
        for dy in -1..=1 {
            for dx in -1..=1 {
                let (x, y) = (i32::from(kill.pos.x) + dx, i32::from(kill.pos.y) + dy);
                if x >= 0 && y >= 0 && (x as usize) < w && (y as usize) < h {
                    reach[y as usize * w + x as usize] = true;
                }
            }
        }
    }
    if !any {
        return None;
    }
    let cells: Vec<PocketCell> = (0..w * h)
        .map(|g| {
            let ag = st.cave.grid((g % w) as i32, (g / w) as i32);
            let walkable = borg_cave_floor_grid(ag) && !lava_forbids_step(st, ag);
            pocket_cell(u32::from(ag.feat), walkable, reach[g])
        })
        .collect();
    let (cx, cy) = (st.borg.c.x, st.borg.c.y);
    if cx < 0 || cy < 0 || cx as usize >= w || cy as usize >= h {
        return None;
    }
    let (pocket, ways) = dead_end_pocket(w, h, &cells, cy as usize * w + cx as usize)?;
    let first = ways[0];
    let blocker = walk_away_next_to(st, (first / w) as i32, (first % w) as i32)?;
    Some(DeadEnd { pocket, ways, blocker })
}

/// #1727: an escape is left: Phase Door (`has_phase` as the dead-end site
/// counts it, the spell up to `caution_walk_away_phase_fail`), Word of
/// Recall, or a Recall already read and counting down (review of #1734,
/// finding 1: reading the last scroll does not unlock the melee while it is
/// pending). Never Deep Descent (owner, 2026-12-03: "a death sentence"):
/// #470 discards it, and the rule neither reads nor counts it.
fn dead_end_escapes_left(st: &BorgState) -> bool {
    crate::borg_escape::has_phase(st, crate::borg_escape::PhaseSite::WalkAwayDeadEnd)
        || st.borg.tr(BI_RECALL) > 0
        || st.borg.goal.recalling != 0
}

/// #1727: no monster but `target` was seen in this think.
fn dead_end_alone(st: &BorgState, target: usize) -> bool {
    let n = usize::try_from(st.kills.nxt).unwrap_or(0).min(st.kills.kills.len());
    !(1..n).any(|i| i != target && st.kills.kills[i].r_idx != 0 && st.kills.kills[i].when == st.borg.time.now)
}

/// #1727: the kill index of the monster the last-resort melee goes on
/// against, re-checked every think: on this level, still known at its
/// grid and a walk-away monster, no escape item come back, and no other
/// monster in view. Otherwise the melee ends.
fn dead_end_melee_target(st: &mut BorgState) -> Option<usize> {
    let (level, at) = st.borg.mon.dead_end_melee?;
    let n = usize::try_from(st.kills.nxt).unwrap_or(0).min(st.kills.kills.len());
    let target = (1..n).find(|&i| {
        let kill = &st.kills.kills[i];
        kill.r_idx != 0 && kill.pos == at && walk_away_listed(st, usize::from(kill.r_idx))
    });
    let holds = dead_end_on(st)
        && level == st.borg.time.level
        && target.is_some_and(|t| dead_end_alone(st, t))
        && !dead_end_escapes_left(st);
    if !holds {
        st.borg.mon.dead_end_melee = None;
        borg_note(st, "# Dead end: the last-resort melee ends (#1727)");
        return None;
    }
    target
}

/// #1727 (re-review, `walk_away_step`): next to walk-away monster `who`,
/// the last-resort melee against it goes on: the step away is skipped and
/// the think is cornered (`walk_away_cornered`), so a blow is allowed.
pub(crate) fn dead_end_melee_holds(st: &mut BorgState, who: usize) -> bool {
    if st.borg.mon.dead_end_melee.is_none() || dead_end_melee_target(st) != Some(who) {
        return false;
    }
    st.borg.mon.walk_away_cornered = Some(st.borg.time.now);
    true
}

/// #1727: one action of the last-resort melee against kill `target`: a blow
/// when next to it, else a step through the pocket toward a way out next to
/// it. Returns whether the Borg acted.
fn dead_end_melee_step(st: &mut BorgState, target: usize) -> bool {
    let at = st.kills.kills[target].pos;
    let name = String::from_utf8_lossy(engine::race_name(usize::from(st.kills.kills[target].r_idx))).into_owned();
    if engine::distance(st.borg.c, at) == 1 {
        st.borg.mon.walk_away_cornered = Some(st.borg.time.now);
        borg_note(st, &format!("# Dead end: a blow at the {name}, the last resort (#1727)"));
        let dir = crate::borg_flow_misc::borg_extract_dir(st.borg.c.y, st.borg.c.x, at.y, at.x);
        borg_keypress(st, key(b'+'));
        borg_keypress(st, i2d(dir));
        return true;
    }
    let Some(de) = dead_end_here(st) else {
        return false;
    };
    let w = AUTO_MAX_X as usize;
    let goals: Vec<usize> = de
        .ways
        .iter()
        .copied()
        .filter(|&g| engine::distance(loc { x: (g % w) as i32, y: (g / w) as i32 }, at) == 1)
        .collect();
    let mut passable = vec![false; w * AUTO_MAX_Y as usize];
    for &g in de.pocket.iter().chain(goals.iter()) {
        passable[g] = true;
    }
    let dist = grid_steps(w, AUTO_MAX_Y as usize, &passable, &goals);
    let (cx, cy) = (st.borg.c.x, st.borg.c.y);
    let here = dist[cy as usize * w + cx as usize];
    let best = (0..8)
        .filter_map(|i| {
            let x = cx + i32::from(engine::ddx_ddd(i));
            let y = cy + i32::from(engine::ddy_ddd(i));
            if x < 0 || y < 0 || x as usize >= w || y as usize >= AUTO_MAX_Y as usize {
                return None;
            }
            let d = dist[y as usize * w + x as usize];
            (d < here && st.cave.grid(x, y).kill == 0).then_some((d, i))
        })
        .min();
    let Some((_, i)) = best else {
        return false;
    };
    borg_note(st, &format!("# Dead end: stepping toward the {name} for the last-resort melee (#1727)"));
    borg_keypress(st, i2d(i32::from(engine::ddd(i))));
    st.borg.goal.type_0 = 0;
    true
}

/// #1727 (owner, 2026-12-03: "walk to a firing square"): with a missile but
/// no attack from here, the step toward a grid of the dead end with a line
/// of fire to the blocking monster (`borg_los_projectable`, within
/// `max_range`), nearest it first: from there it is most likely lit and in
/// view. A grid where the attack found no shot is remembered for the level
/// (`dead_end_no_shot`) and the walk tries the others (review of #1734,
/// finding 3: another angle may see what the nearest one does not). The
/// walk keeps to the pocket, whose grids are out of every walk-away reach,
/// so it never comes next to the monster. Returns the `ddd` index of the
/// step; None when no untried grid with a line of fire is left (then the
/// missile is unusable).
fn dead_end_firing_step(st: &mut BorgState, de: &DeadEnd) -> Option<usize> {
    let (w, h) = (AUTO_MAX_X as usize, AUTO_MAX_Y as usize);
    let at = st.kills.kills[de.blocker].pos;
    let range = i32::from(engine::z_info().max_range);
    let fires = |st: &BorgState, g: usize| {
        let (x, y) = ((g % w) as i32, (g / w) as i32);
        let d = engine::distance(loc { x, y }, at);
        (d <= range && crate::borg_projection::borg_los_projectable(st, y, x, at.y, at.x)).then_some(d)
    };
    // The grids tried belong to this search: this level, this blocker at
    // this grid (re-review of #1734, finding 3). They are cleared when an
    // attack results, when the order acts, and when the Borg is no longer in
    // a dead end (`walk_away_dead_end`).
    let key = (st.borg.time.level, de.blocker, at);
    if st.borg.dead_end_no_shot.0 != Some(key) {
        st.borg.dead_end_no_shot = (Some(key), Vec::new());
    }
    let here = st.borg.c.y as usize * w + st.borg.c.x as usize;
    // No attack resulted here: if it has a line of fire, it is tried.
    if fires(st, here).is_some() && !st.borg.dead_end_no_shot.1.contains(&st.borg.c) {
        let c = st.borg.c;
        st.borg.dead_end_no_shot.1.push(c);
    }
    let tried = |g: usize| st.borg.dead_end_no_shot.1.contains(&loc { x: (g % w) as i32, y: (g / w) as i32 });
    let firing: Vec<(usize, i32)> = de.pocket.iter().filter(|&&g| !tried(g)).filter_map(|&g| fires(st, g).map(|d| (g, d))).collect();
    let nearest = firing.iter().map(|&(_, d)| d).min()?;
    let goals: Vec<usize> = firing.iter().filter(|&&(_, d)| d == nearest).map(|&(g, _)| g).collect();
    let mut passable = vec![false; w * h];
    for &g in &de.pocket {
        passable[g] = true;
    }
    let dist = grid_steps(w, h, &passable, &goals);
    let (cx, cy) = (st.borg.c.x, st.borg.c.y);
    (0..8)
        .filter_map(|i| {
            let x = cx + i32::from(engine::ddx_ddd(i));
            let y = cy + i32::from(engine::ddy_ddd(i));
            if x < 0 || y < 0 || x as usize >= w || y as usize >= h {
                return None;
            }
            let d = dist[y as usize * w + x as usize];
            (d < dist[here] && st.cave.grid(x, y).kill == 0).then_some((d, i))
        })
        .min()
        .map(|(_, i)| i)
}

/// #1727 (re-review of #1734, finding 3): the search for a firing grid
/// ends; the grids it tried are forgotten, so a later search (after a
/// Phase Door landing back inside, a Recall read, an attack, another
/// blocker) tries every grid again.
fn dead_end_search_ends(st: &mut BorgState) {
    st.borg.dead_end_no_shot = (None, Vec::new());
}

/// #1727 (re-review of #1734 at 8ecb58fa): the dungeon think's ordinary
/// attack acted, and it returns before `walk_away_dead_end` is asked: the
/// fight changed (a mobile monster that blocked a shot may be gone), so the
/// firing search ends.
pub(crate) fn dead_end_fight_changed(st: &mut BorgState) {
    dead_end_search_ends(st);
}

/// #1727 (re-review of #1734 at 8ecb58fa): kill record `i` is deleted
/// (`borg_delete_kill`); if it is the blocker of the firing search, the
/// search ends: `borg_new_kill` reuses the slot, so a later monster there
/// must not inherit the grids tried.
pub(crate) fn dead_end_kill_forgotten(st: &mut BorgState, i: usize) {
    if st.borg.dead_end_no_shot.0.is_some_and(|(_, blocker, _)| blocker == i) {
        dead_end_search_ends(st);
    }
}

/// #1727: Phase Door out of the dead end, through the one Phase Door
/// decision as its own site (the teleport block still applies). Neither the
/// owner's rule (#584: "no enemy on an adjacent square", "danger 0") nor a
/// landing check vetoes it, as C's stuck think phases (`twitch_phase`): the
/// landing sampler counts a draw that finds no known floor as scary, and
/// arrived by Word of Recall, Rogue 997402916 knew nothing around its dead
/// end (100 scary landings of 100, every one never seen; #1066's gate is
/// skipped here too). Staying is the certain slow death.
fn dead_end_phase(st: &mut BorgState) -> bool {
    let danger = borg_danger(st, st.borg.c.y, st.borg.c.x, 1, true, false);
    let check = crate::borg_escape::PhaseCheck::None;
    crate::borg_escape::phase_door(st, crate::borg_escape::PhaseSite::WalkAwayDeadEnd, check, Some(danger), |st| {
        borg_activate_item(st, st.act.tele_phase)
            || borg_read_scroll(st, st.item_val.sv_scroll_phase_door)
            || borg_spell_fail(st, PHASE_DOOR, p(Param::caution_walk_away_phase_fail))
    })
}

/// borg-reborn-rs (#1727, owner, 2026-12-03: "only this particular case: a
/// dead end, the way out past a walk-away monster, no missile"):
/// `caution_walk_away_dead_end`. Rogue 997402916 arrived by Word of Recall in
/// a dead end whose only way out passed a floating eye, with no ammunition,
/// no flask and no spare dagger, and died beside the eye 3,009 game turns
/// later (a paralysing blow on a paralysed player does 1 damage,
/// `mon-blows.c:1021`) with a Phase Door unread.
///
/// It acts when all three hold: the Borg is in a dead end (no staircase and
/// nothing to explore reachable without entering a walk-away reach), every
/// way out passes a walk-away monster (`dead_end_here`), and it has no
/// missile (`dead_end_no_missile`). With an attack from where it stands the
/// ordinary attack has already shot (a ranged attack just used and not yet
/// resolved counts too); with a missile but no shot from here, it walks
/// through the dead end to a grid with a line of fire (`dead_end_firing_step`).
/// Otherwise the order of #1125's walk-away rule: Phase Door
/// (`dead_end_phase`; if it lands back inside, the next think tries again
/// while scrolls last), then Word of Recall, never Deep Descent (owner,
/// 2026-12-03); and with neither
/// left and no other monster in view, a blow at the monster that blocks the
/// way out, re-checked every think (`dead_end_melee_target`). The dungeon
/// think asks it once its ordinary actions found nothing, before the bravery
/// boosts and the twitchy step: the Rogue's first think there was its first
/// think on the level. Outside the case nothing changes: no danger, no flow
/// grid. Returns whether the Borg acted.
pub(crate) fn walk_away_dead_end(st: &mut BorgState) -> bool {
    if !dead_end_on(st) {
        return false;
    }
    if st.borg.mon.dead_end_melee.is_some() {
        if let Some(target) = dead_end_melee_target(st) {
            return dead_end_melee_step(st, target);
        }
    }
    let level = st.borg.time.level;
    let Some(de) = dead_end_here(st) else {
        dead_end_search_ends(st);
        return false;
    };
    let name = String::from_utf8_lossy(engine::race_name(usize::from(st.kills.kills[de.blocker].r_idx))).into_owned();
    // A ranged attack just used and not yet resolved (`successful_target`
    // below zero: the shot's message is awaited, or a miss skips one round,
    // `missed_before`) leaves no estimate this think, yet the Borg has a
    // missile: the ordinary attack decides.
    let shot_pending = st.fight_attack.successful_target < 0;
    if shot_pending || !dead_end_no_attack_here(crate::borg_fight_attack::borg_attack_estimate(st)) {
        dead_end_search_ends(st);
        if st.borg.mon.dead_end_noted != Some(level) {
            st.borg.mon.dead_end_noted = Some(level);
            borg_note(st, &format!("# Dead end past the {name}: an attack results from here, the ordinary attack decides (#1727)"));
        }
        return false;
    }
    let carries = crate::borg_ranged::carries_missile(st)
        || crate::borg_fight_attack::carries_surplus_throw(st)
        || crate::borg_fight_attack::carries_unlaunched_throw(st);
    let step = if carries { dead_end_firing_step(st, &de) } else { None };
    if !dead_end_no_missile(carries, step.is_some()) {
        let i = step.expect("a firing step");
        borg_note(st, &format!("# Dead end past the {name}: no shot from here, stepping toward a grid with a line of fire (#1727)"));
        borg_keypress(st, i2d(i32::from(engine::ddd(i))));
        st.borg.goal.type_0 = 0;
        return true;
    }
    if st.borg.mon.dead_end_noted != Some(level) {
        st.borg.mon.dead_end_noted = Some(level);
        let why = if carries { "no grid in it with a line of fire for the missile" } else { "no missile" };
        borg_note(st, &format!(
            "# Dead end: {} grids reachable without entering a walk-away reach, no staircase or unexplored grid among them; {} ways out, past the {name}; {why} (#1727)",
            de.pocket.len(),
            de.ways.len()
        ));
    }
    if dead_end_phase(st) {
        dead_end_search_ends(st);
        borg_note(st, &format!("# Dead end past the {name}: Phase Door (#1727)"));
        return true;
    }
    if crate::borg_escape::borg_recall(st) {
        dead_end_search_ends(st);
        borg_note(st, &format!("# Dead end past the {name}: Word of Recall (#1727)"));
        return true;
    }
    let escapes = dead_end_escapes_left(st);
    let alone = dead_end_alone(st, de.blocker);
    if dead_end_melee_allowed(escapes, alone) {
        dead_end_search_ends(st);
        st.borg.mon.dead_end_melee = Some((level, st.kills.kills[de.blocker].pos));
        borg_note(st, &format!("# Dead end past the {name}: no escape left, no other monster in view: melee as the last resort (#1727, #1125)"));
        return dead_end_melee_step(st, de.blocker);
    }
    false
}

/// A lone adjacent known monster that one blow would kill does not justify
/// retreat: swinging removes the threat outright, while retreating hands the
/// initiative back and lets a flee route walk straight back into reach.
/// Requires exactly one adjacent known kill, so a killable monster never
/// masks a dangerous one.
///
/// (Consumer improvement unit I-001, better-borg-c `4.2.6-impact-v10`.)
fn borg_adjacent_kill_in_one_blow(st: &BorgState) -> bool {
    if st.borg.tr(BI_ISAFRAID) != 0 {
        return false;
    }

    let mut adjacent = 0;
    let mut killable = 0;

    for i in 1..st.kills.nxt {
        let i = i32::from(i);
        let kill = &st.kills.kills[i as usize];

        if kill.r_idx == 0 {
            continue;
        }
        // C: `kill->r_idx >= z_info->r_max - 1`. `r_max` is a `uint16_t`
        // promoted to `int`, so the comparison is signed; with an empty
        // race table `r_max - 1` is -1 and every kill is skipped.
        if engine::r_max() == 0 || kill.r_idx as i32 >= engine::r_max() as i32 - 1 {
            continue;
        }
        if borg_timer(st, kill.when) > p(Param::caution_one_blow_monster_age) {
            continue;
        }
        if engine::distance(st.borg.c, kill.pos) != 1 {
            continue;
        }

        adjacent += 1;
        if crate::borg_fight_attack::borg_thrust_damage_one(st, i) >= kill.power as i32 {
            killable += 1;
        }
    }

    adjacent == 1 && killable == 1
}

/// Be "cautious" and attempt to prevent death or dishonor.
///
/// Strategy:
///
///   (1) Caution
///   (1a) Analyze the situation
///   (1a1) try to heal
///   (1a2) try a defense
///   (1b) Teleport from danger
///   (1c) Handle critical stuff
///   (1d) Retreat to happy grids
///   (1e) Back away from danger
///   (1f) Heal various conditions
///
///   (2) Attack
///   (2a) Simulate possible attacks
///   (2b) Perform optimal attack
///
///   (3) Recover
///   (3a) Recover by spells/prayers
///   (3b) Recover by items/etc
///   (3c) Recover by resting
///
/// When in danger, attempt to "flee" by "teleport" or "recall", and if
/// this is not possible, attempt to "heal" damage, if needed, and else
/// attempt to "flee" by "running".
///
/// Whenever we are in a situation in which, even when fully healed, we
/// could die in a single round, we set the "goal.fleeing" flag, and if
/// we could die in two rounds, we set the "goal.leaving" flag.
///
/// In town, whenever we could die in two rounds if we were to stay still,
/// we set the "goal.leaving" flag.
///
/// We will also take stairs if we happen to be standing on them, and we
/// could die in two rounds.
///
/// (See borg-caution.c for the full commentary.)
/// #759: time in Borg turns, rounded up to complete attack commands.
/// Damage and fallback are RATES in HP per Borg turn, not HP per shot.
/// Per-command damage is rate * duration; duration is turns per primary
/// command (a shot can be fractional). The unlimited melee fallback books
/// whole commands conservatively, even if an early kill saves blow energy
/// (player-attack.c:990-1020). Resource uses are whole commands as well.
// Remove only floating-point roundoff at an integer command boundary.
// This is a numerical error bound, not a gameplay/tuning tolerance.
fn complete_attack_commands(value: f64) -> f64 {
    let nearest = value.round();
    if (value - nearest).abs() <= 8.0 * f64::EPSILON * value.abs().max(1.0) {
        nearest
    } else { value.ceil() }
}

pub(crate) fn race_turns(hp: i32, hp_per_turn: f64, uses: Option<i32>, duration: f64, fallback_hp_per_turn: f64) -> Option<(f64, i32)> {
    if hp <= 0 || !hp_per_turn.is_finite() || hp_per_turn <= 0.0 || !duration.is_finite() || duration <= 0.0 { return None; }
    let hp = f64::from(hp);
    if fallback_hp_per_turn >= hp_per_turn && fallback_hp_per_turn > 0.0 { return Some((complete_attack_commands(hp / fallback_hp_per_turn), 0)); }
    let per_command = hp_per_turn * duration;
    let commands = complete_attack_commands(hp / per_command);
    let Some(uses) = uses else { return Some((commands * duration, 0)); };
    let uses = uses.max(0);
    if commands <= f64::from(uses) { return Some((commands * duration, commands as i32)); }
    if !fallback_hp_per_turn.is_finite() || fallback_hp_per_turn <= 0.0 { return None; }
    let primary_time = f64::from(uses) * duration;
    let remaining = hp - f64::from(uses) * per_command;
    Some((primary_time + complete_attack_commands(remaining / fallback_hp_per_turn), uses))
}

pub(crate) fn wins_race(turns: f64, incoming: f64, hp: i32) -> bool {
    turns.is_finite() && turns > 0.0 && incoming.is_finite() && incoming >= 0.0
        && hp > 0 && turns * incoming < f64::from(hp)
}

#[cfg(test)]
mod winning_fight_tests {
    use super::{race_turns, wins_race};

    #[test]
    fn observed_haste_is_included_without_changing_legacy_speed() {
        let mut kill = crate::borg_flow_kill::BorgKill::default();
        kill.speed = 110;
        assert_eq!(super::forecast_monster_speed(&kill), 110);
        kill.observed_fast = true;
        assert_eq!(super::forecast_monster_speed(&kill), 120);
        assert_eq!(kill.speed, 110, "the off planner keeps its original base-speed field");
    }

    #[test]
    fn remaining_hp_is_used_once_and_ties_do_not_win() {
        let (turns, _) = race_turns(6, 3.0, None, 1.0, 0.0).unwrap();
        assert_eq!(turns, 2.0, "6 remaining HP, not another injury discount");
        assert!(!wins_race(turns, 4.0, 8), "equal races do not win");
        assert!(wins_race(turns, 4.0, 9));
        assert!(!wins_race(turns, 8.0, 9), "double monster speed reverses the race");
    }

    #[test]
    fn a_finite_attack_needs_a_real_fallback() {
        assert_eq!(race_turns(20, 8.0, Some(1), 1.0, 4.0), Some((4.0, 1)));
        assert_eq!(race_turns(20, 8.0, Some(1), 1.0, 0.0), None);
        assert_eq!(race_turns(4, 8.0, Some(1), 1.0, 0.0), Some((1.0, 1)), "a finishing cast consumes a whole action and use");
        assert_eq!(race_turns(4, 8.0, Some(0), 1.0, 2.0), Some((2.0, 0)));
        assert_eq!(race_turns(0, 8.0, None, 1.0, 0.0), None, "unknown HP cannot certify a win");
        assert_eq!(race_turns(8, 8.0, Some(1), 0.5, 0.0), None, "one half-turn shot is not two shots");
        assert_eq!(race_turns(4, 8.0, Some(1), 0.5, 0.0), Some((0.5, 1)));
        assert!(!wins_race(f64::INFINITY, 1.0, 100));
        assert!(!wins_race(1.0, f64::NAN, 100));
    }

    #[test]
    fn finishing_attacks_and_fallbacks_book_complete_commands() {
        assert_eq!(race_turns(5, 10.0, None, 1.0, 0.0), Some((1.0, 0)));
        assert_eq!(race_turns(5, 9.0, Some(3), 1.0 / 3.0, 0.0), Some((2.0 / 3.0, 2)));
        assert_eq!(race_turns(13, 8.0, Some(1), 1.0, 4.0), Some((3.0, 1)));
        assert_eq!(race_turns(1, 2.0, None, 1.0, 0.0), Some((1.0, 0)));
        assert!(!wins_race(race_turns(1, 2.0, None, 1.0, 0.0).unwrap().0, 1.0, 1));
        let three = 3.0 * race_turns(5, 10.0, None, 1.0, 0.0).unwrap().0;
        assert_eq!(three, 3.0, "each foe needs its own finishing command");
    }

    #[test]
    fn fractional_primary_does_not_invent_a_fallback_command() {
        let (turns, arrows) = race_turns(30, 9.0, Some(5), 1.0 / 3.0, 3.0).unwrap();
        assert_eq!(arrows, 5);
        assert!((turns - 20.0 / 3.0).abs() < 1e-12);
        assert_eq!(super::complete_attack_commands(5.0 + 1e-10), 6.0,
            "a real residual above the boundary still requires another command");
        assert_eq!(super::complete_attack_commands(5.0 + f64::EPSILON * 5.0), 5.0);
    }

    #[test]
    fn firing_rate_changes_command_time_not_an_arrows_damage() {
        let rate = crate::borg_fight_attack::focused_projectile_rate(18_000, 30) as f64 / 1000.0;
        assert_eq!(rate, 54.0, "one 18HP arrow, three shots per turn: 54HP/turn");
        assert_eq!(race_turns(30, rate, Some(2), 1.0 / 3.0, 0.0), Some((2.0 / 3.0, 2)));
        let rate = crate::borg_fight_attack::focused_projectile_rate(6000, 30) as f64 / 1000.0;
        assert_eq!(rate, 18.0);
        let (turns, arrows) = race_turns(30, rate, Some(5), 1.0 / 3.0, 0.0).unwrap();
        assert_eq!(arrows, 5, "18HP/turn is 6HP per third-turn arrow, not18 per arrow");
        assert!((turns - 5.0 / 3.0).abs() < 1e-12);
        let rate = crate::borg_fight_attack::focused_projectile_rate(12_000, 20) as f64 / 1000.0;
        assert_eq!(race_turns(30, rate, Some(5), 0.5, 0.0), Some((1.5, 3)));
        let cl20_rate = crate::borg_fight_attack::focused_projectile_rate(12_000, 16) as f64 / 1000.0;
        assert_eq!(race_turns(30, cl20_rate, Some(3), 10.0 / 16.0, 0.0), Some((1.875, 3)), "PF_FAST_SHOT adds level/3: CL20 adds6 shots-tenths, not10");
        assert_eq!(race_turns(30, rate, Some(1), 0.5, 6.0), Some((3.5, 1)), "one12HP shot leaves18HP for three melee commands");
    }

    #[test]
    fn several_attackers_share_the_damage_budget() {
        let first = race_turns(4, 4.0, None, 1.0, 0.0).unwrap().0;
        let second = race_turns(8, 4.0, None, 1.0, 0.0).unwrap().0;
        assert!(wins_race(first, 3.0, 8));
        assert!(!wins_race(first + second, 3.0 + 2.0, 8));
    }
}

/// #758: shortest known/possible route to a grid adjacent to the player.
/// Unknown terrain is permitted by the caller as a conservative bound.
/// Other monsters do not permanently block a route: they may move during
/// Recall. This uses remembered terrain, never the engine's unseen map.
fn recall_contact_steps(from: loc, player: loc, max_moves: i32, passable: impl Fn(i32, i32) -> bool) -> Option<i32> {
    let adjacent = |p: loc| (p.x - player.x).abs().max((p.y - player.y).abs()) <= 1;
    if adjacent(from) { return Some(0); }
    let mut queue = std::collections::VecDeque::from([(from, 0)]);
    let mut seen = std::collections::BTreeSet::from([(from.x, from.y)]);
    while let Some((at, steps)) = queue.pop_front() {
        if steps >= max_moves { continue; }
        for dy in -1..=1 {
            for dx in -1..=1 {
                if dx == 0 && dy == 0 { continue; }
                let next = loc { x: at.x + dx, y: at.y + dy };
                if next.x <= 0 || next.y <= 0 || next.x >= AUTO_MAX_X - 1 || next.y >= AUTO_MAX_Y - 1
                    || !passable(next.x, next.y) || !seen.insert((next.x, next.y)) { continue; }
                if adjacent(next) { return Some(steps + 1); }
                queue.push_back((next, steps + 1));
            }
        }
    }
    None
}

/// Ranged exposure needs line of fire OR a possible melee route. A
/// projectable immobile caster can attack even without a walking route.
fn recall_attack_steps(contact: Option<i32>, has_spells: bool, projectable: bool) -> Option<i32> {
    if has_spells && (projectable || contact.is_some()) { Some(0) } else { contact }
}

#[cfg(test)]
mod recall_ranged_route_tests {
    #[test]
    fn immobile_caster_uses_line_of_fire_without_a_melee_route() {
        assert_eq!(super::recall_attack_steps(None, true, true), Some(0));
        assert_eq!(super::recall_attack_steps(None, true, false), None);
        assert_eq!(super::recall_attack_steps(Some(8), true, false), Some(0));
        assert_eq!(super::recall_attack_steps(Some(8), false, false), Some(8));
        assert_eq!(super::recall_attack_steps(None, false, false), None);
    }
}

fn recall_exposure(damage_per_turn: f64, player_energy: f64, monster_energy: f64, ticks: i32, steps: i32) -> f64 {
    let duration = f64::from(ticks) * player_energy / 10.0;
    let travel = f64::from(steps.max(0)) * player_energy / monster_energy.max(1.0);
    damage_per_turn * (duration - travel).max(0.0)
}

fn recall_forecast_allows(contact_hp: f64, unknown_risks: i32, hp: i32) -> bool {
    unknown_risks == 0 && contact_hp.is_finite() && contact_hp >= 0.0 && contact_hp < f64::from(hp)
}

#[cfg(test)]
mod recall_quantity_tests {
    #[test]
    fn acid_hp_and_unmodelled_risk_are_separate_reasons() {
        assert!(super::recall_forecast_allows(19.0, 0, 20), "modelled1d3 acid exposure can be safe; no200-point fear price");
        assert!(!super::recall_forecast_allows(19.0, 1, 20), "uncertainty refuses qualitatively, not as invented HP");
        assert!(!super::recall_forecast_allows(20.0, 0, 20), "equality at HP still refuses");
        assert!(!super::recall_forecast_allows(0.0, 1, 20), "a projectable immobile caster's unknown spell still counts");
    }
}

/// #758: only the flight's Recall entry point calls this. Evaluate every
/// known monster, including sleepers that may wake, and sum exposure. Doors
/// and walls obey known race movement flags. Casters that can fire now have
/// no approach discount. The maximum delay is conservative, not knowledge
/// of the engine's next random roll (effect-handler-general.c:1145).
pub(crate) fn flight_recall_survivable(st: &mut BorgState) -> bool {
    recall_survivable_with(st, None)
}

/// borg-reborn-rs (#1140, `deal_with_poison`; third review of #1146): the
/// poison triage's Recall gate. The same monster exposure as the flight
/// Recall's, over the triage's own delay (`ticks`: 34, or 15 with no up
/// staircase known), and against its own budget (the HP plus the CLW/CSW it
/// carries, drunk late) instead of the HP alone. The running poison is
/// charged within the delay along with new poison from monsters. The
/// flight Recall charges the whole delay for a running timer (#880), which
/// refused a Borg at 25/25 HP with a CLW and no monster near.
pub(crate) fn poison_recall_survivable(st: &mut BorgState, budget: i32, ticks: i32, pending: i32) -> bool {
    recall_survivable_with(st, Some(PoisonRecall { budget, ticks, pending }))
}

/// The poison triage's Recall terms (`poison_recall_survivable`).
#[derive(Clone, Copy)]
struct PoisonRecall {
    budget: i32,
    ticks: i32,
    pending: i32,
}

/// The poison the triage's Recall gate charges: the running counter's HP
/// within the delay plus the new poison, capped at the HP the delay allows.
fn poison_recall_charge(ticks: i32, pending: i32, new_ticks: f64, per_tick: i32) -> f64 {
    let per_tick = f64::from(per_tick);
    let cap = f64::from(ticks.max(0)) * per_tick;
    (f64::from(pending.max(0)) + new_ticks.max(0.0) * per_tick).min(cap)
}

fn recall_survivable_with(st: &mut BorgState, poison: Option<PoisonRecall>) -> bool {
    if p(Param::caution_recall_survival) == 0 { return true; }
    let ticks = poison.map_or_else(|| p(Param::caution_recall_survival_delay), |b| b.ticks);
    // #880: 1 prices POISON as damage, status blows by their dice and
    // never vetoes on a breeder; 0 is #758's rule (every blow other than
    // HURT/ACID/ELEC/FIRE/COLD/NONE is an unmodelled risk).
    let blow_model = p(Param::caution_recall_blow_model) != 0;
    let mut poison_strike: Option<f64> = None;
    let mut poison_timer = 0.0;
    let mut breeders_waived = 0;
    let mut contact_rates: Vec<f64> = Vec::new();
    let mut through_walls = false;
    let player_energy = f64::from(engine::extract_energy(engine::player_combat_speed().clamp(0, 199) as usize)).max(1.0);
    let mut exposure = 0.0;
    let mut unknown_risks = 0;
    let (mut awake, mut asleep, mut reachable) = (0, 0, 0);
    for i in 1..st.kills.nxt.max(0) as usize {
        let kill = st.kills.kills[i];
        let r = usize::from(kill.r_idx);
        if r == 0 || r >= engine::r_max().saturating_sub(1) { continue; }
        if !kill.awake { asleep += 1; } else { awake += 1; }
        let monster_energy = f64::from(engine::extract_energy(forecast_monster_speed(&kill).clamp(0, 199) as usize)).max(1.0);
        let flag = |f| engine::race_flag_has(r, f);
        let never_move = flag(RF_NEVER_MOVE);
        let pass_wall = flag(crate::headers::list_mon_race_flags_h::RF_PASS_WALL)
            || flag(crate::headers::list_mon_race_flags_h::RF_KILL_WALL);
        let open_door = flag(crate::headers::list_mon_race_flags_h::RF_OPEN_DOOR)
            || flag(crate::headers::list_mon_race_flags_h::RF_BASH_DOOR);
        let steps = recall_contact_steps(kill.pos, st.borg.c,
            if never_move { 0 } else { (f64::from(ticks) * monster_energy / 10.0).ceil() as i32 },
            |x, y| {
                let ag = st.cave.grid(x, y);
                let feat = u32::from(ag.feat);
                if feat == crate::headers::list_terrain_h::FEAT_PERM { return false; }
                if feat == crate::headers::list_terrain_h::FEAT_CLOSED { return open_door || pass_wall; }
                feat == FEAT_NONE || borg_cave_floor_grid(ag) || pass_wall
            });
        // Literal contact HP uses the actual walking route. A harmless
        // HEAL/SCARE flag does not turn a distant bite into a ranged hit.
        let forecast = fight_incoming_with(st, i, true);
        let projectable = forecast.ranged_risk && crate::borg_projection::borg_projectable_pure(
            st, kill.pos.y, kill.pos.x, st.borg.c.y, st.borg.c.x);
        let Some(risk_steps) = recall_attack_steps(steps, forecast.ranged_risk, projectable) else { continue };
        reachable += 1;
        let unknown = if blow_model { forecast.ranged_risk || forecast.recall_unknown_blow } else { forecast.unknown_damage };
        if unknown && recall_exposure(1.0, player_energy, monster_energy, ticks, risk_steps) > 0.0 {
            // #880: a breeder is the reason to leave, not a reason to stay.
            // Every breeder's spells at 574b618c are harmless during Recall
            // (BLIND/CONF/SCARE, DRAIN_MANA); its dice still count as HP.
            if blow_model && flag(RF_MULTIPLY) { breeders_waived += 1; } else { unknown_risks += 1; }
        }
        if let Some(contact_steps) = steps {
            let rate = if blow_model {
                forecast.hp_per_turn * recall_stagger_attack_share(
                    flag(crate::headers::list_mon_race_flags_h::RF_RAND_25),
                    flag(crate::headers::list_mon_race_flags_h::RF_RAND_50))
            } else { forecast.hp_per_turn };
            let hp = recall_exposure(rate, player_energy, monster_energy, ticks, contact_steps);
            exposure += hp;
            if hp > 0.0 {
                contact_rates.push(rate);
                through_walls |= pass_wall;
            }
            if blow_model && forecast.poisons {
                let at = recall_travel_ticks(contact_steps, monster_energy);
                if at < f64::from(ticks) {
                    poison_strike = Some(poison_strike.map_or(at, |t: f64| t.min(at)));
                    poison_timer += recall_poison_timer_ticks(f64::from(ticks) - at, monster_energy, i32::from(engine::race(r).level));
                }
            }
        }
    }
    let mut capped = None;
    if blow_model {
        // #880: only the grids next to the Borg can hold an attacker
        // (make_attack_normal only from a step into the Borg's grid, mon-move.c:1620-1632), so the
        // contact HP is at most the k fastest damage rates for the whole
        // delay, k being the neighbours that are not known wall.
        let open = if through_walls { 8 } else { recall_open_neighbours(|x, y| u32::from(st.cave.grid(x, y).feat), st.borg.c) };
        let cap = recall_contact_cap(&contact_rates, open, player_energy, ticks);
        if cap < exposure { capped = Some((exposure, open)); exposure = cap; }
    }
    let per_tick = crate::borg_poison::hp_per_tick(st.borg.tr(BI_DAM_RED));
    let poison_hp = if let Some(b) = poison {
        let new = if blow_model {
            recall_poison_ticks(ticks, false, poison_strike, poison_timer, st.borg.tr(BI_RPOIS) != 0)
        } else { 0.0 };
        poison_recall_charge(ticks, b.pending, new, per_tick)
    } else if blow_model {
        recall_poison_ticks(ticks, st.borg.tr(BI_ISPOISONED) != 0, poison_strike, poison_timer, st.borg.tr(BI_RPOIS) != 0)
            * f64::from(per_tick)
    } else { 0.0 };
    exposure += poison_hp;
    if poison_hp > 0.0 || breeders_waived > 0 || capped.is_some() {
        let mut parts = Vec::new();
        if let Some((sum, open)) = capped { parts.push(format!("contact HP {sum:.2} capped at {open} adjacent attackers")); }
        if poison_hp > 0.0 { parts.push(format!("{poison_hp:.0} poison HP included")); }
        if breeders_waived > 0 { parts.push(format!("{breeders_waived} breeders' unmodelled risk waived")); }
        borg_note(st, &format!("# Flight Recall forecast: {} (#880)", parts.join("; ")));
    }
    // #1140: the poison triage's budget is the HP plus the healing carried.
    let budget = poison.map_or_else(|| st.borg.tr(BI_CURHP), |b| b.budget);
    let what = if poison.is_some() { "HP + healing" } else { "HP" };
    let allowed = recall_forecast_allows(exposure, unknown_risks, budget);
    if allowed && asleep > 0 {
        borg_note(st, &format!("# Flight Recall forecast: known {awake} awake + {asleep} asleep; {reachable} reachable among them; {exposure:.2} modelled contact HP, {what} {budget}: allowed (#758)"));
    }
    if unknown_risks > 0 {
        borg_note(st, &format!("# Refusing flight Recall: unmodelled spell/status risk from {unknown_risks} reachable monsters; modelled contact exposure {exposure:.2} HP during {ticks} world ticks, {what} {budget} (#758)"));
    } else if !allowed {
        borg_note(st, &format!("# Refusing flight Recall: modelled contact exposure {exposure:.2} HP during {ticks} world ticks, {what} {budget} (#758)"));
    }
    allowed
}

#[cfg(test)]
mod recall_survival_tests {
    use super::*;

    #[test]
    fn poison_recall_charges_the_delay_against_hp_and_healing() {
        // Third review of #1146: 20 HP, no up staircase known, no monster:
        // the 15-tick delay costs 15 poison HP, below 20.
        let short = poison_recall_charge(15, 30, 0.0, 1);
        assert_eq!(poison_recall_charge(34, 0, 20.0, 0), 0.0);
        assert_eq!(short, 15.0);
        assert!(recall_forecast_allows(short, 0, 20));
        // 25/25 HP with one CLW (a budget of 45): 34 ticks cost 34, below 45;
        // the flight Recall charged the 34 against 25 alone and refused.
        let long = poison_recall_charge(34, 50, 0.0, 1);
        assert_eq!(long, 34.0);
        assert!(recall_forecast_allows(long, 0, 45));
        assert!(!recall_forecast_allows(long, 0, 25));
        // A short running poison and a poisoner's new poison: one HP a tick.
        assert_eq!(poison_recall_charge(34, 5, 6.0, 1), 11.0);
        assert_eq!(poison_recall_charge(34, 30, 10.0, 1), 34.0, "never more than a HP a tick");
        // Monster contact still counts on top.
        assert!(!recall_forecast_allows(long + 12.0, 0, 45));
    }

    #[test]
    fn recall_delay_uses_world_time_at_every_player_speed() {
        let normal = recall_exposure(8.0, 10.0, 20.0, 34, 0);
        let fast_player = recall_exposure(4.0, 20.0, 20.0, 34, 0);
        assert_eq!(normal, 272.0);
        assert_eq!(normal, fast_player, "same monster actions during Recall at either player speed");
        assert_eq!(recall_exposure(8.0, 10.0, 20.0, 15, 0), 120.0);
        assert_eq!(recall_exposure(8.0, 10.0, 20.0, 15, 30), 0.0, "cannot arrive during the delay");
    }

    #[test]
    fn a_wall_or_closed_door_can_prevent_contact() {
        let from = loc { x: 3, y: 5 };
        let player = loc { x: 7, y: 5 };
        let corridor = |x, y| y == 5 && (3..=7).contains(&x);
        assert_eq!(recall_contact_steps(from, player, 3, corridor), Some(3));
        assert_eq!(recall_contact_steps(from, player, 2, corridor), None);
        assert_eq!(recall_contact_steps(from, player, 34, |x, y| corridor(x, y) && x != 5), None);
        assert_eq!(recall_contact_steps(loc { x: 6, y: 5 }, player, 0, |_, _| false), Some(0), "immobile but adjacent");
        assert_eq!(recall_contact_steps(from, player, 0, corridor), None, "immobile at range");
    }
}

/// #759/#758: quantities of HP and unmodelled risk are separate. A native
/// danger score includes fear prices and must never be multiplied by time
/// or compared to HP as if it were damage.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct IncomingDamage {
    pub hp_per_turn: f64,
    pub unknown_damage: bool,
    pub unknown_fight: bool,
    pub ranged_risk: bool,
    /// #880: a blow whose HP is not its dice even during Recall (SHATTER's
    /// earthquake). Status blows are priced by their dice alone there.
    pub recall_unknown_blow: bool,
    /// #880: a POISON blow, which also sets the poison timer.
    pub poisons: bool,
    /// #1010: unknown damage once the blows that hurt without stopping the
    /// fight are priced (`status_blow_priced`): a blow that can stop the
    /// Borg acting (PARALYZE, CONFUSE, BLIND, TERRIFY, HALLU), SHATTER and
    /// BLACK_BREATH, or a spell of unknown damage.
    pub unpriced_damage: bool,
}

/// mon-move.c:1929-1934 (574b618c): Haste adds ten. Do not assume Slow
/// persists during a future fight or the Recall delay.
pub(crate) fn forecast_monster_speed(kill: &crate::borg_flow_kill::BorgKill) -> i32 {
    i32::from(kill.speed) + if kill.observed_fast { 10 } else { 0 }
}

/// Current speed for an immediate movement decision (mon-move.c:1928-1935).
fn current_monster_speed(kill: &crate::borg_flow_kill::BorgKill) -> i32 {
    forecast_monster_speed(kill) - 2 * i32::from(kill.observed_slow_level)
}

// Recall is already pending during exposure: these non-damaging spells do
// not stop its countdown. They CAN change the ability to execute attacks,
// so a winning fight with spells still remains uncertified. monster_spell.txt
// :655-663,894-927,959-977,1056-1065 at 574b618c defines these effects.
// Teleporting, HASTE, summons and damaging spells are
// not silently priced as HP: their unmodelled contribution is a risk flag.
fn recall_spell_has_unknown_damage(spell: u32) -> bool {
    use crate::headers::list_mon_spells_h::*;
    !matches!(spell, RSF_HEAL | RSF_HEAL_KIN | RSF_SCARE | RSF_BLIND | RSF_CONF
        | RSF_DRAIN_MANA | RSF_FORGET)
}

fn modelled_blow(effect: &[u8]) -> bool {
    matches!(effect, b"HURT" | b"ACID" | b"ELEC" | b"FIRE" | b"COLD" | b"NONE")
}

/// #1010: blows that deal their dice as HP (`monster_damage_target`,
/// mon-blows.c:564-600, 695-720, 777-1080 at 574b618c) and add a side effect
/// that does not stop the Borg fighting: poison (its timer: mon-blows.c:683-
/// 684), a drained stat or experience, a theft, disenchantment, drained
/// charges. Their dice are already in `hp_per_turn`.
fn status_blow_priced(effect: &[u8]) -> bool {
    matches!(effect, b"POISON" | b"LOSE_STR" | b"LOSE_INT" | b"LOSE_WIS" | b"LOSE_DEX" | b"LOSE_CON"
        | b"LOSE_ALL" | b"EXP_10" | b"EXP_20" | b"EXP_40" | b"EXP_80" | b"EAT_GOLD" | b"EAT_ITEM"
        | b"EAT_FOOD" | b"EAT_LIGHT" | b"DISENCHANT" | b"DRAIN_CHARGES")
}

/// #1010: the fight's rate of the poison timer; #880's `recall_poison_ticks`
/// is the Recall delay's bounded window (from the earliest strike, at most
/// the timer the poisoners can add). Both rest on the same engine fact, 1 HP
/// a world tick, which is the reference: change one, check the other.
/// Poison costs 1 HP a world tick while its timer runs (game-world.c:
/// 513-515; a tick is 10 game turns, game-world.c:1080-1081), and each hit
/// adds 5 + randint1(rlev) ticks, more than a tick a hit: a poisoner in
/// contact keeps the timer running. Each Borg turn has `10 / energy`
/// world ticks on average (1 at normal speed). Resisting poison blocks the timer
/// (player_timed.txt POISONED `fail:2:POIS`). One poisoner's share: several
/// still cost one HP a tick, so a sum over monsters over-counts.
fn poison_hp_per_turn(poisons: bool, resists: bool, player_energy: f64, per_tick: i32) -> f64 {
    if poisons && !resists { 10.0 / player_energy.max(1.0) * f64::from(per_tick) } else { 0.0 }
}

/// #880: during the Recall delay the Borg only waits for the countdown,
/// which no status stops (word_recall ticks down in process_world,
/// game-world.c:709-714, whatever the player's timed effects). A status
/// blow (BLIND, CONFUSE, TERRIFY, PARALYZE, HALLU, LOSE_*, EXP_*,
/// DISENCHANT, DRAIN_CHARGES, EAT_*, BLACK_BREATH) costs the HP of its
/// dice, already counted for every blow at every monster turn; POISON
/// adds the poison timer, counted by `recall_poison_ticks`. Only SHATTER
/// (mon-blows.c:1086-1110: an earthquake, which can hit the player) has HP beyond
/// its dice. The fight certificate (`unknown_fight`) is unchanged.
fn recall_blow_unmodelled(effect: &[u8]) -> bool {
    effect == b"SHATTER"
}

/// #880: (see also #1010's `poison_hp_per_turn`, the same 1 HP a world tick
/// as a fight's rate per Borg turn.) Poison is one timer that costs 1 HP per world tick while it runs
/// (game-world.c:513-515; process_world every ten game turns,
/// game-world.c:1080-1081). Each POISON hit adds 5 + randint1(rlev) ticks
/// (mon-blows.c:683-684, rlev the race level); POISONED is not
/// NONSTACKING (player_timed.txt), so hits add up (player-timed.c:1059-
/// 1070). Several poisoners still produce one poison hit per tick. The bound
/// is the smaller of the window from the earliest possible strike to the
/// end of the delay and the most timer the poisoners can add in it
/// (`timer_ticks`, every action a hit at the largest roll). Already
/// poisoned, the whole delay counts: the Borg sees the flag, not the
/// remaining duration (BI_ISPOISONED), and resistance does not stop it:
/// resist poison only blocks new poison (player_timed.txt POISONED
/// `fail:2:POIS`, checked by player_inc_check when the timer would grow,
/// player-timed.c:926-967), while a running timer keeps costing HP
/// (game-world.c:513-519; #954, P7 review). The caller prices each tick.
fn recall_poison_ticks(ticks: i32, already_poisoned: bool, earliest_strike_tick: Option<f64>, timer_ticks: f64, resists: bool) -> f64 {
    if ticks <= 0 { return 0.0; }
    let ticks = f64::from(ticks);
    if already_poisoned { return ticks; }
    if resists { return 0.0; }
    earliest_strike_tick.map_or(0.0, |t| (ticks - t.max(0.0)).max(0.0).min(timer_ticks.max(0.0)))
}

/// #880: the most poison timer one monster can add in `window` world ticks:
/// one blow per action, each at the largest roll, 5 + rlev ticks.
fn recall_poison_timer_ticks(window: f64, monster_energy: f64, rlev: i32) -> f64 {
    (window.max(0.0) * monster_energy / 10.0).ceil() * f64::from(5 + rlev.max(1))
}

/// #880: world ticks a monster needs to walk `steps` grids. Each game turn
/// it gains extract_energy[speed] and each move costs 100 energy
/// (constants.txt move_energy), so one world tick of ten game turns is
/// energy/10 moves, and a grid costs 10/energy ticks.
fn recall_travel_ticks(steps: i32, monster_energy: f64) -> f64 {
    f64::from(steps.max(0)) * 10.0 / monster_energy.max(1.0)
}

/// #880: the share of an adjacent monster's turns that are attacks.
/// RAND_25/RAND_50 add up to a stagger chance (mon-move.c:1087-1103); a
/// staggering monster tries up to five random directions and attacks if
/// one is the Borg's grid (mon-move.c:1571-1632), at most 1 - (7/8)^5 of
/// the time. Confusion is ignored (it only lowers the share).
fn recall_stagger_attack_share(rand_25: bool, rand_50: bool) -> f64 {
    let stagger = if rand_25 { 0.25 } else { 0.0 } + if rand_50 { 0.5 } else { 0.0 };
    let hit_when_staggering = 1.0 - (7.0_f64 / 8.0).powi(5);
    1.0 - stagger + stagger * hit_when_staggering
}

/// #880: grids next to the Borg a monster could stand on. Known rubble,
/// magma, quartz, granite and permanent rock are closed: none is PASSABLE
/// (terrain.txt; feat_is_passable, cave-square.c:131; the same range as
/// borg_think_dungeon_util.rs's wall test). Unknown grids, doors, passable
/// rubble (PASS_RUBBLE is PASSABLE) and floors count as open. A monster
/// that passes walls is handled by the caller (all eight).
fn recall_open_neighbours(feat: impl Fn(i32, i32) -> u32, at: loc) -> usize {
    use crate::headers::list_terrain_h::{FEAT_PERM, FEAT_RUBBLE};
    let mut open = 0;
    for dy in -1..=1 {
        for dx in -1..=1 {
            if dx == 0 && dy == 0 { continue; }
            if !(FEAT_RUBBLE..=FEAT_PERM).contains(&feat(at.x + dx, at.y + dy)) { open += 1; }
        }
    }
    open
}

/// #880: contact HP at most the `open` largest per-turn rates, each for
/// the whole delay, however many monsters can reach the Borg.
fn recall_contact_cap(rates: &[f64], open: usize, player_energy: f64, ticks: i32) -> f64 {
    let mut sorted = rates.to_vec();
    sorted.sort_by(|a, b| b.total_cmp(a));
    // No approach discount: each of the fastest attackers is at the Borg for
    // the whole delay (ticks * player_energy / 10 player turns).
    let duration = f64::from(ticks) * player_energy / 10.0;
    sorted.iter().take(open).map(|&r| r * duration).sum()
}

fn blow_hp_per_action(average: f64, chance: i32, energy_ratio: f64, vulnerable: bool) -> f64 {
    // project-player.c:72-73: elemental vulnerability multiplies by 4/3.
    // Ignore AC, resistance, immunity and damage reduction conservatively;
    // element melee uses max(physical, elemental), not their sum
    // (mon-blows.c:442-460). RF_HURT/IM in :311-365 belongs to the
    // monster-versus-monster target path, not a blow against the player.
    // Neither fear nor item-damage prices are HP.
    average.max(0.0) * f64::from(chance) / 10_000.0 * energy_ratio
        * if vulnerable { 4.0 / 3.0 } else { 1.0 }
}

pub(crate) fn fight_incoming(st: &BorgState, i: usize) -> IncomingDamage {
    fight_incoming_with(st, i, false)
}

/// Literal expected contact HP/Borg turn plus separate uncertainty flags.
/// Unknown spell/status HP prevents a win certificate and makes Recall
/// refuse explicitly for unmodelled risk, never a fabricated HP number.
pub(crate) fn fight_incoming_with(st: &BorgState, i: usize, wake: bool) -> IncomingDamage {
    let kill = st.kills.kills[i];
    if kill.r_idx == 0 || (!kill.awake && !wake) { return IncomingDamage::default(); }
    let r = usize::from(kill.r_idx);
    let race = engine::race(r);
    let energy = |s: i32| f64::from(engine::extract_energy(s.clamp(0, 199) as usize)).max(1.0);
    let ratio = energy(forecast_monster_speed(&kill)) / energy(engine::player_combat_speed());
    let mut out = IncomingDamage { unknown_fight: kill.ranged_attack != 0, ..IncomingDamage::default() };
    for b in 0..usize::from(engine::z_info().mon_blows_max) {
        let Some(blow) = engine::race_blow(r, b) else { break };
        let effect = blow.effect_name.to_bytes();
        out.unknown_fight |= effect != b"HURT";
        out.unknown_damage |= !modelled_blow(effect);
        out.unpriced_damage |= !modelled_blow(effect) && !status_blow_priced(effect);
        out.recall_unknown_blow |= recall_blow_unmodelled(effect);
        out.poisons |= effect == b"POISON";
        let vulnerable = match effect {
            b"ACID" => st.borg.tr(crate::borg_headers::borg_trait_h::BI_VACID) != 0,
            b"ELEC" => st.borg.tr(crate::borg_headers::borg_trait_h::BI_VELEC) != 0,
            b"FIRE" => st.borg.tr(crate::borg_headers::borg_trait_h::BI_VFIRE) != 0,
            b"COLD" => st.borg.tr(crate::borg_headers::borg_trait_h::BI_VCOLD) != 0,
            _ => false,
        };
        let chance = crate::borg_fight_attack::hit_permyriad(3 * i32::from(race.level).max(1) + blow.hit_power, st.borg.tr(crate::borg_headers::borg_trait_h::BI_ARMOR));
        let average = blow_average_tenths(blow.base, blow.dice, blow.sides, blow.m_bonus, i32::from(race.level)) as f64 / 10.0;
        out.hp_per_turn += blow_hp_per_action(average, chance, ratio, vulnerable);
    }
    use crate::headers::list_mon_spells_h::RSF_MAX;
    for spell in 1..RSF_MAX {
        if engine::flag_has(&race.spell_flags, spell as i32) {
            out.ranged_risk |= recall_spell_has_unknown_damage(spell);
        }
    }
    out.unknown_damage |= out.ranged_risk;
    out.unpriced_damage |= out.ranged_risk;
    out
}

#[cfg(test)]
mod incoming_units_tests {
    #[test]
    fn elemental_blows_and_harmless_spells_are_not_fear_prices() {
        assert_eq!(super::blow_hp_per_action(2.0, 9500, 1.0, false), 1.9, "1d3 acid is not 200/630/1014 HP");
        assert!(super::blow_hp_per_action(2.0, 9500, 2.0, true) < 6.0);
        use crate::headers::list_mon_spells_h::*;
        assert!(!super::recall_spell_has_unknown_damage(RSF_HEAL));
        assert!(!super::recall_spell_has_unknown_damage(RSF_SCARE));
        assert!(super::recall_spell_has_unknown_damage(RSF_MISSILE));
        assert!(super::recall_spell_has_unknown_damage(RSF_HASTE));
        assert!(super::recall_spell_has_unknown_damage(RSF_BLINK), "can bypass the approach route");
        assert!(super::recall_spell_has_unknown_damage(RSF_DARKNESS), "has a DARK_WEAK projection too");
        assert!(super::modelled_blow(b"ACID"));
        assert!(!super::modelled_blow(b"POISON"));
    }

    #[test]
    fn recall_prices_poison_and_status_blows_as_hp() {
        assert!(!super::recall_blow_unmodelled(b"POISON"), "#880: the white worm mass's 1d2 bite is HP");
        assert!(!super::recall_blow_unmodelled(b"PARALYZE"));
        assert!(!super::recall_blow_unmodelled(b"EXP_10"));
        assert!(super::recall_blow_unmodelled(b"SHATTER"), "an earthquake's HP is not its dice");
        // One timer, 1 HP per world tick, bounded by the delay and by the timer the hits can add.
        assert_eq!(super::recall_poison_ticks(34, false, Some(4.0), 99.0, false), 30.0);
        assert_eq!(super::recall_poison_ticks(34, false, Some(0.0), 99.0, false), 34.0);
        assert_eq!(super::recall_poison_ticks(34, false, Some(0.0), 6.0, false), 6.0, "one white worm hit: 5 + randint1(1)");
        assert_eq!(super::recall_poison_ticks(34, false, Some(40.0), 99.0, false), 0.0, "arrives after Recall");
        assert_eq!(super::recall_poison_ticks(34, false, None, 0.0, false), 0.0);
        assert_eq!(super::recall_poison_ticks(34, true, None, 0.0, false), 34.0, "an existing timer still ticks");
        assert_eq!(super::recall_poison_ticks(34, true, Some(0.0), 99.0, true), 34.0, "a running timer ticks under resistance (#954)");
        assert_eq!(super::recall_poison_ticks(34, false, Some(0.0), 99.0, true), 0.0, "resist poison blocks new poison");
        // White worm mass: speed 100 = energy 5, DL1. One action per two
        // ticks, each hit at most 6 ticks of timer: stacking keeps it going.
        assert_eq!(super::recall_poison_timer_ticks(2.0, 5.0, 1), 6.0);
        assert_eq!(super::recall_poison_timer_ticks(34.0, 5.0, 1), 102.0);
        // Normal speed (energy 10 per game turn): one grid per world tick.
        assert_eq!(super::recall_travel_ticks(3, 10.0), 3.0);
        assert_eq!(super::recall_travel_ticks(3, 20.0), 1.5);
        assert_eq!(super::recall_travel_ticks(3, 5.0), 6.0, "the white worm mass: two ticks a grid");
    }

    #[test]
    fn recall_contact_is_capped_by_adjacent_grids_and_erratic_moves() {
        assert_eq!(super::recall_stagger_attack_share(false, false), 1.0);
        let worm = super::recall_stagger_attack_share(true, true);
        assert!((worm - (0.25 + 0.75 * (1.0 - 0.875_f64.powi(5)))).abs() < 1e-12, "RAND_25|RAND_50: 75% stagger");
        let corridor = |_x: i32, y: i32| if y == 5 { crate::headers::list_terrain_h::FEAT_FLOOR } else { crate::headers::list_terrain_h::FEAT_GRANITE };
        assert_eq!(super::recall_open_neighbours(corridor, super::loc { x: 5, y: 5 }), 2);
        assert_eq!(super::recall_open_neighbours(|_, _| 0, super::loc { x: 5, y: 5 }), 8, "unknown grids may hold an attacker");
        use crate::headers::list_terrain_h::{FEAT_FLOOR, FEAT_PASS_RUBBLE, FEAT_RUBBLE};
        let rubble = |_x: i32, y: i32| if y == 5 { FEAT_FLOOR } else { FEAT_RUBBLE };
        assert_eq!(super::recall_open_neighbours(rubble, super::loc { x: 5, y: 5 }), 2, "rubble is not PASSABLE");
        let pass = |_x: i32, y: i32| if y == 5 { FEAT_FLOOR } else { FEAT_PASS_RUBBLE };
        assert_eq!(super::recall_open_neighbours(pass, super::loc { x: 5, y: 5 }), 8, "passable rubble is");
        // 50 worms at 1 HP/turn in a corridor: two can bite at a time.
        let rates = vec![1.0; 50];
        assert_eq!(super::recall_contact_cap(&rates, 2, 10.0, 34), 68.0);
        assert_eq!(super::recall_contact_cap(&[3.0, 1.0, 2.0], 2, 10.0, 34), 170.0, "the fastest two");
    }
}

/// #759: a fresh comparison on every think, including during an existing
/// flight. Count every awake visible attacker, including those which can
/// join while another is fought. A target we cannot damage now prevents a
/// winning verdict; no optimistic missing-foe or unknown-HP assumptions.
fn winning_fight(st: &mut BorgState) -> bool {
    let mode = p(Param::caution_winning_fight);
    if mode == 0 { return false; }
    let Some(race) = fight_race(st, false) else { return false };
    let FightRace { won, turns, incoming, hp, ref plans } = race;
    let margin = p(Param::caution_winning_fight_margin_percent);
    let margin_rejected = won && margin > 0 && !fight_margin_allows(turns, incoming, hp, margin);
    if margin_rejected {
        borg_note(st, &format!("# Fight race: expected HP left {:.3} is below or at the {margin}% reserve (#992)", f64::from(hp) - turns * incoming));
    }
    // The separate reserve note reports the trial veto. Keep the original
    // race verdict in diagnostic mode so both results remain visible.
    let reported_win = won && (mode == 2 || !margin_rejected);
    let foes: Vec<String> = plans.iter().map(|&(i, needed, a)| format!("{}:needs {needed} HP, attack {} {:.3} HP/turn",
        String::from_utf8_lossy(engine::race_name(usize::from(st.kills.kills[i].r_idx))), a.kind, f64::from(a.hp_per_turn_milli) / 1000.0)).collect();
    borg_note(st, &format!("# Fight race: {} attackers, {turns:.3} turns to kill, {incoming:.3} damage/turn, HP {hp}: {} (#759)",
        plans.len(), if reported_win { "winning" } else { "not winning" }));
    borg_note(st, &format!("# Fight race targets: {}", foes.join("; ")));
    // Mode 2 is a diagnostic: retain the unchanged control's actions so
    // estimates can be checked on its original losing AND winning fights.
    if mode == 2 || !won || margin_rejected { return false; }
    let (i, _, attack) = plans[0];
    crate::borg_combat_heal::quaff(st) || crate::borg_fight_attack::perform_focused_attack(st, i, attack)
}

/// #992: reserve a share of current HP for the fight-before-flight verdict.
fn fight_margin_allows(turns: f64, incoming: f64, hp: i32, margin_percent: i32) -> bool {
    turns * incoming * 100.0 < f64::from(hp) * f64::from(100 - margin_percent)
}

#[cfg(test)]
#[test]
fn fang_fight_wins_need_room_for_variation() {
    // Historical Elf Paladin 1194051723 and the shipped replay of Priest 1512540769.
    for (turns, damage, hp) in [(2.0, 4.750, 10), (2.0, 4.750, 11), (6.0, 4.027, 27)] {
        assert!(fight_margin_allows(turns, damage, hp, 0));
        assert!(!fight_margin_allows(turns, damage, hp, 20));
    }
    assert!(fight_margin_allows(6.0, 4.027, 34, 20));
    assert!(!fight_margin_allows(2.0, 4.0, 10, 20));
}

/// #759's race, as computed (`None`: not certified, so never winning).
pub(crate) struct FightRace {
    pub won: bool,
    /// The turns to kill every counted attacker, one after another.
    pub turns: f64,
    /// Their HP a turn against the Borg, for the whole fight.
    pub incoming: f64,
    pub hp: i32,
    /// The counted attackers, fastest to kill first: (kill index, HP to
    /// take, the attack).
    pub plans: Vec<(usize, i32, crate::borg_fight_attack::FocusedAttack)>,
}

/// #759's race (`winning_fight`). borg-reborn-rs (#1066): with
/// `adjacent_only`, only the awake monsters next to the Borg are fought and
/// counted; every other check (the Borg's own status, a town-hunt target,
/// an unseen attacker anywhere) still refuses the verdict.
pub(crate) fn fight_race(st: &mut BorgState, adjacent_only: bool) -> Option<FightRace> {
    // The direct-damage race does not model random confused commands or
    // ongoing poison/bleeding damage. Let the ordinary cures act first.
    if [BI_ISCONFUSED, BI_ISBLIND, BI_ISIMAGE, BI_ISCUT, BI_ISPOISONED].iter().any(|&t| st.borg.tr(t) != 0) { return None; }
    let mut plans = Vec::new();
    let mut incoming = 0.0;
    let mut in_contact = false;
    for i in 1..st.kills.nxt.max(0) as usize {
        let kill = st.kills.kills[i];
        if kill.r_idx == 0 || !kill.awake || kill.r_idx as usize >= engine::r_max().saturating_sub(1) {
            continue;
        }
        if crate::borg_town_hunt::viewed_target(st, &kill) {
            return None;
        }
        let d = engine::distance(st.borg.c, kill.pos);
        if st.cave.grid(kill.pos.x, kill.pos.y).info & crate::borg_cave_view::BORG_VIEW == 0 {
            if d <= 1 || crate::borg_danger::borg_danger_one_kill(st, st.borg.c.y, st.borg.c.x, 1, i as i32, true, true) > 0 {
                return None; // an attacker without a current observable target
            }
            continue;
        }
        if adjacent_only && d > 1 {
            continue;
        }
        if d > 1 && engine::race_flag_has(usize::from(kill.r_idx), RF_NEVER_MOVE) && kill.ranged_attack == 0 {
            continue;
        }
        let forecast = fight_incoming(st, i);
        if forecast.unknown_fight || forecast.unknown_damage { return None; }
        let danger = forecast.hp_per_turn;
        if danger <= 0.0 { continue; }
        in_contact |= d <= 1 || kill.ranged_attack != 0;
        incoming += danger;
        let Some(hp) = crate::borg_fight_attack::observed_kill_hp(&kill) else { return None };
        let Some(attack) = crate::borg_fight_attack::focused_attack(st, i) else { return None };
        plans.push((i, hp, attack));
    }
    if plans.is_empty() || !in_contact { return None; }
    // Remove the fastest-to-kill attacker first. Incoming remains the full
    // sum for the entire fight, a conservative bound as attackers die.
    plans.sort_by(|a, b| {
        let turns = |p: &(usize, i32, crate::borg_fight_attack::FocusedAttack)| f64::from(p.1) / f64::from(p.2.hp_per_turn_milli.max(1));
        turns(a).total_cmp(&turns(b)).then(a.0.cmp(&b.0))
    });
    let mana = st.borg.tr(BI_CURSP);
    let mut mana_left = mana;
    let mut spent = std::collections::BTreeMap::<i32, i32>::new();
    let mut turns = 0.0;
    for &(i, hp, attack) in &plans {
        let cost = attack.cost;
        let uses = cost.and_then(|c| c.uses).map(|u| {
            if cost.is_some_and(|c| c.spell) {
                if mana <= 0 { 0 } else { u * mana_left / mana }
            } else { (u - spent.get(&attack.kind).copied().unwrap_or(0)).max(0) }
        });
        // mon-move.c:1893-1897 gates regen on turn%100==0, regardless of
        // monster speed; :1914-1925 handles each monster once that turn.
        // regen_monster: at least 1 HP each 100 game turns,
        // doubled for REGENERATE. Charge its continuous mean immediately,
        // conservatively, rather than assuming a long fight has no healing.
        let kill = st.kills.kills[i];
        let regen = fight_regeneration(&kill);
        let damage = f64::from(attack.hp_per_turn_milli) / 1000.0 * f64::from(100 - cost.map_or(0, |c| c.fail_pct)) / 100.0 - regen;
        let fallback = (f64::from(attack.fallback) / 1000.0 - regen).max(0.0);
        let Some((t, used)) = race_turns(hp, damage, uses, attack.duration, fallback) else { return None };
        turns += t;
        if let Some(c) = cost {
            if c.spell {
                if let Some(uses) = c.uses {
                    let casts = uses.max(1);
                    let per_cast = (mana + casts - 1) / casts;
                    mana_left = (mana_left - per_cast * used).max(0);
                }
            } else { *spent.entry(attack.kind).or_default() += used; }
        }
    }
    let hp = st.borg.tr(BI_CURHP);
    let won = wins_race(turns, incoming, hp);
    Some(FightRace { won, turns, incoming, hp, plans })
}

pub(crate) fn fight_regeneration(kill: &crate::borg_flow_kill::BorgKill) -> f64 {
    let life_rating = kill.health.and_then(|health| health.life_rating).unwrap_or(0);
    let fast = kill.health.is_some_and(|health| health.regenerates_quickly);
    #[cfg(feature = "test-stair-handoff")]
    let (life_rating, fast) = if let Some((_, max_hp)) = kill.historical_health {
        let quick = engine::race_flag_has(
            usize::from(kill.r_idx), crate::headers::list_mon_race_flags_h::RF_REGENERATE,
        );
        (i32::from(max_hp), quick)
    } else {
        (life_rating, fast)
    };
    f64::from((life_rating / 100).max(1))
        * if fast { 2.0 } else { 1.0 }
        / f64::from(engine::extract_energy(engine::player_combat_speed().clamp(0, 199) as usize)).max(1.0)
}

fn category_threat_safe(hp: i32, target_damage: f64, other_danger: i64, other_limit: i64) -> bool {
    hp > 0 && target_damage.is_finite() && target_damage < f64::from(hp) && other_danger <= other_limit
}

/// Owner-approved review exception: the category itself never creates a
/// scare, but lethal contact or excessive danger from other foes can still
/// reach ordinary cures/escapes. Reuse today's threshold MULTIPLIER. The
/// quantity is other monsters' native danger, excluding the target and the
/// regional/fear-map terms; it is not today's full borg_danger sum.
pub(crate) fn category_attack_safe(st: &mut BorgState, target: usize) -> bool {
    category_attack_safe_with(st, target, true)
}

/// #842: `gate_target` false drops the target's own damage test (`target
/// damage < HP`, and its unmodelled-damage veto) for a fast-fragile monster,
/// which is attacked whatever it does; the other foes' danger still counts.
pub(crate) fn category_attack_safe_with(st: &mut BorgState, target: usize, gate_target: bool) -> bool {
    let hp = st.borg.tr(BI_CURHP);
    let target_damage = fight_incoming_with(st, target, true);
    let mut other_danger = 0_i64;
    for i in 1..st.kills.nxt.max(0) as usize {
        if i == target || st.kills.kills[i].r_idx == 0 { continue; }
        other_danger += i64::from(crate::borg_danger::borg_danger_one_kill(st, st.borg.c.y, st.borg.c.x, 1, i as i32, true, true)).max(0);
    }
    let limit = i64::from(hp) * i64::from(p(Param::caution_flee_danger_hp_multiplier));
    if !gate_target {
        // HP 0 is alive (the engine kills below zero).
        return hp >= 0 && other_danger <= limit;
    }
    // borg-reborn-rs (#1010): with caution_attack_price_status_blows, a
    // poison, drain or theft blow is priced (its dice, and poison's timer)
    // instead of refusing the target; a blow that can stop the Borg acting
    // still refuses it.
    if p(Param::caution_attack_price_status_blows) != 0 {
        let resists = st.borg.tr(BI_RPOIS) != 0 || st.borg.temp.res_pois;
        let energy = f64::from(engine::extract_energy(engine::player_combat_speed().clamp(0, 199) as usize));
        let per_tick = crate::borg_poison::hp_per_tick(st.borg.tr(BI_DAM_RED));
        let damage = target_damage.hp_per_turn + poison_hp_per_turn(target_damage.poisons, resists, energy, per_tick);
        return !target_damage.unpriced_damage && category_threat_safe(hp, damage, other_danger, limit);
    }
    !target_damage.unknown_damage && category_threat_safe(hp, target_damage.hp_per_turn, other_danger, limit)
}

#[cfg(test)]
mod breeder_danger_tests {
    /// #1009 (re-review of #1012): each flag is read at its own site, the
    /// pause's in `note_breeders_stoppable` and the boost's in
    /// `breeder_fight_hard`, and not at the other's. Both need the engine,
    /// so this pins their sources (the `recall_restricts` pattern); swapping
    /// the two reads fails it.
    #[test]
    fn each_breeder_flag_is_read_at_its_own_site() {
        let src = include_str!("borg_caution.rs");
        let body = |head: &str| {
            let at = &src[src.find(head).unwrap_or_else(|| panic!("{head}"))..];
            at[..at.find("\n}\n").unwrap()].to_string()
        };
        let pause = body(concat!("pub(crate) fn note_breeders_", "stoppable("));
        let boost = body(concat!("fn breeder_fight_", "hard(st: &mut BorgState"));
        let pause_flag = concat!("Param::caution_breeder_", "danger_damage_only");
        let boost_flag = concat!("Param::caution_breeder_", "boost_damage_only");
        assert!(pause.contains(pause_flag) && !pause.contains(boost_flag), "the pause reads its own flag only");
        assert!(boost.contains(boost_flag) && !boost.contains(pause_flag), "the boost reads its own flag only");
        assert!(pause.contains(concat!("pick_", "danger(")) && boost.contains(concat!("pick_", "danger(")));
    }

    /// #1009 (review of #1012, F2/F3): each switch picks its danger, and the
    /// other one is never computed.
    #[test]
    fn each_breeder_test_reads_one_danger_and_computes_only_it() {
        let mut calls = (0, 0);
        let full = |c: &mut (i32, i32)| { c.0 += 1; 32 };
        let without = |c: &mut (i32, i32)| { c.1 += 1; 2 };
        assert_eq!(super::pick_danger(&mut calls, false, full, without), 32, "off: the danger with fear");
        assert_eq!(calls, (1, 0), "off: the damage-only danger is not computed");
        assert_eq!(super::pick_danger(&mut calls, true, full, without), 2, "on: without fear");
        assert_eq!(calls, (1, 1), "on: the full danger is not computed again");
        // The boost at the shipped 5 tenths, HP 20: fires at 32, not at 2.
        let fires = |danger: i32| i64::from(danger) * 10 >= 20 * 5;
        assert!(fires(32) && !fires(2));
    }
}

#[cfg(test)]
mod category_threat_tests {
    /// #1010 (review of #1015, F3): `category_attack_safe_with` reads the
    /// switch on the gated path and then judges `unpriced_damage` and the
    /// poison rate, before the default `unknown_damage` test. It needs the
    /// engine, so this pins its source (the `recall_restricts` pattern).
    #[test]
    fn the_target_test_reads_the_price_switch_before_its_default() {
        let src = include_str!("borg_caution.rs");
        let body = &src[src.find(concat!("pub(crate) fn category_attack_", "safe_with(")).unwrap()..];
        let body = &body[..body.find("\n}\n").unwrap()];
        let switch = body.find(concat!("Param::caution_attack_", "price_status_blows")).expect("reads the switch");
        let default = body.find(concat!("!target_damage.", "unknown_damage &&")).expect("the default test");
        assert!(switch < default, "the switch is read before the default test");
        let priced = &body[switch..default];
        for part in [concat!("target_damage.", "unpriced_damage"), concat!("poison_hp_", "per_turn("), "return "] {
            assert!(priced.contains(part), "{part}");
        }
    }

    /// #1010: the white worm mass's poison is priced, a paralyzer is not.
    #[test]
    fn poison_and_drains_are_priced_paralysis_is_not() {
        for e in [b"POISON".as_slice(), b"LOSE_DEX", b"LOSE_ALL", b"EXP_80", b"EAT_GOLD", b"DISENCHANT", b"DRAIN_CHARGES"] {
            assert!(super::status_blow_priced(e), "{}", String::from_utf8_lossy(e));
        }
        for e in [b"PARALYZE".as_slice(), b"CONFUSE", b"BLIND", b"TERRIFY", b"HALLU", b"SHATTER", b"BLACK_BREATH", b"HURT"] {
            assert!(!super::status_blow_priced(e), "{}", String::from_utf8_lossy(e));
        }
        assert_eq!(super::poison_hp_per_turn(true, false, 10.0, 1), 1.0, "a tick a turn at normal speed");
        assert_eq!(super::poison_hp_per_turn(true, false, 20.0, 1), 0.5, "a fast Borg takes half a tick a turn");
        assert_eq!(super::poison_hp_per_turn(true, false, 10.0, 0), 0.0, "flat reduction absorbs the poison");
        assert_eq!(super::poison_hp_per_turn(true, true, 10.0, 1), 0.0, "resisted");
        assert_eq!(super::poison_hp_per_turn(false, false, 10.0, 1), 0.0);
        // The Mage 461220874's worm: 1d2 crawl about 0.9 a turn plus the
        // timer against HP 20: attackable.
        assert!(super::category_threat_safe(20, 0.9 + 1.0, 0, 40));
    }

    #[test]
    fn first_sight_attack_yields_to_real_danger() {
        assert!(super::category_threat_safe(20, 6.5, 0, 40), "healthy Borg shoots lone cat");
        assert!(!super::category_threat_safe(6, 6.5, 0, 12), "cat can kill before another action");
        assert!(!super::category_threat_safe(20, 6.5, 41, 40), "other foes exceed existing flight threshold");
        assert!(super::category_threat_safe(20, 6.5, 40, 40), "ordinary threshold is strict greater-than");
    }
}

/// #760/#759: before any dungeon flight, including the light/countdown
/// and depth-return rungs which otherwise precede borg_caution. In order:
/// attack on sight (#760), the lone slow monster (#878, `lone_slow_attack`),
/// the winning fight (#759).
pub(crate) fn fight_before_flight(st: &mut BorgState) -> bool {
    // borg-reborn-rs (#1125, review of #1129, finding 2): with
    // `escape_paralyser_fight_lost`, next to an awake paralyser the early
    // fight waits: caution and its escapes decide first (an equal-speed
    // homunculus drew `lone_slow_attack` ahead of the Phase rule).
    if crate::borg_escape::paralyser_defers_early_fight(st) {
        return false;
    }
    // borg-reborn-rs (#1140, `deal_with_poison`; review of #1146, finding 3):
    // poisoned next to an awake poisoner, with a cure due, or past the HP and
    // the healing, `borg_caution` (the race, the cure, the leave) goes first.
    if crate::borg_poison::defers_early_fight(st) {
        return false;
    }
    crate::borg_fight_attack::attack_on_sight(st)
        // borg-reborn-rs (#878): a lone slow monster, by the ranged attack.
        || crate::borg_lone_target::attack(st)
        || winning_fight(st)
}

pub fn borg_caution(st: &mut BorgState) -> bool {
    watch_for_recall(st);
    observe_retreat_landing(st);
    // borg-reborn-rs (#1140): the poison still to come, noted (A).
    crate::borg_poison::observe(st);
    let mut nasty = false;

    /*** Notice "nasty" situations ***/

    // About to run out of light is extremely nasty
    if st.borg.tr(BI_LIGHT) == 0
        && i32::from(st.items.items[inven_light()].timeout) < p(Param::caution_nasty_light_timeout)
    {
        nasty = true;
    }

    // Starvation, blindness, confusion, hallucination are nasty
    for f in [BI_ISWEAK, BI_ISBLIND, BI_ISCONFUSED, BI_ISIMAGE] {
        if st.borg.tr(f) != 0 {
            nasty = true;
        }
    }

    // if on level 100 and not ready for Morgoth, run
    if st.borg.tr(BI_CDEPTH) == 100
        && borg_timer(st, st.borg.time.level) < p(Param::caution_questor_arrival_turns)
        && !st.borg.morgoth_position
        && st.borg.ready_morgoth <= 0
        && st.borg.tr(BI_KING) == 0
    {
        // teleport level up to 99 to finish uniques
        if borg_spell(st, TELEPORT_LEVEL)
            || borg_read_scroll(st, st.item_val.sv_scroll_teleport_level)
            || borg_activate_item(st, st.act.tele_level)
        {
            borg_note(st, "# Rising one dlevel (Not ready for Morgoth)");
            return true;
        }

        // Start leaving
        if !st.borg.goal.leaving {
            // Note
            borg_note(st, "# Leaving (Not ready for Morgoth now)");

            // Start leaving
            st.borg.goal.leaving = true;
            if borg_flow_stair_less(st, GOAL_FLEE, false) {
                return true;
            }
        }
    }

    /*** Evaluate local danger ***/

    // Monsters on all sides of me?
    let borg_surround = borg_surrounded(st);

    // Only allow three 'escapes' per level unless heading for morogoth
    // or fighting a unique, then allow 85.
    if ((i32::from(st.borg.escapes) > p(Param::caution_escape_limit) && st.borg.mon.unique == 0 && st.borg.ready_morgoth == 0)
        || i32::from(st.borg.escapes) > p(Param::caution_escape_absolute_limit))
        // No leaving if going after questors
        && st.borg.tr(BI_CDEPTH) <= p(Param::caution_escape_limit_max_depth)
    {
        // Start leaving
        start_leaving(st, "# Leaving (Too many escapes)");

        // Start fleeing
        if i32::from(st.borg.escapes) > p(Param::caution_escape_flee_limit) {
            start_fleeing(st, "# Fleeing (Too many escapes)");
        }
    }

    // No hanging around if nasty here.
    if st.borg.mon.scary {
        // Note
        borg_note(st, "# Scary guy on level.");

        // borg-reborn-rs (#530): which goals the scare itself sets.
        let before = (st.borg.goal.leaving, st.borg.goal.fleeing, st.borg.goal.fleeing_to_town);

        // Start leaving
        start_leaving(st, "# Leaving (Scary guy on level)");

        // Start fleeing
        start_fleeing(st, "# Fleeing (Scary guy on level)");

        // Return to town quickly after leaving town
        if st.borg.tr(BI_CDEPTH) == 0 {
            st.borg.goal.fleeing_to_town = true;
        }
        let goal = st.borg.goal.clone();
        note_scary_goals(&mut st.borg.mon, before, &goal);
    }

    // Make a note if Ignoring monsters (no fighting)
    if st.borg.goal.ignoring {
        borg_note(st, "# Ignoring combat with monsters.");
    }

    // Note if ignorig messages
    if st.borg.dont_react {
        borg_note(st, "# Borg ignoring messges.");
    }

    // Look around
    // borg-reborn-rs (#1762, review of #1764, finding 3, and its re-review,
    // finding 1): a slow monster that has just stepped in may be priced 0
    // for the next action (`with_slow_timing`, `pos_danger`). Only the
    // choices about this one action read it: the situation note, the heals
    // and defences, the backup swap and the one-step retreat and back-away.
    // Every choice that leaves, escapes or looks past the next action (the
    // fleeing and leaving tests, the stairs, recall, the return to town, the
    // unseen-bump Phase Door, the exits, the cornered-fight tests, the
    // escapes and the emergency heal) reads the full danger (`full_danger`);
    // so do the escapes and removals `borg_defend` scores
    // (`borg_defend_with`, second re-review).
    let horizon = p(Param::caution_danger_horizon);
    let pos_danger = with_slow_timing(st, |st| borg_danger(st, st.borg.c.y, st.borg.c.x, horizon, true, false));
    let full_danger = if st.borg.mon.slow_arrived_len == 0 {
        pos_danger
    } else {
        borg_danger(st, st.borg.c.y, st.borg.c.x, horizon, true, false)
    };

    // Describe (briefly) the current situation
    // Danger (ignore stupid "fear" danger)
    if (pos_danger > i32::from(st.borg.avoidance) / 10
        || pos_danger
            > i32::from(
                st.danger.fear_region[(st.borg.c.y / 11) as usize][(st.borg.c.x / 11) as usize],
            )
        || st.borg.morgoth_position
        || st.borg.tr(BI_ISWEAK) != 0
        || st.borg.tr(BI_CDEPTH) == 100)
        && st.borg.tr(BI_KING) == 0
    {
        // Describe (briefly) the current situation
        let note = format!(
            "# Loc:{},{} Dep:{} Lev:{} HP:{}/{} SP:{}/{} Danger:p={}",
            st.borg.c.y,
            st.borg.c.x,
            st.borg.tr(BI_CDEPTH),
            st.borg.tr(BI_CLEVEL),
            st.borg.tr(BI_CURHP),
            st.borg.tr(BI_MAXHP),
            st.borg.tr(BI_CURSP),
            st.borg.tr(BI_MAXSP),
            pos_danger
        );
        borg_note(st, &note);
        if st.borg.resistance != 0 {
            // Divides by borg_game_ratio like C (0 panics where C traps).
            let ratio = i32::from(st.traits.game_ratio);
            let note = format!(
                "# Protected by Resistance (borg turns:{}; game turns:{})",
                i32::from(st.borg.resistance) / ratio,
                engine::player_timed(TMD_OPP_ACID)
            );
            borg_note(st, &note);
        }
        if st.borg.temp.shield {
            borg_note(st, "# Protected by Mystic Shield");
        }
        if st.borg.temp.prot_from_evil {
            borg_note(st, "# Protected by PFE");
        }
        if st.borg.morgoth_position {
            borg_note(st, "# Protected by Sea of Runes.");
        }
        if st.borg.near.unique >= 10 {
            borg_note(st, "# Questor Combat.");
        }
        if st.borg.status.anti_summon {
            borg_note(st, "# Protected by anti-summon corridor.");
        }
    }
    // Comment on glyph and stairs
    let (on_upstair, on_dnstair) = note_standing(st);


    // borg-reborn-rs (#1140, `deal_with_poison`): a fight the pending
    // poison and the poison it adds would finish is lost: leave, and step out
    // of reach of a poisoner that never moves, before any cure is drunk to
    // stay in it.
    if let Some((true, immobile)) = crate::borg_poison::fight_race(st) {
        start_leaving(st, "# Leaving (a poison fight lost, #1140)");
        start_fleeing(st, "# Fleeing (a poison fight lost, #1140)");
        if immobile {
            if let Some(i) = best_step_out_of_immobile_reach(st) {
                borg_note(st, "# Stepping out of reach of a poisoner that never moves (#1140)");
                borg_keypress(st, i2d(i32::from(engine::ddd(i))));
                st.borg.goal.type_0 = 0;
                return true;
            }
        }
    }

    // borg-reborn-rs (#1140, `deal_with_poison`): a poison cure the Borg
    // has is used once the poison matters, at any danger and with no roll.
    if crate::borg_poison::cure_carried(st) {
        return true;
    }

    if !st.borg.goal.fleeing {
        // Start being cautious and trying to not die
        if st.borg.tr(BI_CLASS) == CLASS_MAGE
            && !st.borg.morgoth_position
            && !st.borg.status.anti_summon
            && st.borg.tr(BI_ISBLIND) == 0
            && st.borg.tr(BI_ISCUT) == 0
            && st.borg.tr(BI_ISPOISONED) == 0
            && st.borg.tr(BI_ISCONFUSED) == 0
        {
            // do some defense before running away
            if borg_defend_with(st, pos_danger, full_danger) {
                return true;
            }

            // try healing before running away
            if borg_heal(st, pos_danger) {
                return true;
            }
        } else {
            // try healing before running away
            if borg_heal(st, pos_danger) {
                return true;
            }

            // do some defense before running away!
            if borg_defend_with(st, pos_danger, full_danger) {
                return true;
            }
        }
    } else {
        // borg-reborn-rs (#369): fleeing must not exclude healing merely
        // because the current HP cannot absorb another round. borg_heal()
        // checks whether the chosen cure makes that round survivable and
        // retains the configured wound, level and resource limits.
        //
        // (Consumer improvement unit I-002, better-borg-c `4.2.6-impact-v10`.)
        if borg_heal(st, pos_danger) {
            return true;
        }
    }

    // borg-reborn-rs (#913): Speed after healing (and #1140 and defend) and before the swap, the
    // stair walks, the retreat and the escapes below, when faster monsters are on the Borg
    // (fleeing too: borg_defend's Speed is never asked while fleeing).
    if emergency_speed(st) {
        return true;
    }

    // do some swapping before running away!
    if crate::borg_trait::borg_uses_swaps(st)
        && pos_danger > i32::from(st.borg.avoidance) / p(Param::caution_swap_danger_divisor)
        && borg_backup_swap(st, pos_danger)
    {
        return true;
    }

    // If I am waiting for recall, & safe, and not taking damage, stay put.
    // (Patched carry 0151, official Angband `f514618`: poison and cuts cost
    // hit points every turn, so the stock rest is not taken. Fixed change,
    // not a parameter: it is a bug correction, not a threshold.)
    let afflicted = st.borg.tr(BI_ISPOISONED) != 0 || st.borg.tr(BI_ISCUT) != 0;
    if st.borg.goal.recalling != 0
        && !afflicted
        && crate::borg_flow_misc::borg_check_rest(st, st.borg.c.y, st.borg.c.x)
        && st.borg.tr(BI_CDEPTH) != 0
        && st.borg.tr(BI_ISHUNGRY) == 0
    {
        // borg-reborn-rs (#567): a monster was near a moment ago: one turn.
        if recall_rest_held(st) {
            return true;
        }
        // rest here until lift off
        borg_note(st, "# Resting for Recall.");
        borg_keypress(st, key(b'R'));
        for digit in p(Param::caution_recall_rest_turns).to_string().bytes() {
            borg_keypress(st, key(digit));
        }
        borg_keypress(st, KC_ENTER);

        // I'm not in a store
        st.borg.in_shop = false;

        return true;
    }

    // Waiting for recall but not resting: the heal is skipped when fleeing
    // (0151, official `f514618`)
    if st.borg.goal.fleeing && st.borg.goal.recalling != 0 && borg_heal(st, pos_danger) {
        return true;
    }

    // If I am waiting for recall in town
    if st.borg.goal.recalling != 0
        && st.borg.goal.recalling
            <= i32::from(st.traits.game_ratio) * p(Param::caution_recall_prep_turns)
        && st.borg.tr(BI_CDEPTH) == 0
        && borg_prep_leave_level_spells(st)
    {
        return true;
    }

    /*** Danger ***/

    // Impending doom
    // Don't take off in the middle of a fight
    // just to restock and it is useless to restock
    // if you have just left town.
    if st.borg.near.unique == 0
        && borg_timer(st, st.borg.time.town) > p(Param::caution_restock_town_delay)
        && crate::borg_prepared::borg_restock_c(st, st.borg.tr(BI_CDEPTH)).is_some()
    {
        // Start leaving
        if !st.borg.goal.leaving {
            // Note
            let r = crate::borg_prepared::borg_restock_c(st, st.borg.tr(BI_CDEPTH));
            note_with_reason(st, b"# Leaving (restock) ", r);

            // Start leaving
            st.borg.goal.leaving = true;
        }
        // Start fleeing
        if !st.borg.goal.fleeing
            && st.borg.tr(BI_ACCW) < p(Param::caution_restock_ccw_count)
            && st.borg.tr(BI_FOOD) > p(Param::caution_restock_food_count)
            && st.borg.tr(BI_AFUEL) > p(Param::caution_restock_fuel_count)
            && borg_timer(st, st.borg.time.level) > p(Param::caution_restock_level_delay)
        {
            // Flee
            let r = crate::borg_prepared::borg_restock_c(st, st.borg.tr(BI_CDEPTH));
            note_with_reason(st, b"# Fleeing (restock) ", r);

            // Start fleeing
            st.borg.goal.fleeing = true;
        }
    }
    // Excessive danger
    else if excessive_danger(
        full_danger,
        st.borg.tr(BI_CURHP),
        crate::borg_poison::decision_pending_hp(st),
        p(Param::caution_flee_danger_hp_multiplier),
    ) {
        // Start fleeing
        // do not flee level if going after Morgoth or fighting a unique
        if !st.borg.goal.fleeing
            && st.borg.near.unique == 0
            && st.borg.tr(BI_CLEVEL) < p(Param::caution_flee_max_level)
            && !st.borg.status.vault
            && (st.borg.tr(BI_CDEPTH) < 100 && st.borg.ready_morgoth != 1)
        {
            // Note
            borg_note(st, "# Fleeing (excessive danger)");

            // Start fleeing
            st.borg.goal.fleeing = true;
        }
    }
    // Potential danger (near death) in town
    else if st.borg.tr(BI_CDEPTH) == 0
        && excessive_danger(full_danger, st.borg.tr(BI_CURHP), crate::borg_poison::decision_pending_hp(st), 1)
        && st.borg.tr(BI_CLEVEL) < p(Param::caution_town_flee_max_level)
    {
        // Flee now
        start_leaving(st, "# Leaving (potential danger)");
    }

    // borg-reborn-rs (#840): short of kit, a real danger sends it to the stairs.
    // Its own test, not a branch of the chain above: with `kit_restock` on the
    // restock branch fires first and would mask it (review of #844, finding 3).
    if crate::borg_kit::leave_danger_percent(st)
        .is_some_and(|pct| full_danger >= (st.borg.tr(BI_CURHP) * pct / 100).max(1))
        && !st.borg.goal.fleeing
        && st.borg.near.unique == 0
        && !st.borg.status.vault
    {
        start_fleeing(st, "# Fleeing (short of kit)");
    }

    /*** Stairs ***/

    let avoidance = i32::from(st.borg.avoidance);
    // Leaving or Fleeing, take stairs
    // borg-reborn-rs (#614): the stairs rule sets the way itself; choose_stairs
    // is skipped then, so nothing cancels a departure the rule has noted
    // (review of #616, N1).
    // borg-reborn-rs (#1178, review): a descent the selection machinery
    // itself just chose — leave_stairs_on_monster (a recovering Borg on a
    // staircase a monster threatens) or choose_stairs — is fresh intent,
    // not the stale flag the gate below exists for; it stays eligible.
    // The selectors report their own down choice: a flag that was already
    // set on entry (the failed dive's stale flag) must not hide a fresh
    // selection of the same staircase (re-review of #1185).
    let leave_selection = if !(st.borg.goal.leaving || st.borg.goal.fleeing || st.borg.mon.scary) {
        leave_stairs_on_monster(st, full_danger)
    } else {
        None
    };
    let mut choose_selected_down = false;
    if leave_selection.is_none()
        && (st.borg.goal.leaving
            || st.borg.goal.fleeing
            || st.borg.mon.scary
            || ((full_danger > avoidance
                || (st.borg.tr(BI_CLEVEL) < p(Param::caution_stair_low_level)
                    && full_danger > avoidance / p(Param::caution_stair_danger_divisor)))
                && on_upstair))
    // danger and standing on stair
    {
        choose_selected_down = choose_stairs(st, full_danger);
    }
    // Fresh intent from either selector's own decision.
    let fresh_emergency = leave_selection == Some(false) || choose_selected_down;

    // Take stairs up
    if (st.borg.stair_less || just_fled(st, st.borg.time.flee_less))
        && !engine::player_opt(OPT_birth_force_descend)
        && !recall_holds_up_stair(st, full_danger)
    {
        // Usable stairs
        if u32::from(st.cave.grid(st.borg.c.x, st.borg.c.y).feat) == FEAT_LESS || on_upstair {
            // Log it
            borg_note(st, "# Leaving via up stairs.");

            // Take the stairs
            borg_keypress(st, key(b'<'));

            // Success
            return true;
        }
    }

    // A previous decision to dive can outlast the supplies that justified it.
    let fled_down = just_fled(st, st.borg.time.flee_more)
        && !rising_holds_descent(st, full_danger)
        && !rising_holds_flee_descent(st);
    if !cfg!(feature = "vanilla-angband")
        && p(Param::caution_standing_descent_gated) != 0
        && st.borg.stair_more
        && !fresh_emergency
        && st.borg.tr(BI_CDEPTH) != 0
        && !st.borg.goal.fleeing
        && !st.borg.mon.scary
        && full_danger <= avoidance
        && crate::borg_flow_stairs::more_unfit(st, false)
    {
        st.borg.stair_more = false;
    }

    // Take stairs down
    if (st.borg.stair_more || fled_down) && !recall_restricts(st) {
        // Usable stairs
        if u32::from(st.cave.grid(st.borg.c.x, st.borg.c.y).feat) == FEAT_MORE || on_dnstair {
            if !fresh_emergency && !fled_down && full_danger <= 0 && crate::borg_ranged::return_to_town(st) {
                return true;
            }
            // borg-reborn-rs (#1178): `stair_more` is set before the descent
            // flows it belongs to (the leaving block, the power dive,
            // borg_leave_level's dive) and survives their failure until a
            // new level clears it — C's own bookkeeping. A later think
            // standing on a down staircase then takes it here on a stale
            // flag, past the descent gates the dive itself would have
            // applied. caution_standing_descent_gated applies those gates
            // (more_refused) to this take; a fresh selection of this very
            // call (leave_stairs_on_monster, choose_stairs — the recovering
            // Borg's escape) stays eligible. 0 keeps C.
            let gated_refuses = p(Param::caution_standing_descent_gated) != 0
                && !fresh_emergency
                && !fled_down
                && more_refused(st, false);
            if !gated_refuses {
                if borg_prep_leave_level_spells(st) {
                    return true;
                }

                // Take the stairs
                borg_keypress(st, key(b'>'));

                // Success
                return true;
            }
        }
    }

    // borg-reborn-rs (#1498): True Seeing as a blindness cure, after the stairs.
    if borg_true_seeing_cure(st) {
        return true;
    }

    /*** Deal with critical situations ***/

    // Require light
    if st.borg.tr(BI_LIGHT) == 0 {
        // No Lite, AND Not Glowing
        let need = borg_maintain_light(st);
        if need == BorgNeed::MetNeed {
            return true;
        } else if need == BorgNeed::UnmetNeed && st.borg.tr(BI_CDEPTH) != 0 {
            // Flee for fuel
            start_leaving(st, "# Leaving (need fuel)");
        }
    }

    // Prevent starvation
    if st.borg.tr(BI_ISWEAK) != 0 {
        // Attempt to satisfy hunger
        if borg_try_planned_hunger_spells(st)
            || borg_eat_food_any(st)
            || borg_spell(st, REMOVE_HUNGER)
            || borg_spell(st, HERBAL_CURING)
        {
            // Success
            return true;
        }

        // Try to restore mana then cast the spell next round
        if borg_quaff_potion(st, st.item_val.sv_potion_restore_mana)
            || borg_activate_item(st, st.act.restore_mana)
        {
            return true;
        }

        // Flee for food
        if st.borg.tr(BI_CDEPTH) != 0 {
            start_leaving(st, "# Leaving (need food)");
            start_fleeing(st, "# Fleeing (need food)");
        }
    }

    // borg-reborn-rs (#1770, owner): a monster in view of high danger and no
    // ranged attack to meet it with: back to the stairs.
    unarmed_leave(st);

    // Prevent breeder explosions when low level
    // borg-reborn-rs (#503): not without an easy escape: stand and fight.
    // borg-reborn-rs (#1740): only with caution_breeder_c_flee.
    if st.borg.near.breeder
        && p(Param::caution_breeder_c_flee) != 0
        && st.borg.tr(BI_CLEVEL) < p(Param::caution_breeder_flee_max_level)
        && !breeder_stand(st)
        // borg-reborn-rs (#722, lead b): not from a one-think pause.
        && !breeder_stand_paused(st)
    {
        start_fleeing(st, "# Fleeing (breeder level)");
    }

    // borg-reborn-rs (#781 review): ordinary healing, defence, Recall and
    // emergency food keep priority; the unseen response precedes stair walking.
    if unseen_bump_response(st, full_danger) { return true; }

    /*** Flee on foot ***/

    // Desperation Head for stairs
    if (st.stairs.less.num != 0 || st.stairs.more.num != 0)
        && (st.borg.goal.fleeing
            || st.borg.mon.scary
            || (full_danger > i32::from(st.borg.avoidance)
                && st.borg.tr(BI_CLEVEL) < p(Param::caution_desperate_max_level)))
        && desperate_for_stairs(st, full_danger)
    {
        return true;
    }

    // borg-reborn-rs (#544): only breeders near and outmatched, walk out of
    // their room instead of fighting where it stands.
    if breeder_exit(st, full_danger) {
        return true;
    }

    // borg-reborn-rs (#690): surrounded by monsters slower than the Borg (or
    // that never move) at the danger cap: walk out instead of fighting.
    if slow_crowd_exit(st, full_danger) {
        return true;
    }

    // borg-reborn-rs (#1770): breeders taking over a room are fought from a
    // corridor. After the escapes and the two exits above, which keep their
    // say, and before the cornered boosts and the retreat.
    if breeder_choke(st) {
        return true;
    }

    // borg-reborn-rs (#504): cornered (no escape, a fight on, danger at or
    // above the HP): every buff it carries or can cast, Monster Confusion
    // against a big monster, then a melee class fights without backing away.
    let cornered = fight_cornered(st, full_danger);
    // The boosts. #457's outmatched heal stays at the end of `borg_caution`,
    // after retreat and back-away: tried first, it kept a cornered Borg
    // drinking in place where one step away saved it (#511 replays).
    if cornered && cornered_boost(st, "Cornered") {
        return true;
    }
    if !cornered && breeder_fight_hard(st, full_danger) && cornered_boost(st, "Hard breeder fight") {
        return true;
    }
    let all_out = cornered && melee_class(st);

    // Strategic retreat
    //
    // Do not retreat if
    // 1) we are icky (poisoned, blind, confused etc
    // 2) we have boosted our avoidance because we are stuck
    // 3) we are in a Sea of Runes
    // 4) we are not in a vault
    let danger_test = pos_danger > retreat_danger_threshold(st);
    // borg-reborn-rs (#556): fighting through breeders to the stairs, no
    // retreat or back-away undoes the flight while the danger is below the HP.
    let through = breeder_fighting_through(st, full_danger);
    // borg-reborn-rs (#934, review of #968): poisoned without a cure, the
    // escapes first when one is at hand; when they decline, the retreat.
    if !all_out
        && !through
        && may_move_away(st, danger_test, nasty, borg_surround, pos_danger, true)
        && poisoned_escape_first(st, full_danger)
    {
        return true;
    }
    let from = st.borg.c;
    if !all_out
        && !through
        && may_move_away(st, danger_test, nasty, borg_surround, pos_danger, true)
        && !retreat_oscillation_veto(st)
        && !immobile_neighbour_veto(st)
        && retreat(st, pos_danger, borg_surround)
    {
        note_retreat_taken(st, from);
        return true;
    }

    /*** Escape if possible ***/

    // Attempt to escape via spells
    if borg_escape(st, full_danger) {
        return true;
    }

    // borg-reborn-rs (#584, owner): the Phase Door rule refused a Phase Door
    // and no escape acted: attack, at range when nothing is adjacent, else
    // boost (`phase_rule_act`, once per think).
    if crate::borg_escape::phase_rule_act(st) {
        return true;
    }

    /*** Back away ***/
    // Do not back up if
    // 1) we are nasty (poisoned, blind, confused etc
    // 2) we are boosting our avoidance because we are stuck
    // 3) we are in a sweet Morgoth position (sea of runes)
    // 4) the monster causing concern is asleep
    // 5) we are not in a vault
    // 6) loads of HP
    let danger_test =
        pos_danger > i32::from(st.borg.avoidance) * p(Param::caution_back_danger_tenths) / 10;
    // borg-reborn-rs (#1023): with caution_retreat_oscillation_backaway, a
    // back-away joins the run of retreats (seed 1512540769: "Backing up to
    // 88,45" from 45,89, undone by the stair flight, mixed with retreats from
    // 43,96 until death).
    let backaway_counted = p(Param::caution_retreat_oscillation_backaway) != 0;
    let from = st.borg.c;
    if !all_out
        && !through
        && may_move_away(st, danger_test, nasty, borg_surround, pos_danger, false)
        && !(backaway_counted && retreat_oscillation_veto(st))
        && back_away(st, pos_danger, borg_surround)
    {
        if backaway_counted {
            note_retreat_taken(st, from);
        }
        return true;
    }

    /*** Cures ***/

    // cure confusion, second check, first (slightly different) in
    // borg_heal.
    let held = cure_held_for_attack(st);
    if held {
        borg_note(st, "# Not fixing Confusion next to an immobile confuser: attacking first (#867, cures)");
    }
    if st.borg.tr(BI_ISCONFUSED) != 0 && !held {
        if st.borg.tr(BI_MAXHP) - st.borg.tr(BI_CURHP) >= p(Param::caution_confused_emergency_loss)
            && (borg_quaff_potion(st, st.item_val.sv_potion_healing)
                || borg_quaff_potion(st, st.item_val.sv_potion_star_healing)
                || borg_quaff_potion(st, st.item_val.sv_potion_life))
        {
            borg_note(st, "# Healing.  Confusion.");
            return true;
        }
        if borg_eat(st, TV_MUSHROOM as i32, st.item_val.sv_mush_cure_mind)
            || borg_quaff_potion(st, st.item_val.sv_potion_cure_serious)
            || borg_quaff_crit(st, false)
            || (confusion_clw_cure() && borg_quaff_potion(st, st.item_val.sv_potion_cure_light))
            || borg_quaff_potion(st, st.item_val.sv_potion_healing)
            || borg_activate_item(st, st.act.cure_confusion)
            || borg_use_staff_fail(st, st.item_val.sv_staff_healing)
        {
            borg_note(st, "# Healing.  Confusion.");
            return true;
        }
    }

    // Cure fear when afraid
    if (st.borg.tr(BI_ISAFRAID) != 0 && st.borg.tr(BI_CRSFEAR) == 0)
        && (engine::randint0(100) < p(Param::caution_fear_cure_chance)
            || (st.borg.tr(BI_CLASS) == CLASS_WARRIOR && st.borg.tr(BI_AMISSILES) <= 0))
        && (borg_eat(st, TV_MUSHROOM as i32, st.item_val.sv_mush_cure_mind)
            || borg_quaff_potion(st, st.item_val.sv_potion_boldness)
            || borg_quaff_potion(st, st.item_val.sv_potion_heroism)
            || borg_quaff_potion(st, st.item_val.sv_potion_berserk)
            || borg_spell_fail(st, BERSERK_STRENGTH, p(Param::caution_fear_berserk_fail)) // berserk
            || borg_spell_fail(st, HEROISM, p(Param::caution_fear_hero_fail)) // hero
            || borg_activate_item(st, st.act.cure_paranoia)
            || borg_activate_item(st, st.act.hero)
            || borg_activate_item(st, st.act.shero)
            || borg_activate_item(st, st.act.cure_mind)
            || borg_activate_item(st, st.act.rage_bless_resist)
            || borg_activate_item(st, st.act.rem_fear_pois)
            || borg_spell_fail(st, HOLY_WORD, p(Param::caution_fear_holy_fail)))
    {
        return true;
    }

    /*** Note impending death XXX XXX XXX ***/

    // Flee from low hit-points
    if (st.borg.tr(BI_CURHP) < st.borg.tr(BI_MAXHP) / p(Param::caution_flee_low_hp_divisor)
        || (st.borg.tr(BI_CURHP) < st.borg.tr(BI_MAXHP) / p(Param::caution_flee_moderate_hp_divisor)
            && st.borg.tr(BI_CURHP) < st.borg.tr(BI_CLEVEL) * p(Param::caution_flee_hp_per_level)))
        && st.borg.tr(BI_ACCW) < p(Param::caution_flee_ccw_count)
        && st.borg.tr(BI_AHEAL) < p(Param::caution_flee_heal_count)
        // Flee from low hit-points
        && st.borg.tr(BI_CDEPTH) != 0
        && engine::randint0(100) < p(Param::caution_flee_low_hp_chance)
    {
        start_leaving(st, "# Leaving (low hit-points)");
        start_fleeing(st, "# Fleeing (low hit-points)");
    }

    // borg-reborn-rs (#1140, `deal_with_poison`): the poison will take
    // more than the HP and the healing carried: leave for town now, by
    // Recall or climbing, without waiting for half HP and a roll.
    if let Some(t) = crate::borg_poison::unfixable_here(st) {
        start_leaving(st, "# Leaving (the poison outlasts HP and healing, #1140)");
        start_fleeing(st, "# Fleeing (the poison outlasts HP and healing, #1140)");
        if crate::borg_poison::leave_recall(st, &t) {
            return true;
        }
    }

    // Flee from bleeding wounds or poison and no heals
    if (st.borg.tr(BI_ISCUT) != 0 || st.borg.tr(BI_ISPOISONED) != 0)
        && st.borg.tr(BI_CURHP) < st.borg.tr(BI_MAXHP) / p(Param::caution_flee_status_hp_divisor)
        // Flee from bleeding wounds
        && st.borg.tr(BI_CDEPTH) != 0
        && engine::randint0(100) < p(Param::caution_flee_status_chance)
    {
        start_leaving(st, "# Leaving (bleeding/poison)");
        start_fleeing(st, "# Fleeing (bleeding/poison)");
    }

    // Emergency check on healing.  Borg_heal has already been checked but
    // but we did not use our ez_heal potions.  All other attempts to save
    // ourselves have failed.  Use the ez_heal if I have it.
    if (st.borg.tr(BI_CURHP) < st.borg.tr(BI_MAXHP) / p(Param::caution_reserve_critical_hp_divisor) // dangerously low HP -OR-
        || (full_danger > st.borg.tr(BI_CURHP) // extreme danger -AND-
            && (st.borg.tr(BI_ATELEPORT) + st.borg.tr(BI_AESCAPE) <= p(Param::caution_reserve_escape_count)
                && st.borg.tr(BI_CURHP) < st.borg.tr(BI_MAXHP) / p(Param::caution_reserve_danger_hp_divisor)))
        // low on escapes
        || (st.borg.tr(BI_AEZHEAL) > p(Param::caution_reserve_heal_count) && st.borg.tr(BI_CURHP) < st.borg.tr(BI_MAXHP) / p(Param::caution_reserve_surplus_hp_divisor))
        // moderate danger, lots of heals
        || (st.borg.tr(BI_MAXHP) - st.borg.tr(BI_CURHP) >= p(Param::caution_reserve_unique_loss)
            && st.borg.near.unique != 0
            && st.borg.tr(BI_CDEPTH) >= p(Param::caution_reserve_unique_depth)))
        // moderate danger, unique, deep
        && (borg_quaff_potion(st, st.item_val.sv_potion_star_healing)
            || borg_quaff_potion(st, st.item_val.sv_potion_healing)
            || borg_quaff_potion(st, st.item_val.sv_potion_life))
    {
        borg_note(st, "# Using reserve EZ_Heal.");
        return true;
    }

    // Use "recall" to flee if possible
    // borg-reborn-rs (#539, owner): only when no staircase is known (a free
    // up or down staircase on the level). Otherwise the Borg keeps the
    // scroll and carries on: the flee flow walks it to the stairs, and it
    // still fights and heals on the way. Recall costs the scroll and 15-35
    // turns of waiting, often next to the monster it flees.
    if st.borg.goal.fleeing
        && !st.borg.goal.fleeing_to_town
        && st.borg.tr(BI_CDEPTH) >= 1
        && !stairs_before_recall(st)
        && !ranged_before_recall(st)
        && !breeder_recall_held(st)
        && recall_escape_allowed(st, Some(pos_danger))
        && crate::borg_escape::borg_recall_for_flight(st)
    {
        // Note
        borg_note(st, "# Fleeing the level (recall)");

        // Success
        return true;
    }

    // If I am waiting for recall,and in danger, buy time with
    // phase and cure_anythings.
    // borg-reborn-rs (#603): with caution_recall_wait_as_usual the ordinary
    // escape and attack decisions apply instead.
    // borg-reborn-rs (#1678, owner 2026-12-01): a horde attacking with no
    // group attack to answer it also buys time, at any depth.
    // The danger first (review of #1691 at d761bf5): the horde check runs an
    // attack estimate.
    if pos_danger > i32::from(st.borg.avoidance) * p(Param::caution_recall_danger_multiplier) && {
        let restricted = recall_restricts(st);
        let horde = !restricted && horde_wait(st);
        (restricted || horde) && buy_time_for_recall(st, horde)
    } {
        return true;
    }

    // borg-reborn-rs (#470): C's last resort here used the unknown stuff
    // (device, scroll, potion, mushroom) when the next round looked fatal.
    // An unidentified item is never used: an unknown scroll can be Deep
    // Descent, five levels below the deepest so far (borg-zoo#147).

    // borg-reborn-rs (#457): outmatched, nothing above took a turn. Heal
    // rather than fall through to borg_attack.
    if borg_heal_outmatched(st, pos_danger) {
        return true;
    }

    // Give the interrupted stair walk a turn before ordinary movement.
    resume_emergency_down_flight(st, pos_danger)
}

/// borg-reborn-rs (#539, owner): "use recall only if a stair is not
/// reachable at all". With `caution_flee_stairs_before_recall`, a fleeing
/// Borg that can walk to a free staircase does not read Recall.
fn stairs_before_recall(st: &mut BorgState) -> bool {
    p(Param::caution_flee_stairs_before_recall) != 0 && stair_reachable(st)
}

/// borg-reborn-rs (#539 review): can the Borg walk to a free staircase now?
/// Not "is one known": the probe spreads the flee flows' own stair flow
/// from every free staircase (no monster on it) and asks whether it reaches
/// the Borg. The up flow is `borg_flow_stair_less`'s; the down flow is
/// `borg_flow_stair_both`'s on a scary level and `borg_flow_stair_more`'s,
/// with its gates (preparation, food, sale, light, the #483 rising hold),
/// elsewhere. Nothing is committed: the cost map is rebuilt by the next
/// flow, and the danger marks are the ones that flow would make.
fn stair_reachable(st: &mut BorgState) -> bool {
    crate::borg_flow::with_retreat_avoidance(st, GOAL_FLEE, |st| {
        (!engine::player_opt(OPT_birth_force_descend) && stair_flow_reaches(st, true))
            || (down_stair_allowed(st) && stair_flow_reaches(st, false))
    })
}

/// Would the flee flows take a down staircase (their gates, not the path)?
fn down_stair_allowed(st: &mut BorgState) -> bool {
    if st.borg.tr(BI_LIGHT) == 0 && st.borg.tr(BI_CDEPTH) != 0 {
        return false;
    }
    if st.borg.mon.scary {
        // borg_flow_stair_both: light is its only gate on a fleeing Borg
        return true;
    }
    if recall_restricts(st) {
        return false;
    }
    if st.stairs.less.num != 0 {
        let depth = st.borg.tr(BI_CDEPTH) + 1;
        if crate::borg_prepared::prepared_c_for_decision(st, depth).is_some()
            || (st.borg.tr(BI_CDEPTH) != 0
                && (st.borg.tr(BI_ISWEAK) != 0 || st.borg.tr(BI_ISHUNGRY) != 0 || st.borg.tr(BI_FOOD) < 2))
            || crate::borg_trip::legacy_sale_hold(st)
        {
            return false;
        }
    }
    let (y, x) = (st.borg.c.y, st.borg.c.x);
    let here = borg_danger(st, y, x, 1, true, false);
    !rising_holds_descent(st, here)
}

/// Does the up (`up`) or down stair flow, spread as the flee flows spread
/// it, reach the Borg?
fn stair_flow_reaches(st: &mut BorgState, up: bool) -> bool {
    let avoid = up && !(st.borg.tr(BI_CLEVEL) > 35 || st.borg.tr(BI_LIGHT) == 0) && !st.borg.status.desperate;
    let weight = stair_flight_weight(GOAL_FLEE, false);
    if weight > 0 {
        return crate::borg_flow_stairs::weighted_stair_reachable(st, up, avoid, weight);
    }
    let track = if up { &st.stairs.less } else { &st.stairs.more };
    if st.flow.has_retreat_exclusions() {
        // #932 (review of #964): with a hold active, spread as the walk does.
        return track.num > 0 && crate::borg_flow_stairs::guarded_unweighted_stair_reachable(st, up);
    }
    let stairs: Vec<(i32, i32)> = (0..track.num.max(0) as usize).map(|i| (track.y[i], track.x[i])).collect();
    if stairs.is_empty() {
        return false;
    }
    crate::borg_flow::borg_flow_clear(st);
    for (y, x) in stairs {
        if st.cave.grid(x, y).kill == 0 && (up || !rising_holds_stair_target(st, y, x)) {
            crate::borg_flow::borg_flow_enqueue_grid(st, y, x);
        }
    }
    crate::borg_flow::borg_flow_spread(st, 250, false, avoid, false, -1, false);
    crate::borg_flow_stairs::unweighted_flight_reachable(st)
}

/// borg-reborn-rs (#539, owner): "if it has no stairs, the second best
/// choice is the best available ranged attack". With
/// `caution_scary_ranged_no_stairs` and no staircase the Borg can walk to,
/// a scary level lets `borg_attack` target a `ranged_candidate`.
pub(crate) fn scary_ranged_no_stairs(st: &mut BorgState) -> bool {
    p(Param::caution_scary_ranged_no_stairs) != 0 && !stair_reachable(st)
}

/// borg-reborn-rs (#539): the monster the ranged rule is about: awake, in
/// view and not next to the Borg. Recall and Phase Door wait for one, and
/// `borg_attack` takes only these on a scary level without stairs.
pub(crate) fn ranged_candidate(st: &BorgState, kill: &crate::borg_flow_kill::BorgKill) -> bool {
    ranged_target(
        true,
        &[(
            kill.awake,
            engine::distance(st.borg.c, kill.pos),
            st.cave.grid(kill.pos.x, kill.pos.y).info & crate::borg_cave_view::BORG_VIEW != 0,
        )],
    )
}

/// borg-reborn-rs (#539): Recall and Phase Door wait while the Borg can
/// fight at range instead: switch on, a ranged attack the attack planner
/// would make (`borg_fight_attack::ranged_means`), a `ranged_candidate`,
/// and no staircase it can walk to.
/// borg-reborn-rs (#557, owner): is Word of Recall an escape from this
/// flight? `caution_flee_recall` 1: always (C). 0: only on a level swamped
/// by breeders (`caution_flee_recall_breeders` known on the level) or when
/// chased by several monsters (`caution_flee_recall_chasers` awake, able to
/// move, within
/// `caution_flee_recall_chase_distance`). Otherwise the scroll waits 15-35
/// turns next to the monster it flees and is gone for the trip home.
/// `danger`: the danger here, when the caller has it (the flight's read);
/// the stand tests pass `None` and get no danger exception.
fn recall_escape_allowed(st: &BorgState, danger: Option<i32>) -> bool {
    // borg-reborn-rs (#557, owner): shallower than
    // `caution_flee_recall_gate_below_depth` (2: on DL1) the stairs are a
    // short walk, so the exception is needed whatever `caution_flee_recall`
    // says.
    recall_allowed_with(
        p(Param::caution_flee_recall) != 0,
        st.borg.tr(BI_CDEPTH),
        p(Param::caution_flee_recall_gate_below_depth),
        || recall_exception(st) || danger.is_some_and(|d| recall_danger_reaches(d, st.borg.tr(BI_CURHP))),
    )
}

/// borg-reborn-rs (#587, owner): "Recall only from a certain danger". The
/// danger here at or above `caution_flee_recall_danger_percent` of the
/// current HP allows the flight's Recall where the gate holds it (0 = off).
fn recall_danger_reaches(danger: i32, hp: i32) -> bool {
    danger_reaches_percent(danger, hp, p(Param::caution_flee_recall_danger_percent))
}

fn danger_reaches_percent(danger: i32, hp: i32, percent: i32) -> bool {
    percent > 0 && i64::from(danger) * 100 >= i64::from(hp.max(1)) * i64::from(percent)
}

/// The breeder or chaser exception (#559).
fn recall_exception(st: &BorgState) -> bool {
    let range = p(Param::caution_flee_recall_chase_distance);
    let mut chasers = 0;
    for i in 1..st.kills.nxt.max(0) as usize {
        let kill = &st.kills.kills[i];
        // A monster that never moves (a mold) cannot chase.
        if kill.r_idx != 0
            && kill.awake
            && engine::distance(st.borg.c, kill.pos) <= range
            && !engine::race_flag_has(usize::from(kill.r_idx), RF_NEVER_MOVE)
        {
            chasers += 1;
        }
    }
    recall_escape_with(
        i32::from(st.borg.mon.breeders),
        chasers,
        p(Param::caution_flee_recall_breeders),
        p(Param::caution_flee_recall_chasers),
    )
}

/// Is a flight's Recall allowed? Without the need for the exception, yes;
/// otherwise only with it (`exception`, evaluated only then).
fn recall_allowed_with(c_recall: bool, depth: i32, gate_below: i32, exception: impl FnOnce() -> bool) -> bool {
    !recall_needs_exception(c_recall, depth, gate_below) || exception()
}

/// Does a flight's Recall need the breeder or chaser exception? Always with
/// the gate on (`c_recall` false); with C's Recall, only at depths shallower
/// than `gate_below` (a ceiling: 2 = DL1 only; 0 = off; 1 = off too, since
/// the town never reaches here).
fn recall_needs_exception(c_recall: bool, depth: i32, gate_below: i32) -> bool {
    !c_recall || (gate_below > 0 && depth < gate_below)
}

/// Swamped by breeders or chased by several monsters (a limit of 0 is off).
fn recall_escape_with(breeders: i32, chasers: i32, breeder_limit: i32, chaser_limit: i32) -> bool {
    (breeder_limit > 0 && breeders >= breeder_limit) || (chaser_limit > 0 && chasers >= chaser_limit)
}

pub(crate) fn ranged_before_recall(st: &mut BorgState) -> bool {
    if p(Param::caution_scary_ranged_no_stairs) == 0 {
        return false;
    }
    let means = crate::borg_fight_attack::ranged_means(st);
    let mut known = Vec::new();
    for i in 1..st.kills.nxt.max(0) as usize {
        let kill = &st.kills.kills[i];
        if kill.r_idx == 0 || engine::r_max() == 0 || kill.r_idx as i32 >= engine::r_max() as i32 - 1 {
            continue;
        }
        known.push((
            kill.awake,
            engine::distance(st.borg.c, kill.pos),
            st.cave.grid(kill.pos.x, kill.pos.y).info & crate::borg_cave_view::BORG_VIEW != 0,
        ));
    }
    ranged_target(means, &known) && !stair_reachable(st)
}

/// Something to throw or shoot, and a known monster as (awake, distance,
/// in view) that is awake, in view and not adjacent.
fn ranged_target(means: bool, known: &[(bool, i32, bool)]) -> bool {
    means && known.iter().any(|&(awake, d, view)| awake && view && d > 1)
}

/// `borg_note(format("<prefix>%s", reason))` for a `borg_restock()` reason.
/// A NULL reason prints as empty in Angband's `format()` (it cannot be NULL
/// here: the caller has just seen a non-NULL one for the same depth).
fn note_with_reason(st: &mut BorgState, prefix: &[u8], reason: Option<Vec<u8>>) {
    let mut note = prefix.to_vec();
    note.extend_from_slice(reason.as_deref().unwrap_or(b""));
    borg_note_bytes(st, &note);
}

/// borg-reborn-rs (#503): breeders on the level and no easy escape: stand
/// and fight them at once instead of fleeing while they multiply. An easy
/// escape is a free staircase within `caution_breeder_easy_escape_steps`
/// (the engine's `distance`), or a Phase Door, teleport, Teleport Level,
/// escape or Word of Recall in the pack or spells (recall is slow, but
/// breeders are slow and level-wide). With one, the breeder flees of the C
/// Borg stay (the breeder flee of `borg_caution`, the breeder scary trigger
/// of `borg_near_monster_type`, the "no recall" flee of
/// `borg_check_breeders`). The generic low-HP and bleeding/poison flees
/// stay too: a Borg losing the fight is #504's cornered mode.
pub(crate) fn breeder_stand(st: &BorgState) -> bool {
    // borg-reborn-rs (#556): with caution_breeder_stoppable, the Borg stands
    // while the breeding can be stopped, escape or not.
    if let Some(stop) = breeders_stoppable(st) {
        return stop;
    }
    breeder_stand_with(
        st,
        p(Param::caution_breeder_fight),
        p(Param::caution_breeder_easy_escape_steps),
        nearest_free_stair(st, true),
        nearest_free_stair(st, false),
    )
}

/// `breeder_stand` with its parameters and the nearest free up and down
/// staircases' distances (-1: none known) given.
fn breeder_stand_with(st: &BorgState, fight: i32, steps: i32, up: i32, down: i32) -> bool {
    if fight == 0 || st.borg.mon.breeders == 0 || st.borg.tr(BI_CDEPTH) == 0 {
        return false;
    }
    !easy_escape_with(st, steps, up, down)
}

/// borg-reborn-rs (#503, #530): a free staircase within `steps` (the
/// engine's distance; -1: none known), or a Phase Door, teleport, Teleport
/// Level, escape or Word of Recall in the pack or spells.
fn easy_escape_with(st: &BorgState, steps: i32, up: i32, down: i32) -> bool {
    let near = |d: i32| d != -1 && d <= steps;
    near(up)
        || near(down)
        || st.borg.tr(BI_APHASE) > 0
        || st.borg.tr(BI_ATELEPORT) > 0
        || st.borg.tr(BI_ATELEPORTLVL) > 0
        || st.borg.tr(BI_AESCAPE) > 0
        || (st.borg.tr(BI_RECALL) > 0 && recall_escape_allowed(st, None))
}

/// borg-reborn-rs (#530): whether a scary level is fled (C) or stood.
/// `caution_scary_stand` 1, in the dungeon: a monster that never moves is
/// never scary (it cannot follow), and the Borg flees a scary level only
/// while the escape is real. Real means an easy escape (`easy_escape_with`,
/// the breeder stand's `caution_breeder_easy_escape_steps`), or no scary
/// monster that is awake, can move and is at least as fast as the character
/// (the Borg outpaces every pursuer).
pub(crate) fn scary_stand() -> bool {
    p(Param::caution_scary_stand) != 0
}

/// borg-reborn-rs (#530): applies the decision after a scan of the known
/// monsters. `scary`: a scary monster that can move is known; `pursuer`:
/// one of them is awake and at least as fast as the character. Standing
/// clears the level's scary flag and withdraws the leave and flee the scare
/// set (other cautions set theirs again in this think).
pub(crate) fn apply_scary_stand(st: &mut BorgState, scary: bool, pursuer: bool) {
    // A door scare (an unseen monster opened or burst a door) is scary too,
    // and its monster may be fast: a pursuer (review of #531).
    // borg-reborn-rs (#590, review of #592): a scary monster still known
    // spends any earlier kill, so only the last one's death clears the flag.
    note_scan(&mut st.borg.mon, scary);
    let (scary, pursuer) = stand_inputs(scary, pursuer, st.borg.mon.scary_door);
    if !scary {
        // borg-reborn-rs (#515): without the latch, a level whose scary
        // monsters are gone (dead, forgotten, out of the known monsters)
        // stops being scary. Door scares stay latched (stand_inputs).
        // borg-reborn-rs (#590, owner): with `caution_scary_unlatch_kill`,
        // only after a scary monster was killed, latch on or off: a
        // forgotten monster has not left the level.
        // borg-reborn-rs (#593, owner): `caution_scary_unlatch_calmed` also
        // clears it once a scary monster is known hurt or afraid.
        let killed = st.borg.mon.scary_killed;
        let calmed = st.borg.mon.scary_calmed;
        let rules = UnlatchRules {
            latch: p(Param::caution_scary_latch) != 0,
            kill: p(Param::caution_scary_unlatch_kill) != 0,
            calmed: p(Param::caution_scary_unlatch_calmed) != 0,
        };
        if unlatch_when(rules, killed, calmed) && unlatch_scare(&mut st.borg.mon, &mut st.borg.goal) {
            // borg-reborn-rs (#1206, review 3): the scare's goals were
            // withdrawn mid-think. Observe the actual post-withdrawal
            // state (review 4): another caution's goals may keep the
            // escape armed.
            crate::borg_flow::escape_context_tick(st);
            borg_note(
                st,
                if killed && (rules.kill || rules.calmed) {
                    "# Scary guy killed: the level is no longer scary."
                } else if calmed && rules.calmed {
                    "# Scary guy hurt or afraid: the level is no longer scary."
                } else {
                    "# Scary guy gone: the level is no longer scary."
                },
            );
        }
        return;
    }
    // borg-reborn-rs (#557): while rising, a down staircase the flight may
    // not take is no escape.
    let down = if rising_holds_flee_descent(st) { -1 } else { nearest_free_stair(st, false) };
    let escape = st.borg.tr(BI_CDEPTH) == 0
        || easy_escape_with(st, p(Param::caution_breeder_easy_escape_steps), nearest_free_stair(st, true), down)
        || recall_pending_escape(p(Param::caution_recall_pending_escape) != 0, st.borg.goal.recalling);
    let stand = stand_decision(escape, pursuer);
    if stand {
        st.borg.mon.scary = false;
        // borg-reborn-rs (#1206, review 3): the withdrawal is the
        // transition. Observe the actual post-withdrawal state (review
        // 4): the scare clears only the flags it owns — a restock or
        // breeder flight can keep the aggregate escape armed.
        crate::borg_caution::withdraw_scare_and_observe(st);
        if !st.borg.mon.scary_stand {
            borg_note(st, "# Scary guy on level, no escape: standing and fighting.");
        }
    } else {
        st.borg.mon.scary = true;
    }
    st.borg.mon.scary_stand = stand;
}

/// borg-reborn-rs (#530, review of #531): record which goals the scary check
/// itself set: those that were false `before` it and are set now. A goal
/// another caution had already set stays that caution's.
pub(crate) fn note_scary_goals(mon: &mut crate::borg::BorgMonInfo, before: (bool, bool, bool), goal: &crate::borg::BorgGoal) {
    mon.scary_leaving |= !before.0 && goal.leaving;
    mon.scary_fleeing |= !before.1 && goal.fleeing;
    mon.scary_town |= !before.2 && goal.fleeing_to_town;
}

/// borg-reborn-rs (#530, review of #531): withdraw only the goals the scare
/// set, and forget that it set them. Another caution that still wants a
/// goal sets it again in this think (the scan runs before `borg_caution`).
pub(crate) fn withdraw_scary_goals(mon: &mut crate::borg::BorgMonInfo, goal: &mut crate::borg::BorgGoal) {
    if std::mem::take(&mut mon.scary_leaving) {
        goal.leaving = false;
    }
    if std::mem::take(&mut mon.scary_fleeing) {
        goal.fleeing = false;
    }
    if std::mem::take(&mut mon.scary_town) {
        goal.fleeing_to_town = false;
    }
}

/// borg-reborn-rs (#1206, review 4): withdraw the scare's goals and
/// observe the escape context at that transition. The withdrawal clears
/// only the flags the scare owns, so a restock or breeder flight can
/// keep the aggregate escape armed — stamp the disarm only when nothing
/// remains armed, or the still-armed flight loses the protection on the
/// door it just opened. The decision fixture drives this same transition.
pub(crate) fn withdraw_scare_and_observe(st: &mut BorgState) {
    withdraw_scary_goals(&mut st.borg.mon, &mut st.borg.goal);
    crate::borg_flow::escape_context_tick(st);
}

/// borg-reborn-rs (#515): the scan found nothing scary; clear the flag and
/// withdraw the goals the scare set. True when the level was scary.
/// The stand ends too, even when the last think stood (a stand already
/// cleared the flag), so the next stand prints its note (review of #562).
/// borg-reborn-rs (#590, #593): the settings that decide when the scare
/// clears.
#[derive(Clone, Copy)]
struct UnlatchRules {
    latch: bool,
    kill: bool,
    calmed: bool,
}

/// borg-reborn-rs (#590, #593): may the scare clear, now that no scary
/// monster is known? With the kill rule (`caution_scary_unlatch_kill`), only
/// after a scary race was killed; with the calmed rule
/// (`caution_scary_unlatch_calmed`), after one is known hurt or afraid, or
/// killed; whatever the latch. Without either, only with the latch off.
fn unlatch_when(rules: UnlatchRules, killed: bool, calmed: bool) -> bool {
    if rules.kill || rules.calmed {
        // A kill is the stronger signal: the calmed rule clears on it too
        // (review of #595).
        (rules.kill && killed) || (rules.calmed && (calmed || killed))
    } else {
        !rules.latch
    }
}

/// borg-reborn-rs (#593): this scan's hurt or afraid monsters (`races`):
/// is one of a race that made the level scary?
pub(crate) fn note_calmed(mon: &mut crate::borg::BorgMonInfo, races: &[u16]) {
    mon.scary_calmed = races
        .iter()
        .any(|r| race_bit(*r).is_some_and(|(word, bit)| mon.scary_races[word] & bit != 0));
}

/// borg-reborn-rs (#590): remember a race that made the level scary.
pub(crate) fn note_scary_race(mon: &mut crate::borg::BorgMonInfo, r_idx: u16) {
    if let Some((word, bit)) = race_bit(r_idx) {
        mon.scary_races[word] |= bit;
    }
}

/// borg-reborn-rs (#590): a monster of race `r_idx` died; was it one that
/// made the level scary?
pub(crate) fn note_kill(mon: &mut crate::borg::BorgMonInfo, r_idx: u16) {
    if race_bit(r_idx).is_some_and(|(word, bit)| mon.scary_races[word] & bit != 0) {
        mon.scary_killed = true;
    }
}

/// borg-reborn-rs (#590, review of #592): a scan that finds a scary monster
/// known spends any earlier kill: the flag clears only when the last scary
/// monster known is gone because it was killed.
pub(crate) fn note_scan(mon: &mut crate::borg::BorgMonInfo, scary_known: bool) {
    if scary_known {
        mon.scary_killed = false;
    }
}

/// The word and bit of race `r_idx` in `scary_races` (none for 0 or past
/// the mask).
fn race_bit(r_idx: u16) -> Option<(usize, u64)> {
    let r = usize::from(r_idx);
    (r != 0 && r < 64 * 16).then(|| (r / 64, 1u64 << (r % 64)))
}

fn unlatch_scare(mon: &mut crate::borg::BorgMonInfo, goal: &mut crate::borg::BorgGoal) -> bool {
    mon.scary_stand = false;
    if !std::mem::take(&mut mon.scary) {
        return false;
    }
    mon.scary_killed = false;
    mon.scary_calmed = false;
    mon.scary_races = [0; 16];
    withdraw_scary_goals(mon, goal);
    true
}

/// borg-reborn-rs (#597): the twitch's random step refuses lava without
/// fire immunity (`caution_twitch_avoid_lava`; lava deals 100 + 1d100 fire
/// damage per step, `player-util.c:918`).
pub(crate) fn twitch_refuses(st: &BorgState, grid: &BorgGrid) -> bool {
    p(Param::caution_twitch_avoid_lava) != 0 && lava_forbids_step(st, grid)
}

/// borg-reborn-rs (#597): with `caution_stair_parked_fallback`, a stair flow
/// into which no staircase entered (`enqueued`), while a monster is marked
/// on known ones (`parked`), takes those staircases anyway.
pub(crate) fn stair_parked_fallback(enqueued: usize, parked: usize) -> bool {
    p(Param::caution_stair_parked_fallback) != 0 && only_parked(enqueued, parked)
}

fn only_parked(enqueued: usize, parked: usize) -> bool {
    enqueued == 0 && parked > 0
}

/// borg-reborn-rs (#603, owner): does a pending Word of Recall switch the
/// Borg to its Recall-only rules (no flight by stairs or Teleport Level, the
/// buy-time escapes, fighting because recalling)? With
/// `caution_recall_wait_as_usual` it plays by its ordinary rules instead:
/// the countdown keeps running on a new level (`effect-handler-general.c`).
/// Resting or waiting when safe is kept either way. Only on DL2 and deeper:
/// in town and on DL1 a staircase crosses between town and dungeon, and the
/// Recall would fire on the other side and take the Borg back (owner, #627).
pub(crate) fn recall_restricts(st: &BorgState) -> bool {
    recall_restricts_with(
        st.borg.goal.recalling != 0,
        p(Param::caution_recall_wait_as_usual) != 0,
        st.borg.tr(BI_CDEPTH),
    )
}

/// borg-reborn-rs (#1678, owner 2026-12-01: "should_just_heal while
/// recalling, when a horde is attacking and he has no group attack"): with
/// `caution_recall_horde_wait`, Word of Recall counting down on DL2 or deeper,
/// at least `caution_recall_horde_count` awake monsters within
/// `caution_recall_horde_radius` grids, and no area attack (a ball, storm or
/// dispel: `borg_launch_bolt` radius 1 or more) as the attack `borg_attack`
/// would choose now. Then the buy-time rules (`buy_time_for_recall`: Phase
/// Door through #584's landing check, cures past
/// `caution_recall_cure_min_loss_percent`) run as they do on DL1, although
/// #603's `caution_recall_wait_as_usual` keeps the ordinary rules elsewhere.
/// The #1677 Mage died on DL12 with Recall pending, 12-14 orcs within three
/// grids and 11 Cure Critical Wounds unused.
fn horde_wait(st: &mut BorgState) -> bool {
    if p(Param::caution_recall_horde_wait) == 0 || st.borg.goal.recalling == 0 || st.borg.tr(BI_CDEPTH) < 2 {
        return false;
    }
    let radius = p(Param::caution_recall_horde_radius);
    let c = st.borg.c;
    let horde: Vec<usize> = (1..st.kills.nxt.max(0) as usize)
        .filter(|&i| {
            let k = st.kills.kills[i];
            k.r_idx != 0 && k.awake && engine::distance(c, k.pos) <= radius
        })
        .collect();
    let near = horde.len();
    if (near as i32) < p(Param::caution_recall_horde_count) {
        return false;
    }
    // The dry run draws the Borg's random numbers and may clear the waiting
    // flag: both are restored, as `confused_attack_open` does (review of
    // #1691 at d761bf5).
    let (quick, value) = engine::rand_state();
    let waiting = st.borg.goal.waiting;
    st.fight_attack.horde = horde;
    let _ = crate::borg_fight_attack::borg_attack_estimate(st);
    st.fight_attack.horde.clear();
    engine::set_rand_state(quick, value);
    st.borg.goal.waiting = waiting;
    // A group attack: one the Borg can use now that damages at least
    // caution_recall_horde_area_hits of these monsters (re-review of #1691 at
    // e54ee5d: a hit on an unrelated monster does not count).
    let hits = st.fight_attack.est_horde_hits;
    if hits >= p(Param::caution_recall_horde_area_hits) {
        return false;
    }
    borg_note(st, &format!("# Horde waiting for Recall: {near} awake monsters within {radius} grids, no group attack (best hits {hits}) (#1678)"));
    true
}

fn recall_restricts_with(recalling: bool, as_usual: bool, depth: i32) -> bool {
    recalling && (!as_usual || depth <= 1)
}

/// borg-reborn-rs (#754, owner): with `caution_recall_pending_escape`, a
/// Word of Recall already counting down (`goal.recalling`) is an escape that
/// is running, so a scary level keeps its flight instead of "standing and
/// fighting" (#530 counts only a Recall still in the pack). #603's gates
/// (`recall_restricts`) still hold the flee flows and the down stairs, but
/// an up staircase reached on foot is still taken (`choose_stairs`, "Take
/// stairs up"): on DL1 that is town, where the pending Recall fires and
/// returns the Borg to its maximum depth. 0 = #530.
fn recall_pending_escape(on: bool, recalling: i32) -> bool {
    on && recalling != 0
}

/// borg-reborn-rs (#754, owner): with `caution_recall_wait_no_explore`, while
/// Word of Recall counts down in the dungeon the Borg does not explore or
/// chase far monsters and objects. It waits where it stands instead, and the
/// think ends there: the hook sits before `borg_think_dungeon`'s "Explore the
/// dungeon" block, so that block (vaults, `borg_flow_kill`/`borg_flow_take`/
/// `borg_flow_vein` at 250, `borg_flow_dark`) and the rest of the think
/// (`borg_leave_level`, the shops, C's own late "Wait for recall") are
/// skipped for the wait. The wait rests for Recall as caution's own site
/// does (`caution_recall_rest_turns`) only when `borg_check_rest` allows it
/// here and nothing threatens the Borg (`borg_danger` 0; #567's hold first).
/// Otherwise it stays still one turn (`,`), so each think sees what comes.
/// It never rests while poisoned or cut (`recall_wait_rests`; review of
/// #1781). 0 = C (explore while waiting; the wait comes after exploration).
pub(crate) fn recall_wait_no_explore(st: &mut BorgState) -> bool {
    if !recall_wait_holds(
        p(Param::caution_recall_wait_no_explore) != 0,
        st.borg.goal.recalling,
        st.borg.tr(BI_CDEPTH),
    ) {
        return false;
    }
    let (y, x) = (st.borg.c.y, st.borg.c.x);
    // Review of #762: the rest keeps `borg_check_rest`'s refusals (hungry,
    // weak, unlit, fear, a multiplier just killed, lava).
    // Review of #1781 (P3): not a long rest while poisoned or cut (the stay-still
    // branch below is one turn).
    let safe = recall_wait_rests(
        borg_danger(st, y, x, 1, true, false) <= 0 && crate::borg_flow_misc::borg_check_rest(st, y, x),
        recall_afflicted(st),
    );
    // #567's hold (a monster was near a moment ago) presses its own `,`.
    if safe && recall_rest_held(st) {
        return true;
    }
    if safe {
        borg_note(st, "# Waiting for Recall (not exploring).");
        borg_keypress(st, key(b'R'));
        for digit in p(Param::caution_recall_rest_turns).to_string().bytes() {
            borg_keypress(st, key(digit));
        }
        borg_keypress(st, KC_ENTER);
    } else {
        // Review of #762: keep #567's watch current while a monster is near.
        watch_for_recall(st);
        borg_note(st, "# Waiting for Recall (not exploring): staying still.");
        borg_keypress(st, key(b','));
    }
    st.borg.in_shop = false;
    true
}

/// The test of `recall_wait_no_explore`: on, Recall pending, in the dungeon.
fn recall_wait_holds(on: bool, recalling: i32, depth: i32) -> bool {
    on && recalling != 0 && depth != 0
}

/// borg-reborn-rs (#530): forget every scary fact: the flag, the door scare,
/// the goals the scare owns and the stand (a new level, the jumpstarts).
pub(crate) fn forget_scary(mon: &mut crate::borg::BorgMonInfo) {
    mon.scary = false;
    mon.scary_door = false;
    mon.scary_leaving = false;
    mon.scary_fleeing = false;
    mon.scary_town = false;
    mon.scary_stand = false;
    mon.scary_killed = false;
    mon.scary_calmed = false;
    mon.scary_races = [0; 16];
}

/// borg-reborn-rs (#530, review of #531): the decision's inputs. A door
/// scare is scary, and its unseen monster counts as a pursuer.
fn stand_inputs(scan_scary: bool, scan_pursuer: bool, door: bool) -> (bool, bool) {
    (scan_scary || door, scan_pursuer || door)
}

/// borg-reborn-rs (#530): stand when there is no real escape: no easy
/// escape and a pursuer the Borg cannot outpace. A pursuer is a scary (or
/// calmed, #539) monster that is awake and at least as fast as the
/// character: it can catch a fleeing Borg, so with one the Borg stands and
/// fights; with none, walking away is a real escape (review of #569).
fn stand_decision(escape: bool, pursuer: bool) -> bool {
    !escape && pursuer
}

/// borg-reborn-rs (#503): standing against breeders (`breeder_stand`), at
/// least one breeder within `caution_breeder_stand_radius` grids, and no
/// other known monster within the danger horizon
/// (`danger_monster_max_distance` on the larger axis distance, the reach of
/// `borg_danger`): the danger
/// here is the breeders', so the Borg fights instead of retreating or
/// backing away.
pub(crate) fn breeder_stand_here(st: &BorgState) -> bool {
    if !breeder_stand(st) {
        return false;
    }
    let mut known = Vec::new();
    for i in 1..st.kills.nxt.max(0) as usize {
        let kill = &st.kills.kills[i];
        if kill.r_idx == 0 || engine::r_max() == 0 || kill.r_idx as i32 >= engine::r_max() as i32 - 1 {
            continue;
        }
        // The radius is the engine's distance; the horizon is `borg_danger`'s
        // reach, the larger axis distance (`danger_one_kill`).
        let reach = (kill.pos.x - st.borg.c.x).abs().max((kill.pos.y - st.borg.c.y).abs());
        known.push((
            engine::distance(st.borg.c, kill.pos),
            reach,
            engine::race_flag_has(usize::from(kill.r_idx), RF_MULTIPLY),
        ));
    }
    only_breeders_near(
        &known,
        p(Param::caution_breeder_stand_radius),
        p(Param::danger_monster_max_distance),
    )
}

/// borg-reborn-rs (#544): with only breeders near, one adjacent, and the
/// danger here at or above the HP or the Borg surrounded, walk with the
/// desperate flow (danger ignored, monster grids routed around) to the
/// nearest known corridor grid at least `caution_breeder_exit_distance`
/// grids from every known breeder. The danger of a crowd of breeders
/// saturates at `danger_maximum` on every grid near them, so retreat and
/// back-away find no better grid and the Borg fights on where it stands
/// (priest-1055640847: 236 decisions on one grid of a dead-end worm room).
fn breeder_exit(st: &mut BorgState, pos_danger: i32) -> bool {
    if p(Param::caution_breeder_exit) == 0 {
        return false;
    }
    let distance = p(Param::caution_breeder_exit_distance);
    let mut known = Vec::new();
    let mut breeders = Vec::new();
    for i in 1..st.kills.nxt.max(0) as usize {
        let kill = &st.kills.kills[i];
        if kill.r_idx == 0 || engine::r_max() == 0 || kill.r_idx as i32 >= engine::r_max() as i32 - 1 {
            continue;
        }
        let breeder = engine::race_flag_has(usize::from(kill.r_idx), RF_MULTIPLY);
        let reach = (kill.pos.x - st.borg.c.x).abs().max((kill.pos.y - st.borg.c.y).abs());
        known.push((engine::distance(st.borg.c, kill.pos), reach, breeder));
        if breeder {
            breeders.push(kill.pos);
        }
    }
    if !only_breeders_near(&known, 1, p(Param::danger_monster_max_distance)) {
        return false;
    }
    if pos_danger < st.borg.tr(BI_CURHP) && !borg_surrounded(st) {
        return false;
    }
    let passable = |x: i32, y: i32| {
        engine::square_in_bounds_fully(x, y) && {
            let ag = st.cave.grid(x, y);
            borg_cave_floor_grid(ag) && u32::from(ag.feat) != FEAT_NONE
        }
    };
    let mut exits = Vec::new();
    for y in 1..AUTO_MAX_Y - 1 {
        for x in 1..AUTO_MAX_X - 1 {
            if st.cave.grid(x, y).kill == 0 && breeder_exit_grid(&passable, loc { x, y }, &breeders, distance) {
                exits.push(loc { x, y });
            }
        }
    }
    if exits.is_empty() {
        return false;
    }
    // The desperate flow (danger ignored, unknown and monster grids routed
    // around) is set for this flow only: `breeder_exit_flow` has no other
    // exit, so the flag is always restored.
    st.borg.status.desperate = true;
    let ok = breeder_exit_flow(st, &exits);
    st.borg.status.desperate = false;
    if ok {
        borg_note(st, &format!("# Leaving the breeders' room ({} exit grids)", exits.len()));
    }
    ok
}

/// `unarmed_leave`'s decision from its facts (unit-tested): on, a monster
/// in view whose danger is over the hunt's limit, and no ranged attack.
fn unarmed_leave_wanted(on: bool, danger: i32, limit: i32, ranged: bool) -> bool {
    on && danger > limit && !ranged
}

/// borg-reborn-rs (#1770, owner: "high danger, no ranged attack: back to the
/// stairs, period"; any monster, breeder or not): a monster in view whose
/// danger the Borg is not confident to take (`borg_flow_kill`'s test, danger
/// at its grid over avoidance / 3) and no ranged attack at all
/// (`borg_ranged::carries_missile`: nothing to shoot, throw, cast or aim)
/// start the leave and the flight (`goal.leaving`, `goal.fleeing`) to the
/// stairs at the sight of it, with no object taken or scummed for on the way
/// (`unarmed_fled`), instead of walking about the level while it wakes.
/// Elf Priest 161940965 (31 HP, melee only, no flask left) fetched a potion
/// and sandals past a sleeping white worm mass until it bred and killed him.
/// With a missile, a throw, a ready spell or a device, or with the danger
/// under the limit, nothing here applies. The flight lasts the level.
fn unarmed_leave(st: &mut BorgState) {
    if p(Param::caution_unarmed_leave) == 0 || st.borg.tr(BI_CDEPTH) == 0 {
        return;
    }
    // Latched for the level: the flight is kept on every think (a reset of
    // the goals by another routine does not end it).
    if st.borg.unarmed_fled {
        start_leaving(st, "# Leaving (danger high, no ranged attack) (#1770)");
        start_fleeing(st, "# Fleeing (danger high, no ranged attack) (#1770)");
        return;
    }
    // The Borg's own means, not a target's: with a missile, a flask beyond the
    // lantern's reserve, a ready attack spell, wand or activation it is not
    // unarmed, whatever blocks the line to one monster (Priest 161940965 threw
    // a flask the think after a per-target test said "no ranged attack").
    let ranged = crate::borg_ranged::carries_missile(st);
    if ranged {
        return;
    }
    let limit = i32::from(st.borg.avoidance) / 3;
    for i in 1..st.kills.nxt.max(0) as usize {
        let kill = st.kills.kills[i];
        if kill.r_idx == 0 || engine::r_max() == 0 || kill.r_idx as i32 >= engine::r_max() as i32 - 1 {
            continue;
        }
        // In view: the ranged attack is judged on a target it can reach.
        let ag = st.cave.grid(kill.pos.x, kill.pos.y);
        if ag.info & crate::borg_cave_view::BORG_VIEW == 0 || engine::distance(st.borg.c, kill.pos) > i32::from(engine::z_info().max_range) {
            continue;
        }
        let danger = borg_danger(st, kill.pos.y, kill.pos.x, 1, true, false);
        if danger <= limit {
            continue;
        }
        if unarmed_leave_wanted(true, danger, limit, ranged) {
            start_leaving(st, "# Leaving (danger high, no ranged attack) (#1770)");
            start_fleeing(st, "# Fleeing (danger high, no ranged attack) (#1770)");
            st.borg.unarmed_fled = true;
            // The corridor stand, if one was under way, ends with its route.
            choke_off(st);
            return;
        }
    }
}

/// What the corridor stand (`breeder_choke`) does this think.
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
enum ChokeStep {
    /// Not the stand's: the hunt, the attack and the other decisions go on
    /// (no breeders taking over, or the Borg is in the corridor with a
    /// breeder adjacent, which `borg_attack` fights).
    Nothing,
    /// Taking over, and not in a corridor: walk to the nearest one.
    Walk,
    /// In a corridor, none adjacent, and still within the wait: stay still.
    Hold,
    /// In a corridor, none adjacent, and the wait is spent: give up for a while.
    GiveUp,
}

/// `breeder_choke`'s decision from its counts (unit-tested).
fn choke_step(taking_over: bool, in_corridor: bool, adjacent: i32, held: i32, wait: i32) -> ChokeStep {
    if !taking_over {
        ChokeStep::Nothing
    } else if !in_corridor {
        ChokeStep::Walk
    } else if adjacent > 0 {
        ChokeStep::Nothing
    } else if held < wait {
        ChokeStep::Hold
    } else {
        ChokeStep::GiveUp
    }
}

/// The breeders have taken over the room: `adjacent_min` of them adjacent,
/// or `view_min` awake ones within the radius.
///
/// `retreating`: the stand is already under way (a step was taken or the
/// corridor reached), so it goes on to the corridor and its bounded wait even
/// when the first step leaves fewer breeders adjacent or awake than the
/// thresholds that began it (review of #1771).
fn choke_taking_over(retreating: bool, adjacent: i32, awake_in_view: i32, adjacent_min: i32, view_min: i32) -> bool {
    retreating || adjacent >= adjacent_min || awake_in_view >= view_min
}

/// The corridor route is still the committed flow, and it is a flight's:
/// nothing has committed another since (review of #1771).
fn choke_route_live(route: Option<u32>, commit_seq: u32, goal_type: i32) -> bool {
    route == Some(commit_seq) && goal_type == GOAL_FLEE
}

/// The route to drop when a corridor replan fails: the stand's old route
/// (`had_route`) or the flow this attempt committed (the sequence moved); none
/// when neither is the stand's, so another flight is never dropped.
fn choke_failed_route(had_route: bool, before: u32, after: u32) -> Option<u32> {
    (had_route || after != before).then_some(after)
}

/// The stand ends: nothing is left to continue. Its wait starts again with
/// the next stand, and its corridor route, committed as a flight, is dropped
/// when it is still the committed flow, so the flight that took over finds
/// its own stairs and does not resume the corridor walk (review of #1771).
fn choke_off(st: &mut BorgState) {
    if choke_route_live(st.borg.breeder_choke_route, st.flow.commit_seq, i32::from(st.borg.goal.type_0)) {
        st.borg.goal.type_0 = 0;
    }
    st.borg.breeder_choke_route = None;
    st.borg.breeder_choke_on = false;
    st.borg.breeder_choke_held = 0;
}

/// A grid to fight from: a chokepoint (`chokepoint`) with at most two
/// passable neighbours, so a corridor grid, not a doorway (a door has three
/// room grids beside it and a bend has neighbours that touch). One step into
/// the corridor leaves one grid for the breeders to attack from.
fn corridor_grid(passable: &dyn Fn(i32, i32) -> bool, at: loc) -> bool {
    passable(at.x, at.y)
        && chokepoint(passable, at)
        && NEIGHBOURS.iter().filter(|&&(dx, dy)| passable(at.x + dx, at.y + dy)).count() <= 2
}

/// borg-reborn-rs (#1770): fight breeders that take over a room from a
/// corridor, and keep going back to it. Only while the breeder hunt applies
/// (`breeder_engaged`), with only breeders near, the HP not low and no
/// impairment. Elf Priest 161940965 and Gnome Necromancer 1595974567 (DL1,
/// 17x5 rooms) fought a colony in the open until they died; a corridor
/// grid has one grid for them to come from. Everything else keeps its say:
/// this runs after the escapes, the exits and the stair flights, returns
/// false whenever it is not the stand's move, and gives up after a wait.
fn breeder_choke(st: &mut BorgState) -> bool {
    if p(Param::caution_breeder_choke) == 0 || st.borg.tr(BI_CDEPTH) == 0 {
        return false;
    }
    // Another flow was committed since the corridor walk (a flight, a kill):
    // the stand is over.
    if st.borg.breeder_choke_route.is_some_and(|seq| seq != st.flow.commit_seq) {
        choke_off(st);
    }
    if !breeder_engaged(st) {
        st.borg.breeder_choke_held = 0;
        choke_off(st);
        return false;
    }
    if st.borg.tr(BI_ISCONFUSED) != 0 || st.borg.tr(BI_ISBLIND) != 0 || st.borg.tr(BI_ISIMAGE) != 0 {
        choke_off(st);
        return false;
    }
    if i64::from(st.borg.tr(BI_CURHP)) * 100 < i64::from(st.borg.tr(BI_MAXHP)) * i64::from(p(Param::caution_breeder_choke_min_hp_percent)) {
        choke_off(st);
        return false;
    }
    if st.borg.breeder_choke_gave_up.is_some_and(|t| borg_timer(st, t) < p(Param::caution_breeder_choke_pause_turns)) {
        choke_off(st);
        return false;
    }
    let radius = p(Param::caution_breeder_choke_radius);
    let mut known = Vec::new();
    let mut breeders = Vec::new();
    let (mut adjacent, mut awake_in_view) = (0, 0);
    for i in 1..st.kills.nxt.max(0) as usize {
        let kill = &st.kills.kills[i];
        if kill.r_idx == 0 || engine::r_max() == 0 || kill.r_idx as i32 >= engine::r_max() as i32 - 1 {
            continue;
        }
        let breeder = engine::race_flag_has(usize::from(kill.r_idx), RF_MULTIPLY);
        let d = engine::distance(st.borg.c, kill.pos);
        let reach = (kill.pos.x - st.borg.c.x).abs().max((kill.pos.y - st.borg.c.y).abs());
        known.push((d, reach, breeder));
        if breeder {
            breeders.push(kill.pos);
            if d <= 1 {
                adjacent += 1;
            }
            if kill.awake && d <= radius {
                awake_in_view += 1;
            }
        }
    }
    if !only_breeders_near(&known, radius, p(Param::danger_monster_max_distance)) {
        choke_off(st);
        return false;
    }
    let taking_over = choke_taking_over(
        st.borg.breeder_choke_on,
        adjacent,
        awake_in_view,
        p(Param::caution_breeder_choke_adjacent),
        p(Param::caution_breeder_choke_view),
    );
    let steps = p(Param::caution_breeder_choke_steps);
    let here = st.borg.c;
    let (floor, c_min, c_max) = {
        let (x0, x1) = ((here.x - steps - 1).max(0), (here.x + steps + 1).min(AUTO_MAX_X - 1));
        let (y0, y1) = ((here.y - steps - 1).max(0), (here.y + steps + 1).min(AUTO_MAX_Y - 1));
        let w = (x1 - x0 + 1) as usize;
        let mut floor = vec![false; w * (y1 - y0 + 1) as usize];
        for y in y0..=y1 {
            for x in x0..=x1 {
                let ag = st.cave.grid(x, y);
                floor[(y - y0) as usize * w + (x - x0) as usize] =
                    engine::square_in_bounds_fully(x, y) && borg_cave_floor_grid(ag) && u32::from(ag.feat) != FEAT_NONE;
            }
        }
        (floor, loc { x: x0, y: y0 }, loc { x: x1, y: y1 })
    };
    let w = (c_max.x - c_min.x + 1) as usize;
    let passable = |x: i32, y: i32| {
        (c_min.x..=c_max.x).contains(&x) && (c_min.y..=c_max.y).contains(&y)
            && floor[(y - c_min.y) as usize * w + (x - c_min.x) as usize]
    };
    let in_corridor = corridor_grid(&passable, here);
    let step = choke_step(taking_over, in_corridor, adjacent, st.borg.breeder_choke_held, p(Param::caution_breeder_choke_wait));
    match step {
        ChokeStep::Nothing => {
            st.borg.breeder_choke_held = 0;
            false
        }
        ChokeStep::GiveUp => {
            st.borg.breeder_choke_held = 0;
            choke_off(st);
            st.borg.breeder_choke_gave_up = Some(st.borg.time.now);
            borg_note(st, &format!(
                "# Breeder stand: nothing came in {} turns, giving up for {} (#1770)",
                p(Param::caution_breeder_choke_wait), p(Param::caution_breeder_choke_pause_turns)
            ));
            false
        }
        ChokeStep::Hold => {
            st.borg.breeder_choke_held += 1;
            st.borg.breeder_choke_on = true;
            borg_note(st, &format!(
                "# Breeder stand: holding the corridor, {} awake in view, turn {} of {} (#1770)",
                awake_in_view, st.borg.breeder_choke_held, p(Param::caution_breeder_choke_wait)
            ));
            borg_keypress(st, key(b','));
            st.borg.in_shop = false;
            true
        }
        ChokeStep::Walk => {
            st.borg.breeder_choke_held = 0;
            let mut exits = Vec::new();
            for y in c_min.y..=c_max.y {
                for x in c_min.x..=c_max.x {
                    let at = loc { x, y };
                    if st.cave.grid(x, y).kill == 0
                        && corridor_grid(&passable, at)
                        && breeders.iter().all(|&b| engine::distance(b, at) >= 2)
                    {
                        exits.push(at);
                    }
                }
            }
            if exits.is_empty() {
                choke_off(st);
                return false;
            }
            // As #544's exit: the desperate flow (danger ignored, monster
            // grids routed around) for this flow only, restored.
            st.borg.status.desperate = true;
            let had_route = st.borg.breeder_choke_route == Some(st.flow.commit_seq);
            let seq_before = st.flow.commit_seq;
            let ok = breeder_choke_flow(st, &exits, steps);
            st.borg.status.desperate = false;
            if ok {
                st.borg.breeder_choke_on = true;
                st.borg.breeder_choke_route = Some(st.flow.commit_seq);
            } else {
                // A failed replan leaves the old route, or one this attempt
                // committed before its first step failed, as the committed
                // flight: drop it with the stand while it is still ours
                // (review of #1771).
                st.borg.breeder_choke_route = choke_failed_route(had_route, seq_before, st.flow.commit_seq);
                choke_off(st);
            }
            if ok {
                borg_note(st, &format!(
                    "# Breeder stand: {adjacent} adjacent, {awake_in_view} awake in view: walking to a corridor ({} grids within {steps}) (#1770)",
                    exits.len()
                ));
            }
            ok
        }
    }
}

/// `breeder_exit_flow` for the corridor stand: the nearest of `exits` within
/// `steps` steps of flow.
fn breeder_choke_flow(st: &mut BorgState, exits: &[loc], steps: i32) -> bool {
    crate::borg_flow::borg_flow_clear(st);
    for e in exits {
        crate::borg_flow::borg_flow_enqueue_grid(st, e.y, e.x);
    }
    crate::borg_flow::borg_flow_spread(st, steps, true, false, false, -1, false);
    crate::borg_flow::borg_flow_commit(st, c"breeder-choke", GOAL_FLEE) && crate::borg_flow::borg_flow_old(st, GOAL_FLEE)
}

/// borg-reborn-rs (owner, 2026-12-06; `caution_breeder_trail`): a breeder
/// died at kill `k` (called before the record is deleted): remember the grid
/// and the time.
pub(crate) fn note_breeder_kill(st: &mut BorgState, k: i32) {
    if p(Param::caution_breeder_trail) == 0 || st.borg.tr(BI_CDEPTH) == 0 {
        return;
    }
    let kill = st.kills.kills[k as usize];
    if kill.r_idx == 0 || engine::r_max() == 0 || kill.r_idx as i32 >= engine::r_max() as i32 - 1 {
        return;
    }
    if engine::race_flag_has(usize::from(kill.r_idx), RF_MULTIPLY) {
        st.borg.breeder_trail = Some((kill.pos, st.borg.time.now));
    }
}

/// borg-reborn-rs (owner, 2026-12-06; Half-Troll Paladin 1647850739 of the
/// main 25725c28 release deaths, game turn 8,418): the first giant white
/// louse died to a flask of oil, no breeder was known any more, and the Borg
/// went back to exploring (west, then north, away from the corridor the louse
/// came along) while the colony grew: 13 lice killed one by one in 426 game
/// turns. With `caution_breeder_trail` the Borg goes toward the lice it just
/// killed instead: for `caution_breeder_trail_turns` Borg turns after the
/// last breeder kill, with no breeder in view, it flows to the nearest known
/// floor grid with an unexplored neighbour within `caution_breeder_trail_radius`
/// of where that breeder died, or to that grid itself when none can be reached (or none is left);
/// the breeders it meets are the hunt's. Each further breeder kill moves
/// the trail. Not while ignoring, fleeing or leaving, nor with a scary
/// monster, nor impaired.
pub(crate) fn breeder_trail(st: &mut BorgState) -> bool {
    if p(Param::caution_breeder_trail) == 0 || st.borg.tr(BI_CDEPTH) == 0 {
        return false;
    }
    // PR 1776 review (finding 1): whenever the trail does not take this
    // think, the route it committed does not go on as ordinary exploration.
    let Some((at, when)) = st.borg.breeder_trail else {
        drop_trail_route(st);
        return false;
    };
    if st.borg.time.now.wrapping_sub(when) > p(Param::caution_breeder_trail_turns) {
        st.borg.breeder_trail = None;
        drop_trail_route(st);
        return false;
    }
    // A breeder in view is the hunt's (breeder_hunt_before_take, the kill flows).
    if st.borg.mon.breeders > 0 {
        drop_trail_route(st);
        return false;
    }
    if !engaged_with(
        st.borg.goal.ignoring,
        st.borg.goal.fleeing || st.borg.goal.fleeing_to_town || st.borg.goal.leaving,
        st.borg.mon.scary,
    ) {
        drop_trail_route(st);
        return false;
    }
    if st.borg.tr(BI_ISCONFUSED) != 0 || st.borg.tr(BI_ISBLIND) != 0 || st.borg.tr(BI_ISIMAGE) != 0 {
        drop_trail_route(st);
        return false;
    }
    let radius = p(Param::caution_breeder_trail_radius);
    let here = st.borg.c;
    let mut goals = Vec::new();
    for y in (at.y - radius).max(1)..=(at.y + radius).min(AUTO_MAX_Y - 2) {
        for x in (at.x - radius).max(1)..=(at.x + radius).min(AUTO_MAX_X - 2) {
            if engine::distance(at, loc { x, y }) > radius || (x == here.x && y == here.y) {
                continue;
            }
            let ag = st.cave.grid(x, y);
            if !borg_cave_floor_grid(ag) || u32::from(ag.feat) == FEAT_NONE || ag.kill != 0 {
                continue;
            }
            let unexplored = NEIGHBOURS.iter().any(|&(dx, dy)| u32::from(st.cave.grid(x + dx, y + dy).feat) == FEAT_NONE);
            if unexplored {
                goals.push(loc { x, y });
            }
        }
    }
    let at_kill = on_kill_grid(here, at);
    if goals.is_empty() && at_kill {
        // Nothing unexplored near the kill, and the Borg is at it.
        end_trail(st, "nothing unexplored left near the last kill");
        return false;
    }
    // PR 1776 review (finding 2): the unexplored grids first; when none can
    // be routed to (cut off by known walls, beyond the step limit, rejected
    // at seeding), the kill grid itself, by a separate bounded route.
    if !goals.is_empty() && trail_route(st, &goals) {
        borg_note(
            st,
            &format!("# Breeder trail: searching on from the last breeder kill at {},{} ({} grids to search)", at.y, at.x, goals.len()),
        );
        return true;
    }
    if !at_kill && trail_route(st, &[at]) {
        borg_note(st, &format!("# Breeder trail: back to the last breeder kill at {},{}", at.y, at.x));
        return true;
    }
    // No route to anything: the trail is over, not a stall.
    end_trail(st, "no route to the last kill or to anything unexplored near it");
    false
}

/// Review of #1776 (P3): arrival is standing on the kill grid itself; one step
/// away the Borg still takes the step (it may show more of the corridor the
/// breeder came along).
fn on_kill_grid(here: loc, at: loc) -> bool {
    here.x == at.x && here.y == at.y
}

/// One bounded flow to `goals`, committed as the trail's own route.
fn trail_route(st: &mut BorgState, goals: &[loc]) -> bool {
    crate::borg_flow::borg_flow_clear(st);
    for g in goals {
        crate::borg_flow::borg_flow_enqueue_grid(st, g.y, g.x);
    }
    crate::borg_flow::borg_flow_spread(st, p(Param::caution_breeder_trail_steps), true, false, false, -1, false);
    if crate::borg_flow::borg_flow_commit(st, c"breeder-trail", crate::borg_flow::GOAL_DARK)
        && crate::borg_flow::borg_flow_old(st, crate::borg_flow::GOAL_DARK)
    {
        st.borg.breeder_trail_route = Some(st.flow.commits);
        return true;
    }
    false
}

/// The trail ends: the kill is forgotten and its route cancelled.
fn end_trail(st: &mut BorgState, why: &str) {
    st.borg.breeder_trail = None;
    drop_trail_route(st);
    borg_note(st, &format!("# Breeder trail: {why}"));
}

/// Cancel the trail's own route if it is still the route in force (no other
/// flow was committed since), so the dungeon loop does not walk it on as
/// ordinary exploration.
fn drop_trail_route(st: &mut BorgState) {
    if let Some(commits) = st.borg.breeder_trail_route.take() {
        if st.flow.commits == commits && i32::from(st.borg.goal.type_0) == crate::borg_flow::GOAL_DARK {
            st.borg.goal.type_0 = 0;
        }
    }
}

/// borg-reborn-rs (#690, generalising #544's breeder exit): surrounded,
/// the danger here at or above the HP, and every awake monster within
/// `borg_danger`'s reach slower than the Borg (`slower`) or never moving:
/// walk with the desperate flow to the nearest known chokepoint or
/// staircase at least `caution_slow_crowd_exit_distance` grids from every
/// monster within that reach. A crowd's danger saturates at the cap on every
/// grid near it, so retreat and back-away find no better grid, and with no
/// escape item the Borg fought on one grid until it died (borg-cemetery#78:
/// a Blackguard in a yellow worm mass colony, speed 100 against its 110).
fn slow_crowd_exit(st: &mut BorgState, pos_danger: i32) -> bool {
    if p(Param::caution_slow_crowd_exit) == 0 || st.borg.tr(BI_CDEPTH) == 0 {
        return false;
    }
    if pos_danger < st.borg.tr(BI_CURHP) {
        return false;
    }
    let horizon = p(Param::danger_monster_max_distance);
    let energy = |speed: i32| i32::from(engine::extract_energy(speed.clamp(0, 199) as usize));
    let own = energy(st.borg.tr(BI_SPEED));
    let margin = p(Param::caution_slow_crowd_exit_margin_percent);
    let mut known = Vec::new();
    let mut crowd = Vec::new();
    for i in 1..st.kills.nxt.max(0) as usize {
        let kill = &st.kills.kills[i];
        if kill.r_idx == 0 || engine::r_max() == 0 || kill.r_idx as i32 >= engine::r_max() as i32 - 1 {
            continue;
        }
        let reach = (kill.pos.x - st.borg.c.x).abs().max((kill.pos.y - st.borg.c.y).abs());
        if reach > horizon {
            continue;
        }
        let still = engine::race_flag_has(usize::from(kill.r_idx), RF_NEVER_MOVE);
        known.push(CrowdMonster { reach, awake: kill.awake, still, energy: energy(i32::from(kill.speed)) });
        crowd.push(kill.pos);
    }
    if !slow_crowd(&known, own, margin) {
        return false;
    }
    if !borg_surrounded(st) {
        return false;
    }
    let distance = p(Param::caution_slow_crowd_exit_distance);
    // The known map, read once: the flows below borrow `st` mutably.
    let w = AUTO_MAX_X as usize;
    let mut floor = vec![false; w * AUTO_MAX_Y as usize];
    let mut stair = vec![false; floor.len()];
    let mut taken = vec![false; floor.len()];
    for y in 0..AUTO_MAX_Y {
        for x in 0..AUTO_MAX_X {
            let i = y as usize * w + x as usize;
            let ag = st.cave.grid(x, y);
            let feat = u32::from(ag.feat);
            floor[i] = engine::square_in_bounds_fully(x, y) && borg_cave_floor_grid(ag) && feat != FEAT_NONE;
            stair[i] = feat == FEAT_LESS || feat == FEAT_MORE;
            taken[i] = ag.kill != 0;
        }
    }
    let at_index = |x: i32, y: i32| (0..AUTO_MAX_X).contains(&x) && (0..AUTO_MAX_Y).contains(&y);
    let passable = |x: i32, y: i32| at_index(x, y) && floor[y as usize * w + x as usize];
    let stairs = |x: i32, y: i32| at_index(x, y) && stair[y as usize * w + x as usize];
    // The preferred exits (a corridor, doorway or staircase), and every
    // other open grid beyond the distance: a crowd in a room at the edge of
    // the known map can leave no chokepoint the Borg can reach
    // (borg-cemetery#78: the nearest, 115 grids away, behind the worms).
    // A big crowd can leave no grid that far from all of it, so the
    // distance comes down to 2 (two steps clear of every monster).
    for d in (2..=distance.max(2)).rev() {
        let mut exits = Vec::new();
        let mut open = Vec::new();
        for y in 1..AUTO_MAX_Y - 1 {
            for x in 1..AUTO_MAX_X - 1 {
                let at = loc { x, y };
                if taken[y as usize * w + x as usize] {
                    continue;
                }
                if crowd_exit_grid(&passable, &stairs, at, &crowd, d) {
                    exits.push(at);
                } else if passable(x, y) && crowd.iter().all(|&m| engine::distance(m, at) >= d) {
                    open.push(at);
                }
            }
        }
        // As the breeder exit: the desperate flow for this flow only, restored.
        for (grids, what) in [(&exits, "exit grids"), (&open, "open grids")] {
            if grids.is_empty() {
                continue;
            }
            st.borg.status.desperate = true;
            let ok = breeder_exit_flow(st, grids);
            st.borg.status.desperate = false;
            if ok {
                borg_note(
                    st,
                    &format!(
                        "# Walking out of a slower crowd ({} monsters, danger {pos_danger}, {} {what} at distance {d})",
                        known.len(),
                        grids.len()
                    ),
                );
                return true;
            }
        }
    }
    false
}

/// A monster within reach, for `slow_crowd` (#690).
#[derive(Clone, Copy)]
struct CrowdMonster {
    /// `borg_danger`'s distance (the larger axis distance).
    reach: i32,
    awake: bool,
    /// The race never moves (`RF_NEVER_MOVE`).
    still: bool,
    /// `extract_energy` of its speed: energy per game turn.
    energy: i32,
}

/// The crowd can be walked away from (#690): a monster adjacent, and every
/// awake monster that moves acts less often than the Borg by the margin
/// (`own` energy at least `100 + margin_percent` % of its energy). A
/// sleeping monster does not chase; one that never moves cannot.
fn slow_crowd(known: &[CrowdMonster], own: i32, margin_percent: i32) -> bool {
    let adjacent = known.iter().any(|m| m.reach <= 1);
    adjacent
        && known
            .iter()
            .all(|m| !m.awake || m.still || own * 100 >= m.energy * (100 + margin_percent))
}

/// A crowd exit (#690): a passable grid at least `distance` grids from
/// every monster of the crowd that is a chokepoint (a corridor or doorway,
/// `chokepoint`) or a staircase.
fn crowd_exit_grid(
    passable: &dyn Fn(i32, i32) -> bool,
    stairs: &dyn Fn(i32, i32) -> bool,
    at: loc,
    crowd: &[loc],
    distance: i32,
) -> bool {
    passable(at.x, at.y)
        && (stairs(at.x, at.y) || chokepoint(passable, at))
        && crowd.iter().all(|&m| engine::distance(m, at) >= distance)
}

/// borg-reborn-rs (#697): walk to the nearest known grid at least `distance`
/// grids from `from`: a corridor or doorway (#544's `breeder_exit_grid`) if
/// one is known, else any known floor grid. Unlike #544's exit the flow is
/// not the desperate one: danger is counted, so a dangerous monster's grid
/// is refused; `avoid` keeps the path off unknown grids, as the desperate
/// flow does (review of #698). Takes the first step; false when no grid is
/// known or none can be reached.
pub(crate) fn walk_away_from(st: &mut BorgState, from: loc, distance: i32, why: &std::ffi::CStr) -> bool {
    let passable = |x: i32, y: i32| {
        engine::square_in_bounds_fully(x, y) && {
            let ag = st.cave.grid(x, y);
            borg_cave_floor_grid(ag) && u32::from(ag.feat) != FEAT_NONE
        }
    };
    let mut corridors = Vec::new();
    let mut floors = Vec::new();
    for y in 1..AUTO_MAX_Y - 1 {
        for x in 1..AUTO_MAX_X - 1 {
            let at = loc { x, y };
            if st.cave.grid(x, y).kill != 0 || !passable(x, y) || engine::distance(from, at) < distance {
                continue;
            }
            if breeder_exit_grid(&passable, at, &[from], distance) {
                corridors.push(at);
            } else {
                floors.push(at);
            }
        }
    }
    let targets = if corridors.is_empty() { floors } else { corridors };
    if targets.is_empty() {
        return false;
    }
    crate::borg_flow::borg_flow_clear(st);
    for e in &targets {
        crate::borg_flow::borg_flow_enqueue_grid(st, e.y, e.x);
    }
    crate::borg_flow::borg_flow_spread(st, 250, true, true, false, -1, false);
    crate::borg_flow::borg_flow_commit(st, why, GOAL_FLEE) && crate::borg_flow::borg_flow_old(st, GOAL_FLEE)
}

/// Flow to the nearest of `exits` and take its first step. When the flow
/// is committed but no step can be taken, `borg_flow_old` cancels the goal
/// (`goal.type_0 = 0`), so no `GOAL_FLEE` flow is left for the next think.
fn breeder_exit_flow(st: &mut BorgState, exits: &[loc]) -> bool {
    crate::borg_flow::borg_flow_clear(st);
    for e in exits {
        crate::borg_flow::borg_flow_enqueue_grid(st, e.y, e.x);
    }
    crate::borg_flow::borg_flow_spread(st, 250, true, false, false, -1, false);
    crate::borg_flow::borg_flow_commit(st, c"breeder-exit", GOAL_FLEE) && crate::borg_flow::borg_flow_old(st, GOAL_FLEE)
}

/// borg-reborn-rs (#556): with `caution_breeder_avoid`, remember the grid of
/// every known breeder (with the kill's `when`), forget marks older than
/// `caution_breeder_avoid_turns`, and rebuild `breeder_block`: the grids
/// within `caution_breeder_avoid_radius` of a mark. Called once per think
/// after the monsters are updated; it draws no random numbers.
pub(crate) fn note_breeders(st: &mut BorgState) {
    if p(Param::caution_breeder_avoid) == 0 {
        return;
    }
    let now = st.borg.time.now;
    let turns = p(Param::caution_breeder_avoid_turns);
    for i in 1..st.kills.nxt.max(0) as usize {
        let kill = st.kills.kills[i];
        if kill.r_idx == 0 || engine::r_max() == 0 || kill.r_idx as i32 >= engine::r_max() as i32 - 1 {
            continue;
        }
        if !engine::race_flag_has(usize::from(kill.r_idx), RF_MULTIPLY) {
            continue;
        }
        remember_breeder(&mut st.borg.breeder_marks, kill.pos, kill.when);
    }
    st.borg.breeder_marks.retain(|&(_, when)| now.wrapping_sub(when) <= turns);
    // Only a flight avoids the colony (owner, 2026-11-19: "the flight should
    // be from places where the breeding cannot be stopped any more"); while
    // the Borg fights them, nothing is blocked.
    let mut block = std::mem::take(&mut st.borg.breeder_block);
    if st.borg.goal.fleeing || st.borg.mon.scary {
        breeder_block_grid(&mut block, &st.borg.breeder_marks, p(Param::caution_breeder_avoid_radius));
    } else {
        block.clear();
    }
    st.borg.breeder_block = block;
}

/// borg-reborn-rs (#556, owner 2026-11-19: "the first choice should be to
/// kill them first and only escape if it is not possible"): with
/// `caution_breeder_stoppable`, once per think after the monster update,
/// whether the known breeders can still be wiped out (`breeders_stoppable`).
/// Once they cannot, the level is lost to them until a new level
/// (`breeders_lost`), so the Borg does not swing between fighting and
/// fleeing as breeders leave its view. Draws no random numbers.
pub(crate) fn note_breeders_stoppable(st: &mut BorgState) {
    st.borg.breeders_in_danger = false;
    let rate_leave = p(Param::caution_breeder_rate_leave) != 0;
    // borg-reborn-rs (#1740, owner: "make borgs feel like leaving the level
    // when there are breeders unless they get rid of them"): the breeder
    // rate leave is withdrawn once no breeder is known.
    if clear_breeder_rate_colony(&mut st.borg, rate_leave) {
        borg_note(st, "# Not leaving: no breeder known any more (#1740).");
    }
    if p(Param::caution_breeder_stoppable) == 0 || st.borg.mon.breeders == 0 || st.borg.tr(BI_CDEPTH) == 0 {
        return;
    }
    if st.borg.breeders_lost {
        return;
    }
    let mut breeders = Vec::new();
    for i in 1..st.kills.nxt.max(0) as usize {
        let kill = st.kills.kills[i];
        if kill.r_idx == 0 || engine::r_max() == 0 || kill.r_idx as i32 >= engine::r_max() as i32 - 1 {
            continue;
        }
        if !engine::race_flag_has(usize::from(kill.r_idx), RF_MULTIPLY) {
            continue;
        }
        breeders.push(i);
    }
    if breeders.is_empty() {
        return;
    }
    // borg-reborn-rs (#722, owner: "assume the level is lost if you could not
    // kill all the breeders"): with the policy at 3 or more, more breeders
    // known than the class can clear (caution_breeder_hunt_max_count) lose
    // the level at once.
    // borg-reborn-rs (#1740): with caution_breeder_rate_leave the count
    // loses nothing; the kills against the births decide (below).
    let max = p(Param::caution_breeder_hunt_max_count);
    if !rate_leave && breeder_level_full(p(Param::caution_breeder_policy), breeders.len(), max) {
        st.borg.breeders_lost = true;
        st.borg.breeders_lost_turn = engine::game_turn();
        borg_note(st, &format!("# Breeders: {} known, more than the {max} this class clears: the level is lost.", breeders.len()));
        return;
    }
    let positions: Vec<loc> = (1..st.kills.nxt.max(0) as usize)
        .map(|i| st.kills.kills[i])
        .filter(|k| k.r_idx != 0)
        .map(|k| k.pos)
        .collect();
    let energy = |speed: i32| f64::from(crate::engine::extract_energy(speed.clamp(0, 199) as usize));
    let mut births = 0.0;
    for &i in &breeders {
        let kill = st.kills.kills[i];
        let k = positions.iter().filter(|q| (q.x - kill.pos.x).abs() <= 1 && (q.y - kill.pos.y).abs() <= 1).count();
        births += breed_chance(k as i32) * energy(i32::from(kill.speed)) / energy(st.borg.tr(BI_SPEED)).max(1.0);
    }
    // Every attack the Borg has (owner, 2026-11-19: "count all attacks"): the
    // attack planner's own dry run (`borg_attack_estimate`: melee, missiles,
    // throws, every spell with its mana and fail checks, wands, rods, staves,
    // activations) and the kills of the attack it would choose: for each
    // monster it hits, its true damage over that monster's HP, at most 1, so a
    // finishing blow is a kill and a ball over three mice is three. The dry
    // run draws the Borg's random numbers; their state is restored after it
    // (it also leaves an attack ranking in the decision trace and refills the
    // temporary target list, as #584's estimate does).
    let (quick, value) = crate::engine::rand_state();
    let estimate = crate::borg_fight_attack::borg_attack_estimate(st);
    crate::engine::set_rand_state(quick, value);
    let kills = st.fight_attack.est_kills;
    // Only a turn with something to attack is judged: out of reach is not
    // "cannot be stopped".
    if estimate.unwrap_or(0) <= 0 || kills <= 0.0 {
        return;
    }
    // The danger where the Borg stands (one turn, averaged), against the HP:
    // too high stops the stand for this think only (`breeders_in_danger`);
    // only the breeding outpacing the kills loses the level.
    // borg-reborn-rs (#1009): with caution_breeder_danger_damage_only, the
    // danger without its fear prices (#878's `borg_danger_damage_only`).
    let here = pick_danger(
        st,
        p(Param::caution_breeder_danger_damage_only) != 0,
        |st| borg_danger(st, st.borg.c.y, st.borg.c.x, 1, true, false),
        |st| crate::borg_danger::borg_danger_damage_only(st, st.borg.c.y, st.borg.c.x, 1, true, false),
    );
    st.borg.breeders_in_danger = here >= st.borg.tr(BI_CURHP);
    let flee_percent = p(Param::caution_breeder_stoppable_births_percent);
    // borg-reborn-rs (#1740, owner: "they should both compare kill rate with
    // breeding rate, but with different thresholds"; the leave "as fleeing,
    // but half or one third (configurable)"): the same test at the leave
    // threshold starts an ordinary leave (`goal.leaving`, no flight). The
    // kill flow still takes breeders, nearer ones first; the leave block
    // follows it in the think.
    if rate_leave {
        let leave_percent = leave_births_percent(flee_percent, p(Param::caution_breeder_leave_fraction_percent));
        let leave_ok = stoppable(births, kills, leave_percent);
        st.borg.breeders_leave_behind = if leave_ok { 0 } else { st.borg.breeders_leave_behind.saturating_add(1) };
        if !leave_ok
            && st.borg.breeders_leave_behind >= p(Param::caution_breeder_stoppable_confirm)
            && !st.borg.breeder_rate_leaving
            && !st.borg.goal.leaving
        {
            st.borg.breeder_rate_leaving = true;
            start_leaving(
                st,
                &format!(
                    "# Leaving (breeders: {} known, {births:.2} births a turn at {leave_percent}%, {kills:.2} kills a turn, {} thinks in a row) (#1740)",
                    breeders.len(),
                    st.borg.breeders_leave_behind
                ),
            );
        }
    }
    let ok = stoppable(births, kills, flee_percent);
    // Lost only when the breeding outpaces the kills on
    // caution_breeder_stoppable_confirm judged thinks in a row.
    st.borg.breeders_behind = if ok { 0 } else { st.borg.breeders_behind.saturating_add(1) };
    let ok = ok || st.borg.breeders_behind < p(Param::caution_breeder_stoppable_confirm);
    if !ok {
        st.borg.breeders_lost = true;
        st.borg.breeders_lost_turn = engine::game_turn();
        borg_note(
            st,
            &format!(
                "# Breeders cannot be stopped: {} known, {births:.2} births a turn, {kills:.2} kills a turn (best attack {} damage), {} thinks in a row, danger {here}, HP {}",
                breeders.len(),
                estimate.unwrap_or(0),
                st.borg.breeders_behind,
                st.borg.tr(BI_CURHP)
            ),
        );
        // borg-reborn-rs (#1740): the flight is the ordinary one: fleeing,
        // not the scary level (caution_breeder_c_flee) nor the lost-level
        // Recall timer.
        if rate_leave {
            start_fleeing(st, "# Fleeing (breeders outpace the kills) (#1740)");
        }
    }
}

/// borg-reborn-rs (#1740): the births weight of the leave threshold: the
/// flee threshold's (`flee_percent`) divided by `fraction_percent` / 100, so
/// at 50 the Borg leaves once the breeding reaches half the level that makes
/// it flee.
fn leave_births_percent(flee_percent: i32, fraction_percent: i32) -> i32 {
    let fraction = fraction_percent.clamp(1, 100);
    flee_percent.saturating_mul(100) / fraction
}

/// borg-reborn-rs (#1740): the rate leave is withdrawn only while it is a
/// leave, not a flight.
fn withdraw_rate_leave(leaving: bool, fleeing: bool) -> bool {
    leaving && !fleeing
}

/// Clear the rate confirmation streaks between colonies and return whether
/// the Borg withdrew its breeder-initiated leave.
fn clear_breeder_rate_colony(borg: &mut Borg, rate_leave: bool) -> bool {
    if !rate_leave || borg.mon.breeders != 0 {
        return false;
    }

    borg.breeders_behind = 0;
    borg.breeders_leave_behind = 0;
    if !std::mem::take(&mut borg.breeder_rate_leaving) {
        return false;
    }
    if withdraw_rate_leave(borg.goal.leaving, borg.goal.fleeing || borg.goal.fleeing_to_town) {
        borg.goal.leaving = false;
        return true;
    }
    false
}

/// borg-reborn-rs (#1740): during the breeder rate leave or flight, a breeder
/// on the stair path is judged on its damage, without the fear prices (a
/// giant white mouse: 37 with them, 4 without, at CL4).
pub(crate) fn breeder_walk_damage_only(st: &BorgState, k: usize) -> bool {
    p(Param::caution_breeder_rate_leave) != 0
        && (st.borg.breeder_rate_leaving || st.borg.breeders_lost)
        && {
            let r = usize::from(st.kills.kills[k].r_idx);
            r != 0 && engine::race_flag_has(r, RF_MULTIPLY)
        }
}

/// borg-reborn-rs (#1740): C's breeder flee and scary level (the level
/// caution's breeder flee, `borg_check_breeders`'s, and the breeder scary
/// guys) apply.
pub(crate) fn breeder_c_flee_on() -> bool {
    p(Param::caution_breeder_c_flee) != 0
}

/// borg-reborn-rs (#722): with the policy at 3 or more, more breeders known
/// than the class clears (`max`) lose the level.
fn breeder_level_full(policy: i32, known: usize, max: i32) -> bool {
    policy >= 3 && known > usize::try_from(max.max(0)).unwrap_or(0)
}

/// borg-reborn-rs (#722): with the policy at 3 or more, on a lost level,
/// whether Recall waits (the flight searches for stairs first) and whether
/// it is due (`caution_breeder_lost_recall_turns` game turns after the loss).
fn lost_recall(policy: i32, lost: bool, lost_turn: i32, now: i32, turns: i32) -> (bool, bool) {
    let applies = policy >= 3 && lost && lost_turn > 0;
    let due = applies && now - lost_turn >= turns;
    (applies && !due, due)
}

/// borg-reborn-rs (#722): Recall is held on a level lost to breeders until
/// the search for stairs has had its turns.
pub(crate) fn breeder_recall_held(st: &BorgState) -> bool {
    // borg-reborn-rs (#1740): no hold and no timer with the rate leave.
    p(Param::caution_breeder_rate_leave) == 0
        && lost_recall(
        p(Param::caution_breeder_policy),
        st.borg.breeders_lost,
        st.borg.breeders_lost_turn,
        engine::game_turn(),
        p(Param::caution_breeder_lost_recall_turns),
    )
    .0
}

/// borg-reborn-rs (#722, owner: "if paths are blocked by breeders, recall
/// at some point"): on a level lost to breeders, Recall is due once the
/// search for stairs has had `caution_breeder_lost_recall_turns`.
pub(crate) fn breeder_recall_due(st: &BorgState) -> bool {
    st.borg.tr(BI_CDEPTH) > 0
        && p(Param::caution_breeder_rate_leave) == 0
        && lost_recall(
            p(Param::caution_breeder_policy),
            st.borg.breeders_lost,
            st.borg.breeders_lost_turn,
            engine::game_turn(),
            p(Param::caution_breeder_lost_recall_turns),
        )
        .1
}

/// The engine's chance that a breeder with `k` monsters in its 3x3 block
/// (itself included) breeds on its turn: 1 in `k` x `mon-play:mult-rate` (8,
/// constants.txt) while `k` < 4, never with 4 or more
/// (`monster_turn_multiply`, mon-move.c).
fn breed_chance(k: i32) -> f64 {
    let rate = f64::from(crate::engine::z_info().repro_monster_rate.max(1));
    if (1..4).contains(&k) {
        1.0 / (f64::from(k) * rate)
    } else {
        0.0
    }
}

/// borg-reborn-rs (#556, owner): stand while the colony can be stopped; on a
/// level lost to the breeders, still stand while no staircase is known (a
/// flight with nowhere to go only wanders through the colony,
/// borg-cemetery#77); never while the danger here is at or above the HP.
/// borg-reborn-rs (#722, lead b): with `caution_breeder_stoppable`, the stand
/// is paused for this think only: the level is not lost, but the danger here
/// is at or above the HP. The level-long effects of not standing (the
/// "ignoring breeders" leave of `borg_check_breeders`, the breeder flee, the
/// breeder scary level) must not follow from a pause, or one dangerous turn
/// latches the flight for the whole level.
pub(crate) fn breeder_stand_paused(st: &BorgState) -> bool {
    stand_paused(
        p(Param::caution_breeder_stoppable) != 0,
        st.borg.breeders_lost,
        st.borg.breeders_in_danger,
        st.borg.mon.breeders > 0 && st.borg.tr(BI_CDEPTH) != 0,
    )
}

/// `breeder_stand_paused` with its inputs given.
fn stand_paused(stoppable: bool, lost: bool, in_danger: bool, breeders_here: bool) -> bool {
    stoppable && breeders_here && !lost && in_danger
}

fn stand_against_breeders(lost: bool, no_stairs_known: bool, in_danger: bool) -> bool {
    !in_danger && (!lost || no_stairs_known)
}

/// The colony can be stopped: the Borg kills `kills` breeders a turn, more
/// than the known breeders are expected to breed (`births` a turn, weighted
/// by `births_percent` for the walk between them and the ones not seen).
fn stoppable(births: f64, kills: f64, births_percent: i32) -> bool {
    births * f64::from(births_percent) / 100.0 < kills
}

/// borg-reborn-rs (#556): with `caution_breeder_stoppable`, the decision to
/// stand and hunt (`Some(stoppable)`); `None` with the switch off (the #503
/// stand and #558 hunt decide).
fn breeders_stoppable(st: &BorgState) -> Option<bool> {
    (p(Param::caution_breeder_stoppable) != 0)
        .then(|| {
            stand_against_breeders(
                st.borg.breeders_lost,
                // borg-reborn-rs (#722, owner: "search for stairs first"):
                // with the policy at 3 or more a lost level is left even
                // with no stairs known; the flight searches for them.
                st.stairs.less.num == 0 && st.stairs.more.num == 0 && p(Param::caution_breeder_policy) < 3,
                st.borg.breeders_in_danger,
            ) && st.borg.mon.breeders > 0
                && st.borg.tr(BI_CDEPTH) != 0
        })
}

/// borg-reborn-rs (#556): the Borg is stuck (the dungeon think's bravery
/// boosts are next) and remembered breeders block its flows: with
/// `caution_breeder_stuck_turns` above 0, the marks are suspended for that
/// many Borg turns (`breeder_marks_suspended`), so the flows may cross the
/// colony instead of leaving the Borg boxed in (human-druid-102023799: no
/// staircase known, every exploration route marked, 1,200 turns stuck
/// until the mice killed it). Draws no random numbers.
pub(crate) fn suspend_breeder_marks_when_stuck(st: &mut BorgState) {
    let turns = p(Param::caution_breeder_stuck_turns);
    if turns == 0 || st.borg.breeder_block.is_empty() || breeder_marks_suspended(st) {
        return;
    }
    st.borg.breeder_stuck = Some(st.borg.time.now);
    borg_note(st, &format!("# Stuck behind remembered breeders: ignoring them for {turns} turns"));
}

/// borg-reborn-rs (#556): the marks are suspended
/// (`suspend_breeder_marks_when_stuck`).
fn breeder_marks_suspended(st: &BorgState) -> bool {
    st.borg.breeder_stuck.is_some_and(|t| st.borg.time.now.wrapping_sub(t) < p(Param::caution_breeder_stuck_turns))
}

/// borg-reborn-rs (#556): `caution_breeder_avoid_fight_through` is on (the
/// stair flows' fallback through the breeders, `fight_through`).
pub(crate) fn breeder_fight_through_on() -> bool {
    p(Param::caution_breeder_avoid_fight_through) != 0
}

/// borg-reborn-rs (#556): a flight took the plain route through remembered
/// breeders (`fight_through`, borg_flow_stairs.rs) within the last
/// `caution_breeder_through_turns` Borg turns, and the danger here is below
/// the HP: the Borg fights its way along it instead of backing away.
pub(crate) fn breeder_fighting_through(st: &BorgState, pos_danger: i32) -> bool {
    st.borg.breeder_through.is_some_and(|t| {
        st.borg.time.now.wrapping_sub(t) <= p(Param::caution_breeder_through_turns)
    }) && pos_danger < st.borg.tr(BI_CURHP)
}

/// Record a breeder seen at `at` at `when`, keeping the latest time per grid.
fn remember_breeder(marks: &mut Vec<(loc, BorgTime)>, at: loc, when: BorgTime) {
    match marks.iter_mut().find(|(g, _)| g.x == at.x && g.y == at.y) {
        Some(m) => m.1 = m.1.max(when),
        None => marks.push((at, when)),
    }
}

/// Fill `block` with the grids (`y * AUTO_MAX_X + x`) within `radius` (the
/// engine's distance) of a mark; empty when there is no mark. The buffer is
/// reused from think to think.
fn breeder_block_grid(block: &mut Vec<bool>, marks: &[(loc, BorgTime)], radius: i32) {
    block.clear();
    if marks.is_empty() {
        return;
    }
    block.resize((AUTO_MAX_X * AUTO_MAX_Y) as usize, false);
    for &(m, _) in marks {
        for y in (m.y - radius).max(0)..=(m.y + radius).min(AUTO_MAX_Y - 1) {
            for x in (m.x - radius).max(0)..=(m.x + radius).min(AUTO_MAX_X - 1) {
                if engine::distance(m, loc { x, y }) <= radius {
                    block[(y * AUTO_MAX_X + x) as usize] = true;
                }
            }
        }
    }
}

/// borg-reborn-rs (#556): `(x, y)` is near a remembered breeder
/// (`breeder_block`; always false with `caution_breeder_avoid` 0).
pub(crate) fn near_known_breeder(st: &BorgState, x: i32, y: i32) -> bool {
    if x < 0 || y < 0 || x >= AUTO_MAX_X || y >= AUTO_MAX_Y || breeder_marks_suspended(st) {
        return false;
    }
    st.borg.breeder_block.get((y * AUTO_MAX_X + x) as usize).copied().unwrap_or(false)
}

/// The 8 neighbours' offsets.
const NEIGHBOURS: [(i32, i32); 8] = [(-1, -1), (0, -1), (1, -1), (1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0)];

/// A breeder exit (#544): a passable grid at least `distance` grids from
/// every known breeder that is a chokepoint (`chokepoint`). `passable` is
/// known floor: an unknown grid counts as a wall, and the desperate flow does
/// not cross unknown grids either, so every exit it reaches is on a known path.
fn breeder_exit_grid(passable: &dyn Fn(i32, i32) -> bool, at: loc, breeders: &[loc], distance: i32) -> bool {
    passable(at.x, at.y)
        && chokepoint(passable, at)
        && breeders.iter().all(|&b| engine::distance(b, at) >= distance)
}

/// A chokepoint: the passable neighbours of `at` fall into at least two
/// groups that do not touch each other (8-connected), so the grid is a
/// corridor or doorway between them. A room grid, a room edge or corner, a
/// dead-end tip and an isolated grid have at most one group.
fn chokepoint(passable: &dyn Fn(i32, i32) -> bool, at: loc) -> bool {
    let open: Vec<(i32, i32)> = NEIGHBOURS.iter().copied().filter(|&(dx, dy)| passable(at.x + dx, at.y + dy)).collect();
    let mut group = vec![usize::MAX; open.len()];
    let mut groups = 0;
    for start in 0..open.len() {
        if group[start] != usize::MAX {
            continue;
        }
        group[start] = groups;
        let mut stack = vec![start];
        while let Some(i) = stack.pop() {
            for j in 0..open.len() {
                if group[j] == usize::MAX
                    && (open[i].0 - open[j].0).abs() <= 1
                    && (open[i].1 - open[j].1).abs() <= 1
                {
                    group[j] = groups;
                    stack.push(j);
                }
            }
        }
        groups += 1;
    }
    groups >= 2
}

/// borg-reborn-rs (#549): with `caution_stair_scum_threat`, the stair scum
/// (after fleeing town, grabbing DL1 items near the stairs before going back
/// up, `borg_think_stair_scum`) is skipped while the Borg is threatened: the
/// level scary, the danger here above `caution_stair_scum_danger`, or the HP
/// below the maximum. The stair scum runs before `borg_caution` and checks
/// only light, so the Borg picked up items while Grip bit it, one step from
/// the up staircase home (ranger-2107852048).
///
/// When it reports a threat it also cancels a live `GOAL_TAKE` flow: the
/// stair scum's `borg_flow_old` keeps the goal after each step, and the
/// "Continue flowing towards objects" step in `borg_think_dungeon` comes
/// before the flee flows, so a flow committed on an earlier, unthreatened
/// turn would take the Borg one more step toward the item (review of #550).
pub(crate) fn stair_scum_threatened(st: &mut BorgState) -> bool {
    if p(Param::caution_stair_scum_threat) == 0 {
        return false;
    }
    let here = borg_danger(st, st.borg.c.y, st.borg.c.x, 1, true, false);
    stair_scum_threatened_with(st, 1, here, p(Param::caution_stair_scum_danger))
}

/// `stair_scum_threatened` with the flag, the danger here and its limit given.
fn stair_scum_threatened_with(st: &mut BorgState, flag: i32, here: i32, danger_limit: i32) -> bool {
    if flag == 0 {
        return false;
    }
    let threat = stair_scum_threat(st.borg.mon.scary, here, st.borg.tr(BI_CURHP), st.borg.tr(BI_MAXHP), danger_limit);
    if threat && i32::from(st.borg.goal.type_0) == i32::from(GOAL_TAKE) {
        st.borg.goal.type_0 = 0;
    }
    threat
}

/// The threat test of `stair_scum_threatened` (#549).
fn stair_scum_threat(scary: bool, danger: i32, hp: i32, max_hp: i32, danger_limit: i32) -> bool {
    scary || danger > danger_limit || hp < max_hp
}

/// borg-reborn-rs (#557): with `caution_rising_hold_flee_descent`, while
/// rising in the dungeon a flight takes no down staircase unless the danger
/// here is at or above the HP. With `birth_connect_stairs` the down staircase
/// lands the Borg on DL+1's up staircase, it climbs back to a fresh level on
/// a down staircase again, and the walk home restarts: priest-1055640847
/// bounced DL2-DL3 eight times in 30,000 turns without reaching town.
///
/// borg-reborn-rs (`caution_flee_up_first`, owner 2026-12-07): the same hold,
/// with the same exceptions, in any flight at any stage while a free up
/// staircase is known and reachable (`flee_up_first`): the up staircase has
/// priority over a down one that lies on or beside the way to it, and the
/// Borg gives that up only when the up staircase is deemed unreachable.
pub(crate) fn rising_holds_flee_descent(st: &mut BorgState) -> bool {
    let rising = p(Param::caution_rising_hold_flee_descent) != 0 && st.rising_to_town();
    if st.borg.tr(BI_CDEPTH) == 0 || !(rising || flee_up_first(st)) {
        return false;
    }
    // borg-reborn-rs (#753): not for a fleeing Borg at low HP (214960633:
    // held at 2 of 47 HP on a down staircase, danger 0 there, beside a
    // grey mold it kept walking past).
    if fleeing_hurt(st.borg.goal.fleeing, st.borg.tr(BI_CURHP), st.borg.tr(BI_MAXHP), p(Param::caution_rising_hold_min_hp_percent)) {
        return false;
    }
    let here = borg_danger(st, st.borg.c.y, st.borg.c.x, 1, true, false);
    rising_hold(here, st.borg.tr(BI_CURHP))
}

/// `caution_flee_up_first`: does the up staircase have priority in this
/// flight? The switch is on, the Borg flees or a scary monster is in view,
/// at least one known up staircase has no monster on it and the Borg can
/// walk to one over known grids (`borg_leash::reaches_any`, whether or not
/// `explore_stair_exit_stranded` is on: both answers come from the same free
/// staircases, review of #1781) and the descent is not forced.
fn flee_up_first(st: &mut BorgState) -> bool {
    if p(Param::caution_flee_up_first) == 0 || !(st.borg.goal.fleeing || st.borg.mon.scary) {
        return false;
    }
    let free: Vec<(i32, i32)> = (0..usize::try_from(st.stairs.less.num).unwrap_or(0))
        .map(|i| st.stairs.less.at(i))
        .filter(|&(y, x)| st.cave.grid(x, y).kill == 0 && !unseen_bump_blocked(st, x, y))
        .collect();
    up_first_holds(!free.is_empty() && crate::borg_leash::reaches_any(st, &free), engine::player_opt(OPT_birth_force_descend))
}

/// The facts of `flee_up_first` (pure): a free up staircase is reachable on
/// foot and the descent is not forced.
fn up_first_holds(free_reachable: bool, force_descend: bool) -> bool {
    free_reachable && !force_descend
}

/// #753: fleeing with less than `min_percent` of the max HP (0 = off).
fn fleeing_hurt(fleeing: bool, hp: i32, max_hp: i32, min_percent: i32) -> bool {
    fleeing && min_percent > 0 && i64::from(hp) * 100 < i64::from(max_hp.max(1)) * i64::from(min_percent)
}

/// The danger test of `rising_holds_flee_descent` (#557): held unless the
/// danger here is at or above the HP.
fn rising_hold(danger: i32, hp: i32) -> bool {
    danger < hp
}

/// The known monsters as (distance, danger reach, breeder): a breeder
/// within `radius` (distance) and no other monster within `horizon` (reach).
fn only_breeders_near(known: &[(i32, i32, bool)], radius: i32, horizon: i32) -> bool {
    let mut breeders = 0;
    for &(d, reach, breeder) in known {
        if !breeder && reach <= horizon {
            return false;
        }
        if breeder && d <= radius {
            breeders += 1;
        }
    }
    breeders > 0
}

/// borg-reborn-rs (#622, owner): how many character levels sooner a town
/// race (race level 0) stops being scary on the named list.
pub(crate) fn town_scary_levels_less(r_idx: usize) -> i32 {
    if crate::engine::race(r_idx).level == 0 { p(Param::caution_town_scary_levels_less) } else { 0 }
}

/// borg-reborn-rs (#503): whether the C Borg's hard-coded scary monsters by
/// character level (`borg_near_monster_type`) and the low-level door scares
/// (`borg_update`, `borg_messages`) mark the level scary.
pub(crate) fn scary_named_monsters() -> bool {
    p(Param::caution_scary_named_monsters) != 0
}

/// borg-reborn-rs (#647): with `caution_town_flee_no_worse`, in town while
/// the level is scary or the Borg flees, the flow refuses no grid that is
/// at most as dangerous as the Borg's own: standing still is no safer. A
/// low-level Borg next to a filthy street urchin rated its own grid 406 and
/// the one toward the stairs 203, above the flow's fear (90): no path left
/// its grid, and it twitched in town for 70,000 turns. 0 when off, when not
/// in town or not fleeing (the flow's own fear applies alone). It applies to
/// every flow in town while scary or fleeing, not only the stair flow. A grid
/// marked icky under a lower floor stays icky until the level changes
/// (`data_icky` is cleared by `borg_forget_map`): the floor unblocks grids
/// assessed while it holds, not earlier marks (review of #660). The depth is
/// the game's, as `keep_fox_form`'s.
pub(crate) fn town_flee_fear_floor(st: &mut BorgState) -> i32 {
    if !town_flee_applies(
        p(Param::caution_town_flee_no_worse),
        crate::engine::player_depth(),
        st.borg.mon.scary || st.borg.goal.fleeing || st.borg.goal.leaving,
    ) {
        return 0;
    }
    borg_danger(st, st.borg.c.y, st.borg.c.x, 1, true, false)
}

fn town_flee_applies(switch: i32, depth: i32, fleeing: bool) -> bool {
    switch != 0 && depth == 0 && fleeing
}

/// borg-reborn-rs (#604): with `caution_town_never_scary`, no monster makes
/// the town scary: the Borg meets town monsters by its danger rules (fights
/// or avoids them) instead of fleeing to DL1.
pub(crate) fn town_never_scary(depth: i32) -> bool {
    town_never_scary_with(p(Param::caution_town_never_scary), depth)
}

fn town_never_scary_with(switch: i32, depth: i32) -> bool {
    switch != 0 && depth == 0
}

#[cfg(test)]
mod town_flee_tests {
    #[test]
    fn the_no_worse_floor_is_for_a_flight_in_town() {
        assert!(super::town_flee_applies(1, 0, true));
        assert!(!super::town_flee_applies(0, 0, true), "switch off");
        assert!(!super::town_flee_applies(1, 1, true), "the dungeon");
        assert!(!super::town_flee_applies(1, 0, false), "not fleeing");
    }
}

/// borg-reborn-rs (#505): a monster is scary when one of the character's
/// turns of its melee can take at least `caution_scary_damage_percent` of
/// the character's max HP (owner: scary is a monster that can one- or
/// two-shot you, as a percentage of HP). The damage is the monster's own:
/// the average of its blows (`randcalc` AVERAGE: base, dice and level bonus), times its moves per character turn
/// (`extract_energy` of both speeds, at least one). Not `borg_danger`, which
/// adds large penalties for stealing, paralysis or confusion (a street
/// urchin rated 245 against 10 HP). Spells are not counted. Max HP, not
/// current HP: a wounded character is the danger-against-avoidance flight's
/// business. 0 = off. `note`: write the scare's note (#539: not for a
/// calmed monster, which makes nothing scary).
pub(crate) fn scary_by_damage(st: &mut BorgState, i: i32, note: bool) -> bool {
    let percent = p(Param::caution_scary_damage_percent);
    let max_hp = st.borg.tr(BI_MAXHP);
    if percent <= 0 || max_hp <= 0 { return false; }
    let kill = st.kills.kills[i as usize];
    let r_idx = usize::from(kill.r_idx);
    if r_idx == 0 || r_idx >= usize::from(crate::engine::z_info().r_max) - 1 { return false; }
    let damage = melee_damage_per_turn(r_idx, i32::from(kill.speed), st.borg.tr(BI_SPEED));
    let scary = scary_damage_reaches(damage, max_hp, percent);
    if note && scary && !st.borg.mon.scary {
        let name = crate::borg_flow_kill::borg_race_name(r_idx as i32).to_string_lossy();
        borg_note(st, &format!("# Scary by damage: {name}, {damage} of max HP {max_hp}"));
    }
    scary
}

/// borg-reborn-rs (#539): a monster that is hurt or afraid is no named-list
/// or damage-rule scare (owner: Grip fled from one flask of oil). Hurt: it
/// has lost at least `caution_scary_hurt_percent` of its HP (`kill.injury`,
/// from the health bar); afraid: `kill.afraid`, with `caution_scary_afraid`.
/// The resist-based scares and door scares are not affected. A calmed
/// monster that is awake and fast still counts as a pursuer in stand mode:
/// it can follow (else, with other scary monsters asleep, a monster turning
/// afraid made a stand into a flight; two deaths on 18 starts). 0 and 0 = C.
pub(crate) fn scary_calmed(injury: i16, afraid: bool) -> bool {
    calmed(i32::from(injury), afraid, p(Param::caution_scary_hurt_percent), p(Param::caution_scary_afraid) != 0)
}

fn calmed(injury: i32, afraid: bool, hurt_percent: i32, afraid_counts: bool) -> bool {
    (hurt_percent > 0 && injury >= hurt_percent) || (afraid_counts && afraid)
}

/// borg-reborn-rs (#539, review of #569): one monster's scare in the scan
/// of `borg_near_monster_type`. `scary`: it makes the level scary.
/// `calmed_scare`: it is calmed but would have been a named-list or
/// damage-rule scare (it can still pursue).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Scare {
    pub(crate) scary: bool,
    pub(crate) calmed_scare: bool,
}

/// borg-reborn-rs (#539, review of #569): the scan's rule, explicit.
/// `named`: the named list says scary; `resist`: a resist-based scare;
/// `calmed`: hurt or afraid (`scary_calmed`); `damage(note)`: the damage
/// rule, writing its note when `note`. A calmed monster is no named-list or
/// damage-rule scare; a resist-based scare always counts. The damage rule
/// is asked only when the monster is not already scary, so with `calmed`
/// false the calls (and notes) are C's: called unless named or resist.
pub(crate) fn classify_scare(named: bool, resist: bool, calmed: bool, damage: impl FnOnce(bool) -> bool) -> Scare {
    let mut scare = Scare { scary: (named && !calmed) || resist, calmed_scare: calmed && named };
    if !scare.scary && damage(!calmed) {
        if calmed {
            scare.calmed_scare = true;
        } else {
            scare.scary = true;
        }
    }
    scare
}

/// borg-reborn-rs (#530, #539): what one monster adds in stand mode:
/// (makes the level scary, is a pursuer). A monster that never moves is
/// neither: it cannot follow. A calmed one is only a pursuer, when it is
/// awake and at least as fast as the character.
pub(crate) fn stand_contribution(scare: Scare, never_move: bool, awake_and_fast: bool) -> (bool, bool) {
    if never_move {
        return (false, false);
    }
    (scare.scary, awake_and_fast && (scare.scary || scare.calmed_scare))
}

/// borg-reborn-rs (#505): the average melee damage of race `r_idx` in one
/// character turn, at these speeds.
fn melee_damage_per_turn(r_idx: usize, monster_speed: i32, player_speed: i32) -> i32 {
    let never_blow = crate::engine::race_flag_has(r_idx, crate::headers::list_mon_race_flags_h::RF_NEVER_BLOW);
    let level = i32::from(crate::engine::race(r_idx).level);
    let blows: Vec<_> = (0..usize::from(crate::engine::z_info().mon_blows_max))
        .map_while(|k| crate::engine::race_blow(r_idx, k))
        .map(|b| (b.base, b.dice, b.sides, b.m_bonus))
        .collect();
    let energy = |speed: i32| i32::from(crate::engine::extract_energy(speed.clamp(0, 199) as usize));
    melee_damage(&blows, level, never_blow, energy(monster_speed), energy(player_speed))
}

/// borg-reborn-rs (#505): `randcalc(dice, level, AVERAGE)` (z-rand.c) in
/// tenths of a point: `base + dice x (sides + 1) / 2 + m_bonus x level /
/// MAX_RAND_DEPTH`, keeping the dice average's half point that the engine's
/// integer `damcalc` drops (1d4 is 2.5, not 2). The engine rolls the same
/// `random_value` for a blow (mon-attack.c `make_attack_normal`).
fn blow_average_tenths(base: i32, dice: i32, sides: i32, m_bonus: i32, level: i32) -> i64 {
    const MAX_RAND_DEPTH: i64 = 128; // z-rand.h
    i64::from(base) * 10 + i64::from(dice) * i64::from(sides + 1) * 5
        + i64::from(m_bonus) * i64::from(level) * 10 / MAX_RAND_DEPTH
}

/// borg-reborn-rs (#505): the sum of the blows' averages (`(base, dice,
/// sides, m_bonus)`), times the monster's moves per character turn (its
/// energy over the character's, at least one move), in whole points;
/// nothing for a race that never blows.
fn melee_damage(blows: &[(i32, i32, i32, i32)], level: i32, never_blow: bool, monster_energy: i32, player_energy: i32) -> i32 {
    if never_blow { return 0; }
    let tenths: i64 = blows.iter().map(|&(b, d, s, m)| blow_average_tenths(b, d, s, m, level)).sum();
    let moves_tenths = (10 * i64::from(monster_energy.max(1)) / i64::from(player_energy.max(1))).max(10);
    i32::try_from(tenths * moves_tenths / 100).unwrap_or(i32::MAX)
}

/// borg-reborn-rs (#505): `damage` is at least `percent` of `max_hp`.
pub(crate) fn scary_damage_reaches(damage: i32, max_hp: i32, percent: i32) -> bool {
    percent > 0 && i64::from(damage) * 100 >= i64::from(max_hp) * i64::from(percent)
}

/// borg-reborn-rs (#503, #558): the Borg hunts breeders while there are at
/// most `caution_breeder_hunt_max_count` of them, instead of avoiding them
/// below clevel 10 (`borg_flow_kill`; the gate is here too, since #558's
/// rest and acid-fear switches read it). Every class hunts; the count has
/// class values (the class files), and 0 turns a class's hunt off. Being
/// surrounded is left to
/// `borg_flow_kill_corridor`, which already counts a breeder next to the
/// Borg as a reason to move to a corridor.
pub(crate) fn breeder_hunt(st: &BorgState) -> bool {
    // borg-reborn-rs (#556): with caution_breeder_stoppable, the Borg hunts
    // while the breeding can be stopped, at any count and level.
    if let Some(stop) = breeders_stoppable(st) {
        return stop;
    }
    breeder_hunt_with(st, p(Param::caution_breeder_fight), p(Param::caution_breeder_hunt_max_count))
}

/// `breeder_hunt` with its parameters given.
fn breeder_hunt_with(st: &BorgState, fight: i32, max_count: i32) -> bool {
    fight != 0
        && st.borg.tr(BI_CDEPTH) != 0
        && st.borg.tr(BI_CLEVEL) < 10
        && st.borg.mon.breeders > 0
        && i32::from(st.borg.mon.breeders) <= max_count
}

/// borg-reborn-rs (#558): the hunt applies and the Borg is engaging the
/// breeders: not ignoring them (`borg_check_breeders`), not fleeing or
/// leaving the level, and no scary monster on it (`borg_flow_kill` then
/// walks to no fight). Read only by #558's own switches, so the hunt of
/// #503 keeps its keys with them off.
pub(crate) fn breeder_engaged(st: &BorgState) -> bool {
    breeder_hunt(st)
        && engaged_with(
            st.borg.goal.ignoring,
            st.borg.goal.fleeing || st.borg.goal.fleeing_to_town || st.borg.goal.leaving,
            st.borg.mon.scary,
        )
}

/// borg-reborn-rs (#1770): the Borg hunts the breeders it sees before it
/// picks up an item (`caution_breeder_hunt_before_take`). C's think tries
/// "a really close object" (5 steps) before "a really close monster" (20),
/// so a breeder asleep two grids away was left alone for the walk to an
/// item until it woke (Elf Priest 161940965, DL1, turn 51,644). The hunt
/// applies as for `breeder_engaged`: not ignoring, fleeing or leaving, no
/// scary monster, and the colony still stoppable.
pub(crate) fn breeder_hunt_before_take(st: &BorgState) -> bool {
    p(Param::caution_breeder_hunt_before_take) != 0 && breeder_engaged(st)
}

/// `breeder_engaged`, except that a leave set by #644's rule
/// (`own_leave`) does not count (review of #656).
pub(crate) fn breeder_engaged_but_own_leave(st: &BorgState, own_leave: bool) -> bool {
    breeder_hunt(st)
        && engaged_ignoring_own_leave(
            st.borg.goal.ignoring,
            st.borg.goal.fleeing || st.borg.goal.fleeing_to_town,
            st.borg.goal.leaving,
            st.borg.mon.scary,
            own_leave,
        )
}

/// `engaged_with` with the leave split out: `own_leave` = the leave is #644's.
pub(crate) fn engaged_ignoring_own_leave(ignoring: bool, fleeing: bool, leaving: bool, scary: bool, own_leave: bool) -> bool {
    engaged_with(ignoring, fleeing || (leaving && !own_leave), scary)
}

fn engaged_with(ignoring: bool, fleeing: bool, scary: bool) -> bool {
    !ignoring && !fleeing && !scary
}

/// borg-reborn-rs (#504): Warriors, Paladins, Rogues and Blackguards.
fn melee_class(st: &BorgState) -> bool {
    matches!(st.borg.tr(BI_CLASS), 0 | 5 | 6 | 8)
}

/// borg-reborn-rs (#504): cornered. In the dungeon, with no Phase Door,
/// teleport, Teleport Level or escape in the pack or spells (unlike #503's
/// easy escapes, Word of Recall does not count: it takes 15-35 turns, too
/// slow for a fight already lost), a known monster within
/// `caution_cornered_radius` grids, and danger here at or above
/// `caution_cornered_danger_tenths` / 10 of the current HP.
pub(crate) fn fight_cornered(st: &BorgState, pos_danger: i32) -> bool {
    fight_cornered_with(
        st,
        pos_danger,
        p(Param::caution_cornered),
        p(Param::caution_cornered_danger_tenths),
        nearest_kill(st),
        p(Param::caution_cornered_radius),
    )
}

/// `fight_cornered` with its parameters and the nearest known monster's
/// distance (-1: none) given.
fn fight_cornered_with(st: &BorgState, pos_danger: i32, on: i32, tenths: i32, nearest: i32, radius: i32) -> bool {
    on != 0
        && st.borg.tr(BI_CDEPTH) != 0
        && i64::from(pos_danger) * 10 >= i64::from(st.borg.tr(BI_CURHP)) * i64::from(tenths)
        && nearest != -1
        && nearest <= radius
        && st.borg.tr(BI_APHASE) <= 0
        && st.borg.tr(BI_ATELEPORT) <= 0
        && st.borg.tr(BI_ATELEPORTLVL) <= 0
        && st.borg.tr(BI_AESCAPE) <= 0
}

/// The distance to the nearest known monster that can move, -1 when none is
/// known. A monster that never moves (a mold) does not corner the Borg: one
/// step away leaves it.
fn nearest_kill(st: &BorgState) -> i32 {
    let mut best = -1;
    for i in 1..st.kills.nxt.max(0) as usize {
        let kill = &st.kills.kills[i];
        if kill.r_idx == 0 || engine::r_max() == 0 || kill.r_idx as i32 >= engine::r_max() as i32 - 1 {
            continue;
        }
        if engine::race_flag_has(usize::from(kill.r_idx), RF_NEVER_MOVE) {
            continue;
        }
        let d = engine::distance(st.borg.c, kill.pos);
        if best == -1 || d < best {
            best = d;
        }
    }
    best
}

/// borg-reborn-rs (#504, owner): standing against breeders (`breeder_stand`:
/// no easy escape) and the fight seems hard, danger here at or above
/// `caution_breeder_boost_danger_tenths` / 10 of the current HP: the same
/// boosts as cornered (Heroism, Berserk Strength, Blessing, Speed), which
/// `borg_defend`'s danger windows otherwise never use there (0 = off).
///
/// borg-reborn-rs (#1009, review of #1012): with
/// `caution_breeder_boost_damage_only`, the danger without its fear prices,
/// at `pos_danger`'s horizon, computed only when the boost is otherwise due
/// (on, standing). It can only fall: without the breeder bonus one white worm
/// mass is danger 2, not 32, and the boost (danger ≥ HP x tenths / 10) stays
/// off. Hence a switch of its own, apart from the stand pause's.
fn breeder_fight_hard(st: &mut BorgState, pos_danger: i32) -> bool {
    let tenths = p(Param::caution_breeder_boost_danger_tenths);
    if tenths <= 0 || !breeder_stand(st) {
        return false;
    }
    let danger = pick_danger(
        st,
        p(Param::caution_breeder_boost_damage_only) != 0,
        |_| pos_danger,
        |st| crate::borg_danger::borg_danger_damage_only(st, st.borg.c.y, st.borg.c.x, p(Param::caution_danger_horizon), true, false),
    );
    breeder_fight_hard_with(st, danger, tenths)
}

/// borg-reborn-rs (#1009): the danger a breeder test reads: `full` (with
/// its fear prices) or, with `damage_only` on, `without` (#878's
/// `borg_danger_damage_only`). Only the one read is computed.
fn pick_danger<S>(st: &mut S, damage_only: bool, full: impl FnOnce(&mut S) -> i32, without: impl FnOnce(&mut S) -> i32) -> i32 {
    if damage_only { without(st) } else { full(st) }
}

/// The danger half of `breeder_fight_hard`, with its parameter given.
fn breeder_fight_hard_with(st: &BorgState, pos_danger: i32, tenths: i32) -> bool {
    tenths > 0 && pos_danger > 0 && i64::from(pos_danger) * 10 >= i64::from(st.borg.tr(BI_CURHP)) * i64::from(tenths)
}

/// An adjacent known monster that is "big": unique, or above the Borg's
/// level by more than `caution_cornered_big_level_margin`, and not immune to
/// confusion (`RF_NO_CONF`).
fn big_monster_adjacent(st: &BorgState) -> bool {
    let margin = p(Param::caution_cornered_big_level_margin);
    (1..st.kills.nxt.max(0) as usize).any(|i| {
        let kill = &st.kills.kills[i];
        kill.r_idx != 0
            && engine::r_max() != 0
            && (kill.r_idx as i32) < engine::r_max() as i32 - 1
            && engine::distance(st.borg.c, kill.pos) == 1
            && !engine::race_flag_has(usize::from(kill.r_idx), RF_NO_CONF)
            && (engine::race_flag_has(usize::from(kill.r_idx), RF_UNIQUE)
                || i32::from(kill.level) > st.borg.tr(BI_CLEVEL) + margin)
    })
}

/// borg-reborn-rs (#913): the summed danger here of the awake known monsters
/// within `radius` that are faster than the Borg by `margin` (a haste forecast, observed FAST
/// counted, `forecast_monster_speed`; no SLOW term, mon-move.c:1928-1938), and how many.
fn faster_danger_near(st: &mut BorgState, radius: i32, margin: i32) -> (i32, i32) {
    let own = engine::player_combat_speed();
    let (y, x) = (st.borg.c.y, st.borg.c.x);
    let (mut danger, mut count) = (0i32, 0i32);
    for i in 1..st.kills.nxt.max(0) as usize {
        let kill = st.kills.kills[i];
        if kill.r_idx == 0 || !kill.awake || engine::distance(st.borg.c, kill.pos) > radius {
            continue;
        }
        if forecast_monster_speed(&kill) - own < margin.max(1) {
            continue;
        }
        danger = danger.saturating_add(
            crate::borg_danger::borg_danger_one_kill(st, y, x, 1, i as i32, true, false).max(0),
        );
        count += 1;
    }
    (danger, count)
}

/// borg-reborn-rs (#913): Speed is wanted when the danger of the faster
/// monsters near reaches `percent` of the current HP (0 = off).
fn emergency_speed_wanted(percent: i32, fast: bool, depth: i32, danger: i32, hp: i32) -> bool {
    percent > 0 && !fast && depth > 0 && i64::from(danger) * 100 >= i64::from(hp.max(1)) * i64::from(percent)
}

/// borg-reborn-rs (#913): drink a Potion of Speed (+10 speed, 20+2d10 turns,
/// object.txt:3429-3439, player-calcs.c:2176-2177) or cast Haste Self when
/// faster monsters near are a large share of the HP (seed 2008390085: three
/// cave spiders, hasted to +20, killed a rogue carrying three potions).
fn emergency_speed(st: &mut BorgState) -> bool {
    let percent = p(Param::caution_emergency_speed_danger_percent);
    if percent == 0 || st.borg.temp.fast || st.borg.tr(BI_CDEPTH) == 0 {
        return false;
    }
    let (danger, count) = faster_danger_near(
        st,
        p(Param::caution_emergency_speed_radius),
        p(Param::caution_emergency_speed_margin),
    );
    let hp = st.borg.tr(BI_CURHP);
    if count == 0 || !emergency_speed_wanted(percent, false, 1, danger, hp) {
        return false;
    }
    let fail = p(Param::caution_cornered_spell_fail);
    if borg_spell_fail(st, HASTE_SELF, fail) || borg_quaff_potion(st, st.item_val.sv_potion_speed) {
        borg_note(st, &format!("# Emergency Speed: {count} faster monsters near, danger {danger} at HP {hp} (#913)"));
        return true;
    }
    false
}

#[cfg(test)]
mod emergency_speed_tests {
    #[test]
    fn speed_when_the_faster_monsters_reach_the_share_of_hp() {
        let w = super::emergency_speed_wanted;
        assert!(!w(0, false, 2, 1000, 10), "0 is off");
        assert!(w(50, false, 2, 20, 39), "20 of 39 is over half");
        assert!(!w(50, false, 2, 19, 39));
        assert!(!w(50, true, 2, 1000, 10), "already fast");
        assert!(!w(50, false, 0, 1000, 10), "town");
        assert!(w(50, false, 2, 1, 0), "HP 0 counts as 1");
    }
}

/// borg-reborn-rs (#504): a cornered boost.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Boost {
    FearCure,
    Speed,
    Heroism,
    Berserk,
    Blessing,
    MonsterConfusion,
}

/// The boosts to try, in order, from what is active now: a fear cure when
/// afraid, Speed, Heroism, Berserk Strength, Blessing, then Monster
/// Confusion against an adjacent big monster. Each only while it is not
/// active.
fn boost_order(afraid: bool, fast: bool, hero: bool, berserk: bool, bless: bool, confusing: bool, big: bool) -> Vec<Boost> {
    let mut out = Vec::new();
    if afraid {
        out.push(Boost::FearCure);
    }
    if !fast {
        out.push(Boost::Speed);
    }
    if !hero {
        out.push(Boost::Heroism);
    }
    if !berserk {
        out.push(Boost::Berserk);
    }
    if !bless {
        out.push(Boost::Blessing);
    }
    if !confusing && big {
        out.push(Boost::MonsterConfusion);
    }
    out
}

/// borg-reborn-rs (#504): the cornered boosts (`boost_order`), the first one
/// carried or castable. Their usual danger windows (`borg_defend`'s "some
/// danger but not much") do not apply: the Borg is losing and cannot leave.
/// Spells (Haste Self, Heroism, Berserk Strength, Bless) are cast only at or
/// below `caution_cornered_spell_fail` percent failure,
/// so a failing cast is not retried turn after turn under fire.
pub(crate) fn cornered_boost(st: &mut BorgState, why: &str) -> bool {
    // borg-reborn-rs (#719, owner): "if I am cornered I should throw missile
    // and then boost myself".
    if throw_first(st, why) {
        return true;
    }
    let v = st.item_val;
    let fail = p(Param::caution_cornered_spell_fail);
    // borg-reborn-rs (#883): the Heroism spell sets HERO only from
    // `borg_heroism_level` (Priest 20, Paladin 15: its duration is
    // `PLAYER_LEVEL - 19 (14)` + d of the same, class.txt:767-777,
    // 1293-1303). Below it the cast heals 10 HP and cures fear, so HERO
    // never appears and every think cast it again, at full HP, until the
    // mana was gone. Below that level the spell is a fear cure, not a boost.
    let hero_spell = heroism_spell_boosts_now(st);
    let order = boost_order(
        st.borg.tr(BI_ISAFRAID) != 0 && st.borg.tr(BI_CRSFEAR) == 0,
        st.borg.temp.fast,
        st.borg.temp.hero,
        st.borg.temp.berserk,
        st.borg.temp.bless,
        engine::player_timed(TMD_ATT_CONF) != 0,
        big_monster_adjacent(st),
    );
    for boost in order {
        let (done, what) = match boost {
            Boost::FearCure => (
                borg_quaff_potion(st, v.sv_potion_boldness)
                    || borg_eat(st, TV_MUSHROOM as i32, v.sv_mush_cure_mind)
                    || borg_quaff_potion(st, v.sv_potion_heroism)
                    || borg_quaff_potion(st, v.sv_potion_berserk)
                    // #883: the spell cures fear at any level (CURE:AFRAID).
                    || borg_spell_fail(st, HEROISM, fail),
                "curing fear",
            ),
            Boost::Speed => (
                borg_spell_fail(st, HASTE_SELF, fail) || borg_quaff_potion(st, v.sv_potion_speed),
                "Speed",
            ),
            Boost::Heroism => (
                (hero_spell && borg_spell_fail(st, HEROISM, fail)) || borg_quaff_potion(st, v.sv_potion_heroism),
                "Heroism",
            ),
            Boost::Berserk => (
                borg_spell_fail(st, BERSERK_STRENGTH, fail) || borg_quaff_potion(st, v.sv_potion_berserk),
                "Berserk Strength",
            ),
            Boost::Blessing => (
                borg_spell_fail(st, BLESS, fail)
                    || borg_read_scroll(st, v.sv_scroll_holy_chant)
                    || borg_read_scroll(st, v.sv_scroll_blessing),
                "Blessing",
            ),
            Boost::MonsterConfusion => (borg_read_scroll(st, v.sv_scroll_monster_confusion), "Monster Confusion"),
        };
        if done {
            borg_note(st, &format!("# {why}: {what}"));
            return true;
        }
    }
    false
}

/// borg-reborn-rs (#883): whether the Heroism spell sets HERO at this
/// character level (`hero_level`: `borg_heroism_level`) for long enough
/// to be seen. Duration `B+dS` with `B = S = PLAYER_LEVEL - (hero_level -
/// 1)` (class.txt:767-777, 1293-1303): none below `hero_level`, at least
/// `B + 1` world ticks from it (2 at `hero_level`).
///
/// Review of #1584: the world (and every timed effect) ticks once every 10
/// game turns (game-world.c:1079-1080) and the player gains
/// `extract_energy[speed]` energy a game turn (game-world.c:1092, :136-139)
/// against `move_energy` 100 an action (constants.txt:125). Slowed to speed
/// 100 (5 a turn), two ticks pass between actions, so a 2-tick HERO is gone
/// before the next think and the cast would be made again and again. The
/// spell counts only when its shortest duration outlasts the ticks to the
/// next action. `energy` is the energy gained a game turn.
pub(crate) fn heroism_spell_boosts(clevel: i32, hero_level: i32, energy: i32) -> bool {
    const MOVE_ENERGY: i32 = 100;
    if clevel < hero_level {
        return false;
    }
    let shortest = clevel - hero_level + 2;
    let game_turns = (MOVE_ENERGY + energy.max(1) - 1) / energy.max(1);
    let ticks = (game_turns + 9) / 10;
    shortest > ticks
}

/// `heroism_spell_boosts` for the Borg now: its class, level and speed.
pub(crate) fn heroism_spell_boosts_now(st: &BorgState) -> bool {
    let speed = engine::player_combat_speed().clamp(0, 199) as usize;
    heroism_spell_boosts(st.borg.tr(BI_CLEVEL), borg_heroism_level(st), i32::from(engine::extract_energy(speed)))
}

/// borg-reborn-rs (#719, owner): with `caution_cornered_throw_first`, a
/// boost waits while no monster is adjacent yet and an attack from range
/// would do damage (`borg_attack_estimate`: throws, shots, attack spells,
/// wands; with nothing adjacent no melee blow is possible). The Borg attacks
/// instead, and buffs once a monster is next to it or nothing reaches. Mode 1
/// is the "Cornered" boost only; mode 2 also the hard breeder fight's (the
/// Phase Door rule's boost is reached only after its own attack found nothing,
/// so mode 2 changes nothing there).
fn throw_first(st: &mut BorgState, why: &str) -> bool {
    let mode = p(Param::caution_cornered_throw_first);
    if mode == 0 {
        return false;
    }
    let adjacent = (1..st.kills.nxt.max(0) as usize)
        .any(|i| st.kills.kills[i].r_idx != 0 && engine::distance(st.borg.c, st.kills.kills[i].pos) <= 1);
    // The dry run draws the Borg's random numbers and may clear the waiting
    // flag: both are restored, so a check that does not act changes nothing
    // (as the breeder estimate does).
    if !throw_first_applies(mode, why == "Cornered", adjacent, || {
        let (quick, value) = engine::rand_state();
        let waiting = st.borg.goal.waiting;
        let damage = crate::borg_fight_attack::borg_attack_estimate(st).unwrap_or(0);
        engine::set_rand_state(quick, value);
        st.borg.goal.waiting = waiting;
        damage
    }) {
        return false;
    }
    if crate::borg_fight_attack::borg_attack(st, false) {
        borg_note(st, &format!("# {why}: attacking at range before the boost (#719)"));
        return true;
    }
    false
}

/// The test of `throw_first`: on for this caller, nothing adjacent, and a
/// ranged attack that does damage (asked last: the estimate runs a dry run).
fn throw_first_applies(mode: i32, cornered_caller: bool, adjacent: bool, ranged_damage: impl FnOnce() -> i32) -> bool {
    (mode >= 2 || (mode == 1 && cornered_caller)) && !adjacent && ranged_damage() > 0
}

/// borg-reborn-rs (#483): while rising to town (a trip or town return),
/// hold a descent that is not a desperate escape. With connected stairs a
/// Borg that arrives on a down staircase and takes it because the level is
/// "scary" (or because no up staircase is known) lands on an up staircase,
/// climbs back onto another down staircase and repeats: it never reaches
/// town. Held, it explores for an up staircase instead. Real danger here
/// (`caution_rising_descend_danger_tenths` of avoidance) or more than
/// `caution_rising_explore_ticks` Borg ticks on the level (one per think,
/// `borg_think`; restarted on each new level) lets the descent through.
pub(crate) fn rising_holds_descent(st: &BorgState, pos_danger: i32) -> bool {
    rising_holds_descent_with(st, pos_danger, p(Param::caution_rising_explore_ticks))
}

/// `rising_holds_descent` with the exploration budget given (#1357: the
/// compiled default is 0, so the tests name the budget they exercise).
fn rising_holds_descent_with(st: &BorgState, pos_danger: i32, budget: i32) -> bool {
    rising_descent_window_with(st, budget)
        && pos_danger <= i32::from(st.borg.avoidance) * p(Param::caution_rising_descend_danger_tenths) / 10
}

fn rising_descent_window(st: &BorgState) -> bool {
    rising_descent_window_with(st, p(Param::caution_rising_explore_ticks))
}

fn rising_descent_window_with(st: &BorgState, budget: i32) -> bool {
    st.rising_to_town()
        && st.borg.tr(BI_CDEPTH) > 0
        && budget > 0
        && borg_timer(st, st.borg.time.level) < budget
}

/// #1159: a stair walk that intends to depart should apply the rising
/// hold at the destination, where caution will decide whether to use it.
pub(crate) fn rising_checks_stair_targets(st: &BorgState) -> bool {
    let return_only = st.borg.goal.less && !st.borg.goal.leaving
        && !st.borg.goal.fleeing && !st.borg.status.desperate;
    p(Param::caution_rising_skip_held_stairs) != 0 && rising_descent_window(st) && !return_only
}

pub(crate) fn rising_holds_stair_target(st: &mut BorgState, y: i32, x: i32) -> bool {
    if !rising_checks_stair_targets(st) {
        return false;
    }
    let danger = borg_danger(st, y, x, p(Param::caution_danger_horizon), true, false);
    rising_holds_descent(st, danger)
}

/// borg-reborn-rs (#750): whether a stair flow for `why` skips the danger
/// limit (`caution_stairs_flight_ignore_danger`): a flight (`GOAL_FLEE`), or
/// any stair flow of `GOAL_BORE` while fleeing or leaving: the bored walk up
/// (`borg_think_dungeon_util.rs:1047`), the bored walks down (`:1087`,
/// `:1122`, `:1160`) and the powerdive (`borg_think_dungeon.rs:1264`).
pub(crate) fn stairs_flight_ignores_danger(why: i32, fleeing_or_leaving: bool) -> bool {
    p(Param::caution_stairs_flight_ignore_danger) != 0 && flight_goal(why, fleeing_or_leaving)
}

/// `fleeing_or_leaving`: `goal.fleeing || goal.leaving` (the caller's).
pub(crate) fn flight_goal(why: i32, fleeing_or_leaving: bool) -> bool {
    why == GOAL_FLEE || (why == GOAL_BORE && fleeing_or_leaving)
}

/// borg-reborn-rs (#751): `caution_stairs_clean_path`, the mode of the path
/// test (read here, as the registry asks of a caution parameter): at 2 a
/// monster blocks the path to the stairs only when it stands on it; at 3
/// also when it is next to it and ahead of the Borg.
pub(crate) fn stairs_clean_path_mode() -> i32 {
    p(Param::caution_stairs_clean_path)
}

/// #907: compare current monster speed when the opt-in veto is active.
fn desperate_neighbour_faster(kill: &crate::borg_flow_kill::BorgKill, player_speed: i32, current_speed: bool) -> bool {
    let speed = if current_speed { current_monster_speed(kill) } else { i32::from(kill.speed) };
    speed > player_speed
}

#[cfg(test)]
#[test]
fn hasted_soldier_can_veto_the_desperate_stair_walk() {
    let mut soldier = crate::borg_flow_kill::BorgKill::default();
    soldier.speed = 109;
    soldier.observed_fast = true;
    assert!(!desperate_neighbour_faster(&soldier, 110, false));
    assert!(desperate_neighbour_faster(&soldier, 110, true));
    assert!(!desperate_neighbour_faster(&soldier, 119, true));
    soldier.observed_slow_level = 5;
    assert!(!desperate_neighbour_faster(&soldier, 110, true));
    assert!(desperate_neighbour_faster(&soldier, 100, true));
    soldier.observed_slow_level = 0;
    assert!(danger_share_reaches(41, 23, 50));
    assert!(!danger_share_reaches(11, 23, 50));
    soldier.observed_fast = false;
    assert!(!desperate_neighbour_faster(&soldier, 110, true));
}

/// borg-reborn-rs (#747, owner case 432972050: a fruit bat next to the Borg
/// cancelled its walk to stairs 6 steps away). With
/// `caution_desperate_fast_danger_percent` above 0, a faster adjacent
/// monster stops the desperate walk only when its danger is at least that
/// percent of the HP; 0 = C (any faster monster).
fn fast_neighbour_counts(st: &mut BorgState, kill: usize) -> bool {
    let percent = p(Param::caution_desperate_fast_danger_percent);
    if percent <= 0 {
        return true;
    }
    let (y, x) = (st.borg.c.y, st.borg.c.x);
    let danger = crate::borg_danger::borg_danger_one_kill(st, y, x, 1, kill as i32, true, false);
    danger_share_reaches(danger, st.borg.tr(BI_CURHP), percent)
}

fn danger_share_reaches(danger: i32, hp: i32, percent: i32) -> bool {
    i64::from(danger) * 100 >= i64::from(hp.max(1)) * i64::from(percent)
}

/// #908: in a corridor a pursuer spends one action following each step.
/// Charge the selected route for its excess contact actions.
pub(crate) struct DesperateWalkBudget {
    per_step: f64,
    percent: i32,
    refused: bool,
}

impl DesperateWalkBudget {
    fn for_contact(st: &BorgState) -> Option<Self> {
        let percent = p(Param::caution_desperate_walk_cost_percent);
        if percent == 0 {
            return None;
        }

        let energy = |speed: i32| f64::from(engine::extract_energy(speed.clamp(0, 199) as usize)).max(1.0);
        let player_energy = energy(engine::player_combat_speed());
        let mut per_step = 0.0;
        for i in 1..st.kills.nxt.max(0) as usize {
            let kill = &st.kills.kills[i];
            if kill.r_idx == 0 || !kill.awake || engine::distance(st.borg.c, kill.pos) != 1
                || engine::race_flag_has(usize::from(kill.r_idx), RF_NEVER_MOVE)
            {
                continue;
            }
            let current_actions = energy(current_monster_speed(kill)) / player_energy;
            if current_actions > 1.0 {
                // Undo the action-rate multiplier used by the fight forecast,
                // then price pursuit using the current net speed.
                let forecast_actions = energy(forecast_monster_speed(kill)) / player_energy;
                per_step += pursuit_damage(fight_incoming(st, i).hp_per_turn, forecast_actions, current_actions);
            }
        }
        (per_step > 0.0).then_some(Self { per_step, percent, refused: false })
    }

    pub(crate) fn refuses(&mut self, st: &mut BorgState, steps: usize) -> bool {
        let hp = st.borg.tr(BI_CURHP);
        if !desperate_walk_over_budget(steps, self.per_step, hp, self.percent) {
            return false;
        }
        let Self { per_step, percent, .. } = *self;
        let cost = steps as f64 * per_step;
        borg_note(st, &format!("# Desperate walk refused: {steps} route steps x {per_step:.2} HP/step = {cost:.1} >= {percent}% of HP {hp} (#908)"));
        self.refused = true;
        true
    }
}

fn pursuit_damage(incoming_per_player_turn: f64, forecast_actions: f64, current_actions: f64) -> f64 {
    incoming_per_player_turn / forecast_actions * (current_actions - 1.0).max(0.0)
}

fn desperate_walk_over_budget(steps: usize, per_step: f64, hp: i32, percent: i32) -> bool {
    steps as f64 * per_step * 100.0 >= f64::from(hp.max(1)) * f64::from(percent)
}

#[cfg(test)]
#[test]
fn hasted_pursuer_makes_the_rogues_stair_walk_unaffordable() {
    let per_step = pursuit_damage(9.5, 1.9, 1.9);
    assert!((per_step - 4.5).abs() < 1e-9);
    assert!(desperate_walk_over_budget(13, per_step, 23, 100));
    assert!(!desperate_walk_over_budget(3, per_step, 23, 100));
    assert_eq!(pursuit_damage(9.5, 1.9, 0.9), 0.0);
    assert_eq!(pursuit_damage(9.5, 1.9, 1.0), 0.0);
    assert!((pursuit_damage(9.5, 1.9, 1.3) - 1.5).abs() < 1e-9);
}

#[cfg(feature = "test-stair-handoff")]
pub(crate) fn run_desperate_walk_budget_regression(st: &mut BorgState, case: &str) -> ! {
    use crate::borg_flow_kill::BorgKill;
    use crate::borg_flow_stairs::UpSearchDeparture;
    use crate::borg_headers::borg_trait_h::BI_ARMOR;
    use crate::headers::list_terrain_h::{FEAT_FLOOR, FEAT_GRANITE};

    assert!(engine::option_set(c"birth_force_descend", false));
    crate::borg_cave::borg_init_cave(st);
    st.borg.c = loc { x: 40, y: 20 };
    st.borg.avoidance = 23;
    st.borg.mon.scary = true;
    st.borg.stair_less = true;
    st.borg.goal.fleeing = true;
    for (index, value) in [
        (BI_CLEVEL, 4), (BI_CURHP, 23), (BI_MAXHP, 35),
        (BI_SPEED, 110), (BI_LIGHT, 1), (BI_ARMOR, 28),
    ] {
        st.borg.trait_[index as usize] = value;
    }
    assert_eq!(engine::player_combat_speed(), 110);
    for y in 15..=24 {
        for x in 25..=44 {
            st.cave.grid_mut(x, y).feat = if y == 20 && (27..=41).contains(&x) {
                FEAT_FLOOR as u8
            } else {
                FEAT_GRANITE as u8
            };
        }
    }
    for (i, (x, y)) in [(40, 17), (27, 20)].into_iter().enumerate() {
        st.stairs.less.x[i] = x;
        st.stairs.less.y[i] = y;
        st.cave.grid_mut(x, y).feat = FEAT_LESS as u8;
    }
    st.stairs.less.num = 2;
    st.stairs.more.num = 1;
    st.stairs.more.x[0] = 40;
    st.stairs.more.y[0] = 22;
    st.cave.grid_mut(40, 22).feat = FEAT_MORE as u8;
    st.stairs.up_search_departure = Some(UpSearchDeparture {
        stair: loc { x: 40, y: 22 },
        next: st.borg.c,
        turn: st.borg.time.now.wrapping_sub(1),
        level_started: st.borg.time.level,
        expected_danger: 41,
        known: true,
    });

    let soldier = (1..engine::r_max())
        .find(|&i| engine::race_name(i) == b"soldier")
        .expect("soldier race");
    st.kills.cnt = 1;
    st.kills.nxt = 2;
    st.kills.kills[1] = BorgKill {
        r_idx: soldier as u16,
        pos: loc { x: 41, y: 20 },
        awake: true,
        speed: 109,
        observed_fast: true,
        observed_slow_level: if case == "pursuit-budget-slowed" { 5 } else { 0 },
        ..BorgKill::default()
    };
    st.cave.grid_mut(41, 20).kill = 1;
    st.danger = Default::default();

    // Check that the existing handoff could take the same route on its own.
    let walked = if case == "pursuit-budget-handoff" {
        crate::borg_flow_stairs::resume_known_up_stair_flight(st, 41)
    } else {
        desperate_for_stairs(st, 41)
    };
    if case == "pursuit-budget" {
        assert!(!walked, "the selected 13-step route was over budget, including the #871 handoff");
        assert!(st.io.queued_keys().is_empty(), "caution can take the turn");
    } else {
        assert!(walked, "the 13-step corridor route was available");
        assert_eq!(st.io.queued_keys(), [u32::from(b'4')]);
    }
    println!("emergency stair handoff passed: {case}");
    std::process::exit(0);
}

/// borg-reborn-rs (#1558, review of #1569): a Potion of Healing may be drunk
/// in Healing Level 6: only with `item_use_consumables_first`, not while the
/// heal pots are kept for the end game (`conserve`), and only past the
/// potion's own loss gate (Level 7's).
fn level6_potion_eligible(first: bool, conserve: bool, pct_down: i32, potion_min_loss: i32) -> bool {
    first && !conserve && pct_down > potion_min_loss
}

/// borg-reborn-rs (#1558, re-review of #1569): the eligible potion is drunk
/// before the Staff of Healing only when the staff would fire itself
/// (`device_would_fire`): the preference applies when both are usable.
/// Without a ready staff the chain goes on as written (the Healing spell, the
/// Emergency mushroom) and Level 7 drinks the potion later.
fn level6_potion_before_staff(eligible: bool, staff_ready: bool) -> bool {
    eligible && staff_ready
}

/// borg-reborn-rs (#749): enough HP lost for a Recall buy-time cure: at
/// least `min_percent` of the max HP (0 = C: any loss, even none).
/// The buy-time cure (#749): less than `cure_loss` HP lost (C's rule), or
/// any loss in a horde (#1678), and at least `min_percent` of the max HP.
fn recall_cure_due(lost: i32, max_hp: i32, cure_loss: i32, min_percent: i32, horde: bool) -> bool {
    (lost < cure_loss || horde) && recall_cure_hurt_enough(lost, max_hp, min_percent)
}

fn recall_cure_hurt_enough(lost: i32, max_hp: i32, min_percent: i32) -> bool {
    min_percent <= 0 || i64::from(lost) * 100 >= i64::from(max_hp.max(1)) * i64::from(min_percent)
}

/// Decide which stairs to take when leaving or fleeing (the body of the
/// "Leaving or Fleeing, take stairs" test of `borg_caution`): sets
/// `borg.stair_less` / `borg.stair_more`.
/// borg-reborn-rs (#614, owner): "he can rest on the stairs, and if a mob
/// appears he can climb up/down immediately". With
/// `caution_stairs_leave_on_monster`, a Borg standing on a staircase that
/// still needs to recover (HP or SP below the maximum) takes the stairs as
/// soon as a monster threatens it (danger here at least
/// `caution_stairs_leave_danger_percent` of the HP), instead of fighting or
/// reading an escape. The staircase under the Borg is the way; while rising,
/// a down staircase is held as in `choose_stairs`.
fn leave_stairs_on_monster(st: &mut BorgState, pos_danger: i32) -> Option<bool> {
    let feat = u32::from(st.cave.grid(st.borg.c.x, st.borg.c.y).feat);
    let recovering = st.borg.tr(BI_CURHP) < st.borg.tr(BI_MAXHP) || st.borg.tr(BI_CURSP) < st.borg.tr(BI_MAXSP);
    // Review of #616: a real threat (a share of the HP), not any danger; and
    // never in town, whose down staircase is a dive into DL1.
    let threshold = (st.borg.tr(BI_CURHP) * p(Param::caution_stairs_leave_danger_percent) / 100).max(1);
    let on = p(Param::caution_stairs_leave_on_monster) != 0;
    let up = feat == FEAT_LESS;
    // Review of #616 (N1): while rising, the holds of #483 and #557 keep a
    // descent off, as they do in choose_stairs (asked only when the rule is on).
    let down = on
        && feat == FEAT_MORE
        && p(Param::caution_stairs_leave_down) != 0
        && !rising_holds_descent(st, pos_danger)
        && !rising_holds_flee_descent(st);
    // borg-reborn-rs (#840): a Borg short of kit, on an up staircase, leaves at
    // the first danger of `kit_leave_danger_percent` of its HP.
    let kit = crate::borg_kit::leave_danger_percent(st)
        .is_some_and(|pct| up && pos_danger >= (st.borg.tr(BI_CURHP) * pct / 100).max(1));
    // borg-reborn-rs (#1061): stair_scum leaves by the staircase it stands
    // on at the first threat the fight race (fight_before_flight, before
    // caution) did not take, recovering or not.
    let scum = if kit { None } else { crate::borg_stair_scum::leave_on_threat(st, pos_danger, threshold) };
    if !(kit || scum.is_some() || stairs_leave_when(on, st.borg.tr(BI_CDEPTH), up || down, recovering, pos_danger, threshold)) {
        return None;
    }
    // The staircase under the Borg decides the way: choose_stairs alone may
    // not set it for a Borg that is recovering, not fleeing.
    let up = scum.unwrap_or(up);
    if up {
        st.borg.stair_less = true;
    } else {
        st.borg.stair_more = true;
    }
    let why = if kit { "short of kit" } else if scum.is_some() { "in stair scum" } else { "while recovering" };
    borg_note(st, &format!("# Leaving by the stairs: a monster {why} (danger {pos_danger}, {}).", if up { "up" } else { "down" }));
    // The selection itself (the #1178 review): which staircase the rule
    // chose, so a fresh down selection stays eligible under the switch.
    Some(up)
}

fn stairs_leave_when(on: bool, depth: i32, usable_stairs: bool, recovering: bool, pos_danger: i32, threshold: i32) -> bool {
    on && depth > 0 && usable_stairs && recovering && pos_danger >= threshold
}

fn choose_stairs(st: &mut BorgState, pos_danger: i32) -> bool {
    let force_descend = engine::player_opt(OPT_birth_force_descend);
    if st.borg.ready_morgoth == 0 && st.borg.tr(BI_KING) == 0 && !force_descend {
        st.borg.stair_less = true;
        if st.borg.mon.scary {
            borg_note(st, "# Fleeing and leaving the level. (scaryguy)");
        }
        if pos_danger > i32::from(st.borg.avoidance)
            && st.borg.tr(BI_CLEVEL) <= p(Param::caution_stair_danger_max_level)
            && u32::from(st.cave.grid(st.borg.c.x, st.borg.c.y).feat) == FEAT_LESS
        {
            borg_note(st, "# Leaving level,  Some danger but I'm on a stair.");
        }
    }

    if st.borg.mon.scary && !engine::player_opt(OPT_birth_force_descend) {
        st.borg.stair_less = true;
    }

    // Only go down if fleeing or prepared
    // borg-reborn-rs (#1178, review): the fleeing arm is the selector's
    // explicit emergency down choice; the caller exempts it from the
    // standing-descent gate.
    let mut selected_down = false;
    if st.borg.goal.fleeing {
        st.borg.stair_more = true;
        selected_down = true;
    }

    if crate::borg_prepared::prepared_c_for_decision(st, st.borg.tr(BI_CDEPTH) + 1).is_none() {
        st.borg.stair_more = true;
    }

    // don't go down if we can go up and are hungry
    if st.stairs.less.num != 0
        && (st.borg.tr(BI_LIGHT) == 0
            || st.borg.tr(BI_ISHUNGRY) != 0
            || st.borg.tr(BI_ISWEAK) != 0
            || st.borg.tr(BI_FOOD) < p(Param::caution_stair_min_food))
    {
        st.borg.stair_more = false;
    }

    // If I need to sell crap, then don't go down if I can go up
    if st.stairs.less.num != 0
        && st.borg.tr(BI_CDEPTH) != 0
        && st.borg.tr(BI_CLEVEL) < p(Param::caution_sell_max_level)
        && st.borg.tr(BI_GOLD) < p(Param::caution_sell_max_gold)
        && borg_count_sell(st) >= p(Param::caution_sell_min_count)
    {
        st.borg.stair_more = false;
    }

    // Its ok to go one level deep if evading scary guy
    if st.borg.mon.scary {
        st.borg.stair_more = true;
    }

    // if fleeing town, then dive
    if st.borg.tr(BI_CDEPTH) == 0 {
        st.borg.stair_more = true;
    }

    // borg-reborn-rs (#483): not while rising, unless in real danger.
    if rising_holds_descent(st, pos_danger) {
        let arrival = (st.borg.time.level, st.borg.flight_time);
        if st.borg.stair_more && !recall_restricts(st)
            && st.borg.flight_to_stairs && st.borg.flight_steps == 1
            && st.flow.at_destination(st.borg.c)
            && st.borg.flight_depth == engine::player_depth()
            && borg_timer(st, st.borg.flight_time) == 1
            && u32::from(st.cave.grid(st.borg.c.x, st.borg.c.y).feat) == FEAT_MORE
            && st.stairs.rising_refusal_noted != Some(arrival)
        {
            st.stairs.rising_refusal_noted = Some(arrival);
            borg_note(st, "# Down-stair flight arrival held while rising (#1159)");
        }
        st.borg.stair_more = false;
    }

    // borg-reborn-rs (#557): no descent while rising, unless in real danger.
    if st.borg.stair_more && rising_holds_flee_descent(st) {
        st.borg.stair_more = false;
        selected_down = false;
    }
    selected_down
}

/// borg-reborn-rs (#567): with `caution_recall_rest_monster_turns`, record
/// the game turn whenever an awake monster is known within
/// `caution_recall_rest_monster_distance`. priest-809881907 saw Grip 4 grids
/// away, read its only Word of Recall, forgot Grip a think later (out of
/// view: danger 0) and rested for Recall; Grip came back and bit.
fn watch_for_recall(st: &mut BorgState) {
    if p(Param::caution_recall_rest_monster_turns) == 0 {
        return;
    }
    let range = p(Param::caution_recall_rest_monster_distance);
    if let Some(k) = nearest_mover_seen(st, range) {
        st.borg.recall_watch_turn = engine::game_turn();
        st.borg.recall_watch_depth = engine::player_depth();
        st.borg.recall_watch_kill = k;
    }
    // #615 rule a: the same memory for every rest.
    crate::borg_recover::watch_for_rest(st);
}

/// An awake monster that can move, seen in this update, within `range` of
/// the Borg (`mover_seen_within`; #615 rule a).
/// The kill index of the nearest one, if any (review of #645: a clock set by
/// a monster is cleared when that monster dies, `monster_died`).
pub(crate) fn nearest_mover_seen(st: &BorgState, range: i32) -> Option<i32> {
    let kills = &st.kills.kills[1..st.kills.nxt.max(1) as usize];
    nearest_mover_seen_in(kills, st.borg.c, range, |r| engine::race_flag_has(usize::from(r), RF_NEVER_MOVE))
        .map(|i| i as i32 + 1)
}

/// borg-reborn-rs (#567, review of #645): the monster that set a watch
/// clock died, so the clock no longer stands for a monster that may come
/// back; clear it. A monster forgotten out of view (not dead) keeps the
/// clock: that is #567's case (Grip came back).
pub(crate) fn monster_died(st: &mut BorgState, k: i32) {
    if st.borg.recall_watch_kill == k {
        st.borg.recall_watch_turn = 0;
        st.borg.recall_watch_kill = 0;
    }
    if st.borg.rest_watch_kill == k {
        st.borg.rest_watch_turn = 0;
        st.borg.rest_watch_kill = 0;
    }
}

/// An awake monster that can move, seen in this update (`kill.seen`; review
/// of #640: a record keeps its last position for up to 2,000 ticks after the
/// monster is lost, and refreshed the watch every think), within `range`
/// (the engine's distance) of `c`. A monster that never moves (a floating
/// eye, a mold) cannot come back.
#[cfg(test)]
fn mover_seen_within(kills: &[crate::borg_flow_kill::BorgKill], c: loc, range: i32, never_moves: impl Fn(u16) -> bool) -> bool {
    nearest_mover_seen_in(kills, c, range, never_moves).is_some()
}

/// The position in `kills` of the nearest such monster.
fn nearest_mover_seen_in(
    kills: &[crate::borg_flow_kill::BorgKill],
    c: loc,
    range: i32,
    never_moves: impl Fn(u16) -> bool,
) -> Option<usize> {
    kills
        .iter()
        .enumerate()
        .filter(|(_, kill)| {
            kill.r_idx != 0 && kill.seen && kill.awake && engine::distance(c, kill.pos) <= range && !never_moves(kill.r_idx)
        })
        .min_by_key(|(_, kill)| engine::distance(c, kill.pos))
        .map(|(i, _)| i)
}

/// Poisoned or cut: the hit points go every turn, so no long Recall rest
/// (carry 0151's guard; review of #1781).
pub(crate) fn recall_afflicted(st: &BorgState) -> bool {
    st.borg.tr(BI_ISPOISONED) != 0 || st.borg.tr(BI_ISCUT) != 0
}

/// The configurable no-explore wait rests only when it is safe and the Borg
/// is neither poisoned nor cut (review of #1781, P3); otherwise it stays
/// still one turn.
fn recall_wait_rests(safe: bool, afflicted: bool) -> bool {
    safe && !afflicted
}

/// Review of #1781 (P2, re-review), on carry 0151's guard (poison and cuts
/// cost hit points every turn, so the Recall rest is not taken): the other
/// multi-turn Recall waits (the light emergency's and the late dungeon one)
/// are, while poisoned or cut, a survival-only decision with no ordinary
/// movement or stair navigation: a carried poison cure
/// (`borg_poison::cure_carried`), then a heal (`borg_heal`), then #567's hold
/// (which keeps its watch), else one turn of staying still (`,`). The one
/// movement it may make is `borg_heal`'s own emergency escape: when blind and
/// no heal outlasts the next round (`blind_heal_rounds`), `blind_heal` uses a
/// Staff of Teleportation or a teleport activation. That is a survival
/// action and is kept. The #567 watch is refreshed first, so a monster seen on
/// a cure turn is still recorded. The light emergency's wait runs before
/// `borg_caution` on every think and its caller (`borg_lightless`) would
/// otherwise navigate on a false return, so it makes this decision itself
/// rather than hand the turn over. False when neither poisoned nor cut.
pub(crate) fn recall_wait_afflicted(st: &mut BorgState) -> bool {
    if !recall_afflicted(st) {
        return false;
    }
    // Review of #1781 (re-review of #1783): record a monster in view first, so
    // a cure or heal turn does not lose #567's watch; the hold itself still
    // comes after the cure and the heal.
    watch_for_recall(st);
    if crate::borg_poison::cure_carried(st) {
        return true;
    }
    let (y, x) = (st.borg.c.y, st.borg.c.x);
    let danger = borg_danger(st, y, x, 1, true, false);
    if borg_heal(st, danger) {
        return true;
    }
    if recall_rest_held(st) {
        return true;
    }
    borg_note(st, "# Waiting for Recall, poisoned or bleeding: one turn.");
    borg_keypress(st, key(b','));
    st.borg.in_shop = false;
    true
}

/// borg-reborn-rs (#567): instead of a long rest for Recall, stay still one
/// turn (`,`, the engine's "stay still"; a rest count of 1 would repeat the
/// last count) while an awake monster was near within the last
/// `caution_recall_rest_monster_turns` game turns on this level. Each think
/// then sees a monster that comes back before it bites.
pub(crate) fn recall_rest_held(st: &mut BorgState) -> bool {
    // Re-review of #640 (N2): the light path's wait runs before borg_caution,
    // so refresh the watch here too.
    watch_for_recall(st);
    let turns = p(Param::caution_recall_rest_monster_turns);
    let ago = engine::game_turn() - st.borg.recall_watch_turn;
    let here = st.borg.recall_watch_depth == engine::player_depth();
    if !recall_watch_holds(turns, st.borg.recall_watch_turn, ago, here) {
        return false;
    }
    borg_note(st, &format!("# Watching for Recall: a monster was near {ago} game turns ago."));
    borg_keypress(st, key(b','));
    st.borg.in_shop = false;
    true
}

/// The test of `recall_rest_held`: on, a monster recorded (turn above 0), on
/// this level, within `turns` game turns.
pub(crate) fn recall_watch_holds(turns: i32, seen_turn: i32, ago: i32, same_level: bool) -> bool {
    turns > 0 && seen_turn > 0 && same_level && ago <= turns
}

/// Buy time while waiting for recall in danger: mana, phase door, cure
/// potions (the last block but one of `borg_caution`).
/// The buy-time heals stronger than the wound cures, in #749's order.
fn recall_big_heal(st: &mut BorgState) -> bool {
    borg_zap_rod(st, st.item_val.sv_rod_healing)
        || borg_quaff_potion(st, st.item_val.sv_potion_healing)
        || borg_quaff_potion(st, st.item_val.sv_potion_star_healing)
        || borg_quaff_potion(st, st.item_val.sv_potion_life)
}

/// `horde`: asked by `horde_wait` (#1678), where a cure is due at any HP
/// lost past `caution_recall_cure_min_loss_percent` (review of #1691 at
/// d761bf5: the cure below `caution_recall_cure_loss` and the heal above
/// `caution_recall_heal_loss` left a gap where nothing was drunk).
fn buy_time_for_recall(st: &mut BorgState, horde: bool) -> bool {
    // `CURSP < MAXSP / 4` (before milestone6 patch 0054 C compared the
    // current mana with itself, true only for negative mana).
    if st.borg.tr(BI_ISCONFUSED) == 0
        && st.borg.tr(BI_ISBLIND) == 0
        && st.borg.tr(BI_MAXSP) > p(Param::caution_recall_mana_maxsp)
        && st.borg.tr(BI_CURSP) < st.borg.tr(BI_MAXSP) / p(Param::caution_recall_mana_divisor)
        && (borg_quaff_potion(st, st.item_val.sv_potion_restore_mana)
            || borg_activate_item(st, st.act.restore_mana))
    {
        borg_note(st, "# Buying time waiting for Recall.(1)");
        return true;
    }

    // borg-reborn-rs (#584): through the one Phase Door decision.
    if crate::borg_escape::phase_door(
        st,
        crate::borg_escape::PhaseSite::RecallWait,
        crate::borg_escape::PhaseCheck::Landing {
            tolerance: p(Param::caution_recall_phase_tolerance),
            horizon: p(Param::caution_recall_phase_horizon),
        },
        None,
        |st| {
            borg_read_scroll(st, st.item_val.sv_scroll_phase_door)
                || borg_spell_fail(st, PHASE_DOOR, p(Param::caution_recall_phase_fail))
                || borg_spell_fail(st, PORTAL, p(Param::caution_recall_portal_fail))
                || borg_activate_item(st, st.act.tele_phase)
        },
    )
    {
        borg_note(st, "# Buying time waiting for Recall.(2)");
        return true;
    }

    // borg-reborn-rs (#749): C's "less than 100 HP lost" is true at full HP for
    // a low-level character; with caution_recall_cure_min_loss_percent, a cure
    // needs at least that share of the max HP lost.
    let lost = st.borg.tr(BI_MAXHP) - st.borg.tr(BI_CURHP);
    // In a horde past caution_recall_heal_loss the big heals first (re-review
    // of #1691 at e54ee5d: a CCW would otherwise take the turn).
    if horde && lost > p(Param::caution_recall_heal_loss) && recall_big_heal(st) {
        borg_note(st, "# Buying time waiting for Recall.(4)");
        return true;
    }
    if recall_cure_due(lost, st.borg.tr(BI_MAXHP), p(Param::caution_recall_cure_loss), p(Param::caution_recall_cure_min_loss_percent), horde)
        && (borg_quaff_crit(st, true)
            || borg_quaff_potion(st, st.item_val.sv_potion_cure_serious)
            || borg_quaff_potion(st, st.item_val.sv_potion_cure_light))
    {
        borg_note(st, "# Buying time waiting for Recall.(3)");
        return true;
    }

    // In a horde the wound cures keep the percent floor here too (re-review
    // of #1691 at 13d46e7: 200 of 800 HP lost is past the 150 HP threshold
    // and short of 30%).
    let wound_ok = !horde || recall_cure_hurt_enough(lost, st.borg.tr(BI_MAXHP), p(Param::caution_recall_cure_min_loss_percent));
    if st.borg.tr(BI_MAXHP) - st.borg.tr(BI_CURHP) > p(Param::caution_recall_heal_loss)
        && (recall_big_heal(st)
            || (wound_ok
                && (borg_quaff_crit(st, true)
                    || borg_quaff_potion(st, st.item_val.sv_potion_cure_serious)
                    || borg_quaff_potion(st, st.item_val.sv_potion_cure_light))))
    {
        borg_note(st, "# Buying time waiting for Recall.(4)");
        return true;
    }
    false
}

/// borg-reborn-rs (#548): cornered for #544's flight down a known
/// staircase. A known monster that can move is adjacent (`nearest_kill` ==
/// 1, diagonals included; #504's `fight_cornered` takes any within
/// `caution_cornered_radius`), it has no Phase Door, teleport, Teleport Level
/// or escape in the pack (the traits count items, not spells; Recall is no
/// escape here, as in #504), and the danger here is at or above the HP or
/// the Borg is surrounded (as #544's `breeder_exit`). The caller has already
/// found no free up staircase known.
fn flee_down_cornered(st: &mut BorgState, pos_danger: i32) -> bool {
    let adjacent = nearest_kill(st);
    let no_escape = st.borg.tr(BI_APHASE) <= 0
        && st.borg.tr(BI_ATELEPORT) <= 0
        && st.borg.tr(BI_ATELEPORTLVL) <= 0
        && st.borg.tr(BI_AESCAPE) <= 0;
    let outmatched = pos_danger >= st.borg.tr(BI_CURHP);
    cornered_shape(adjacent, no_escape, outmatched, || borg_surrounded(st))
}

/// `flee_down_cornered`'s test: `adjacent == 1 && no_escape && (outmatched
/// || surrounded)`; `surrounded` (which notes) is asked only when needed.
fn cornered_shape(adjacent: i32, no_escape: bool, outmatched: bool, surrounded: impl FnOnce() -> bool) -> bool {
    adjacent == 1 && no_escape && (outmatched || surrounded())
}

/// borg-reborn-rs (#548): `borg_flow_stair_more(GOAL_FLEE)` for #544's
/// flight, with the flow's depth capped at `max_cost` steps of flow (0: 250,
/// any distance the flow reaches). It keeps that function's refusals
/// (`more_refused`: with an up staircase known, not prepared for the next
/// depth, hungry, a sale held or no light; recalling; review of #566) and
/// #557's rising hold. Desperate (danger ignored, monster grids routed
/// around). A staircase farther than the cap leaves the cost at the Borg's
/// grid unset, so the commit fails and nothing is noted.
fn flee_known_down_flow(st: &mut BorgState, max_cost: i32) -> bool {
    if rising_holds_flee_descent(st) || crate::borg_flow_stairs::more_refused(st, false) {
        return false;
    }
    // Desperate before the enqueue too: `borg_flow_enqueue_grid` rates an
    // unknown staircase grid's danger unless the flow ignores danger
    // (review of #566; `desperate_flow` set it before the whole flow).
    st.borg.status.desperate = true;
    let weight = stair_flight_weight(GOAL_FLEE, false);
    let depth = flee_down_depth(max_cost);
    let ok = if weight > 0 {
        crate::borg_flow_stairs::weighted_down_flight(st, depth, weight)
    } else {
        crate::borg_flow::with_retreat_avoidance(st, GOAL_FLEE, |st| {
            crate::borg_flow::borg_flow_clear(st);
            crate::borg_flow_stairs::enqueue_down_stairs(st);
            crate::borg_flow::borg_flow_spread(st, depth, true, false, false, -1, false);
            crate::borg_flow::borg_flow_commit(st, c"down-stairs", GOAL_FLEE) && {
                st.borg.flight_to_stairs = true; // #614: a flight to a staircase
                crate::borg_flow::borg_flow_old(st, GOAL_FLEE)
            }
        })
    };
    st.borg.status.desperate = false;
    if ok {
        borg_note(st, "# Desperate for Stairs (down, no up stairs known)");
    }
    ok
}

/// #765: the weight is also the opt-in switch. Case 807683971 takes the
/// bored ascent while fleeing, so the up-stair flow can opt in there too.
pub(crate) fn stair_flight_weight(why: i32, leaving_up: bool) -> i32 {
    if flight_goal(why, leaving_up) { p(Param::caution_stairs_flight_threat_weight) } else { 0 }
}

/// #932: remember a tactical retreat for this many Borg thinks during a
/// dungeon flight. Zero leaves the original routes intact.
pub(crate) fn flight_retreat_ticks() -> i32 {
    p(Param::caution_retreat_reentry_ticks)
}

/// Re-open the abandoned grid if the current danger has fallen below the
/// strategic-retreat threshold.
pub(crate) fn retreat_danger_threshold(st: &BorgState) -> i32 {
    retreat_cut(st, i32::from(st.borg.avoidance))
}

/// borg-reborn-rs (owner, 2026-12-06; Half-Troll Paladin 1647850739, game
/// turns 9,713 and 9,783): `base` (the avoidance, or the held grid's lower
/// of avoidance and HP) as the strategic retreat's danger cut. With
/// `caution_retreat_danger_percent` 0 (the default) it is
/// `base / caution_retreat_danger_divisor`, as the C Borg's `avoidance / 3`.
/// Otherwise `base * percent / 100`, the percent being
/// `caution_retreat_danger_percent_breeders` while only breeders are near (a
/// breeder within `caution_breeder_stand_radius` and no other monster within
/// `danger_monster_max_distance`, as `breeder_stand_here` reads them) when
/// that is not 0, so the retreat from breeders can be calibrated apart from
/// the retreat from anything else.
fn retreat_cut(st: &BorgState, base: i32) -> i32 {
    let (percent, breeders) = (p(Param::caution_retreat_danger_percent), p(Param::caution_retreat_danger_percent_breeders));
    if percent == 0 && breeders == 0 {
        return base / p(Param::caution_retreat_danger_divisor);
    }
    let use_percent = if breeders != 0 && only_breeders_known_near(st) { breeders } else { percent };
    if use_percent == 0 {
        return base / p(Param::caution_retreat_danger_divisor);
    }
    (i64::from(base) * i64::from(use_percent) / 100) as i32
}

/// A breeder within `caution_breeder_stand_radius` and no other known monster
/// within `danger_monster_max_distance` (`breeder_stand_here`'s reading of the
/// monsters, without its `breeder_stand` condition).
fn only_breeders_known_near(st: &BorgState) -> bool {
    let mut known = Vec::new();
    for i in 1..st.kills.nxt.max(0) as usize {
        let kill = &st.kills.kills[i];
        if kill.r_idx == 0 || engine::r_max() == 0 || kill.r_idx as i32 >= engine::r_max() as i32 - 1 {
            continue;
        }
        let reach = (kill.pos.x - st.borg.c.x).abs().max((kill.pos.y - st.borg.c.y).abs());
        known.push((
            engine::distance(st.borg.c, kill.pos),
            reach,
            engine::race_flag_has(usize::from(kill.r_idx), RF_MULTIPLY),
        ));
    }
    only_breeders_near(&known, p(Param::caution_breeder_stand_radius), p(Param::danger_monster_max_distance))
}

/// borg-reborn-rs (owner, 2026-12-06): the surround clause of the retreat and
/// of the back-away asks for any danger (`pos_danger != 0`, the C Borg's);
/// with `caution_retreat_danger_percent_breeders` set and only breeders near
/// it asks for the danger over the same cut as the danger clause
/// (`retreat_danger_threshold`): seven lice (1 HP each) against two open
/// grids stepped the Paladin back at game turn 9,783 with danger 16 of HP 53.
fn surround_danger_asks(st: &BorgState, pos_danger: i32) -> bool {
    let cut = (p(Param::caution_retreat_danger_percent_breeders) != 0 && only_breeders_known_near(st))
        .then(|| retreat_danger_threshold(st));
    surround_asks(pos_danger, cut)
}

/// `surround_danger_asks` with the breeders' cut (`Some`) or none given.
fn surround_asks(pos_danger: i32, breeders_cut: Option<i32>) -> bool {
    match breeders_cut {
        Some(cut) => pos_danger > cut,
        None => pos_danger != 0,
    }
}

/// borg-reborn-rs (#1581): the danger at which a held retreat grid (#932)
/// opens again. It reads the unboosted avoidance: the lower of the
/// avoidance and the current HP, which is what `boost_bravery` resets the
/// avoidance to. A stuck Borg's boost (`boost_bravery_2`: four times the max
/// HP) is there to accept more danger along the way, not to undo a retreat
/// from a grid where nothing changed. Priest `Borg261130012454` (CL16, HP 110,
/// borg-cemetery#185): with the avoidance boosted to 440 the cutoff rose
/// from 36 to 146, above the doorway's 136, and the up-stair route stepped
/// back through it after every rest.
pub(crate) fn retreat_hold_threshold(st: &BorgState) -> i32 {
    if p(Param::caution_retreat_danger_percent) == 0 && p(Param::caution_retreat_danger_percent_breeders) == 0 {
        return retreat_hold_threshold_with(
            i32::from(st.borg.avoidance),
            st.borg.tr(BI_CURHP),
            p(Param::caution_retreat_danger_divisor),
        );
    }
    retreat_cut(st, i32::from(st.borg.avoidance).min(st.borg.tr(BI_CURHP).max(0)))
}

/// The arithmetic of `retreat_hold_threshold`.
fn retreat_hold_threshold_with(avoidance: i32, curhp: i32, divisor: i32) -> i32 {
    avoidance.min(curhp.max(0)) / divisor.max(1)
}

#[cfg(test)]
mod retreat_hold_threshold_tests {
    use super::retreat_hold_threshold_with as cut;

    /// #1581: Priest Borg261130012454's doorway, danger 136, HP 110,
    /// divisor 3: held at the normal avoidance and under every boost.
    #[test]
    fn a_bravery_boost_does_not_open_a_held_retreat_grid() {
        let doorway = 136;
        assert_eq!(cut(110, 110, 3), 36, "normal avoidance");
        assert_eq!(cut(220, 110, 3), 36, "boost_bravery_1: twice the HP");
        assert_eq!(cut(440, 110, 3), 36, "boost_bravery_2: four times the max HP");
        assert_eq!(cut(30000, 110, 3), 36, "boost_bravery_3");
        assert!(doorway > cut(440, 110, 3), "the doorway stays held");
        assert!(doorway <= 440 / 3, "where the boosted avoidance opened it");
    }

    #[test]
    fn the_hold_still_opens_when_the_danger_falls() {
        assert!(30 <= cut(440, 110, 3), "danger 30 is below the cutoff: open");
        assert_eq!(cut(20, 110, 3), 6, "an avoidance below the HP is kept");
        assert_eq!(cut(110, 0, 3), 0, "HP 0");
        assert_eq!(cut(110, 110, 0), 110, "divisor 0 reads as 1");
    }
}

/// #932 (review of #964): the danger of a held grid, over the horizon the
/// strategic retreat reads (`caution_danger_horizon`), so the hold lasts as
/// long as the same retreat would still fire there.
pub(crate) fn retreat_hold_danger(st: &mut BorgState, y: i32, x: i32) -> i32 {
    borg_danger(st, y, x, p(Param::caution_danger_horizon), true, false)
}

/// borg-reborn-rs (#881): `caution_stairs_flight_unknown` (0 = an unknown
/// grid is one step of a weighted flight, like floor; 1 = it costs
/// `caution_stairs_flight_unknown_steps` more; 2 = refused) and the steps.
pub(crate) fn stair_flight_unknown_rule() -> (i32, i32) {
    (p(Param::caution_stairs_flight_unknown), p(Param::caution_stairs_flight_unknown_steps))
}

/// The weighted route is checked after it is planned, including for a
/// desperate walk. A clean detour can satisfy the same check.
pub(crate) fn weighted_stairs_blocker_percent(st: &BorgState) -> Option<i32> {
    let check = if st.borg.status.desperate {
        p(Param::caution_stairs_clean_path) != 0
    } else {
        stairs_clean_path_flee_on()
    };
    check.then(|| p(Param::caution_stairs_block_danger_percent))
}

/// borg-reborn-rs (#548, K of #544): whether the stuck jumpstart (bravery
/// boost 3, `borg_think_dungeon.rs`) keeps the known staircases.
pub(crate) fn jumpstart_keeps_stairs() -> bool {
    p(Param::caution_jumpstart_keep_stairs) != 0
}

/// The flow depth for `caution_flee_known_down_max_cost`: 0 is any
/// distance (250, `borg_flow_stair_more`'s depth).
fn flee_down_depth(max_cost: i32) -> i32 {
    if max_cost <= 0 { 250 } else { max_cost.min(250) }
}

#[cfg(test)]
mod recall_watch_tests {
    use super::{mover_seen_within, recall_watch_holds};
    use crate::borg_flow_kill::BorgKill;
    use crate::headers::z_type_h::loc;

    /// Review of #640: only a monster seen now refreshes the watch; a record
    /// left at its last position does not.
    #[test]
    fn only_a_monster_seen_now_refreshes_the_watch() {
        let borg = loc { x: 10, y: 10 };
        let grip = BorgKill { r_idx: 54, awake: true, seen: true, pos: loc { x: 14, y: 10 }, ..BorgKill::BLANK };
        let moves = |_: u16| false;
        assert!(mover_seen_within(&[grip], borg, 20, moves), "Grip in view, 4 grids away");
        assert!(!mover_seen_within(&[BorgKill { seen: false, ..grip }], borg, 20, moves), "a stale record");
        assert!(!mover_seen_within(&[BorgKill { awake: false, ..grip }], borg, 20, moves), "asleep");
        assert!(!mover_seen_within(&[grip], borg, 3, moves), "out of range");
        assert!(!mover_seen_within(&[grip], borg, 20, |_| true), "never moves (a floating eye)");
        assert!(!mover_seen_within(&[BorgKill { r_idx: 0, ..grip }], borg, 20, moves), "a wiped record");
    }

    /// #567: priest-809881907 saw Grip at game turn 1,761 and rested for
    /// Recall at 1,771, 10 game turns later.
    #[test]
    fn no_recall_rest_soon_after_a_monster_was_near() {
        assert!(recall_watch_holds(100, 1761, 10, true), "Grip, 10 game turns ago");
        assert!(recall_watch_holds(100, 1761, 100, true), "at the limit");
        assert!(!recall_watch_holds(100, 1761, 101, true), "long enough ago: rest");
        assert!(!recall_watch_holds(100, 1761, 10, false), "another level");
        assert!(!recall_watch_holds(100, 0, 10, true), "no monster recorded yet");
        assert!(!recall_watch_holds(0, 1761, 10, true), "off (C)");
    }
}

#[cfg(test)]
mod stairs_leave_tests {
    use super::stairs_leave_when;

    #[test]
    fn a_recovering_borg_on_the_stairs_leaves_when_a_monster_threatens() {
        assert!(stairs_leave_when(true, 2, true, true, 5, 3));
        assert!(!stairs_leave_when(true, 2, true, true, 2, 3), "below the threat threshold");
        assert!(!stairs_leave_when(true, 0, true, true, 5, 3), "town: no dive into DL1");
        assert!(!stairs_leave_when(true, 2, true, false, 5, 3), "nothing to recover: fight as before");
        assert!(!stairs_leave_when(true, 2, false, true, 5, 3), "no usable staircase (or a down one with leave_down 0)");
        assert!(!stairs_leave_when(false, 2, true, true, 5, 3), "switch off (C)");
    }
}

#[cfg(test)]
mod outmatched_tests {
    use super::*;

    #[test]
    fn outmatched_heal_needs_the_flag() {
        // 29 max HP, 10 HP left, danger 40: the Gnome Druid of #457.
        assert!(!outmatched_heal_applies(0, 10, 29, 40, 50, 0));
        assert!(outmatched_heal_applies(1, 10, 29, 40, 50, 0));
    }

    #[test]
    fn outmatched_heal_needs_a_hurt_borg_in_lethal_danger() {
        // not hurt enough: 15/29 is 48% down, below the 50% threshold
        assert!(!outmatched_heal_applies(1, 15, 29, 40, 50, 0));
        // 14/29 is 51% down
        assert!(outmatched_heal_applies(1, 14, 29, 40, 50, 0));
        // danger below current HP: the ordinary tiers decide
        assert!(!outmatched_heal_applies(1, 10, 29, 9, 50, 0));
        assert!(outmatched_heal_applies(1, 10, 29, 10, 50, 0));
        // unhurt (even with a zero threshold) and a degenerate maximum
        assert!(!outmatched_heal_applies(1, 29, 29, 40, 0, 0));
        assert!(!outmatched_heal_applies(1, 0, 0, 40, 0, 0));
    }

    #[test]
    fn pending_poison_changes_outmatched_cure_and_flight() {
        assert!(!outmatched_heal_applies(1, 14, 29, 9, 50, 0));
        assert!(outmatched_heal_applies(1, 14, 29, 9, 50, 5));

        assert!(!excessive_danger(19, 14, 0, 2));
        assert!(!excessive_danger(18, 14, 5, 2));
        assert!(excessive_danger(19, 14, 5, 2));
        assert!(!excessive_danger(0, 14, 15, 2));
    }

    #[test]
    fn true_seeing_blind_cure_ships_on() {
        let spec = |name| crate::params::SPECS.iter().find(|s| s.name == name).unwrap();
        let flag = spec("caution_blind_true_seeing");
        assert_eq!((flag.default, flag.min, flag.max), (1, 0, 1));
        assert!(!true_seeing_cures_blind(0));
        assert!(true_seeing_cures_blind(flag.default));
    }

    #[test]
    fn true_seeing_is_asked_after_the_stairs_and_not_in_the_heal_chain() {
        // A source-order check (the stair logic needs flags it sets itself, so
        // the cure is placed after it rather than guarded by a copy of it): the
        // True Seeing cure comes after both stair takes, and `borg_heal` has no
        // True Seeing in it.
        let src = include_str!("borg_caution.rs");
        let at = |needle: &str| src.find(needle).unwrap_or_else(|| panic!("missing {needle}"));
        let ask = at(concat!("if borg_true_seeing", "_cure(st) {"));
        assert!(at("    // Take stairs up\n") < ask, "up stairs first");
        assert!(at("    // Take stairs down\n") < ask, "down stairs first");
        assert!(at("// Take the stairs\n                borg_keypress(st, key(b'>'))") < ask, "the down take itself");
        let chain = &src[at("// Heal when blind. This is deadly.")..at("// We generally try to conserve ez-heal pots")];
        assert!(!chain.contains("sv_potion_detect_invis"), "not in the blind-cure chain");
        // The chain marks a think where it ran and cured nothing, and only then
        // is True Seeing asked, so a failed roll or a carried cure comes first.
        assert!(chain.contains(concat!("blind_cures_dry = ", "Some(st.borg.time.now)")));
        let helper = &src[at("fn borg_true_seeing_cure(st: &mut BorgState)")..at("/// Try healing.")];
        assert!(helper.contains("blind_cures_dry != Some(st.borg.time.now)"));
    }

    #[test]
    fn outmatched_heal_ships_on() {
        let spec = |name| crate::params::SPECS.iter().find(|s| s.name == name).unwrap();
        let flag = spec("caution_heal_when_outmatched");
        assert_eq!((flag.default, flag.min, flag.max), (1, 0, 1));
        assert_eq!(spec("caution_heal_outmatched_min_loss").default, 50);
    }
}

#[cfg(test)]
mod scary_stand_tests {
    use super::*;

    fn st() -> BorgState {
        let mut st = BorgState::default();
        st.borg.trait_ = vec![0; crate::borg_headers::borg_trait_h::BI_MAX as usize];
        st
    }

    #[test]
    fn stand_only_without_a_real_escape() {
        assert!(stand_decision(false, true), "no escape, a pursuer as fast: stand");
        assert!(!stand_decision(true, true), "an easy escape: flee");
        assert!(!stand_decision(false, false), "every scary monster slower or asleep: flee");
    }

    use crate::borg::{BorgGoal, BorgMonInfo};

    fn caution_scare(mon: &mut BorgMonInfo, goal: &mut BorgGoal, town: bool) {
        // borg_caution's scary block: start_leaving, start_fleeing (each
        // only when not set yet), fleeing_to_town in town, then the note.
        let before = (goal.leaving, goal.fleeing, goal.fleeing_to_town);
        goal.leaving = true;
        goal.fleeing = true;
        if town {
            goal.fleeing_to_town = true;
        }
        note_scary_goals(mon, before, goal);
    }

    #[test]
    fn a_the_scare_sets_both_goals_and_standing_withdraws_them() {
        let (mut mon, mut goal) = (BorgMonInfo::default(), BorgGoal::default());
        caution_scare(&mut mon, &mut goal, false);
        assert!(mon.scary_leaving && mon.scary_fleeing && !mon.scary_town);
        withdraw_scary_goals(&mut mon, &mut goal);
        assert!(!goal.leaving && !goal.fleeing);
        assert!(!mon.scary_leaving && !mon.scary_fleeing, "ownership forgotten");
    }

    #[test]
    fn b_another_cautions_goal_set_first_survives_the_stand() {
        let (mut mon, mut goal) = (BorgMonInfo::default(), BorgGoal::default());
        goal.leaving = true; // e.g. the restock caution
        caution_scare(&mut mon, &mut goal, false);
        assert!(!mon.scary_leaving && mon.scary_fleeing, "the scare owns only fleeing");
        withdraw_scary_goals(&mut mon, &mut goal);
        assert!(goal.leaving, "the restock's leave survives");
        assert!(!goal.fleeing);
    }

    #[test]
    fn c_a_goal_another_caution_sets_after_the_scare_is_not_the_scares() {
        let (mut mon, mut goal) = (BorgMonInfo::default(), BorgGoal::default());
        goal.fleeing = true; // fleeing for another reason before the scare
        caution_scare(&mut mon, &mut goal, false);
        assert!(mon.scary_leaving && !mon.scary_fleeing);
        // Later the other caution still wants fleeing; the scare set only leaving.
        withdraw_scary_goals(&mut mon, &mut goal);
        assert!(!goal.leaving, "the scare's leave is withdrawn");
        assert!(goal.fleeing, "the other caution's flee is not");
    }

    #[test]
    fn e_a_scare_that_is_gone_unlatches_only_its_own_goals() {
        let (mut mon, mut goal) = (BorgMonInfo::default(), BorgGoal::default());
        assert!(!unlatch_scare(&mut mon, &mut goal), "never scary: nothing to clear");
        goal.leaving = true; // another caution's leave, set first
        mon.scary = true;
        caution_scare(&mut mon, &mut goal, true);
        assert!(unlatch_scare(&mut mon, &mut goal), "the scary monster is gone");
        assert!(!mon.scary);
        assert!(goal.leaving, "the other caution's leave survives");
        assert!(!goal.fleeing && !goal.fleeing_to_town, "the scare's goals are withdrawn");
        assert!(!unlatch_scare(&mut mon, &mut goal), "already clear");
    }

    /// Review of #569: off, the rule and the damage calls are C's.
    #[test]
    fn h_uncalmed_scares_and_damage_calls_are_cs() {
        for named in [false, true] {
            for resist in [false, true] {
                for dmg in [false, true] {
                    let mut asked = None;
                    let scare = classify_scare(named, resist, false, |note| {
                        asked = Some(note);
                        dmg
                    });
                    assert_eq!(scare, Scare { scary: named || resist || dmg, calmed_scare: false });
                    let expect = if named || resist { None } else { Some(true) };
                    assert_eq!(asked, expect, "named {named} resist {resist}");
                }
            }
        }
    }

    /// Review of #569: the four combinations, calmed.
    #[test]
    fn i_a_calmed_monster_keeps_only_its_resist_scare() {
        let never = |_: bool| -> bool { panic!("the damage rule is not asked") };
        // Damage rule only: not scary, a calmed scare, and no note.
        let mut note = None;
        let damage_only = classify_scare(false, false, true, |n| {
            note = Some(n);
            true
        });
        assert_eq!(damage_only, Scare { scary: false, calmed_scare: true });
        assert_eq!(note, Some(false), "a calmed monster writes no damage note");
        // Named list only.
        assert_eq!(classify_scare(true, false, true, |_| false), Scare { scary: false, calmed_scare: true });
        // Resist-based only: still scary.
        assert_eq!(classify_scare(false, true, true, never), Scare { scary: true, calmed_scare: false });
        // Named and resist-based: scary through the resist scare.
        assert_eq!(classify_scare(true, true, true, never), Scare { scary: true, calmed_scare: true });
        // Calmed and nothing scary about it: nothing.
        assert_eq!(classify_scare(false, false, true, |_| false), Scare { scary: false, calmed_scare: false });
    }

    /// Review of #569: the same in stand mode, through to the decision.
    #[test]
    fn j_in_stand_mode_a_calmed_monster_is_only_a_pursuer() {
        let calmed = Scare { scary: false, calmed_scare: true };
        let resist = Scare { scary: true, calmed_scare: false };
        assert_eq!(stand_contribution(calmed, false, true), (false, true));
        assert_eq!(stand_contribution(calmed, false, false), (false, false));
        assert_eq!(stand_contribution(resist, false, true), (true, true));
        assert_eq!(stand_contribution(resist, false, false), (true, false));
        assert_eq!(stand_contribution(calmed, true, true), (false, false), "never moves");
        assert_eq!(stand_contribution(resist, true, true), (false, false), "never moves");
        // A calmed monster alone makes no level scary.
        let (scary, pursuer) = stand_contribution(calmed, false, true);
        assert!(!stand_inputs(scary, pursuer, false).0);
        // A sleeping scary monster plus a calmed fast one: the Borg stands
        // (the two deaths of #539's first version fled instead).
        let (s1, p1) = stand_contribution(Scare { scary: true, calmed_scare: false }, false, false);
        let (s2, p2) = stand_contribution(calmed, false, true);
        let (scary, pursuer) = stand_inputs(s1 || s2, p1 || p2, false);
        assert!(scary && stand_decision(false, pursuer));
    }

    #[test]
    fn g_a_hurt_or_afraid_monster_is_calmed_only_when_switched_on() {
        // Off (C): never calmed.
        assert!(!calmed(100, true, 0, false));
        // Hurt: at the threshold and above, not below.
        assert!(!calmed(49, false, 50, false));
        assert!(calmed(50, false, 50, false));
        assert!(calmed(90, false, 50, false));
        // Afraid: only with its switch, whatever the injury.
        assert!(!calmed(0, true, 50, false));
        assert!(calmed(0, true, 50, true));
        assert!(calmed(0, true, 0, true));
        assert!(!calmed(0, false, 0, true));
    }

    #[test]
    fn f_a_stand_whose_scary_monster_is_gone_ends() {
        let (mut mon, mut goal) = (BorgMonInfo::default(), BorgGoal::default());
        // The last think stood: the flag is clear, the stand is recorded.
        mon.scary_stand = true;
        assert!(!unlatch_scare(&mut mon, &mut goal), "the flag was already clear");
        assert!(!mon.scary_stand, "the next stand prints its note again");
    }

    #[test]
    fn d_forgetting_the_scare_clears_every_fact() {
        let (mut mon, mut goal) = (BorgMonInfo::default(), BorgGoal::default());
        mon.scary = true;
        mon.scary_door = true;
        mon.scary_stand = true;
        caution_scare(&mut mon, &mut goal, true);
        assert!(mon.scary_town);
        forget_scary(&mut mon); // the jumpstarts, a new level
        assert!(!mon.scary && !mon.scary_door && !mon.scary_stand);
        assert!(!mon.scary_leaving && !mon.scary_fleeing && !mon.scary_town);
        // A later stand withdraws nothing the forgotten scare owned.
        withdraw_scary_goals(&mut mon, &mut goal);
        assert!(goal.leaving && goal.fleeing && goal.fleeing_to_town);
    }

    #[test]
    fn a_door_scare_enters_the_decision_as_a_pursuer() {
        // Nothing scary in the scan, but a door scare: scary, and a pursuer.
        assert_eq!(stand_inputs(false, false, true), (true, true));
        let (scary, pursuer) = stand_inputs(false, false, true);
        assert!(scary && stand_decision(false, pursuer), "no escape: stand");
        assert!(!stand_decision(true, pursuer), "an easy escape: flee");
        assert_eq!(stand_inputs(false, false, false), (false, false), "nothing scary: no decision");
        assert_eq!(stand_inputs(true, false, false), (true, false));
    }

    #[test]
    fn a_shallow_flight_recall_needs_the_exception() {
        assert!(!recall_needs_exception(true, 1, 0), "C, no minimum depth");
        assert!(recall_needs_exception(true, 1, 2), "C, DL1 below the minimum");
        assert!(!recall_needs_exception(true, 2, 2), "C, at the minimum");
        assert!(recall_needs_exception(false, 10, 2), "the gate on: any depth");
        assert!(recall_needs_exception(false, 10, 0));
    }

    #[test]
    fn the_shipped_dl1_gate_allows_recall_only_with_the_exception() {
        // Shipped: C's Recall (1) and the gate below depth 2.
        let never = || -> bool { panic!("the exception is not needed") };
        assert!(!recall_allowed_with(true, 1, 2, || false), "DL1, no breeders or chasers: no Recall");
        assert!(recall_allowed_with(true, 1, 2, || true), "DL1 with the exception: Recall");
        assert!(recall_allowed_with(true, 2, 2, never), "DL2: C's Recall, the exception not asked");
        assert!(recall_allowed_with(true, 1, 0, never), "the gate off: C everywhere");
        assert!(!recall_allowed_with(false, 5, 0, || false), "the full gate: any depth");
    }

    #[test]
    fn recall_is_an_escape_only_from_breeders_or_several_chasers() {
        assert!(!recall_escape_with(0, 0, 5, 3), "one scary monster: no Recall");
        assert!(!recall_escape_with(4, 2, 5, 3), "below both limits");
        assert!(recall_escape_with(5, 0, 5, 3), "a level swamped by breeders");
        assert!(recall_escape_with(0, 3, 5, 3), "chased by several monsters");
        assert!(!recall_escape_with(100, 100, 0, 0), "both limits off");
    }

    #[test]
    fn a_flight_recall_from_a_danger_share_of_the_hp() {
        assert!(!danger_reaches_percent(1000, 10, 0), "0 = off");
        assert!(danger_reaches_percent(50, 100, 50), "at the share");
        assert!(!danger_reaches_percent(49, 100, 50));
        assert!(danger_reaches_percent(200, 100, 150), "above the HP");
        assert!(danger_reaches_percent(1, 0, 100), "no HP left");
        assert!(!danger_reaches_percent(i32::MAX, i32::MAX, 101), "no overflow");
    }

    #[test]
    fn a_kill_clears_the_scare_whatever_the_latch() {
        let r = |latch, kill, calmed| UnlatchRules { latch, kill, calmed };
        assert!(!unlatch_when(r(true, false, false), true, true), "C: the latch holds even after a kill");
        assert!(unlatch_when(r(false, false, false), false, false), "latch off: whenever none is known");
        assert!(!unlatch_when(r(false, true, false), false, false), "kill rule: forgotten is not enough");
        assert!(unlatch_when(r(true, true, false), true, false), "kill rule: a kill clears with the latch on");
        assert!(unlatch_when(r(false, true, false), true, false));
        assert!(!unlatch_when(r(true, true, false), false, true), "kill rule alone: calmed is not enough");
        let mut mon = BorgMonInfo::default();
        note_scary_race(&mut mon, 42);
        note_kill(&mut mon, 7);
        assert!(!mon.scary_killed, "another race died");
        note_kill(&mut mon, 42);
        assert!(mon.scary_killed, "the scary race died");
        forget_scary(&mut mon);
        assert!(!mon.scary_killed && mon.scary_races == [0; 16], "a new level forgets");
        for r in [1u16, 40, 63, 64, 400, 623] {
            note_scary_race(&mut mon, r);
        }
        for r in [1u16, 40, 63, 64, 400, 623] {
            mon.scary_killed = false;
            note_kill(&mut mon, r);
            assert!(mon.scary_killed, "race {r}: no cap on the races kept");
        }
        note_scary_race(&mut mon, u16::MAX);
        note_kill(&mut mon, 0);
    }

    #[test]
    fn an_old_kill_does_not_clear_a_later_scare() {
        // The review's sequence: a stand, a kill, then a later monster of the
        // same race that is only forgotten.
        let mut mon = BorgMonInfo::default();
        note_scary_race(&mut mon, 42);
        note_scan(&mut mon, true);
        note_kill(&mut mon, 42);
        assert!(mon.scary_killed, "the first one killed");
        note_scan(&mut mon, true); // a later one of race 42 is known: the kill is spent
        assert!(!mon.scary_killed);
        note_scan(&mut mon, false); // then forgotten: nothing scary known
        assert!(
            !unlatch_when(UnlatchRules { latch: true, kill: true, calmed: false }, mon.scary_killed, false),
            "forgotten, not killed: the flag stays"
        );
        note_kill(&mut mon, 42);
        note_scan(&mut mon, false); // killed and none left known
        assert!(
            unlatch_when(UnlatchRules { latch: true, kill: true, calmed: false }, mon.scary_killed, false),
            "the last one killed: the flag clears"
        );
    }

    #[test]
    fn the_up_staircase_has_priority_in_any_flight_while_reachable() {
        // `caution_flee_up_first`: Ranger 1517990203 and Rogue 842608791
        // fled a small kobold with the arrival up staircase 6 and 12 grids
        // away; the rule holds at any stage, not only in mixed exploration.
        assert!(up_first_holds(true, false));
        assert!(!up_first_holds(false, false), "no free staircase can be walked to: give up");
        assert!(!up_first_holds(true, true), "forced descent has no up staircase use");
        // The hold keeps #557's danger exception: at or above the HP the
        // down staircase is allowed.
        assert!(rising_hold(10, 26) && !rising_hold(26, 26));
    }

    #[test]
    fn the_no_explore_recall_wait_does_not_rest_while_afflicted() {
        // Review of #1781 (P3): `caution_recall_wait_no_explore`'s rest keeps
        // `borg_check_rest`'s refusals and adds poison and cuts.
        assert!(recall_wait_rests(true, false));
        assert!(!recall_wait_rests(true, true), "poisoned or cut: one turn, not a rest");
        assert!(!recall_wait_rests(false, false));
    }

    #[test]
    fn poison_and_cuts_afflict_the_recall_wait() {
        // Review of #1781 (P2, re-review): what sends the Recall waits to
        // `recall_wait_afflicted`. (The decision itself reaches the engine's
        // grids through `borg_danger`, so a unit test cannot link it; the
        // callers are checked by review and the smoke suites.)
        let mut st = BorgState::default();
        st.borg.trait_ = vec![0; crate::borg_headers::borg_trait_h::BI_MAX as usize];
        assert!(!recall_afflicted(&st));
        st.borg.trait_[BI_ISPOISONED as usize] = 1;
        assert!(recall_afflicted(&st));
        st.borg.trait_[BI_ISPOISONED as usize] = 0;
        st.borg.trait_[BI_ISCUT as usize] = 1;
        assert!(recall_afflicted(&st));
    }

    #[test]
    fn a_hurt_or_afraid_scary_monster_clears_the_scare() {
        let r = |latch, kill, calmed| UnlatchRules { latch, kill, calmed };
        assert!(unlatch_when(r(true, false, true), false, true), "calmed rule, latch on");
        assert!(unlatch_when(r(true, false, true), true, false), "calmed rule alone: a kill clears too");
        assert!(unlatch_when(r(true, true, true), true, false), "both rules: a kill");
        assert!(unlatch_when(r(true, true, true), false, true), "both rules: calmed");
        assert!(!unlatch_when(r(false, false, true), false, false), "calmed rule, latch off: forgotten is not enough");
        assert!(!unlatch_when(r(true, false, true), false, false), "calmed rule alone: forgotten is not enough");
        let mut mon = BorgMonInfo::default();
        note_scary_race(&mut mon, 42);
        note_calmed(&mut mon, &[7]);
        assert!(!mon.scary_calmed, "another race calmed");
        note_calmed(&mut mon, &[42]);
        assert!(mon.scary_calmed, "the scary race is hurt or afraid");
        note_calmed(&mut mon, &[]);
        assert!(!mon.scary_calmed, "each scan decides afresh");
    }

    #[test]
    fn only_races_that_made_the_level_scary_clear_it() {
        // The second review of #595: race 42 made the level scary; race 7 was
        // only ever seen hurt or afraid, so it is not in the record.
        let r = |latch, kill, calmed| UnlatchRules { latch, kill, calmed };
        let mut mon = BorgMonInfo::default();
        note_scary_race(&mut mon, 42);
        note_scan(&mut mon, true);
        note_kill(&mut mon, 7); // a hurt race-7 monster is killed
        assert!(!mon.scary_killed, "a race that never made the level scary is no kill");
        note_calmed(&mut mon, &[7]); // race 42 forgotten, race 7 known hurt
        assert!(!mon.scary_calmed, "nor is it calmed");
        assert!(!unlatch_when(r(true, true, true), mon.scary_killed, mon.scary_calmed), "the flag stays");
        note_calmed(&mut mon, &[42]);
        assert!(unlatch_when(r(true, false, true), mon.scary_killed, mon.scary_calmed), "race 42 hurt: it clears");
    }

    #[test]
    fn a_pending_recall_restricts_only_without_the_switch() {
        assert!(recall_restricts_with(true, false, 5), "C: Recall-only rules");
        assert!(!recall_restricts_with(true, true, 5), "the switch: the ordinary rules on DL5");
        assert!(!recall_restricts_with(true, true, 2), "and on DL2");
        assert!(recall_restricts_with(true, true, 1), "not on DL1: the up staircase leads to town");
        assert!(recall_restricts_with(true, true, 0), "not in town: the down staircase leads to the dungeon");
        assert!(!recall_restricts_with(false, false, 5), "no Recall pending");
        assert!(!recall_restricts_with(false, true, 0));
    }

    #[test]
    fn a_pending_recall_is_an_escape_only_with_the_switch() {
        assert!(!recall_pending_escape(false, 30), "#530: a pending Recall is no escape");
        assert!(recall_pending_escape(true, 30), "the switch: it is one");
        assert!(!recall_pending_escape(true, 0), "no Recall pending");
    }

    #[test]
    fn the_recall_wait_skips_exploration_only_in_the_dungeon() {
        assert!(!recall_wait_holds(false, 30, 1), "off: C explores while waiting");
        assert!(recall_wait_holds(true, 30, 1), "on, DL1");
        assert!(recall_wait_holds(true, 30, 7), "on, DL7");
        assert!(!recall_wait_holds(true, 30, 0), "not in town");
        assert!(!recall_wait_holds(true, 0, 3), "no Recall pending");
    }

    #[test]
    fn every_switched_site_asks_recall_restricts() {
        // Count the callers so a raw Recall check cannot silently bypass
        // the switch. In caution this covers the three #603 checks, the
        // #1147 walk-away staircase, and the #1159 refusal note that
        // distinguishes a rising hold from a pending Recall.
        for (file, src, calls) in [
            ("borg_caution.rs", include_str!("borg_caution.rs"), 5),
            ("borg_flow_stairs.rs", include_str!("borg_flow_stairs.rs"), 1),
            ("borg_escape.rs", include_str!("borg_escape.rs"), 1),
            ("borg_fight_attack.rs", include_str!("borg_fight_attack.rs"), 1),
            ("borg_think_dungeon.rs", include_str!("borg_think_dungeon.rs"), 2),
        ] {
            assert_eq!(src.matches(concat!("recall_", "restricts(st)")).count(), calls, "{file}");
        }
    }

    #[test]
    fn an_easy_escape_is_near_stairs_or_an_escape_item() {
        let mut s = st();
        assert!(!easy_escape_with(&s, 5, -1, -1), "nothing");
        assert!(easy_escape_with(&s, 5, 5, -1), "an up staircase within the steps");
        assert!(easy_escape_with(&s, 5, -1, 3), "a down staircase");
        assert!(!easy_escape_with(&s, 5, 6, 9), "both too far");
        for t in [BI_APHASE, BI_ATELEPORT, BI_ATELEPORTLVL, BI_AESCAPE, BI_RECALL] {
            s.borg.trait_[t as usize] = 1;
            assert!(easy_escape_with(&s, 5, -1, -1), "escape trait {t}");
            s.borg.trait_[t as usize] = 0;
        }
    }
}

#[cfg(test)]
mod scary_damage_tests {
    use super::*;

    #[test]
    fn a_monster_that_can_two_shot_you_is_scary() {
        // 50 percent: two of its turns kill a character at full health.
        assert!(scary_damage_reaches(5, 10, 50), "5 of 10 HP is half");
        assert!(!scary_damage_reaches(4, 10, 50));
        assert!(!scary_damage_reaches(12, 80, 50), "the same monster against 80 HP");
        assert!(scary_damage_reaches(10, 10, 100), "100 = one shot only");
        assert!(!scary_damage_reaches(9, 10, 100));
        assert!(!scary_damage_reaches(1000, 10, 0), "0 = off");
        assert!(scary_damage_reaches(i32::MAX, i32::MAX, 100), "no overflow");
        assert!(!scary_damage_reaches(i32::MAX, i32::MAX, 1000));
    }

    #[test]
    fn a_blow_averages_its_whole_random_value() {
        assert_eq!(blow_average_tenths(0, 1, 4, 0, 10), 25, "1d4 is 2.5");
        assert_eq!(blow_average_tenths(3, 1, 4, 0, 10), 55, "a fixed base adds");
        // m_bonus 64 at level 64 averages 64 x 64 / 128 = 32.
        assert_eq!(blow_average_tenths(0, 0, 0, 64, 64), 320, "the level-scaled bonus adds");
        assert_eq!(blow_average_tenths(5, 2, 6, 64, 32), 50 + 70 + 160);
    }

    #[test]
    fn melee_damage_sums_the_blows_times_the_moves() {
        let bite = (0, 1, 8, 0); // 4.5
        let claw = (0, 1, 3, 0); // 2.0
        assert_eq!(melee_damage(&[bite], 1, false, 10, 10), 4, "one move: 4.5 rounds down");
        assert_eq!(melee_damage(&[bite, claw], 1, false, 10, 10), 6, "several blows add");
        // Twice the character's energy per game turn: two moves per character turn.
        assert_eq!(melee_damage(&[bite], 1, false, 20, 10), 9, "a monster twice as fast doubles");
        assert_eq!(melee_damage(&[bite], 1, false, 5, 10), 4, "a slower monster still gets one move");
        assert_eq!(melee_damage(&[bite, claw], 1, true, 20, 10), 0, "RF_NEVER_BLOW");
        assert_eq!(melee_damage(&[(4, 1, 8, 0)], 1, false, 10, 10), 8, "a base counts");
        assert_eq!(melee_damage(&[], 1, false, 10, 10), 0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::borg_headers::borg_trait_h::BI_MAX;
    use crate::headers::list_terrain_h::FEAT_FLOOR;

    fn grid_of(feat: u32) -> BorgGrid {
        BorgGrid {
            feat: feat as u8,
            ..BorgGrid::default()
        }
    }

    // borg-reborn-rs#458: lava does 100+1d100 fire damage a turn, so
    // backing away onto it killed full-HP low-level Borgs. (`back_away`
    // itself needs the engine, so the test is on its lava rule.)
    /// #1558, review of #1569: Level 6's potion keeps the reserve.
    #[test]
    fn level6_potion_keeps_the_reserve() {
        assert!(level6_potion_eligible(true, false, 60, 50));
        assert!(!level6_potion_eligible(false, false, 60, 50), "switch off: the staff first, as before");
        assert!(!level6_potion_eligible(true, true, 60, 50), "the heal pots kept for the end game");
        assert!(!level6_potion_eligible(true, false, 50, 50), "not past the potion's own gate");
        // Re-review of #1569: both usable, or the chain as written.
        assert!(level6_potion_before_staff(true, true));
        assert!(!level6_potion_before_staff(true, false), "no ready staff: the Healing spell keeps its turn");
        assert!(!level6_potion_before_staff(false, true));
    }

    #[test]
    fn lava_is_a_forbidden_step_without_fire_immunity() {
        let mut st = BorgState::default();
        st.borg.trait_ = vec![0; BI_MAX as usize];
        assert!(lava_forbids_step(&st, &grid_of(FEAT_LAVA)));
        assert!(!lava_forbids_step(&st, &grid_of(FEAT_FLOOR)));
        // an immune Borg may step on it
        st.borg.trait_[BI_IFIRE as usize] = 1;
        assert!(!lava_forbids_step(&st, &grid_of(FEAT_LAVA)));
    }
}

#[cfg(test)]
mod rising_tests {
    use super::*;
    use crate::borg_headers::borg_trait_h::BI_MAX;

    /// A Borg rising to town on DL2, 100 turns into the level, 20 avoidance.
    fn rising() -> BorgState {
        let mut st = BorgState::default();
        st.borg.trait_ = vec![0; BI_MAX as usize];
        st.borg.trait_[BI_CDEPTH as usize] = 2;
        st.borg.goal.rising = true;
        st.borg.avoidance = 20;
        st.borg.time.now = 1100;
        st.borg.time.level = 1000;
        st
    }

    /// #483: while rising, a descent is held in low danger and early on the
    /// level, and released by real danger, the exploration budget, town or
    /// not rising.
    #[test]
    fn rising_holds_a_descent_until_danger_or_budget() {
        let hold = |st: &BorgState, danger| rising_holds_descent_with(st, danger, 300);
        assert!(hold(&rising(), 0));
        assert!(hold(&rising(), 20), "danger at avoidance x 10/10 still holds");
        assert!(!hold(&rising(), 21), "real danger lets the descent through");
        let mut st = rising();
        st.borg.time.now = st.borg.time.level + 300;
        assert!(!hold(&st, 0), "the exploration budget is spent");
        let mut st = rising();
        st.borg.goal.rising = false;
        assert!(!hold(&st, 0), "not rising");
        let mut st = rising();
        st.borg.trait_[BI_CDEPTH as usize] = 0;
        assert!(!hold(&st, 0), "in town");
    }

    /// #1357: compiled, the hold is off (C and borg-rs); it ships at 500.
    #[test]
    fn rising_hold_compiles_off() {
        assert_eq!(p(Param::caution_rising_explore_ticks), 0);
        assert!(!rising_holds_descent(&rising(), 0));
    }
}

#[cfg(test)]
mod town_scary_tests {
    use super::*;

    /// #604: only in town, and only with the switch on.
    #[test]
    fn town_is_never_scary_with_the_switch() {
        assert!(town_never_scary_with(1, 0));
        assert!(!town_never_scary_with(0, 0), "switch off");
        assert!(!town_never_scary_with(1, 1), "dungeon");
    }
}

#[cfg(test)]
mod breeder_tests {
    use super::*;
    use crate::borg_headers::borg_trait_h::BI_MAX;

    /// A CL3 Rogue on DL1 with 3 breeders known, no stairs known and
    /// nothing to escape with.
    fn cornered() -> BorgState {
        let mut st = BorgState::default();
        st.borg.trait_ = vec![0; BI_MAX as usize];
        st.borg.trait_[BI_CDEPTH as usize] = 1;
        st.borg.trait_[BI_CLEVEL as usize] = 3;
        st.borg.trait_[BI_CLASS as usize] = 6;
        st.borg.mon.breeders = 3;
        st
    }

    /// #503: breeders and no easy escape: stand; an escape in the pack
    /// (Phase Door, teleport, escape, recall), no breeders, town or the
    /// switch off: the C Borg's flees stay.
    #[test]
    fn breeders_without_an_easy_escape_make_the_borg_stand() {
        assert!(breeder_stand_with(&cornered(), 1, 5, -1, -1));
        assert!(!breeder_stand_with(&cornered(), 0, 5, -1, -1), "switch off");
        for t in [BI_APHASE, BI_ATELEPORT, BI_ATELEPORTLVL, BI_AESCAPE, BI_RECALL] {
            let mut st = cornered();
            st.borg.trait_[t as usize] = 1;
            assert!(!breeder_stand_with(&st, 1, 5, -1, -1), "escape {t} in the pack");
        }
        let mut st = cornered();
        st.borg.mon.breeders = 0;
        assert!(!breeder_stand_with(&st, 1, 5, -1, -1), "no breeders");
        let mut st = cornered();
        st.borg.trait_[BI_CDEPTH as usize] = 0;
        assert!(!breeder_stand_with(&st, 1, 5, -1, -1), "town");
    }

    /// #503 review: a free staircase within the steps is an easy escape,
    /// up or down; one step beyond is not.
    #[test]
    fn a_near_staircase_is_an_easy_escape() {
        let st = cornered();
        assert!(!breeder_stand_with(&st, 1, 5, 5, -1), "up staircase at the boundary");
        assert!(!breeder_stand_with(&st, 1, 5, -1, 5), "down staircase at the boundary");
        assert!(!breeder_stand_with(&st, 1, 5, 0, -1), "standing on a staircase");
        assert!(breeder_stand_with(&st, 1, 5, 6, 6), "both one step beyond");
        assert!(breeder_stand_with(&st, 1, 0, 1, 1), "steps 0: only a staircase underfoot counts");
    }

    /// #503 review: no retreat only while the danger is the breeders': a
    /// breeder within the radius and no other monster within the horizon.
    #[test]
    fn standing_needs_only_breeders_within_the_danger_horizon() {
        assert!(only_breeders_near(&[(1, 1, true)], 5, 20));
        assert!(only_breeders_near(&[(1, 1, true), (5, 4, true)], 5, 20));
        assert!(!only_breeders_near(&[], 5, 20), "no monster");
        assert!(!only_breeders_near(&[(6, 5, true)], 5, 20), "breeder beyond the radius");
        assert!(!only_breeders_near(&[(1, 1, true), (12, 10, false)], 5, 20), "a caster within the horizon");
        assert!(only_breeders_near(&[(1, 1, true), (21, 21, false)], 5, 20), "a monster beyond the horizon");
        // #510 re-review: a breather at (+14,+14) is engine distance 21 but
        // within borg_danger's reach (14): it vetoes.
        assert!(!only_breeders_near(&[(1, 1, true), (21, 14, false)], 5, 20), "a diagonal monster within reach");
        assert!(!only_breeders_near(&[(1, 1, false), (2, 2, true)], 5, 20), "a non-breeder adjacent");
    }

    /// The Borg's map of priest-1055640847's worm room (its last `Borg.map`,
    /// #544): `#` and `%` walls, ` ` unknown, everything else known floor,
    /// `w` a worm. The only way out is the corridor north to `>`.
    const WORM_ROOM: [&str; 28] = [
        "#                 #.#",
        "#                 #>#",
        "#                 #.#",
        "#                 #.#",
        "#                 #.#####",
        "#                 #.....#",
        "#                 #####.#",
        "#                     #.#",
        "#                     #.#######",
        "#                     #.......#",
        "#                     #######.##",
        "#                          %%..%",
        "#                          %.%.%",
        "#                          %%#.#",
        "#                            #.%",
        "#                            #.#",
        "#                            #.#",
        "#                            #.#",
        "#                            #&#",
        "#                            #.#",
        "#                            #.#",
        "#                      #######.#############",
        "#                      #.ww..w.ww.w.w..w.w.#",
        "#                      #..w.w.wwwww.wwww..w#",
        "#                      #....w.w.wwww.ww..w.#",
        "#                      #....w..&ww@wwww.w..#",
        "#                      #ww.w.www.wwwwwww...#",
        "#                      #.w.......w&w.w.....#",
    ];

    fn map_passable(map: &'static [&'static str]) -> impl Fn(i32, i32) -> bool {
        move |x, y| {
            y >= 0
                && (y as usize) < map.len()
                && x >= 0
                && map[y as usize].as_bytes().get(x as usize).is_some_and(|&c| !matches!(c, b'#' | b'%' | b' '))
        }
    }

    /// #881 part 2: a lattice pocket (squares linked only diagonally) under a
    /// corridor, the Borg at 3,5. The tip 2,6 is reached only through the
    /// Borg's grid: a dead end (mode 1). 6,6 is out of the way (farther than
    /// the Borg from the corridor), refused only by mode 2.
    #[test]
    fn retreat_refuses_the_pocket_tip_and_mode_2_the_grids_deeper_in() {
        const POCKET: [&str; 7] = [
            "#########",
            "#.......#",
            "####.####",
            "###,#,###",
            "####,####",
            "###,#,###",
            "##,###,##",
        ];
        let passable = map_passable(&POCKET);
        let out: Vec<loc> = (1..8).map(|x| loc { x, y: 1 }).collect();
        let borg = loc { x: 3, y: 5 };
        let map = exit_map(&passable, 9, 7, &out, borg);
        assert_eq!(map.at(3, 5).0, Some(4), "the Borg, four steps from the corridor");
        assert_eq!(map.at(4, 4).0, Some(3));
        let b = (3, 5);
        for mode in [1, 2] {
            assert!(exit_refuses(&map, mode, b, (2, 6)), "the tip, mode {mode}");
            assert!(!exit_refuses(&map, mode, b, (4, 4)), "toward the door, mode {mode}");
            assert!(!exit_refuses(&map, mode, b, (5, 5)), "as far as the Borg, mode {mode}");
            assert!(!exit_refuses(&map, mode, b, b), "its own grid, mode {mode}");
        }
        assert!(!exit_refuses(&map, 1, b, (6, 6)), "deeper, not a dead end");
        assert!(exit_refuses(&map, 2, b, (6, 6)), "deeper: farther from the way out");
        // With the Borg at 4,4 the whole branch behind it (3,5 and the tip)
        // is a dead end; with the Borg at 5,5 the tip is not.
        let map = exit_map(&passable, 9, 7, &out, loc { x: 4, y: 4 });
        assert!(exit_refuses(&map, 1, (4, 4), (3, 5)));
        assert!(exit_refuses(&map, 1, (4, 4), (2, 6)));
        let map = exit_map(&passable, 9, 7, &out, loc { x: 5, y: 5 });
        assert!(!exit_refuses(&map, 1, (5, 5), (2, 6)));
    }

    /// A lattice room (squares linked only diagonally) under a corridor, as
    /// the priest's room is: every square has two or more links.
    const LATTICE: [&str; 9] = [
        "###########",
        "#.........#",
        "#####.#####",
        "####,#,####",
        "###,#,#,###",
        "####,#,####",
        "###,#,#,###",
        "####,#,####",
        "###########",
    ];

    /// Review of #953, F1: in a lattice the corner square 3,6 keeps a second
    /// link (4,7) beside the Borg's (4,5), so mode 1 refuses nothing; mode 2
    /// refuses it, one step farther from the corridor than the Borg.
    #[test]
    fn in_a_lattice_room_mode_1_refuses_nothing_and_mode_2_the_corner() {
        let passable = map_passable(&LATTICE);
        let out: Vec<loc> = (1..10).map(|x| loc { x, y: 1 }).collect();
        let borg = loc { x: 4, y: 5 };
        let map = exit_map(&passable, 11, 9, &out, borg);
        assert_eq!(map.at(4, 5).0, Some(4));
        assert_eq!(map.at(3, 6).0, Some(5));
        let b = (4, 5);
        for at in [(3, 4), (5, 4), (3, 6), (5, 6)] {
            assert!(!exit_refuses(&map, 1, b, at), "mode 1, {at:?}");
        }
        assert!(exit_refuses(&map, 2, b, (3, 6)), "the corner, farther out");
        assert!(exit_refuses(&map, 2, b, (5, 6)), "deeper in");
        assert!(!exit_refuses(&map, 2, b, (3, 4)), "toward the door");
        assert!(!exit_refuses(&map, 2, b, (5, 4)), "toward the door");
    }

    /// Review of #953, F11: the gates of `RetreatExits::build`.
    #[test]
    fn the_dead_end_rule_is_inert_outside_its_gates() {
        let passable = map_passable(&LATTICE);
        let no_stair = |_: i32, _: i32| false;
        let gates = ExitGates { mode: 2, depth: 1, reach: 20, clear: 6 };
        let worm = [loc { x: 6, y: 7 }];
        let borg = loc { x: 4, y: 5 };
        let build = |gates, borg, breeders: &[loc]| RetreatExits::build(gates, borg, breeders, &passable, &no_stair, 11, 9);
        let exits = build(gates, borg, &worm).expect("in the room, a worm near: the rule is on");
        assert!(exits.refuses(5, 6) && !exits.refuses(5, 4));
        assert!(build(ExitGates { mode: 0, ..gates }, borg, &worm).is_none(), "mode 0");
        assert!(build(ExitGates { depth: 0, ..gates }, borg, &worm).is_none(), "in town");
        assert!(build(gates, borg, &[]).is_none(), "no breeder known");
        assert!(build(ExitGates { reach: 2, ..gates }, borg, &worm).is_none(), "the breeder out of reach");
        assert!(build(gates, loc { x: 8, y: 1 }, &worm).is_none(), "on the way out");
        assert!(build(ExitGates { clear: 30, ..gates }, borg, &worm).is_none(), "no way out known");
        // A staircase is a way out even next to the breeder.
        let stair = |x: i32, y: i32| (x, y) == (6, 5);
        let exits = RetreatExits::build(ExitGates { clear: 30, ..gates }, borg, &worm, &passable, &stair, 11, 9)
            .expect("the staircase is the way out");
        assert!(exits.refuses(3, 4), "away from the staircase, mode 2");
    }

    #[test]
    fn breeder_exits_of_the_worm_room_are_on_its_corridor() {
        let passable = map_passable(&WORM_ROOM);
        let mut worms = Vec::new();
        for (y, row) in WORM_ROOM.iter().enumerate() {
            for (x, c) in row.bytes().enumerate() {
                if c == b'w' {
                    worms.push(loc { x: x as i32, y: y as i32 });
                }
            }
        }
        let room = |at: loc| at.y >= 22;
        let mut exits = Vec::new();
        for y in 0..WORM_ROOM.len() as i32 {
            for x in 0..50 {
                if breeder_exit_grid(&passable, loc { x, y }, &worms, 6) {
                    exits.push(loc { x, y });
                }
            }
        }
        assert!(!exits.is_empty(), "the corridor has exits");
        for e in &exits {
            assert!(!room(*e), "no exit inside the room: {},{}", e.x, e.y);
            assert!(worms.iter().all(|w| engine::distance(*w, *e) >= 6), "beyond the radius: {},{}", e.x, e.y);
        }
        // The corridor's dead-end tip (its unknown end, above `>`) and the
        // room's corners and edges are not exits.
        for at in [loc { x: 19, y: 0 }, loc { x: 24, y: 22 }, loc { x: 43, y: 22 }, loc { x: 24, y: 27 }, loc { x: 30, y: 22 }] {
            assert!(!breeder_exit_grid(&passable, at, &[], 6), "{},{}", at.x, at.y);
        }
        // The doorway and the corridor are chokepoints.
        assert!(chokepoint(&passable, loc { x: 30, y: 21 }), "the doorway");
        assert!(chokepoint(&passable, loc { x: 30, y: 16 }), "the corridor");
        assert!(breeder_exit_grid(&passable, loc { x: 30, y: 16 }, &worms, 6), "the corridor, 6 grids up");
        assert!(exits.contains(&loc { x: 30, y: 16 }), "found by the scan");
    }

    /// #690: the crowd can be walked away from only when a monster is
    /// adjacent and every awake monster that moves is slower by the margin.
    #[test]
    fn a_crowd_is_slow_when_every_awake_mover_is_slower_by_the_margin() {
        let m = |reach, awake, still, energy| CrowdMonster { reach, awake, still, energy };
        // The case (borg-cemetery#78): yellow worm masses, speed 100 (energy
        // 5) against the Borg's 110 (energy 10), with a grey mushroom patch.
        let worms = [m(1, true, false, 5), m(1, true, false, 5), m(2, true, false, 5), m(1, true, true, 10)];
        assert!(slow_crowd(&worms, 10, 25), "the worm colony with a mushroom patch");
        assert!(!slow_crowd(&[m(1, true, false, 10)], 10, 25), "as fast as the Borg");
        assert!(!slow_crowd(&[m(1, true, false, 5), m(4, true, false, 20)], 10, 25), "a faster monster near holds it");
        assert!(slow_crowd(&[m(1, true, false, 5), m(4, false, false, 20)], 10, 25), "a faster one asleep does not");
        assert!(slow_crowd(&[m(1, true, true, 30)], 10, 25), "a fast one that never moves");
        // Speed 105 is energy 7: 10 against 7 clears a 25% margin, not 50%.
        assert!(slow_crowd(&[m(1, true, false, 7)], 10, 25), "105 at 25%");
        assert!(!slow_crowd(&[m(1, true, false, 7)], 10, 50), "105 at 50%");
        assert!(!slow_crowd(&[m(2, true, false, 5)], 10, 25), "none adjacent");
        assert!(!slow_crowd(&[], 10, 25), "no monster");
    }

    /// #690: a crowd exit is a chokepoint or a staircase, beyond the distance
    /// from every monster of the crowd; a room corner is not, unless it holds
    /// a staircase.
    #[test]
    fn crowd_exits_are_corridors_and_staircases_beyond_the_crowd() {
        const ROOM: [&str; 7] = [
            "##############",
            "#ww.........>#",
            "#w@w.........#",
            "#ww..........#",
            "#............####",
            "#................",
            "#################",
        ];
        let passable = map_passable(&ROOM);
        let stairs = |x: i32, y: i32| ROOM.get(y as usize).and_then(|r| r.as_bytes().get(x as usize)) == Some(&b'>');
        let mut crowd = Vec::new();
        for (y, row) in ROOM.iter().enumerate() {
            for (x, c) in row.bytes().enumerate() {
                if c == b'w' {
                    crowd.push(loc { x: x as i32, y: y as i32 });
                }
            }
        }
        assert!(crowd_exit_grid(&passable, &stairs, loc { x: 12, y: 1 }, &crowd, 6), "the staircase in the far corner");
        assert!(!crowd_exit_grid(&passable, &stairs, loc { x: 12, y: 4 }, &crowd, 6), "a room grid");
        assert!(!crowd_exit_grid(&passable, &stairs, loc { x: 12, y: 1 }, &crowd, 12), "the staircase within the distance");
        assert!(crowd_exit_grid(&passable, &stairs, loc { x: 13, y: 5 }, &crowd, 6), "the doorway on the east wall");
        assert!(!breeder_exit_grid(&passable, loc { x: 12, y: 1 }, &crowd, 6), "the breeder exit takes no staircase");
    }

    #[test]
    fn stair_scum_stops_under_any_threat() {
        assert!(!stair_scum_threat(false, 0, 14, 14, 0), "nothing near, full HP");
        assert!(stair_scum_threat(true, 0, 14, 14, 0), "the level is scary");
        assert!(stair_scum_threat(false, 4, 14, 14, 0), "Grip in view (ranger-2107852048, turn 191)");
        assert!(!stair_scum_threat(false, 4, 14, 14, 4), "danger at the limit");
        assert!(stair_scum_threat(false, 0, 6, 14, 0), "hurt");
    }

    #[test]
    fn rising_holds_a_flight_down_unless_in_real_danger() {
        assert!(rising_hold(0, 70), "nothing near");
        assert!(rising_hold(69, 70), "danger below the HP");
        assert!(!rising_hold(70, 70), "danger at the HP");
        assert!(!rising_hold(2000, 70), "a worm crowd");
    }

    /// Review of #550: the skip also ends the stair scum's own flow, so no
    /// `GOAL_TAKE` step follows it; other goals and the unthreatened case
    /// keep theirs.
    #[test]
    fn a_threat_cancels_the_stair_scum_flow() {
        let scum = || {
            let mut st = cornered();
            st.borg.trait_[BI_CURHP as usize] = 14;
            st.borg.trait_[BI_MAXHP as usize] = 14;
            st.borg.goal.type_0 = GOAL_TAKE as _;
            st
        };
        let mut st = scum();
        st.borg.mon.scary = true;
        assert!(stair_scum_threatened_with(&mut st, 1, 0, 0));
        assert_eq!(st.borg.goal.type_0, 0, "the scum flow is cancelled");

        let mut st = scum();
        assert!(stair_scum_threatened_with(&mut st, 1, 4, 0), "danger here");
        assert_eq!(st.borg.goal.type_0, 0);

        let mut st = scum();
        assert!(!stair_scum_threatened_with(&mut st, 1, 0, 0), "no threat");
        assert_eq!(i32::from(st.borg.goal.type_0), i32::from(GOAL_TAKE), "no threat: the scum goes on");

        let mut st = scum();
        st.borg.mon.scary = true;
        assert!(!stair_scum_threatened_with(&mut st, 0, 0, 0), "flag off");
        assert_eq!(i32::from(st.borg.goal.type_0), i32::from(GOAL_TAKE), "flag off: untouched");

        let mut st = scum();
        st.borg.mon.scary = true;
        st.borg.goal.type_0 = GOAL_FLEE as _;
        assert!(stair_scum_threatened_with(&mut st, 1, 0, 0));
        assert_eq!(i32::from(st.borg.goal.type_0), i32::from(GOAL_FLEE), "a flee flow is kept");
    }

    #[test]
    fn chokepoints_are_corridors_not_rooms() {
        const LIT_ROOM: [&str; 5] = ["#####", "#...#", "#...#", "#...#", "#####"];
        let passable = map_passable(&LIT_ROOM);
        for at in [loc { x: 1, y: 1 }, loc { x: 2, y: 1 }, loc { x: 2, y: 2 }] {
            assert!(!chokepoint(&passable, at), "corner, edge, middle: {},{}", at.x, at.y);
        }
        const CORRIDOR: [&str; 3] = ["####", "....", "####"];
        assert!(chokepoint(&map_passable(&CORRIDOR), loc { x: 1, y: 1 }), "a corridor");
        // A bend's corner is not one: its two neighbours touch diagonally,
        // and the flow steps across it.
        const BEND: [&str; 3] = ["#.##", "#..#", "####"];
        assert!(!chokepoint(&map_passable(&BEND), loc { x: 1, y: 1 }), "a bend's corner");
        const TIP: [&str; 3] = ["####", "#..#", "####"];
        assert!(!chokepoint(&map_passable(&TIP), loc { x: 1, y: 1 }), "a dead-end tip");
        const ALONE: [&str; 3] = ["###", "#.#", "###"];
        assert!(!chokepoint(&map_passable(&ALONE), loc { x: 1, y: 1 }), "an isolated grid");
    }

    /// #1770: leave at the sight of a breeder only when the danger is over
    /// the hunt's limit and no ranged attack meets it.
    #[test]
    fn an_unarmed_borg_leaves_a_dangerous_monster() {
        assert!(unarmed_leave_wanted(true, 34, 10, false), "worm at 34, limit 10, no missile");
        assert!(!unarmed_leave_wanted(true, 34, 10, true), "a ranged attack: hunt it");
        assert!(!unarmed_leave_wanted(true, 10, 10, false), "danger at the limit: the hunt takes it");
        assert!(!unarmed_leave_wanted(true, 2, 10, false), "a mouse: the hunt takes it");
        assert!(!unarmed_leave_wanted(false, 34, 10, false), "switch off");
    }

    /// #1770: the stand fights from a corridor grid (one step in from a
    /// doorway), not from the doorway, the room or a bend.
    #[test]
    fn corridor_stand_grids_are_corridors_not_doorways() {
        // The Priest's room: a door in the top wall, a corridor above it.
        const ROOM: [&str; 6] = ["###.###", "###.###", "###.###", "#.....#", "#.....#", "#######"];
        let passable = map_passable(&ROOM);
        assert!(corridor_grid(&passable, loc { x: 3, y: 1 }), "one step into the corridor");
        assert!(!corridor_grid(&passable, loc { x: 3, y: 0 }), "the known end is a tip: unknown counts as wall");
        assert!(chokepoint(&passable, loc { x: 3, y: 2 }), "the doorway is a chokepoint");
        assert!(!corridor_grid(&passable, loc { x: 3, y: 2 }), "but three room grids stand beside it");
        for at in [loc { x: 1, y: 3 }, loc { x: 3, y: 3 }, loc { x: 3, y: 4 }] {
            assert!(!corridor_grid(&passable, at), "room grid {},{}", at.x, at.y);
        }
        const BEND: [&str; 3] = ["#.##", "#..#", "####"];
        assert!(!corridor_grid(&map_passable(&BEND), loc { x: 1, y: 1 }), "a bend");
        assert!(!corridor_grid(&passable, loc { x: 0, y: 0 }), "a wall");
    }

    /// #1770: breeders take over a room with `adjacent` of them next to the
    /// Borg or `view` awake in view; a sleeping one or a pair does not.
    #[test]
    fn breeders_take_over_a_room_by_count() {
        assert!(!choke_taking_over(false, 0, 1, 2, 3), "one worm in view");
        assert!(!choke_taking_over(false, 1, 2, 2, 3), "a pair, one adjacent");
        assert!(choke_taking_over(false, 2, 2, 2, 3), "two adjacent");
        assert!(choke_taking_over(false, 0, 3, 2, 3), "three awake in view");
        assert!(choke_taking_over(false, 1, 5, 2, 3), "a colony");
    }

    /// #1770 (review of #1771): a stand that began on two adjacent breeders
    /// goes on after the first step leaves none adjacent and only two awake;
    /// without it the hunt walks the Borg back into the room.
    #[test]
    fn the_corridor_route_is_dropped_only_while_it_is_the_committed_flight() {
        assert!(choke_route_live(Some(7), 7, GOAL_FLEE), "still the committed flight");
        assert!(!choke_route_live(Some(7), 8, GOAL_FLEE), "another flow was committed since");
        assert!(!choke_route_live(Some(7), 7, 2), "the goal is no longer a flight");
        assert!(!choke_route_live(None, 7, GOAL_FLEE), "no corridor walk was made");
    }

    #[test]
    fn a_failed_replan_drops_only_the_stands_own_route() {
        assert_eq!(choke_failed_route(true, 7, 7), Some(7), "the old route, no new commit");
        assert_eq!(choke_failed_route(true, 7, 8), Some(8), "the old route, and a commit that failed after");
        assert_eq!(choke_failed_route(false, 7, 8), Some(8), "no old route, but this attempt committed one");
        assert_eq!(choke_failed_route(false, 7, 7), None, "no route of the stand's: another flight is left alone");
        // The route that follows is dropped only while it is the committed flight.
        assert!(choke_route_live(choke_failed_route(true, 7, 7), 7, GOAL_FLEE));
        assert!(!choke_route_live(choke_failed_route(false, 7, 7), 7, GOAL_FLEE));
    }

    #[test]
    fn a_retreat_under_way_goes_on_below_the_thresholds() {
        assert!(!choke_taking_over(false, 0, 2, 2, 3), "two awake, none adjacent: not taken over");
        assert!(choke_taking_over(true, 0, 2, 2, 3), "the same, with the retreat under way");
        assert_eq!(choke_step(choke_taking_over(true, 0, 2, 2, 3), false, 0, 0, 6), ChokeStep::Walk, "keeps walking to the corridor");
        assert_eq!(choke_step(choke_taking_over(true, 0, 2, 2, 3), true, 0, 0, 6), ChokeStep::Hold, "holds it once there");
        assert_eq!(choke_step(choke_taking_over(true, 0, 0, 2, 3), true, 0, 6, 6), ChokeStep::GiveUp, "and still gives up after the wait");
    }

    /// #1770: the stand's move from its counts: walk to a corridor while
    /// the breeders take over and the Borg is not in one, fight in it with
    /// one adjacent, hold up to the wait with none, then give up.
    #[test]
    fn corridor_stand_steps() {
        use ChokeStep::*;
        assert_eq!(choke_step(false, false, 0, 0, 6), Nothing, "not taking over: the hunt goes on");
        assert_eq!(choke_step(false, true, 1, 0, 6), Nothing, "not taking over, in a corridor");
        assert_eq!(choke_step(true, false, 0, 0, 6), Walk, "taking over, in the open");
        assert_eq!(choke_step(true, false, 3, 0, 6), Walk, "surrounded in the open: still back to the corridor");
        assert_eq!(choke_step(true, true, 1, 0, 6), Nothing, "in the corridor with one adjacent: borg_attack fights");
        assert_eq!(choke_step(true, true, 0, 0, 6), Hold, "in the corridor, none adjacent: wait");
        assert_eq!(choke_step(true, true, 0, 5, 6), Hold, "the last turn of the wait");
        assert_eq!(choke_step(true, true, 0, 6, 6), GiveUp, "nothing came");
        assert_eq!(choke_step(true, true, 0, 0, 0), GiveUp, "a wait of 0 never holds");
    }

    /// #503, #558: every class hunts while few breeders are known; the
    /// count (a class value) decides, and 0 or the switch off stops it.
    #[test]
    fn every_class_hunts_few_breeders() {
        assert!(breeder_hunt_with(&cornered(), 1, 4));
        assert!(!breeder_hunt_with(&cornered(), 0, 4), "switch off");
        assert!(!breeder_hunt_with(&cornered(), 1, 2), "too many breeders");
        assert!(!breeder_hunt_with(&cornered(), 1, 0), "count 0: no hunt");
        let mut high = cornered();
        high.borg.trait_[BI_CLEVEL as usize] = 10;
        assert!(!breeder_hunt_with(&high, 1, 4), "CL10: no hunt");
        for class in 0..9 {
            let mut st = cornered();
            st.borg.trait_[BI_CLASS as usize] = class;
            assert!(breeder_hunt_with(&st, 1, 4), "class {class}");
        }
    }

    /// #558 review: no engagement while ignoring, fleeing or scared.
    #[test]
    fn breeders_are_engaged_only_while_staying() {
        assert!(engaged_with(false, false, false));
        assert!(!engaged_with(true, false, false), "ignoring breeders");
        assert!(!engaged_with(false, true, false), "fleeing or leaving");
        assert!(!engaged_with(false, false, true), "scary monster");
    }
}

#[cfg(test)]
mod cornered_tests {
    use super::*;
    use crate::borg_headers::borg_trait_h::BI_MAX;

    /// A Blackguard on DL1 at 5 HP, nothing to escape with.
    fn trapped() -> BorgState {
        let mut st = BorgState::default();
        st.borg.trait_ = vec![0; BI_MAX as usize];
        st.borg.trait_[BI_CDEPTH as usize] = 1;
        st.borg.trait_[BI_CURHP as usize] = 5;
        st.borg.trait_[BI_CLASS as usize] = 8;
        st
    }

    /// #504: cornered with danger at or above the HP, a monster within the
    /// radius and no Phase Door, teleport or escape; not in town, not with
    /// an escape, not with the monster far or the danger low, not off.
    #[test]
    fn cornered_needs_danger_a_fight_and_no_escape() {
        let st = trapped();
        assert!(fight_cornered_with(&st, 5, 1, 10, 1, 2), "danger = HP, monster adjacent");
        assert!(!fight_cornered_with(&st, 4, 1, 10, 1, 2), "danger below the HP");
        assert!(fight_cornered_with(&st, 3, 1, 5, 1, 2), "half the HP at 5 tenths");
        assert!(!fight_cornered_with(&st, 5, 0, 10, 1, 2), "switch off");
        assert!(!fight_cornered_with(&st, 5, 1, 10, -1, 2), "no monster known");
        assert!(!fight_cornered_with(&st, 5, 1, 10, 3, 2), "monster beyond the radius");
        for t in [BI_APHASE, BI_ATELEPORT, BI_ATELEPORTLVL, BI_AESCAPE] {
            let mut st = trapped();
            st.borg.trait_[t as usize] = 1;
            assert!(!fight_cornered_with(&st, 5, 1, 10, 1, 2), "escape {t}");
        }
        let mut st = trapped();
        st.borg.trait_[BI_CDEPTH as usize] = 0;
        assert!(!fight_cornered_with(&st, 5, 1, 10, 1, 2), "town");
    }

    /// #504 (owner): a hard breeder fight boosts from danger at tenths x HP
    /// / 10; 0 = off; no danger, no boost.
    #[test]
    fn a_hard_breeder_fight_boosts() {
        let st = trapped();
        assert!(breeder_fight_hard_with(&st, 3, 5), "danger 3 >= half of 5 HP");
        assert!(!breeder_fight_hard_with(&st, 2, 5), "danger below half the HP");
        assert!(!breeder_fight_hard_with(&st, 9, 0), "off");
        assert!(!breeder_fight_hard_with(&st, 0, 5), "no danger");
    }

    /// #504 review: the boost order, each only while not active.
    #[test]
    fn boosts_come_in_order_and_skip_what_is_active() {
        use Boost::*;
        assert_eq!(
            boost_order(true, false, false, false, false, false, true),
            [FearCure, Speed, Heroism, Berserk, Blessing, MonsterConfusion]
        );
        assert_eq!(boost_order(false, false, false, false, false, false, false), [Speed, Heroism, Berserk, Blessing]);
        assert_eq!(boost_order(false, true, true, false, true, false, false), [Berserk]);
        assert_eq!(boost_order(false, true, true, true, true, true, true), [], "all active, hands already confusing");
    }

    #[test]
    fn heroism_spell_boosts_only_from_the_level_it_sets_hero() {
        // #883: Priest 399497898 at CL6 cast it five times at full HP.
        // #1584 review: the stairs prep reads the same test.
        let b = |clevel, level| super::heroism_spell_boosts(clevel, level, 10);
        assert!(!b(6, 20), "priest CL6: heal and fear cure only");
        assert!(!b(19, 20));
        assert!(b(20, 20), "priest CL20: 1+1d1 turns of HERO");
        assert!(!b(14, 15) && b(15, 15), "paladin from CL15");
        assert!(!b(50, 99), "no other class has the spell");
    }

    /// Review of #1584: energy a game turn is `extract_energy[speed]`
    /// (game-world.c:68-89): 10 at normal speed, 5 at speed 100, 1 at
    /// speed 60 or below.
    #[test]
    fn heroism_counts_only_when_it_outlasts_the_next_action() {
        let b = super::heroism_spell_boosts;
        assert!(b(20, 20, 10), "normal speed: 1 tick to the next action, HERO 2");
        assert!(!b(20, 20, 5), "speed 100: 2 ticks, a 2-tick HERO is gone");
        assert!(b(21, 20, 5), "CL21: HERO at least 3");
        assert!(!b(15, 15, 5) && b(16, 15, 5), "paladin, slowed");
        assert!(!b(20, 20, 9) && b(20, 20, 10), "9 a turn needs 12 game turns: 2 ticks");
        assert!(!b(25, 20, 1) && b(30, 20, 1), "speed 60: 10 ticks between actions");
        assert!(b(30, 20, 49), "fast: one tick");
        assert!(!b(19, 20, 49), "below the level, never");
    }

    #[test]
    fn melee_classes_fight_all_out() {
        for (class, melee) in [(0, true), (1, false), (2, false), (3, false), (4, false), (5, true), (6, true), (7, false), (8, true)] {
            let mut st = trapped();
            st.borg.trait_[BI_CLASS as usize] = class;
            assert_eq!(melee_class(&st), melee, "class {class}");
        }
    }
}

#[cfg(test)]
mod throw_first_tests {
    use super::throw_first_applies;

    /// #719: the order decision.
    #[test]
    fn throw_before_the_boost() {
        assert!(!throw_first_applies(0, true, false, || 10), "off");
        assert!(throw_first_applies(1, true, false, || 10), "cornered, closing in, a throw");
        assert!(!throw_first_applies(1, false, false, || 10), "mode 1: not the breeder or Phase rule boost");
        assert!(throw_first_applies(2, false, false, || 10), "mode 2: every boost");
        assert!(!throw_first_applies(1, true, true, || 10), "adjacent: buff");
        assert!(!throw_first_applies(1, true, false, || 0), "nothing reaches: buff");
        assert!(!throw_first_applies(1, true, true, || panic!("no dry run when adjacent")));
    }
}

#[cfg(test)]
mod flight_tuning_tests {
    use super::{danger_share_reaches, flight_goal, recall_cure_due, recall_cure_hurt_enough, GOAL_BORE, GOAL_FLEE};

    /// #753: the rising hold lets a hurt fleeing Borg down.
    #[test]
    fn a_hurt_flight_is_not_held() {
        use super::fleeing_hurt;
        assert!(fleeing_hurt(true, 2, 47, 50), "2 of 47 HP");
        assert!(!fleeing_hurt(true, 30, 47, 50));
        assert!(!fleeing_hurt(false, 2, 47, 50), "not fleeing");
        assert!(!fleeing_hurt(true, 2, 47, 0), "0: today");
    }

    /// #750: which stair flows are flights.
    #[test]
    fn flight_goals() {
        assert!(flight_goal(GOAL_FLEE, false));
        assert!(flight_goal(GOAL_BORE, true), "heading up while fleeing");
        assert!(!flight_goal(GOAL_BORE, false), "a calm bored walk keeps the danger limit");
        assert!(!flight_goal(1, true));
    }

    /// #747: a faster neighbour counts only when dangerous enough.
    #[test]
    fn a_fast_neighbour_needs_danger() {
        assert!(danger_share_reaches(8, 15, 50), "half the HP");
        assert!(!danger_share_reaches(1, 15, 50), "a fruit bat's bite");
        assert!(danger_share_reaches(0, 15, 0), "0: any danger counts");
    }

    /// #749: a Recall buy-time cure needs real HP lost.
    #[test]
    fn a_cure_needs_hp_lost() {
        assert!(recall_cure_hurt_enough(0, 15, 0), "0 = C: even at full HP");
        assert!(!recall_cure_hurt_enough(0, 15, 30), "full HP: no cure");
        assert!(!recall_cure_hurt_enough(4, 15, 30));
        assert!(recall_cure_hurt_enough(5, 15, 30));
    }

    /// #1678 (review of #1691 at d761bf5): at 175/300 HP (125 lost) the
    /// shipped 100 HP cure limit skipped the cure; a horde drinks.
    #[test]
    fn a_horde_cures_past_the_hp_limit() {
        assert!(!recall_cure_due(125, 300, 100, 30, false), "#749 outside a horde");
        assert!(recall_cure_due(125, 300, 100, 30, true));
        assert!(!recall_cure_due(60, 300, 100, 30, true), "still 30% lost first");
        assert!(recall_cure_due(90, 300, 100, 30, false));
    }
}

#[cfg(test)]
mod recall_tests {
    use super::*;

    /// #539: with no stairs, Recall waits for a ranged attack on a monster
    /// in view at range.
    #[test]
    fn a_ranged_target_comes_before_recall_without_stairs() {
        assert!(ranged_target(true, &[(true, 4, true)]), "Grip four grids up the corridor");
        assert!(!ranged_target(false, &[(true, 4, true)]), "nothing to throw or shoot");
        assert!(!ranged_target(true, &[(true, 1, true)]), "adjacent: melee's business");
        assert!(!ranged_target(true, &[(true, 4, false)]), "out of view");
        assert!(!ranged_target(true, &[(false, 4, true)]), "asleep");
        assert!(!ranged_target(true, &[]), "no monster");
    }

    /// #539 review: `borg_attack` on a scary level without stairs takes a
    /// monster only if `ranged_candidate` holds for it alone, so it targets
    /// exactly the monsters Recall and Phase Door wait for, not any monster
    /// the accumulated `adjacent_monster` happened to let through.
    #[test]
    fn the_attack_targets_the_monster_recall_waits_for() {
        let grip = (true, 4, true);
        let sleeper = (false, 5, true);
        let behind_wall = (true, 3, false);
        let next_to_me = (true, 1, true);
        let level = [sleeper, behind_wall, next_to_me, grip];
        let targets: Vec<_> = level.iter().filter(|&&m| ranged_target(true, &[m])).collect();
        assert_eq!(targets, vec![&grip], "only Grip, awake in view at range");
        assert!(ranged_target(true, &level), "so Recall waits");
        assert!(!ranged_target(true, &[sleeper, behind_wall, next_to_me]), "no candidate: Recall may go");
    }
}

#[cfg(test)]
mod flee_known_down_tests {
    use super::*;

    #[test]
    fn parked_stairs_are_taken_only_when_no_staircase_entered_the_flow() {
        assert!(only_parked(0, 1), "every known staircase parked");
        assert!(!only_parked(1, 1), "a free staircase entered the flow");
        assert!(only_parked(0, 2), "the free one was refused as icky: it does not count");
        assert!(!only_parked(0, 0), "none known");
    }

    /// #548: cornered means an adjacent moving monster, no escape item, and
    /// the danger here at or above the HP or surrounded.
    #[test]
    fn cornered_needs_an_adjacent_monster_no_escape_and_the_danger_or_a_surround() {
        assert!(cornered_shape(1, true, true, || false));
        assert!(cornered_shape(1, true, false, || true), "surrounded");
        assert!(!cornered_shape(1, true, false, || false), "neither");
        assert!(!cornered_shape(2, true, true, || true), "nothing adjacent");
        assert!(!cornered_shape(-1, true, true, || true), "no monster known");
        assert!(!cornered_shape(1, false, true, || true), "an escape in the pack");
        assert!(cornered_shape(1, true, true, || panic!("not asked when outmatched")));
    }

    /// #548: 0 keeps #545's any distance (the flow's 250); a cap is the
    /// flow's depth, never above 250.
    #[test]
    fn the_distance_cap_is_the_flow_depth() {
        assert_eq!(flee_down_depth(0), 250);
        assert_eq!(flee_down_depth(-3), 250);
        assert_eq!(flee_down_depth(40), 40);
        assert_eq!(flee_down_depth(1000), 250);
    }
}

#[cfg(test)]
mod breeder_avoid_tests {
    use super::*;

    /// #556: one mark per grid, with the latest time it was seen there.
    #[test]
    fn a_breeder_grid_keeps_its_latest_sighting() {
        let mut marks = Vec::new();
        remember_breeder(&mut marks, loc { x: 5, y: 7 }, 10);
        remember_breeder(&mut marks, loc { x: 5, y: 7 }, 30);
        remember_breeder(&mut marks, loc { x: 5, y: 7 }, 20);
        remember_breeder(&mut marks, loc { x: 6, y: 7 }, 25);
        assert_eq!(marks.len(), 2);
        assert_eq!(marks[0].1, 30, "the latest sighting wins");
        assert_eq!(marks[1].1, 25);
    }

    /// #556 (owner): the engine's breeding chance, and the colony stoppable
    /// while the kills outpace the weighted births.
    #[test]
    fn a_colony_is_stoppable_while_the_borg_kills_faster_than_it_breeds() {
        // 4 lone mice: 4 x 1/8 = 0.5 births a turn; one kill a turn.
        assert!(stoppable(0.5, 1.0, 100));
        assert!(!stoppable(0.5, 1.0, 200), "doubled for the walk: 1.0, not below 1");
        assert!(stoppable(0.4, 1.0, 200));
        // Two turns a kill: 0.5 kills a turn.
        assert!(!stoppable(0.3, 0.5, 200));
        assert!(!stoppable(0.0, 0.0, 200), "cannot hurt them");
        // The kills of one attack (borg_fight_attack::kill_fraction): a
        // finishing blow on a 1 HP mouse is a kill; a flask (7) on a 2 HP
        // mouse is one, not 3.5; a 2-damage whip on a 5 HP worm is 0.4.
        use crate::borg_fight_attack::kill_fraction;
        assert_eq!(kill_fraction(1, 1), 1.0);
        assert_eq!(kill_fraction(7, 2), 1.0);
        assert_eq!(kill_fraction(2, 5), 0.4);
        assert_eq!(kill_fraction(3, 0), 0.0, "no HP known");
        // Lost, but no staircase known: fight on; with one, flee.
        assert!(stand_against_breeders(false, false, false));
        assert!(stand_against_breeders(true, true, false), "nowhere to flee");
        assert!(!stand_against_breeders(true, false, false));
        assert!(!stand_against_breeders(false, true, true), "danger at or above the HP");
    }

    /// #556: the blocked grids are those within the radius (the engine's
    /// distance) of a mark, clipped to the map; none without a mark.
    #[test]
    fn grids_near_a_mark_are_blocked_within_the_radius() {
        let grid = |marks: &[(loc, BorgTime)], radius| {
            let mut b = vec![true; 3];
            breeder_block_grid(&mut b, marks, radius);
            b
        };
        assert!(grid(&[], 1).is_empty(), "the buffer is cleared");
        let at = |b: &[bool], x: i32, y: i32| b[(y * AUTO_MAX_X + x) as usize];
        let b = grid(&[(loc { x: 10, y: 10 }, 0)], 1);
        assert!(at(&b, 10, 10) && at(&b, 11, 11) && at(&b, 9, 10));
        assert!(!at(&b, 12, 10) && !at(&b, 10, 8));
        let b0 = grid(&[(loc { x: 10, y: 10 }, 0)], 0);
        assert!(at(&b0, 10, 10) && !at(&b0, 11, 10), "radius 0: only its own grid");
        // distance((10,10), (12,11)) = 2 + 1/2 = 2: inside radius 2
        let b2 = grid(&[(loc { x: 10, y: 10 }, 0)], 2);
        assert!(at(&b2, 12, 11) && !at(&b2, 12, 12), "the engine's distance, not the square");
        let corner = grid(&[(loc { x: 0, y: 0 }, 0)], 3);
        assert!(at(&corner, 0, 0) && at(&corner, 2, 1));
        let far = grid(&[(loc { x: AUTO_MAX_X - 1, y: AUTO_MAX_Y - 1 }, 0)], 2);
        assert!(at(&far, AUTO_MAX_X - 1, AUTO_MAX_Y - 1) && at(&far, AUTO_MAX_X - 3, AUTO_MAX_Y - 1));
    }

    /// #556: with the switches off (compiled 0) nothing is remembered,
    /// nothing blocks, and the stand and hunt decisions are #503's and #558's.
    #[test]
    fn with_the_switches_off_nothing_changes() {
        let mut st = BorgState::default();
        note_breeders(&mut st);
        note_breeders_stoppable(&mut st);
        assert!(st.borg.breeder_marks.is_empty() && st.borg.breeder_block.is_empty());
        assert!(!near_known_breeder(&st, 5, 5));
        assert_eq!(breeders_stoppable(&st), None);
        assert!(!st.borg.breeders_lost && !st.borg.breeders_in_danger);
        // A block outside a flight is never built; a set one is honoured.
        st.borg.breeder_block = vec![false; (AUTO_MAX_X * AUTO_MAX_Y) as usize];
        st.borg.breeder_block[(5 * AUTO_MAX_X + 5) as usize] = true;
        assert!(near_known_breeder(&st, 5, 5) && !near_known_breeder(&st, 6, 6));
        assert!(!near_known_breeder(&st, -1, 5) && !near_known_breeder(&st, AUTO_MAX_X, 5), "off the map");
    }
}

#[cfg(test)]
mod ranged_target_tests {
    /// #852: the protection for each blow effect, as `borg_danger_one_kill`.
    #[test]
    fn effect_protections() {
        use super::effect_protection;
        use crate::borg_headers::borg_trait_h::{BI_FRACT, BI_RBLIND, BI_RCONF, BI_RFEAR, BI_RPOIS};
        assert_eq!(effect_protection(b"PARALYZE"), Some(BI_FRACT));
        assert_eq!(effect_protection(b"CONFUSE"), Some(BI_RCONF));
        assert_eq!(effect_protection(b"POISON"), Some(BI_RPOIS));
        assert_eq!(effect_protection(b"BLIND"), Some(BI_RBLIND));
        assert_eq!(effect_protection(b"TERRIFY"), Some(BI_RFEAR));
        for e in [&b"LOSE_STR"[..], b"LOSE_CON", b"LOSE_WIS", b"EAT_LIGHT", b"EAT_FOOD", b"EXP_10", b"DISENCHANT", b"ACID", b"HALLU", b"HURT"] {
            assert_eq!(effect_protection(e), None, "{}", String::from_utf8_lossy(e));
        }
    }

    /// #852: the scary list's ranged entries, with and without each protection
    /// (monster.txt's blows for the shipped entries).
    #[test]
    fn listed_with_resists() {
        use super::{not_protected_from_all, unprotected_annoying};
        use crate::borg_headers::borg_trait_h::{BI_FRACT, BI_RBLIND, BI_RCONF, BI_RFEAR, BI_RPOIS};
        let none = |_: u32| false;
        let with = |t: u32| move |bi: u32| bi == t;
        let cases: [(&str, &[&[u8]], Option<u32>); 6] = [
            ("floating eye", &[b"PARALYZE"], Some(BI_FRACT)),
            ("grey mushroom patch", &[b"CONFUSE"], Some(BI_RCONF)),
            ("yellow mushroom patch", &[b"TERRIFY"], Some(BI_RFEAR)),
            ("spotted mushroom patch", &[b"POISON"], Some(BI_RPOIS)),
            ("bloodshot eye", &[b"BLIND"], Some(BI_RBLIND)),
            ("rot jelly", &[b"EAT_FOOD", b"LOSE_WIS"], None),
        ];
        for (name, blows, prot) in cases {
            assert!(not_protected_from_all(blows, none), "{name}: kept without protection");
            match prot {
                Some(t) => {
                    assert!(!not_protected_from_all(blows, with(t)), "{name}: protected, fought");
                    for other in [BI_FRACT, BI_RCONF, BI_RPOIS, BI_RBLIND, BI_RFEAR].into_iter().filter(|&o| o != t) {
                        assert!(not_protected_from_all(blows, with(other)), "{name}: another protection does not help");
                    }
                }
                None => assert!(not_protected_from_all(blows, |_| true), "{name}: no protection exists"),
            }
        }
        // A blow protected and one not: still kept.
        assert!(not_protected_from_all(&[b"POISON", b"CONFUSE"], with(BI_RPOIS)));
        assert!(!not_protected_from_all(&[b"POISON", b"CONFUSE"], |bi| bi == BI_RPOIS || bi == BI_RCONF));
        // Plain damage beside a protected blow does not keep it; alone it does.
        assert!(!not_protected_from_all(&[b"HURT", b"PARALYZE"], with(BI_FRACT)));
        assert!(not_protected_from_all(&[b"HURT"], |_| true), "only plain damage: kept, as listed");
        assert!(not_protected_from_all(&[], |_| true), "no blows: kept, as listed");
        // Mode 2's check: plain damage is never annoying.
        assert!(!unprotected_annoying(&[b"HURT"], none));
        assert!(unprotected_annoying(&[b"CONFUSE"], none));
        assert!(!unprotected_annoying(&[b"CONFUSE"], with(BI_RCONF)));
        assert!(unprotected_annoying(&[b"LOSE_STR"], |_| true));
    }

    /// Review of #1126: temporary poison resistance protects, as in
    /// `borg_danger_one_kill`; it protects from nothing else.
    #[test]
    fn temporary_poison_resistance() {
        use super::{not_protected_from_all, protected, unprotected_annoying};
        use crate::borg_headers::borg_trait_h::{BI_MAX, BI_RCONF, BI_RPOIS};
        let mut st = crate::state::BorgState::default();
        st.borg.trait_ = vec![0; BI_MAX as usize];
        let spotted: &[&[u8]] = &[b"POISON"];
        assert!(!protected(&st, BI_RPOIS));
        assert!(not_protected_from_all(spotted, |bi| protected(&st, bi)), "no resistance: kept");
        st.borg.temp.res_pois = true;
        assert!(protected(&st, BI_RPOIS), "temporary only");
        assert!(!protected(&st, BI_RCONF), "poison only");
        assert!(!not_protected_from_all(spotted, |bi| protected(&st, bi)), "the spotted mushroom patch is fought");
        assert!(!unprotected_annoying(spotted, |bi| protected(&st, bi)), "mode 2's check too");
        assert!(not_protected_from_all(&[b"CONFUSE"], |bi| protected(&st, bi)), "a grey mushroom patch still kept");
        st.borg.temp.res_pois = false;
        st.borg.trait_[BI_RPOIS as usize] = 1;
        assert!(!not_protected_from_all(spotted, |bi| protected(&st, bi)), "the permanent one");
    }
}

#[cfg(test)]
mod breeder_policy_tests {
    use super::{
        breeder_level_full, clear_breeder_rate_colony, leave_births_percent, lost_recall,
        stoppable, withdraw_rate_leave, Borg,
    };

    #[test]
    fn a_cleared_breeder_colony_resets_both_pending_streaks() {
        let mut borg = Borg { breeders_behind: 4, breeders_leave_behind: 4, ..Borg::default() };
        borg.mon.breeders = 1;
        assert!(!clear_breeder_rate_colony(&mut borg, true));
        assert_eq!((borg.breeders_behind, borg.breeders_leave_behind), (4, 4));

        borg.mon.breeders = 0;
        assert!(!clear_breeder_rate_colony(&mut borg, false));
        assert_eq!((borg.breeders_behind, borg.breeders_leave_behind), (4, 4));

        assert!(!clear_breeder_rate_colony(&mut borg, true));
        assert_eq!((borg.breeders_behind, borg.breeders_leave_behind), (0, 0));
    }

    #[test]
    fn a_cleared_breeder_colony_only_withdraws_its_own_leave() {
        let mut borg = Borg::default();
        borg.goal.leaving = true;
        assert!(!clear_breeder_rate_colony(&mut borg, true));
        assert!(borg.goal.leaving);

        borg.breeder_rate_leaving = true;
        assert!(clear_breeder_rate_colony(&mut borg, true));
        assert!(!borg.breeder_rate_leaving && !borg.goal.leaving);

        borg.goal.leaving = true;
        borg.goal.fleeing = true;
        borg.breeders_lost = true;
        borg.breeder_rate_leaving = true;
        assert!(!clear_breeder_rate_colony(&mut borg, true));
        assert!(!borg.breeder_rate_leaving);
        assert!(borg.goal.leaving && borg.goal.fleeing && borg.breeders_lost);
    }

    /// #1740: the leave threshold is the flight's divided by the fraction.
    #[test]
    fn the_leave_threshold_is_a_fraction_of_the_flight() {
        assert_eq!(leave_births_percent(200, 50), 400, "half");
        assert_eq!(leave_births_percent(200, 33), 606, "a third");
        assert_eq!(leave_births_percent(200, 100), 200, "leave and flee at once");
        assert_eq!(leave_births_percent(200, 0), 20_000, "clamped to 1");
    }

    /// #1740: a colony the Borg still outkills twice over, but not four
    /// times, makes it leave and not flee; one that outbreeds that makes it
    /// do both.
    #[test]
    fn between_the_thresholds_the_borg_leaves_and_does_not_flee() {
        let leave = leave_births_percent(200, 50);
        // 0.3 births, 1.0 kills a turn: 0.6 < 1.0 (no flight), 1.2 >= 1.0 (leave).
        assert!(stoppable(0.3, 1.0, 200));
        assert!(!stoppable(0.3, 1.0, leave));
        // 0.1 births: neither.
        assert!(stoppable(0.1, 1.0, 200) && stoppable(0.1, 1.0, leave));
        // 0.6 births: both.
        assert!(!stoppable(0.6, 1.0, 200) && !stoppable(0.6, 1.0, leave));
    }

    /// #1740: the rate leave is withdrawn only while it is not a flight.
    #[test]
    fn the_rate_leave_is_withdrawn_only_without_a_flight() {
        assert!(withdraw_rate_leave(true, false));
        assert!(!withdraw_rate_leave(true, true), "fleeing stays");
        assert!(!withdraw_rate_leave(false, false), "nothing to withdraw");
    }

    /// #722: the level is full above the class's count, from policy 3.
    #[test]
    fn full_level() {
        assert!(breeder_level_full(3, 8, 7), "a warrior with 8 known");
        assert!(!breeder_level_full(3, 7, 7), "7 a warrior still clears");
        assert!(!breeder_level_full(2, 20, 4), "below policy 3 no count loses");
        assert!(!breeder_level_full(-1, 20, 4), "the switches as set");
    }

    /// #722: on a lost level Recall waits for the search, then is due.
    #[test]
    fn recall_after_the_search() {
        assert_eq!(lost_recall(3, true, 1_000, 1_100, 500), (true, false), "searching");
        assert_eq!(lost_recall(3, true, 1_000, 1_500, 500), (false, true), "due");
        assert_eq!(lost_recall(3, true, 1_000, 1_000, 0), (false, true), "0: at once");
        assert_eq!(lost_recall(3, false, 0, 9_000, 500), (false, false), "not lost");
        assert_eq!(lost_recall(2, true, 1_000, 9_000, 500), (false, false), "below 3");
    }
}

#[cfg(test)]
mod breeder_pause_tests {
    use super::stand_paused;

    /// #722 lead b: a pause is a stoppable, unlost level in danger this think.
    #[test]
    fn pause() {
        assert!(stand_paused(true, false, true, true));
        assert!(!stand_paused(true, true, true, true), "a lost level is not a pause");
        assert!(!stand_paused(true, false, false, true), "no danger: standing");
        assert!(!stand_paused(false, false, true, true), "stoppable off: C");
        assert!(!stand_paused(true, false, true, false), "no breeders");
    }
}

// borg-reborn-rs (#781): an unseen occupant is an observation, not a race
// guessed from the engine. Only a queued movement plus melee feedback plus
// an unchanged position establishes its grid. See player-attack.c:738-743,
// :767, :840-860 (574b618c), mon-desc.h:45 and mon-desc.c:143-165.
#[derive(Clone, Default)]
pub struct UnseenBumps {
    step: Option<(loc, loc, bool)>,
    shot: Option<UnseenOilShot>,
    grids: Vec<UnseenBump>,
}

#[derive(Clone, Copy)]
struct UnseenOilShot {
    grid: loc,
    dead: bool,
    resolved: bool,
}

#[derive(Clone)]
struct UnseenBump {
    grid: loc,
    at: i32,
    throws: i32,
    detection_read: bool,
}

fn same_grid(a: loc, b: loc) -> bool { a.x == b.x && a.y == b.y }

fn bump_recent(now: i32, at: i32, turns: i32) -> bool {
    turns > 0 && now >= at && now - at < turns
}

pub(crate) fn unseen_bump_step(st: &mut BorgState, x: i32, y: i32) {
    let usable = p(Param::caution_unseen_bump_turns) > 0 && st.borg.tr(BI_CDEPTH) > 0
        && st.borg.tr(BI_ISCONFUSED) == 0 && st.borg.tr(BI_ISIMAGE) == 0
        && st.borg.tr(BI_ISBLIND) == 0;
    st.borg.unseen_bumps.step = usable.then_some((st.borg.c, loc { x, y }, false));
}

pub(crate) fn unseen_melee_message(msg: &[u8]) -> bool {
    // Every melee verb at 574b618c: player-attack.c plus brand.txt,
    // slay.txt and shape.txt. Ranged feedback starts "Your", not "You".
    const VERBS: &[&[u8]] = &[
        b"bite",
        b"burn",
        b"chill",
        b"claw",
        b"clout",
        b"corrode",
        b"crush",
        b"cuff",
        b"dissolve",
        b"fail to harm",
        b"fiercely smite",
        b"freeze",
        b"hit",
        b"miss",
        b"peck",
        b"poison",
        b"punch",
        b"scratch",
        b"shock",
        b"sicken",
        b"singe",
        b"slash",
        b"smite",
        b"strike",
        b"swipe",
        b"tear",
        b"thump",
        b"zap",
    ];
    let Some(rest) = msg.strip_prefix(b"You ") else { return false };
    VERBS.iter().any(|verb| rest.strip_prefix(*verb).is_some_and(|who| {
        [b" something".as_slice(), b" someone"].iter().any(|name| {
            who.strip_prefix(*name).is_some_and(|tail| tail.starts_with(b".") || tail.starts_with(b" ("))
        })
    }))
}

pub(crate) fn unseen_bump_message(st: &mut BorgState, msg: &[u8]) {
    if unseen_melee_message(msg) {
        if let Some((_, _, hit)) = &mut st.borg.unseen_bumps.step { *hit = true; }
    }
    // Oil is a single-target throw into the adjacent square (not an area
    // spell). Its unseen victim's death identifies the now-cleared grid.
    if [b"It dies.".as_slice(), b"Something dies.", b"Someone dies.", b"It is destroyed."].contains(&msg) {
        if let Some(shot) = &mut st.borg.unseen_bumps.shot { shot.dead = true; }
    }
    // Explicit throw completion: a miss must not carry its attribution
    // into another command. The pinned oil object always breaks.
    if msg == b"The Flask of oil breaks." {
        if let Some(shot) = &mut st.borg.unseen_bumps.shot { shot.resolved = true; }
    }
}

/// Consume the command's evidence once, after the observed position changed.
/// A successful (possibly confused) move cannot mark its intended grid.
fn finish_bump(bumps: &mut UnseenBumps, pos: loc, now: i32, turns: i32) -> Option<loc> {
    bumps.grids.retain(|b| bump_recent(now, b.at, turns) && !same_grid(b.grid, pos));
    if let Some(shot) = bumps.shot {
        if shot.dead { bumps.grids.retain(|b| !same_grid(b.grid, shot.grid)); }
        if shot.dead || shot.resolved || !bumps.grids.iter().any(|b| same_grid(b.grid, shot.grid)) {
            bumps.shot = None;
        }
    }
    let (from, grid, hit) = bumps.step.take()?;
    if turns == 0 || !hit || !same_grid(from, pos) { return None; }
    if let Some(b) = bumps.grids.iter_mut().find(|b| same_grid(b.grid, grid)) {
        b.at = now;
    } else {
        bumps.grids.push(UnseenBump { grid, at: now, throws: 0, detection_read: false });
    }
    Some(grid)
}

pub(crate) fn unseen_bump_update(st: &mut BorgState) {
    let turns = p(Param::caution_unseen_bump_turns);
    if let Some(shot) = st.borg.unseen_bumps.shot.filter(|s| s.dead) {
        borg_note(st, &format!("# Unseen bump cleared: oil killed occupant ({},{})", shot.grid.y, shot.grid.x));
    }
    if let Some(g) = finish_bump(&mut st.borg.unseen_bumps, st.borg.c, engine::game_turn(), turns) {
        st.borg.goal.type_0 = 0;
        borg_note(st, &format!("# Unseen bump: ({},{}) occupied for {turns} game turns", g.y, g.x));
    }
}

pub(crate) fn unseen_bump_blocked(st: &BorgState, x: i32, y: i32) -> bool {
    let turns = p(Param::caution_unseen_bump_turns);
    turns > 0 && (x, y) != (st.borg.c.x, st.borg.c.y)
        && st.borg.unseen_bumps.grids.iter().any(|b| b.grid.x == x && b.grid.y == y
            && bump_recent(engine::game_turn(), b.at, turns))
}

fn bump_heal_due(hp: i32, max: i32, percent: i32) -> bool {
    percent > 0 && hp * 100 < max * percent
}

/// Before a desperate stair walk: cures do not require the unknown monster
/// to have a race (and therefore an estimated danger). Detection is tried
/// once per observation; oil is bounded per grid; then a Phase Door. None
/// of these invents a monster index, HP, armour or a clear target.
fn unseen_bump_response(st: &mut BorgState, danger: i32) -> bool {
    let turns = p(Param::caution_unseen_bump_turns);
    if turns == 0 || st.borg.tr(BI_CDEPTH) == 0 { return false; }
    let now = engine::game_turn();
    let Some(i) = st.borg.unseen_bumps.grids.iter().position(|b| {
        bump_recent(now, b.at, turns) && engine::distance(st.borg.c, b.grid) == 1
            && st.cave.grid(b.grid.x, b.grid.y).kill == 0
    }) else { return false };
    if bump_heal_due(st.borg.tr(BI_CURHP), st.borg.tr(BI_MAXHP), p(Param::caution_unseen_bump_heal_hp_percent))
        && (borg_quaff_potion(st, st.item_val.sv_potion_cure_light)
            || borg_quaff_potion(st, st.item_val.sv_potion_cure_serious)
            || borg_quaff_potion(st, st.item_val.sv_potion_cure_critical))
    {
        borg_note(st, "# Healing before stairs: an unseen monster blocks the step");
        return true;
    }
    if p(Param::caution_unseen_bump_response) == 0 { return false; }
    if !st.borg.unseen_bumps.grids[i].detection_read
        && crate::borg_fight_defend::unseen_detection_safe(st, danger)
        && borg_read_scroll(st, st.item_val.sv_scroll_detect_invis)
    {
        st.borg.unseen_bumps.grids[i].detection_read = true;
        borg_note(st, "# Detect Invisible: an unseen monster blocks the step");
        return true;
    }
    let g = st.borg.unseen_bumps.grids[i].grid;
    if st.borg.tr(BI_ISCONFUSED) == 0 && st.borg.tr(BI_ISBLIND) == 0 && st.borg.tr(BI_ISIMAGE) == 0
        && st.borg.unseen_bumps.grids[i].throws < p(Param::caution_unseen_bump_throw_tries)
        && crate::borg_fight_attack::throw_at_unseen_bump(st, g)
    {
        st.borg.unseen_bumps.grids[i].throws += 1;
        st.borg.unseen_bumps.shot = Some(UnseenOilShot { grid: g, dead: false, resolved: false });
        return true;
    }
    // borg-reborn-rs (#878): a Phase Door only for a fresh bump, and only
    // with danger here (both off at 0).
    let age = now - st.borg.unseen_bumps.grids[i].at;
    if let Some(why) = unseen_phase_refusal(age, danger,
        p(Param::caution_unseen_bump_phase_turns), p(Param::caution_unseen_bump_phase_min_danger))
    {
        borg_note(st, &format!("# Phase (unseen bump): no, {why} (#878)"));
        return false;
    }
    // The ordinary adjacent-monster rule cannot rate a monster with no
    // known race. This site's explicit, bounded bump evidence is its gate.
    if crate::borg_escape::unseen_bump_phase(st, danger) {
        st.borg.escapes = st.borg.escapes.wrapping_add(1);
        st.borg.goal.type_0 = 0;
        return true;
    }
    false
}

/// borg-reborn-rs (#878): why the unseen-bump Phase Door is refused, if it
/// is: the bump `age` game turns old over `max_age`, or the danger here
/// under `min_danger` (each off at 0).
fn unseen_phase_refusal(age: i32, danger: i32, max_age: i32, min_danger: i32) -> Option<String> {
    if max_age > 0 && age > max_age {
        Some(format!("the bump is {age} game turns old (more than {max_age})"))
    } else if min_danger > 0 && danger < min_danger {
        Some(format!("danger {danger} under {min_danger}"))
    } else {
        None
    }
}

#[cfg(test)]
mod unseen_bump_tests {
    use super::*;

    /// #878: the Mage 461220874's second unseen-bump Phase Door came 132
    /// game turns after the bump, at danger 0.
    #[test]
    fn the_unseen_bump_phase_needs_a_fresh_bump_and_danger() {
        assert!(unseen_phase_refusal(132, 0, 0, 0).is_none(), "both off: today's play");
        assert!(unseen_phase_refusal(132, 0, 20, 0).is_some(), "an old bump");
        assert!(unseen_phase_refusal(20, 0, 20, 0).is_none(), "a fresh one");
        assert!(unseen_phase_refusal(0, 1, 0, 5).is_some(), "danger 1 under 5");
        assert!(unseen_phase_refusal(0, 5, 0, 5).is_none());
    }
    fn pos(x: i32, y: i32) -> loc { loc { x, y } }
    #[test]
    fn only_unseen_player_melee_is_evidence() {
        for msg in [b"You fail to harm something.".as_slice(), b"You miss someone.", b"You hit something (3)."] {
            assert!(unseen_melee_message(msg));
        }
        for msg in [b"Something touches you.".as_slice(), b"You hit the kobold.", b"You feel something give way!", b"You hit someone's sword."] {
            assert!(!unseen_melee_message(msg));
        }
    }
    #[test]
    fn failed_step_is_consumed_and_expires_without_renewing_itself() {
        let mut bumps = UnseenBumps::default();
        bumps.step = Some((pos(40,35), pos(40,34), true));
        assert!(finish_bump(&mut bumps, pos(40,35), 36669, 100).is_some());
        assert_eq!(bumps.grids.len(), 1);
        assert!(finish_bump(&mut bumps, pos(40,35), 36768, 100).is_none());
        assert_eq!(bumps.grids.len(), 1);
        finish_bump(&mut bumps, pos(40,35), 36769, 100);
        assert!(bumps.grids.is_empty());
    }
    #[test]
    fn successful_movement_no_feedback_and_switch_off_never_mark_a_grid() {
        for (pos, hit, turns) in [(pos(40,34), true, 100), (pos(40,35), false, 100), (pos(40,35), true, 0)] {
            let mut bumps = UnseenBumps::default();
            bumps.step = Some((self::pos(40,35), self::pos(40,34), hit));
            assert!(finish_bump(&mut bumps, pos, 36669, turns).is_none());
            assert!(bumps.grids.is_empty());
            assert!(bumps.step.is_none());
        }
    }
    #[test]
    fn revisiting_a_grid_clears_it_and_repeated_bumps_keep_the_response_budget() {
        let mut bumps = UnseenBumps::default();
        bumps.step = Some((pos(40,35), pos(40,34), true));
        finish_bump(&mut bumps, pos(40,35), 100, 100);
        bumps.grids[0].throws = 3;
        bumps.grids[0].detection_read = true;
        bumps.step = Some((pos(40,35), pos(40,34), true));
        finish_bump(&mut bumps, pos(40,35), 110, 100);
        assert_eq!(bumps.grids[0].throws, 3);
        assert!(bumps.grids[0].detection_read);
        finish_bump(&mut bumps, pos(40,34), 120, 100);
        assert!(bumps.grids.is_empty());
    }
    #[test]
    fn emergency_cure_has_a_strict_configured_hp_boundary() {
        assert!(bump_heal_due(21, 44, 50));
        assert!(!bump_heal_due(22, 44, 50));
        assert!(!bump_heal_due(1, 44, 0));
        assert!(!bump_recent(99, 100, 100));
    }
}

#[cfg(test)]
mod unseen_bump_kill_tests {
    use super::*;
    #[test]
    fn a_directional_oil_kill_clears_only_its_grid() {
        let mut st = BorgState::default();
        st.borg.unseen_bumps.grids = vec![
            UnseenBump { grid: loc { x: 40, y: 34 }, at: 100, throws: 1, detection_read: false },
            UnseenBump { grid: loc { x: 41, y: 35 }, at: 100, throws: 0, detection_read: false },
        ];
        // An unassociated death cannot clear an inferred occupant.
        unseen_bump_message(&mut st, b"It dies.");
        finish_bump(&mut st.borg.unseen_bumps, loc { x: 40, y: 35 }, 110, 100);
        assert_eq!(st.borg.unseen_bumps.grids.len(), 2);
        st.borg.unseen_bumps.shot = Some(UnseenOilShot { grid: loc { x: 40, y: 34 }, dead: false, resolved: false });
        unseen_bump_message(&mut st, b"It dies.");
        finish_bump(&mut st.borg.unseen_bumps, loc { x: 40, y: 35 }, 120, 100);
        assert_eq!(st.borg.unseen_bumps.grids.len(), 1);
        assert_eq!(st.borg.unseen_bumps.grids[0].grid.x, 41);
        assert!(st.borg.unseen_bumps.shot.is_none());
    }
}


#[cfg(test)]
mod unseen_melee_vocabulary_tests {
    use super::unseen_melee_message;
    #[test]
    fn all_engine_brand_slay_and_shape_melee_verbs_are_recognized() {
        for (data, prefix) in [
            (include_str!("../../engine/angband/lib/gamedata/brand.txt"), "verb:"),
            (include_str!("../../engine/angband/lib/gamedata/slay.txt"), "melee-verb:"),
            (include_str!("../../engine/angband/lib/gamedata/shape.txt"), "blow:"),
        ] {
            for verb in data.lines().filter_map(|line| line.strip_prefix(prefix)) {
                assert!(unseen_melee_message(format!("You {verb} something.").as_bytes()), "{verb}");
                assert!(!unseen_melee_message(format!("Your weapon {verb} something.").as_bytes()));
            }
        }
    }
}

#[cfg(test)]
mod unseen_oil_lifecycle_tests {
    use super::*;
    fn pending() -> BorgState {
        let mut st = BorgState::default();
        let grid = loc { x: 40, y: 34 };
        st.borg.unseen_bumps.grids.push(UnseenBump { grid, at: 100, throws: 1, detection_read: false });
        st.borg.unseen_bumps.shot = Some(UnseenOilShot { grid, dead: false, resolved: false });
        st
    }
    #[test]
    fn pending_shot_survives_an_intermediate_update_until_feedback() {
        let mut st = pending();
        finish_bump(&mut st.borg.unseen_bumps, loc { x: 40, y: 35 }, 110, 100);
        assert!(st.borg.unseen_bumps.shot.is_some());
        unseen_bump_message(&mut st, b"It dies.");
        unseen_bump_message(&mut st, b"The Flask of oil breaks.");
        finish_bump(&mut st.borg.unseen_bumps, loc { x: 40, y: 35 }, 120, 100);
        assert!(st.borg.unseen_bumps.grids.is_empty());
        assert!(st.borg.unseen_bumps.shot.is_none());
    }
    #[test]
    fn a_resolved_miss_cannot_claim_a_later_unrelated_death() {
        let mut st = pending();
        unseen_bump_message(&mut st, b"The Flask of oil breaks.");
        finish_bump(&mut st.borg.unseen_bumps, loc { x: 40, y: 35 }, 110, 100);
        assert!(st.borg.unseen_bumps.shot.is_none());
        unseen_bump_message(&mut st, b"It dies.");
        finish_bump(&mut st.borg.unseen_bumps, loc { x: 40, y: 35 }, 120, 100);
        assert_eq!(st.borg.unseen_bumps.grids.len(), 1);
    }
    #[test]
    fn pending_shots_cannot_outlive_their_grid_or_a_cancelled_command() {
        for (pos, now, turns) in [(loc { x: 40, y: 34 }, 110, 100),
            (loc { x: 40, y: 35 }, 200, 100), (loc { x: 40, y: 35 }, 110, 0)] {
            let mut st = pending();
            finish_bump(&mut st.borg.unseen_bumps, pos, now, turns);
            assert!(st.borg.unseen_bumps.shot.is_none());
        }
        let mut st = pending();
        crate::borg_io::borg_flush(&mut st);
        assert!(st.borg.unseen_bumps.shot.is_none());
    }
}

/// Cancelled input cannot later attribute another command's death to oil.
pub(crate) fn unseen_bump_cancel_shot(st: &mut BorgState) {
    st.borg.unseen_bumps.shot = None;
}

/// #811: apply self-care before routing in darkness. This cannot start a flow.
pub(crate) fn lightless_self_care(st: &mut BorgState, danger: i32) -> bool {
    // Cure known poison before paying for the walk with HP, even when the
    // ordinary fight rule would wait for lower HP.
    (st.borg.tr(BI_ISPOISONED) != 0
        && danger <= i32::from(st.borg.avoidance) * p(Param::caution_cure_safe_danger_tenths) / 10
        && borg_quaff_potion(st, st.item_val.sv_potion_cure_poison))
        || borg_heal(st, danger)
        || (st.borg.tr(BI_ISHUNGRY) != 0
            && crate::borg_item_use::borg_eat_when_hungry(st))
        || (st.borg.tr(BI_ISWEAK) != 0 && borg_eat_food_any(st))
}

enum DesperateStairRange {
    Nearby(i32),
    Remaining(i32),
}

impl DesperateStairRange {
    fn moves(&self) -> i32 {
        match *self {
            Self::Nearby(moves) | Self::Remaining(moves) => moves,
        }
    }
}

/// #1052: caution has had its full turn to act on the current danger.
/// Replan the remaining escape before the dungeon thinker resumes exploring.
fn resume_emergency_down_flight(st: &mut BorgState, danger: i32) -> bool {
    let Some(handoff) = st.stairs.off_stair_handoff.down else { return false; };
    if !handoff.can_resume(st.borg.c, st.borg.time.level, st.borg.time.now, danger, st.borg.tr(BI_CURHP))
        || st.borg.tr(BI_ISCONFUSED) != 0
        || rising_holds_descent(st, danger)
    {
        st.stairs.off_stair_handoff.down = None;
        return false;
    }

    if u32::from(st.cave.grid(st.borg.c.x, st.borg.c.y).feat) == FEAT_MORE {
        st.stairs.off_stair_handoff.down = None;
        if !rising_holds_flee_descent(st) && !crate::borg_flow_stairs::more_refused(st, false) {
            borg_note(st, "# Taking down stairs after emergency flight (#1052)");
            borg_keypress(st, key(b'>'));
            return true;
        }
    } else if handoff.steps_left > 0
        && desperate_flow(st, false, DesperateStairRange::Remaining(handoff.steps_left), "# Continuing emergency down-stair flight (#1052)", None)
    {
        return true;
    }

    st.stairs.off_stair_handoff.down = None;
    false
}

/// borg-reborn-rs (#984): with `caution_recall_dl1_hold_up`, a Word of
/// Recall counting down on DL1 holds caution's "Take stairs up" (the `if`
/// that calls this): the staircase leads to town, where the Recall fires and
/// takes the Borg back to its maximum depth (`game-world.c:707-731`), 15 to
/// 34 world ticks after the reading (`effect-handler-general.c:1145`).
/// 312081895 read its last scroll on DL1, took the stairs, had 42 game turns
/// in town and was pulled to DL2 with no Recall bought. Held, the Recall
/// fires on DL1 and the Borg reaches town with nothing pending. A danger
/// above the avoidance still takes the stairs (the boundary of the stairs
/// rule above it, `pos_danger > avoidance`), and the danger escapes
/// (`borg_escape_stair`) are not held. 0 = C (`borg-caution.c:1171`).
/// This is the up half of the crossing between town and DL1: the down half
/// is already held by `recall_restricts` (#603, #627), and
/// `recall_pending_escape`'s note names this gap. An arena level
/// (`game-world.c:709` suspends the countdown there) has no staircase
/// (`arena_gen`, `gen-cave.c:4010`), so the hold never applies there.
pub(crate) fn recall_holds_up_stair(st: &BorgState, pos_danger: i32) -> bool {
    recall_holds_up_with(
        p(Param::caution_recall_dl1_hold_up) != 0,
        st.borg.goal.recalling,
        st.borg.tr(BI_CDEPTH),
        pos_danger,
        i32::from(st.borg.avoidance),
    )
}

fn recall_holds_up_with(on: bool, recalling: i32, depth: i32, danger: i32, avoidance: i32) -> bool {
    on && recalling != 0 && depth == 1 && danger <= avoidance
}

#[cfg(test)]
mod recall_dl1_hold_up_tests {
    use super::recall_holds_up_with;

    #[test]
    fn a_pending_recall_holds_the_dl1_up_staircase_only_with_the_switch() {
        // 312081895 at 10948: Recall pending on DL1, danger 0, avoidance 40.
        assert!(!recall_holds_up_with(false, 140, 1, 0, 40), "C: the stairs are taken");
        assert!(recall_holds_up_with(true, 140, 1, 0, 40), "the switch: held, the Recall fires on DL1");
        assert!(recall_holds_up_with(true, 140, 1, 40, 40), "a danger at the avoidance: held, as the stairs rule (pos_danger > avoidance)");
        assert!(!recall_holds_up_with(true, 140, 1, 41, 40), "a danger above the avoidance still takes them");
        assert!(!recall_holds_up_with(true, 140, 2, 0, 40), "DL2: the staircase leads to DL1, not town");
        assert!(!recall_holds_up_with(true, 0, 1, 0, 40), "no Recall pending");
    }
}

// borg-reborn-rs (#1064, review of #1082, P3)
#[cfg(test)]
mod attack_hold_tests {
    use super::attack_hold;
    use crate::state::BorgState;

    /// The confuser at kill index 3, the moving danger low, an attack open.
    fn hold(armed: bool, declines: bool) -> bool {
        let mut st = BorgState::default();
        attack_hold(&mut st, armed, |_| Some(3), |_, i| { assert_eq!(i, 3); declines }, |_| true)
    }

    /// No cure potion, the stairs underfoot: #969's floor declines the
    /// attack on the patch, and #867's hold must not keep the caution's own
    /// confusion cure (a Cure Mind mushroom, which the floor does not count)
    /// waiting for an attack that will not come.
    #[test]
    fn an_escape_only_decline_lifts_the_hold() {
        assert!(!hold(true, true), "the floor declines: no hold");
        assert!(hold(true, false), "the floor attacks first: #867's hold");
        assert!(!hold(false, false), "not confused, or no direction attacks: no hold");
    }

    /// The floor is asked only next to a confuser, and the danger and the
    /// attack's dry run only when the floor does not decline.
    #[test]
    fn each_test_is_asked_only_after_the_one_before() {
        let mut st = BorgState::default();
        assert!(!attack_hold(&mut st, true, |_| None, |_, _| panic!("no confuser"), |_| panic!("no confuser")));
        assert!(!attack_hold(&mut st, true, |_| Some(1), |_, _| true, |_| panic!("the floor declined")));
        assert!(!attack_hold(&mut st, false, |_| panic!("not armed"), |_, _| panic!(), |_| panic!()));
    }
}

#[cfg(test)]
mod paralyser_tests {
    //! #1125's decisions with the race facts given (unit tests have no
    //! engine tables): race 7 paralyses and never moves (a floating eye),
    //! race 8 paralyses and moves (a ghoul), race 9 neither.
    use super::{kills_tail, paralyser_among};
    use crate::borg_flow_kill::BorgKill;
    use crate::headers::z_type_h::loc;

    fn kill(r_idx: u16, y: i32, x: i32, awake: bool) -> BorgKill {
        BorgKill { r_idx: r_idx as _, pos: loc { x, y }, awake, ..BorgKill::BLANK }
    }
    fn paralyses(r: usize) -> bool {
        r == 7 || r == 8
    }
    fn never_moves(r: usize) -> bool {
        r == 7 || r == 9
    }
    fn find(kills: &[BorgKill], at: (i32, i32), fa: bool, awake: bool, immobile: bool) -> Option<usize> {
        paralyser_among(kills, at, fa, (awake, immobile), paralyses, never_moves)
    }

    /// The floating eye of 453254028 at (43,88), the Borg next to it.
    #[test]
    fn next_to_a_never_moving_paralyser_without_free_action() {
        let kills = [BorgKill::BLANK, kill(9, 42, 87, true), kill(7, 43, 88, true)];
        assert_eq!(find(&kills, (42, 89), false, true, false), Some(2), "the fight is lost (point 1)");
        assert_eq!(find(&kills, (42, 89), false, false, true), Some(2), "a step out of reach first (point 2)");
        assert_eq!(find(&kills, (42, 89), true, true, false), None, "with Free Action: today's play");
        assert_eq!(find(&kills, (42, 89), true, false, true), None);
    }

    #[test]
    fn its_reach_is_closed_and_two_grids_away_is_not() {
        let kills = [BorgKill::BLANK, kill(7, 43, 88, false)];
        for (y, x) in [(43, 88), (42, 87), (44, 89), (43, 89)] {
            assert_eq!(find(&kills, (y, x), false, false, false), Some(1), "({y},{x}) is in its reach (point 3)");
        }
        assert_eq!(find(&kills, (41, 88), false, false, false), None, "two grids away is open");
        assert_eq!(find(&kills, (45, 90), false, false, false), None);
        assert_eq!(find(&kills, (43, 88), true, false, false), None, "Free Action opens it");
    }

    #[test]
    fn sleeping_and_moving_paralysers() {
        let asleep = [BorgKill::BLANK, kill(7, 10, 10, false)];
        assert_eq!(find(&asleep, (10, 11), false, true, false), None, "point 1 reads only awake ones");
        assert_eq!(find(&asleep, (10, 11), false, false, true), Some(1), "point 2 steps from a sleeping eye");
        let ghoul = [BorgKill::BLANK, kill(8, 10, 10, true)];
        assert_eq!(find(&ghoul, (10, 11), false, true, false), Some(1), "a mobile paralyser: the fight is lost");
        assert_eq!(find(&ghoul, (10, 11), false, false, true), None, "no step from one that follows");
        assert_eq!(find(&ghoul, (10, 11), false, false, false), Some(1), "its reach is closed too");
        let neither = [BorgKill::BLANK, kill(9, 10, 10, true)];
        assert_eq!(find(&neither, (10, 11), false, false, false), None);
    }

    /// The bounce reset keeps the forgotten eye's record (point 4): the
    /// next free index stays past it.
    #[test]
    fn the_kept_records_keep_their_indices() {
        let mut kills = vec![BorgKill::BLANK; 30];
        assert_eq!(kills_tail(&kills, 28), 1, "none kept");
        kills[27] = kill(7, 43, 88, true);
        assert_eq!(kills_tail(&kills, 28), 28, "the eye was index 27 in 453254028");
        kills[3] = kill(7, 1, 1, true);
        kills[27] = BorgKill::BLANK;
        assert_eq!(kills_tail(&kills, 28), 4);
    }

    /// #1125's four switches are compiled 0 (today's play).
    #[test]
    fn the_switches_are_off_by_default() {
        let st = crate::state::BorgState::default();
        assert_eq!(crate::params::value(crate::params::Param::escape_paralyser_fight_lost), 0);
        assert_eq!(crate::params::value(crate::params::Param::caution_paralyser_step_away), 0);
        assert!(!super::in_paralyser_reach(&st, 88, 43));
        assert!(!super::remember_never_move(7));
    }
}

#[cfg(test)]
mod walk_away_tests {
    use super::{grid_steps, walk_away_rank, WalkAwaySquare};

    fn sq(dir: usize, clean: Option<u16>, mobile: i32, exit: Option<u16>, open: u8, danger: i32) -> WalkAwaySquare {
        WalkAwaySquare { dir, clean, mobile, exit, open, danger }
    }

    #[test]
    fn a_clean_way_to_the_stairs_comes_first() {
        // Owner (#1147): "with a clean way to the stairs, if possible".
        let far_clean = sq(0, Some(12), 40, None, 2, 30);
        let safe_dead_end = sq(1, None, 0, Some(1), 8, 0);
        assert_eq!(walk_away_rank(&[safe_dead_end, far_clean]).unwrap().dir, 0);
        let near_clean = sq(2, Some(5), 40, None, 2, 30);
        assert_eq!(walk_away_rank(&[far_clean, near_clean, safe_dead_end]).unwrap().dir, 2, "the fewest steps");
        let near_clean_safer = sq(3, Some(5), 40, None, 2, 10);
        assert_eq!(walk_away_rank(&[near_clean, near_clean_safer]).unwrap().dir, 3, "then the least danger");
    }

    #[test]
    fn otherwise_away_from_monsters_then_toward_a_room_exit_then_free_space() {
        // "if not something not close to monsters, towards a room exit".
        let near_mover = sq(0, None, 20, Some(1), 8, 0);
        let calm = sq(1, None, 0, Some(9), 3, 0);
        assert_eq!(walk_away_rank(&[near_mover, calm]).unwrap().dir, 1, "movers before the exit");
        let calm_near_exit = sq(2, None, 0, Some(2), 3, 0);
        assert_eq!(walk_away_rank(&[calm, calm_near_exit]).unwrap().dir, 2, "then the nearest exit");
        let calm_no_exit = sq(3, None, 0, None, 8, 0);
        assert_eq!(walk_away_rank(&[calm_no_exit, calm]).unwrap().dir, 1, "a known exit beats none");
        let roomy = sq(4, None, 0, Some(2), 6, 0);
        assert_eq!(walk_away_rank(&[calm_near_exit, roomy]).unwrap().dir, 4, "then free space");
        assert_eq!(walk_away_rank(&[]), None);
    }

    /// A map from rows of text: `.` floor, `<` a staircase, `#` wall, `x`
    /// floor in a walk-away reach (closed).
    fn map(rows: &[&str]) -> (usize, usize, Vec<bool>) {
        let (w, h) = (rows[0].len(), rows.len());
        (w, h, rows.iter().flat_map(|r| r.bytes().map(|c| c == b'.' || c == b'<')).collect())
    }

    #[test]
    fn steps_go_around_a_reach_and_stop_where_it_closes_the_way() {
        // A room (left), a doorway at x=4, a corridor to a staircase at x=9.
        let (w, h, open) = map(&["####.#####", "....x....<", "####.#####"]);
        let stairs = [1 * w + 9];
        let d = grid_steps(w, h, &open, &stairs);
        assert_eq!(d[1 * w + 9], 0);
        assert_eq!(d[1 * w + 5], 4);
        assert_eq!(d[1 * w + 3], 6, "around the closed grid through the gaps above and below it");
        let (w, h, shut) = map(&["##########", "....x....<", "##########"]);
        let d = grid_steps(w, h, &shut, &stairs);
        assert_eq!(d[1 * w + 3], u16::MAX, "a reach across a one-grid corridor closes the way");
        assert_eq!(d[1 * w + 5], 4);
    }

    #[test]
    fn shipped_off() {
        assert_eq!(crate::params::value(crate::params::Param::caution_walk_away_immobile), 0);
        assert_eq!(crate::params::value(crate::params::Param::caution_walk_away_unlisted), 0);
    }

    /// #1703 (review of #1704): the whole classification with the shipped
    /// list, as `walk_away_listed` reads it: the four molds are `ranged`
    /// entries of harness/scary_monsters.txt, and each is a walk-away monster
    /// only while the Borg is not protected from its blow.
    #[test]
    fn shipped_list_molds_and_protection() {
        use super::walk_away_class;
        use crate::borg_headers::borg_trait_h::{BI_RCONF, BI_RFEAR, BI_RPOIS};
        let names = ["brown mold", "green mold", "disenchanter mold", "hairy mold", "grey mold", "grey mushroom patch"];
        let race = |n: &str| names.iter().position(|m| m.eq_ignore_ascii_case(n)).map(|i| i + 1);
        // Every other name of the list resolves to one index outside these.
        let any = |n: &str| race(n).or(Some(1000));
        let list = crate::scary_list::parse(include_str!("../../harness/scary_monsters.txt"), &any).unwrap();
        let who = crate::scary_list::Situation { clevel: 6, class: 2, breeder_count: 0, breeder_stand: false, levels_less: 0 };
        let listed = |name: &str| crate::scary_list::ranged_reason(&list, race(name).unwrap(), || b"mold".as_slice(), who).is_some();
        for name in ["brown mold", "green mold", "disenchanter mold", "hairy mold"] {
            assert!(listed(name), "{name}: a ranged entry of the shipped list");
        }
        assert!(!listed("grey mold"), "grey mold: plain damage, not listed");
        let none = |_: u32| false;
        let with = |t: u32| move |bi: u32| bi == t;
        // (name, blows, the protection that covers them)
        let cases: [(&str, &[&[u8]], Option<u32>); 4] = [
            ("brown mold", &[b"CONFUSE"], Some(BI_RCONF)),
            ("green mold", &[b"TERRIFY"], Some(BI_RFEAR)),
            ("hairy mold", &[b"POISON"], Some(BI_RPOIS)),
            ("disenchanter mold", &[b"DISENCHANT"], None),
        ];
        for (name, blows, prot) in cases {
            let l = listed(name);
            assert!(walk_away_class(l, false, true, true, blows, none), "{name}: walk away unprotected");
            assert!(walk_away_class(l, false, false, true, blows, none), "{name}: listed, switch off");
            match prot {
                Some(t) => {
                    assert!(!walk_away_class(l, false, true, true, blows, with(t)), "{name}: protected, fought");
                    assert!(walk_away_class(l, false, false, true, blows, with(t)), "{name}: switch off, the list alone decides");
                }
                None => assert!(walk_away_class(l, false, true, true, blows, |_| true), "{name}: no protection exists"),
            }
        }
        // The list before #1703 (no mold) and the switch off: the brown mold
        // is no walk-away monster.
        assert!(!walk_away_class(false, false, false, true, &[b"CONFUSE"], none));
        // A listed patch with confusion resistance: fought with the switch
        // on (#852), still walked away from with it off (the play before #1703).
        assert!(listed("grey mushroom patch"));
        assert!(!walk_away_class(true, false, true, true, &[b"CONFUSE"], with(BI_RCONF)));
        assert!(walk_away_class(true, false, false, true, &[b"CONFUSE"], with(BI_RCONF)));
        // Unlisted, the switch on, but no blows: not a walk-away monster.
        assert!(!walk_away_class(false, false, true, false, &[b"CONFUSE"], none));
        // A paralyser without Free Action stays a walk-away monster whatever the list says.
        assert!(walk_away_class(false, true, false, false, &[b"PARALYZE"], none));
    }

    /// #1703: the never-moving monsters the list does not name, by their
    /// blows (monster.txt at c14fa18b).
    #[test]
    fn unlisted_never_movers_by_their_blows() {
        use super::unlisted_walk_away;
        use crate::borg_headers::borg_trait_h::{BI_RCONF, BI_RPOIS};
        let none = |_: u32| false;
        // brown mold, SPORE:CONFUSE:1d4: Druid 1954553879's killer.
        assert!(unlisted_walk_away(&[b"CONFUSE"], none), "brown mold");
        assert!(!unlisted_walk_away(&[b"CONFUSE"], |bi| bi == BI_RCONF), "brown mold, confusion resisted");
        assert!(unlisted_walk_away(&[b"TERRIFY"], none), "green mold");
        assert!(unlisted_walk_away(&[b"DISENCHANT"], |_| true), "disenchanter mold: no protection exists");
        assert!(unlisted_walk_away(&[b"POISON"], none), "hairy mold");
        assert!(!unlisted_walk_away(&[b"POISON"], |bi| bi == BI_RPOIS), "hairy mold, poison resisted");
        assert!(unlisted_walk_away(&[b"FIRE"], none), "red mold");
        assert!(unlisted_walk_away(&[b"CONFUSE", b"CONFUSE", b"HALLU", b"HALLU"], |bi| bi == BI_RCONF), "magic mushroom patch: hallucination stays");
        // Plain damage only: still a target.
        assert!(!unlisted_walk_away(&[b"HURT", b"HURT"], none), "grey mold");
        assert!(!unlisted_walk_away(&[b"HURT"], none), "yellow mold");
        assert!(!unlisted_walk_away(&[], none), "no blows");
    }

    /// #1762: the slow walk-away class (monster.txt at c14fa18b), against a
    /// Borg at normal speed (110) with the shipped margin (6).
    #[test]
    fn slow_walk_away_class_by_speed_blows_and_protection() {
        use super::slow_walk_away_class;
        use crate::borg_headers::borg_trait_h::BI_RPOIS;
        let none = |_: u32| false;
        let rpois = |bi: u32| bi == BI_RPOIS;
        // name, never_move, breeder, speed, blows
        let copper: (&str, bool, bool, i32, &[&[u8]]) = ("creeping copper coins", false, false, 100, &[b"HURT", b"POISON"]);
        let cases: &[(&str, bool, bool, i32, &[&[u8]], bool)] = &[
            (copper.0, copper.1, copper.2, copper.3, copper.4, true),
            ("giant white tick", false, false, 100, &[b"POISON"], true),
            // Breeders (MULTIPLY): left to the breeder policies. The blue
            // icky thing breeds too, though the issue's table lists it.
            ("blue icky thing", false, true, 100, &[b"POISON", b"EAT_FOOD", b"HURT", b"HURT"], false),
            ("green worm mass", false, true, 100, &[b"ACID"], false),
            // Never moves: walk_away_immobile's class, not this one.
            ("floating eye", true, false, 110, &[b"PARALYZE"], false),
            // Faster than the Borg.
            ("cave spider", false, false, 120, &[b"HURT"], false),
            // A slow monster with plain damage only (no such race at DL15
            // or less; a constructed case).
            ("slow biter", false, false, 100, &[b"HURT"], false),
        ];
        for &(name, never_move, breeder, speed, blows, walk) in cases {
            assert_eq!(slow_walk_away_class(never_move, breeder, true, speed, 110, 6, blows, none), walk, "{name}");
        }
        let (_, nm, br, sp, blows) = copper;
        // Poison resistance (or its temporary form, `protected`): fought.
        assert!(!slow_walk_away_class(nm, br, true, sp, 110, 6, blows, rpois));
        // No blows: nothing to walk away from.
        assert!(!slow_walk_away_class(nm, br, false, sp, 110, 6, blows, none));
        // The Borg's current speed, with the shipped margin of 6: slowed by
        // its load to 100, the coins are as fast as it is, and it does not
        // qualify; at 105 (6 energy against 5) neither; at 106 (7 against
        // 5, one point of overweight less than 105) it does; hasted to 120, too.
        assert!(!slow_walk_away_class(nm, br, true, sp, 100, 6, blows, none));
        assert!(!slow_walk_away_class(nm, br, true, sp, 105, 6, blows, none));
        assert!(slow_walk_away_class(nm, br, true, sp, 106, 6, blows, none));
        assert!(slow_walk_away_class(nm, br, true, sp, 120, 6, blows, none));
        // Margin 0: any monster no faster than the Borg; 10: the 106 Borg does not qualify.
        assert!(slow_walk_away_class(nm, br, true, sp, 100, 0, blows, none));
        assert!(!slow_walk_away_class(nm, br, true, sp, 106, 10, blows, none));
        // A margin near the top of i32 does not overflow.
        assert!(!slow_walk_away_class(nm, br, true, sp, 110, i32::MAX, blows, none));
    }

    /// #1762: after the step away from a slow walk-away monster, leave the
    /// level only with neither a ranged attack nor the hit and run; a
    /// never-moving one never starts it.
    #[test]
    fn slow_walk_away_leaves_only_without_a_ranged_attack_or_hit_and_run() {
        use super::slow_leaves;
        assert!(slow_leaves(true, false, false));
        assert!(!slow_leaves(true, true, false), "shoots: kites");
        assert!(!slow_leaves(true, false, true), "hits and runs");
        assert!(!slow_leaves(false, false, false), "never moves: one step is enough");
    }

    /// #1762 (owner, 2026-12-05): hit, walk back, hit, walk back, unless a
    /// Ranger with something to shoot.
    #[test]
    fn hit_and_run_strikes_only_a_monster_that_just_stepped_in() {
        use super::hit_and_run;
        assert!(hit_and_run(true, true, false), "it stepped in: the blow");
        assert!(!hit_and_run(false, true, false), "struck last action (or first contact): step back");
        assert!(!hit_and_run(true, false, false), "another walk-away monster next to the Borg");
        assert!(!hit_and_run(true, true, true), "a Ranger with missiles kites");
    }

    /// #1762: two Borg turns for each of the monster's, by extract_energy
    /// (game-world.c:68), with the owner's +3 on the Borg's speed.
    #[test]
    fn review_of_1764_the_timing_reads_current_speed_and_only_the_look_around_gets_the_zero() {
        // Finding 1: a hasted coin pile (100 + 10) against a Borg at 110
        // (+3): 13 against 10, no two turns.
        assert!(!super::two_turns(13, 10));
        let src = include_str!("borg_caution.rs");
        let hit = &src[src.find("fn slow_hit_able(").unwrap()..src.find("fn energy_at(").unwrap()];
        assert!(hit.contains("current_monster_speed("), "finding 1: the hit reads the current speed");
        let zero = &src[src.find("fn slow_cannot_strike_first(").unwrap()..src.find("fn slow_arrivals(").unwrap()];
        assert!(zero.contains("current_monster_speed(kill)"), "finding 1: the zero reads the current speed");
        // Finding 3: the zero is opt-in, and only the look around opts in.
        let danger = include_str!("borg_danger.rs");
        assert!(danger.contains("c == 1 && st.borg.mon.slow_timing_now && crate::borg_caution::slow_cannot_strike_first"));
        let calls = src[..src.find("mod walk_away_tests").unwrap()].matches(concat!("with_slow_timing", "(st,")).count();
        assert_eq!(calls, 1, "one opt-in: borg_caution's look around");
        assert!(src.contains("borg_escape(st, full_danger)"), "the escapes see the full danger");
        assert!(src.contains("unseen_bump_response(st, full_danger)"), "re-review, finding 1: the bump's Phase Door too");
        assert_eq!(src.matches(concat!("borg_defend_with", "(st, pos_danger, full_danger)")).count(), 2, "second re-review: the defences' escapes read the full danger");
        assert!(src.contains("desperate_for_stairs(st, full_danger)") && src.contains("choose_stairs(st, full_danger)"));
        // Finding 5: the blow needs the square to step back to.
        let act = &src[src.find("fn walk_away_act(").unwrap()..src.find("fn slow_leaves(").unwrap()];
        assert!(act.find("let step = walk_away_best_step(st);").unwrap() < act.find("borg_keypress(st, key(b'+'))").unwrap());
        assert!(act.contains("&& step.is_some()"));
    }

    #[test]
    fn two_turns_with_the_speed_bonus() {
        use super::two_turns;
        // extract_energy: 100 -> 5, 103 -> 5, 105 -> 6, 106 -> 7, 107 -> 7,
        // 109 -> 9, 110 -> 10, 113 -> 13, 120 -> 20.
        let e = |speed: usize| -> i32 {
            const ROW_S10: [i32; 10] = [5, 5, 5, 5, 6, 6, 7, 7, 8, 9];
            match speed {
                100..=109 => ROW_S10[speed - 100],
                110..=119 => (speed - 100) as i32,
                120..=129 => (speed - 100) as i32,
                _ => unreachable!(),
            }
        };
        let m = e(100);
        assert!(two_turns(e(110), m), "normal speed: 10 against 5");
        assert!(two_turns(e(107 + 3), m), "107 with the bonus: as 110");
        assert!(!two_turns(e(106 + 3), m), "106 with the bonus: 9 against 5, step back only");
        assert!(!two_turns(e(107), m), "107 without the bonus: 7 against 5");
        assert!(two_turns(e(120), e(110)), "120 against 110: 20 against 10");
        assert!(!two_turns(e(115), e(110)));
    }

    /// #1762: a look is the Borg's previous action when no more than one
    /// action's worth of game ticks (100 energy) has passed.
    #[test]
    fn the_last_look_is_fresh_for_one_action() {
        use super::look_fresh;
        assert!(look_fresh(10, 10), "speed 110: an action every 10 ticks");
        assert!(look_fresh(0, 10));
        assert!(!look_fresh(11, 10), "a turn missed");
        assert!(look_fresh(15, 7), "speed 106: 15 ticks for 100 energy");
        assert!(!look_fresh(20, 7));
        assert!(!look_fresh(-1, 10), "a new game's turn count");
        assert!(!look_fresh(5, 0));
    }

    /// #1762: a monster arrived when the last look had it on another grid;
    /// one the last look did not have (first contact) did not.
    #[test]
    fn arrival_is_a_move_since_the_last_look() {
        use super::moved_since;
        let before = [(4u16, 30u16, 10, 10), (6u16, 30u16, 20, 20)];
        assert!(moved_since(&before, 4, 30, 11, 10));
        assert!(!moved_since(&before, 4, 30, 10, 10), "did not move: struck last action");
        assert!(!moved_since(&before, 5, 30, 11, 10), "not in the last look");
        assert!(!moved_since(&before, 4, 31, 11, 10), "the slot went to another race (review of #1764, finding 4)");
    }

    #[test]
    fn lava_the_borg_may_not_cross_is_no_way_to_the_stairs() {
        // Review of #1148, finding 4: a neighbour whose only way to the
        // stairs crosses forbidden lava has no clean way.
        use super::route_floor;
        assert!(route_floor(true, true, false));
        assert!(!route_floor(true, true, true), "forbidden lava");
        assert!(!route_floor(true, false, false), "unknown");
        let lava = [route_floor(true, true, false), route_floor(true, true, true), route_floor(true, true, false)];
        let d = grid_steps(3, 1, &lava, &[2]);
        assert_eq!(d[0], u16::MAX, "the stairs at x=2 only across the lava at x=1");
    }

    #[test]
    fn the_cornered_fallback_takes_the_last_ccw_and_the_shared_phase_door() {
        // Re-review of #1148: the emergency CCW path (finding 1) and the one
        // Phase Door decision with a site of its own (finding 2).
        let src = include_str!("borg_caution.rs");
        let cure = src.find(concat!("fn walk_away_", "confusion_cure")).expect("cure");
        let phase = src.find(concat!("fn walk_away_", "phase")).expect("phase");
        assert!(src[cure..phase].contains(concat!("borg_quaff_crit(st, ", "true)")));
        assert!(src[phase..].contains(concat!("PhaseSite::", "WalkAwayCornered")));
        assert_eq!(crate::borg_escape::PhaseSite::WalkAwayCornered.label(), "walk-away cornered");
    }

    #[test]
    fn the_walk_away_step_comes_before_the_paralyser_step() {
        // Review of #1148, finding 5: with both switches on, the walk-away
        // policy (which takes the staircase underfoot) acts first.
        let src = include_str!("borg_think_dungeon.rs");
        let walk = src.find(concat!("walk_away_", "step(st)")).expect("walk-away call");
        let para = src.find(concat!("paralyser_", "step_away(st)")).expect("paralyser call");
        assert!(walk < para);
    }
}

#[cfg(test)]
mod dead_end_tests {
    use super::{
        dead_end_melee_allowed, dead_end_no_attack_here, dead_end_no_missile, dead_end_pocket, pocket_cell, PocketCell,
    };
    use crate::headers::list_terrain_h::{FEAT_CLOSED, FEAT_FLOOR, FEAT_GRANITE, FEAT_LESS, FEAT_MORE, FEAT_NONE, FEAT_RUBBLE};

    /// A map drawn row by row: `#` wall, `.` floor, `@` the Borg (floor),
    /// `e` a walk-away monster (a floating eye), `<` `>` staircases, `?`
    /// never seen, `+` a closed door, `:` rubble. The eye's eight neighbours
    /// are its reach (`in_walk_away_reach`). Returns the cells and the
    /// Borg's grid.
    fn map(rows: &[&str]) -> (usize, usize, Vec<PocketCell>, usize) {
        let (w, h) = (rows[0].len(), rows.len());
        let at = |x: usize, y: usize| rows[y].as_bytes()[x];
        let eyes: Vec<(usize, usize)> =
            (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).filter(|&(x, y)| at(x, y) == b'e').collect();
        let mut start = usize::MAX;
        let mut cells = Vec::new();
        for y in 0..h {
            for x in 0..w {
                let c = at(x, y);
                let feat = match c {
                    b'#' => FEAT_GRANITE,
                    b'<' => FEAT_LESS,
                    b'>' => FEAT_MORE,
                    b'?' => FEAT_NONE,
                    b'+' => FEAT_CLOSED,
                    b':' => FEAT_RUBBLE,
                    _ => FEAT_FLOOR,
                };
                if c == b'@' {
                    start = y * w + x;
                }
                let walkable = matches!(c, b'.' | b'@' | b'e' | b'<' | b'>' | b'?');
                let reach = eyes.iter().any(|&(ex, ey)| ex.abs_diff(x) <= 1 && ey.abs_diff(y) <= 1);
                cells.push(pocket_cell(feat, walkable, reach));
            }
        }
        (w, h, cells, start)
    }

    fn dead_end(rows: &[&str]) -> Option<(usize, usize)> {
        let (w, h, cells, start) = map(rows);
        dead_end_pocket(w, h, &cells, start).map(|(pocket, ways)| (pocket.len(), ways.len()))
    }

    // Rogue 997402916 at (93,18): the dead end's only open neighbour (94,18)
    // is diagonal to the floating eye at (95,19); the corridor goes on past
    // the eye into the unexplored level.
    const ROGUE: [&str; 5] = [
        "#######",
        "##@..??",
        "####e??",
        "###...?",
        "#######",
    ];

    #[test]
    fn the_rogues_dead_end_is_one() {
        assert_eq!(dead_end(&ROGUE), Some((1, 1)), "one grid, one way out, in the eye's reach");
    }

    #[test]
    fn a_clean_way_out_is_no_dead_end() {
        // A staircase, a never-seen grid, a closed door or rubble reachable
        // without entering the reach: no dead end, the ordinary flows go.
        for clean in [
            ["#######", "#<@..??", "####e??", "###...?", "#######"],
            ["#######", "#?@..??", "####e??", "###...?", "#######"],
            ["#######", "#+@..??", "####e??", "###...?", "#######"],
            ["#######", "#:@..??", "####e??", "###...?", "#######"],
            // a staircase two grids away inside the pocket
            ["#######", "#.@..??", "#>##e??", "###...?", "#######"],
        ] {
            assert_eq!(dead_end(&clean), None, "{clean:?}");
        }
        // The pocket goes round the eye's reach to the unexplored level.
        assert_eq!(dead_end(&["#########", "#.@..????", "#.##e????", "#.###....", "#......??", "#########"]), None);
        // A staircase or a frontier in the eye's reach is no clean way.
        assert_eq!(dead_end(&["#######", "##@>.??", "####e??", "###...?", "#######"]), Some((1, 1)));
        assert_eq!(dead_end(&["#######", "##@?.??", "####e??", "###...?", "#######"]), Some((1, 1)));
    }

    #[test]
    fn a_sealed_alcove_is_not_the_case() {
        // Review of #1734, finding 4: the grid next to the eye leads only
        // to walls and the eye: nothing lies past it, no way out.
        assert_eq!(dead_end(&["######", "#@.e##", "######"]), None);
        // Re-review of #1734, finding 1: a staircase next to the eye is a
        // way on in itself, the only one here; so are a never-seen grid, a
        // closed door and rubble there.
        for way in ["#@<e##", "#@>e##", "#@?e##", "#@+e##", "#@:e##"] {
            assert_eq!(dead_end(&["######", way, "######"]), Some((1, 1)), "{way}");
        }
        // The corridor goes on past the eye (through its grid, as the eye
        // fills it): one way out.
        assert_eq!(dead_end(&["#######", "#@.e.??", "#######"]), Some((1, 1)));
        // Of two reach grids next to the pocket, only the one leading on
        // counts.
        assert_eq!(
            dead_end(&["#########", "#..@.e.??", "#.#######", "#.#######", "#..e#####", "#########"]),
            Some((6, 1))
        );
    }

    #[test]
    fn a_closed_room_or_a_borg_in_reach_is_not_the_case() {
        // Condition 2: some way out must pass a walk-away monster.
        assert_eq!(dead_end(&["#####", "#.@.#", "#####"]), None, "walled in, no walk-away monster");
        // Next to the eye the walk-away step decides (#1147).
        assert_eq!(dead_end(&["#####", "#.@e#", "#####"]), None);
    }

    #[test]
    fn a_larger_pocket_counts_every_way_out() {
        let rows = [
            "#########",
            "#...@.###",
            "#.....e??",
            "#########",
        ];
        assert_eq!(dead_end(&rows), Some((8, 2)));
    }

    #[test]
    fn with_a_missile_the_rule_stays_out() {
        // borg_attack's estimate from here (any target, any kind): an
        // attack results with a launcher and ammunition, a throw, a wand, a
        // spell; none without, or without a line of fire.
        assert!(dead_end_no_attack_here(None));
        assert!(dead_end_no_attack_here(Some(0)));
        assert!(!dead_end_no_attack_here(Some(7)));
        // Condition 3 (owner: "carries none, or can't shoot from anywhere"):
        // no shot from here, a missile carried and a grid with a line of
        // fire nearer the monster: no escape yet, the Borg walks there.
        assert!(!dead_end_no_missile(true, true));
        assert!(dead_end_no_missile(true, false), "no grid to shoot from");
        assert!(dead_end_no_missile(false, false), "no missile");
        assert!(dead_end_no_missile(false, true), "no missile");
    }

    #[test]
    fn melee_only_as_the_last_resort() {
        // Escape items first (Phase Door, Recall; never Deep Descent).
        assert!(!dead_end_melee_allowed(true, true));
        // Another monster in view (#1125: paralysis lets it hit for free).
        assert!(!dead_end_melee_allowed(false, false));
        // Owner, 2026-12-03: as soon as the escapes run out.
        assert!(dead_end_melee_allowed(false, true));
    }

    #[test]
    fn the_rule_comes_after_the_ordinary_think_and_before_the_twitch() {
        let src = include_str!("borg_think_dungeon.rs");
        let attack = src.find(concat!("borg_fight_attack::", "borg_attack(st, false)")).expect("attack");
        let aim = src.find(concat!("borg_flow_kill_", "aim(st, true)")).expect("aim");
        let rule = src.find(concat!("walk_away_", "dead_end(st)")).expect("rule");
        let boost = src.find(concat!("choice!(\"boost_", "bravery_1\")")).expect("boost");
        let twitch = src.find(concat!("borg_", "twitchy(st)")).expect("twitchy");
        assert!(attack < rule && aim < rule && rule < boost && boost < twitch);
        assert_eq!(crate::borg_escape::PhaseSite::WalkAwayDeadEnd.label(), "walk-away dead end");
    }
}

#[cfg(test)]
mod emergency_mushroom_tests {
    use super::*;

    /// #1509: object.txt: Emergency is `HEAL_HP` 200 with `TIMED_INC:IMAGE`.
    #[test]
    fn the_emergency_mushroom_heals_what_the_data_says() {
        let object = include_str!("../../engine/angband/lib/gamedata/object.txt");
        let m = object.split("name:Emergency\ntype:mushroom").nth(1).unwrap().split("\n\n").next().unwrap();
        assert!(m.contains("effect:HEAL_HP\ndice:200"));
        assert!(m.contains("effect:TIMED_INC:IMAGE"));
        assert_eq!(EMERGENCY_HEAL, 200);
    }

    #[test]
    fn it_is_eaten_only_on_the_switch_unhallucinated_and_within_its_heal() {
        assert!(emergency_mushroom_wanted(true, false, 250, 60, 400), "250 < 60 + 200");
        assert!(!emergency_mushroom_wanted(true, false, 260, 60, 400), "the heal does not outlive the danger");
        assert!(!emergency_mushroom_wanted(false, false, 10, 60, 400), "switch off");
        assert!(!emergency_mushroom_wanted(true, true, 10, 60, 400), "already hallucinating");
        // Review of #1519: 60/100 HP, danger 150. The heal stops at 100.
        assert!(!emergency_mushroom_wanted(true, false, 150, 60, 100), "danger above the maximum HP");
        assert!(emergency_mushroom_wanted(true, false, 99, 60, 100), "below the maximum HP");
        assert!(!emergency_mushroom_wanted(true, false, 100, 60, 100), "strictly below");
    }
}

#[cfg(test)]
mod confusion_staff_tests {
    use super::*;
    use crate::borg_headers::borg_trait_h::{BI_DEV, BI_MAX};

    /// Review of #1519: `confusion_staff_carried` asks `device_would_fire`,
    /// whose failure test is `staff_use_ok`. A confused Borg's device skill is
    /// cut by a quarter, so a staff it could use at rest can be one it would
    /// decline, and then it is no cure to hold the stair walk for. (The slot
    /// lookup needs the engine; the failure test is checked here.)
    #[test]
    fn a_confused_borg_can_decline_a_staff_it_could_use_at_rest() {
        let max = p(Param::item_use_staff_use_max_failure);
        let at = |dev: i32, confused: bool| {
            let mut st = BorgState::default();
            st.borg.trait_ = vec![0; BI_MAX as usize];
            st.borg.trait_[BI_DEV as usize] = dev;
            st.borg.trait_[BI_ISCONFUSED as usize] = i32::from(confused);
            crate::borg_item_use::staff_use_ok(&st, 80, max)
        };
        let dev = (1..200).find(|&d| at(d, false) && !at(d, true));
        assert!(dev.is_some(), "some skill fires at rest and not confused (max failure {max})");
        assert!(at(200, true), "a skilled Borg uses it confused too");
        assert!(!at(1, false), "a hopeless skill never does");
        let dev = dev.unwrap();
        assert!(at(dev, false) && !at(dev, true), "skill {dev}: usable at rest, declined confused");
    }
}

/// #1693: native regression cases for `horde_wait`'s group-attack check.
/// Each case builds a horde round a constructed character with one named
/// attack, asserts `horde_wait`'s entry conditions, calls it once and reads,
/// from that call's estimate, the named attack kind's own score, horde
/// members damaged and touched, the ranking's winner and the predicate.
#[cfg(feature = "test-horde-wait")]
pub(crate) mod horde_fixture {
    use super::*;
    use crate::borg_flow_kill::BorgKill;
    use crate::borg_headers::borg_fight_attack_h::*;
    use crate::borg_headers::borg_magic_h::{ACID_SPRAY, LIGHTNING_STRIKE, MASS_SLEEP, VOLCANIC_ERUPTION, WHIRLWIND_ATTACK};
    use crate::borg_headers::borg_trait_h::{BI_CLEVEL, BI_CURSP, BI_FAIL1, BI_MAXCLEVEL, BI_MAXSP};
    use crate::borg_magic::BORG_MAGIC_KNOW;
    use crate::headers::list_mon_spells_h::RSF_MAX;
    use crate::headers::list_terrain_h::FEAT_FLOOR;
    use crate::headers::list_tvals_h::{TV_SCROLL, TV_WAND};

    fn add_monster(st: &mut BorgState, name: &[u8], at: loc, awake: bool, hp: i16) {
        let index = (1..engine::r_max() - 1)
            .find(|&i| engine::race_name(i) == name)
            .expect("fixture race is in the engine");
        let race = engine::race(index);
        let mut kill = BorgKill {
            r_idx: index as u16,
            known: true,
            awake,
            seen: true,
            pos: at,
            speed: race.speed as u8,
            power: hp,
            health: Some(crate::borg_flow_kill::MonsterHealth::fixture(10, i32::from(hp))),
            when: st.borg.time.now,
            ..BorgKill::BLANK
        };
        for flag in 1..RSF_MAX {
            if engine::flag_has(&race.spell_flags, flag as i32) {
                kill.spell[usize::from(kill.ranged_attack)] = flag as u8;
                kill.ranged_attack += 1;
            }
        }
        let i = st.kills.nxt;
        st.kills.kills[i as usize] = kill;
        st.kills.nxt += 1;
        st.kills.cnt += 1;
        st.cave.grid_mut(at.x, at.y).kill = i as u8;
    }

    fn add_item(st: &mut BorgState, slot: usize, tval: u32, sval: i32, pval: i16) {
        let kind = (1..engine::k_max())
            .find(|&i| {
                let kind = engine::kind(i);
                kind.tval as u32 == tval && i32::from(kind.sval) == sval
            })
            .expect("fixture kind is in the engine");
        let item = &mut st.items.items[slot];
        item.aware = true;
        item.ident = true;
        item.kind = kind as u32;
        item.tval = tval as u8;
        item.sval = sval as u8;
        item.iqty = 1;
        item.pval = pval;
        item.value = engine::kind_cost_of(kind);
        st.borg.has[kind] = 1;
    }

    /// The class's own spell, known, its book held, the mana to cast it.
    fn learn(st: &mut BorgState, spell: crate::borg_headers::borg_magic_h::borg_spells) {
        let n = crate::borg_magic::borg_get_spell_number(st, spell);
        assert!(n >= 0, "the fixture class has spell {spell}");
        let book = st.magic.magics[n as usize].book as usize;
        st.magic.magics[n as usize].status = BORG_MAGIC_KNOW;
        st.borg.book_idx[book] = 0;
    }

    /// Seven monsters within three grids of (40,20), none adjacent.
    const RING: [(i32, i32); 7] = [(38, 18), (39, 18), (40, 18), (41, 18), (42, 18), (39, 17), (41, 17)];
    /// Seven of the eight grids next to (40,20).
    const ADJACENT: [(i32, i32); 7] = [(39, 19), (40, 19), (41, 19), (39, 20), (41, 20), (39, 21), (41, 21)];

    pub(crate) fn run(st: &mut BorgState, case: &str) -> ! {
        assert!(p(Param::caution_recall_horde_wait) != 0, "run with caution_recall_horde_wait 1");
        crate::borg_cave::borg_init_cave(st);
        let c = loc { x: 40, y: 20 };
        st.borg.c = c;
        for y in 5..=35 {
            for x in 25..=55 {
                let grid = st.cave.grid_mut(x, y);
                grid.feat = FEAT_FLOOR as u8;
                grid.info = crate::borg_cave_view::BORG_VIEW | 0x08 /* BORG_OKAY */;
            }
        }
        st.kills.nxt = 1;
        st.kills.cnt = 0;
        st.danger = Default::default();
        st.stairs.less.num = 0;
        st.stairs.more.num = 0;
        st.borg.goal = Default::default();
        st.borg.goal.recalling = 50;
        st.borg.time.now += 10;
        st.borg.time.level = st.borg.time.now;
        st.borg.avoidance = 500;
        for (t, v) in [(BI_CDEPTH, 5), (BI_CLEVEL, 50), (BI_MAXCLEVEL, 50), (BI_CURHP, 500), (BI_MAXHP, 500), (BI_MAXSP, 300), (BI_CURSP, 300), (BI_FAIL1, 30)] {
            // A caster's stat bonus to spell failure (BI_FAIL1): the deeper spells under the attack fail limit.
            st.borg.trait_[t as usize] = v;
        }
        let n = usize::from(engine::z_info().pack_size);
        st.items.items[..n].fill(crate::borg_item::blank_item());
        st.borg.has.fill(0);
        st.borg.book_idx = [-1; 9];

        // Case 6: the aim pairing, with a fixed score per aim.
        if case == "aim-pairing" {
            let (hits, scored) = crate::borg_fight_attack::probe_aim_pairing(st, loc { x: 35, y: 20 }, loc { x: 45, y: 20 });
            assert_eq!(scored, [(35, 20), (45, 20)], "both aims were scored");
            assert_eq!(hits, 1, "the rejected two-hit aim lends no count");
            println!("#1693 horde fixture passed: {case} (scored {scored:?}, hits {hits})");
            std::process::exit(0);
        }

        let v = st.item_val.clone();
        // (attack kind under test, monster, positions, expect a horde wait)
        let (kind, monster, at, wait): (u32, &[u8], &[(i32, i32)], bool) = match case {
            "ball" => {
                add_item(st, 0, TV_WAND, v.sv_wand_stinking_cloud, 20);
                (BF_WAND_STINKING_CLOUD, b"snaga", &RING, false)
            }
            "ball-second" => {
                add_item(st, 0, TV_WAND, v.sv_wand_stinking_cloud, 20);
                add_item(st, 1, TV_WAND, v.sv_wand_drain_life, 20);
                (BF_WAND_STINKING_CLOUD, b"snaga", &RING, false)
            }
            "acid-spray" => {
                learn(st, ACID_SPRAY);
                (BF_SPELL_ACID_SPRAY, b"snaga", &RING, false)
            }
            "dragons-breath" => {
                add_item(st, 0, TV_WAND, v.sv_wand_dragons_breath, 20);
                (BF_WAND_DRAGONS_BREATH_FIRE, b"snaga", &RING, false)
            }
            "lightning-strike" => {
                learn(st, LIGHTNING_STRIKE);
                (BF_SPELL_LIGHTNING_STRIKE, b"snaga", &RING, false)
            }
            "volcanic-eruption" => {
                learn(st, VOLCANIC_ERUPTION);
                (BF_SPELL_VOLCANIC_ERUPTION, b"snaga", &RING, false)
            }
            "dispel-undead" => {
                add_item(st, 0, TV_SCROLL, v.sv_scroll_dispel_undead, 0);
                st.items.items[0].iqty = 5;
                (BF_SCROLL_DISPEL_UNDEAD, b"zombified kobold", &RING, false)
            }
            "whirlwind" => {
                learn(st, WHIRLWIND_ATTACK);
                (BF_SPELL_WHIRLWIND_ATTACK, b"snaga", &ADJACENT, false)
            }
            "mass-sleep" => {
                learn(st, MASS_SLEEP);
                (BF_SPELL_SLEEP_III, b"snaga", &RING, true)
            }
            "dispel-evil-off-horde" => {
                add_item(st, 0, crate::headers::list_tvals_h::TV_STAFF, v.sv_staff_dispel_evil, 20);
                // A distant evil monster; the horde is not evil.
                add_monster(st, b"snaga", loc { x: 40, y: 12 }, true, 36);
                (BF_STAFF_DISPEL_EVIL, b"wild dog", &RING, true)
            }
            _ => panic!("unknown #1693 fixture: {case}"),
        };
        for &(x, y) in at {
            add_monster(st, monster, loc { x, y }, true, 30);
        }

        // The entry conditions of horde_wait (review of #1693, finding 2).
        let radius = p(Param::caution_recall_horde_radius);
        let near = (1..st.kills.nxt as usize)
            .filter(|&i| st.kills.kills[i].awake && engine::distance(c, st.kills.kills[i].pos) <= radius)
            .count() as i32;
        assert!(st.borg.goal.recalling != 0 && st.borg.tr(BI_CDEPTH) >= 2, "{case}: Recall pending below DL1");
        assert!(near >= p(Param::caution_recall_horde_count), "{case}: {near} monsters within {radius}");
        assert!(!recall_restricts(&*st), "{case}: #603 keeps the ordinary rules");

        st.fight_attack.horde_probe = Some(Default::default());
        let fired = horde_wait(st);
        let probe = st.fight_attack.horde_probe.take().expect("the probe");
        let hits = st.fight_attack.est_horde_hits;
        let row = probe.kinds.iter().find(|r| r.0 == kind as i32).copied();
        println!("#1693 horde fixture {case}: fired {fired}, est hits {hits}, winner {:?}, kind {kind}: {row:?}", probe.winner);
        let (_, raw, own_hits, touched) = row.unwrap_or_else(|| panic!("{case}: kind {kind} was not rated"));
        assert!(raw > 0, "{case}: the named attack scores ({raw})");
        let area = p(Param::caution_recall_horde_area_hits);
        if wait {
            assert!(fired, "{case}: horde wait expected");
            assert!(own_hits < area, "{case}: the named attack damages {own_hits} horde members");
            if case == "mass-sleep" {
                assert!(touched >= 2, "{case}: Mass Sleep reaches {touched} horde members");
                assert_eq!(own_hits, 0, "{case}: Mass Sleep deals no damage");
            } else {
                assert_eq!(touched, 0, "{case}: Dispel Evil touches no horde member");
            }
        } else {
            assert!(!fired, "{case}: no horde wait with a group attack");
            assert!(own_hits >= area, "{case}: the named attack itself damages {own_hits} horde members");
            match case {
                "ball" => assert_eq!(probe.winner, Some(kind as i32), "{case}: the ball wins"),
                "ball-second" => assert_ne!(probe.winner, Some(kind as i32), "{case}: a single-target attack wins"),
                _ => {}
            }
        }
        println!("#1693 horde fixture passed: {case}");
        std::process::exit(0);
    }
}

/// borg-reborn-rs (re-review of #1716): native fixtures for the blind heal,
/// run with the engine's own kinds, svals and message parser
/// (`BORG_TEST_BLIND_HEAL`, `engine/tests/test_blind_heal.py`).
#[cfg(feature = "test-combat-heal")]
pub(crate) mod blind_fixture {
    use super::*;
    use crate::borg_headers::borg_trait_h::{BI_CDEPTH, BI_CLASS, BI_DEV, BI_ESP, BI_ISBLIND, BI_ISCONFUSED, BI_MAXHP};
    use crate::borg_messages::borg_parse;

    fn add_item(st: &mut BorgState, slot: usize, tval: u32, sval: i32, pval: i16) {
        let kind = (1..engine::k_max())
            .find(|&i| {
                let kind = engine::kind(i);
                kind.tval as u32 == tval && i32::from(kind.sval) == sval
            })
            .expect("fixture kind is in the engine");
        let item = &mut st.items.items[slot];
        item.aware = true;
        item.ident = true;
        item.kind = kind as u32;
        item.tval = tval as u8;
        item.sval = sval as u8;
        item.iqty = 1;
        item.pval = pval;
        item.value = engine::kind_cost_of(kind);
        st.borg.has[kind] = 1;
    }

    fn reset(st: &mut BorgState, hp: i32, maxhp: i32, blind: bool) {
        let n = usize::from(engine::z_info().pack_size);
        st.items.items[..n].fill(crate::borg_item::blank_item());
        st.borg.has.fill(0);
        st.kills.nxt = 1;
        st.kills.cnt = 0;
        st.borg.damage_watch = Default::default();
        crate::borg_io::borg_flush_keys(st);
        for (t, v) in [(BI_CDEPTH, 5), (BI_CURHP, hp), (BI_MAXHP, maxhp), (BI_ISBLIND, i32::from(blind)), (BI_ISCONFUSED, 0), (BI_ESP, 0), (BI_DEV, 100), (BI_CLASS, CLASS_WARRIOR)] {
            st.borg.trait_[t as usize] = v;
        }
    }

    pub(crate) fn run(st: &mut BorgState, case: &str) -> ! {
        let v = st.item_val.clone();
        let now = engine::game_turn();
        match case {
            // P2: a Staff of Healing used through the production path
            // (`borg_use_staff_fail`, which records the expected heal), then
            // the engine's failure message (cmd-obj.c:83, :93) through
            // `borg_parse`, flushed as `borg_inkey` does before the next
            // think (borg.rs). The next think's loss is the blows only.
            "device-failure" => {
                for (line, failed) in [
                    (&b"You failed to use the staff properly."[..], true),
                    (b"You failed to use the staff properly.  It hits you.", true),
                    (b"The staff has no charges left.", true),
                    (b"You feel much better.", false),
                ] {
                    reset(st, 100, 206, false);
                    add_item(st, 0, TV_STAFF, v.sv_staff_healing, 5);
                    st.borg.damage_watch.step(now, 5, 100, 206, 30);
                    assert!(crate::borg_item_use::borg_use_staff_fail(st, v.sv_staff_healing), "the staff is used");
                    assert_eq!(st.io.queued_keys()[3], u32::from(b'u'), "after the repeat count of one (0152)");
                    assert_eq!(st.borg.damage_watch.device_heal, 106, "the 106 HP missing");
                    borg_parse(st, Some(line));
                    borg_parse(st, None);
                    let text = String::from_utf8_lossy(line);
                    if failed {
                        assert_eq!(st.borg.damage_watch.device_heal, 0, "{text}");
                        st.borg.damage_watch.step(now + 10, 5, 90, 206, 30);
                    } else {
                        assert_eq!(st.borg.damage_watch.device_heal, 106, "{text}");
                        st.borg.damage_watch.step(now + 10, 5, 196, 206, 30);
                    }
                    assert_eq!(st.borg.damage_watch.peak(), 10, "{text}: the blows, not the heal");
                }
            }
            // P1: the Rod of Curing first, blind, with no loss observed yet:
            // HP 30 against a danger of 50, `borg_heal` drinks the Cure Light
            // Wounds (it heals, and cures the blindness), not the rod. With
            // 5 observed a think (not threatened: 30 HP > 3 rounds of 5) the
            // rod goes first.
            "rod-cold-start" => {
                assert_eq!(p(Param::caution_blind_rod_curing), 1, "run with caution_blind_rod_curing 1");
                assert!(p(Param::blind_heal_rounds) > 0, "run with blind_heal_rounds on");
                for (losses, expected) in [(vec![], b'q'), (vec![(now, 0)], b'q'), (vec![(now, 5)], b'z')] {
                    reset(st, 30, 100, true);
                    add_item(st, 0, TV_POTION, v.sv_potion_cure_light, 0);
                    add_item(st, 1, TV_ROD, v.sv_rod_curing, 1);
                    st.borg.damage_watch.losses = losses.clone();
                    assert!(super::borg_heal(st, 50), "{losses:?}: borg_heal acts");
                    let keys = st.io.queued_keys();
                    // a rod's keys follow the repeat count of one (0152)
                    let at = if expected == b'z' { 3 } else { 0 };
                    assert_eq!(keys[at], u32::from(expected), "{losses:?}: keys {keys:?}");
                }
            }
            _ => panic!("unknown blind fixture: {case}"),
        }
        println!("#1716 blind fixture passed: {case}");
        std::process::exit(0);
    }
}

/// borg-reborn-rs (#1727): native fixtures for the walk-away dead end, with
/// the engine's own races, kinds and the shipped profile
/// (`BORG_TEST_DEAD_END`, `engine/tests/test_dead_end.py`). The Borg stands
/// at (40,20) in a one-grid pocket of granite; its only way out, (41,20), is
/// next to a floating eye at (42,20).
#[cfg(feature = "test-stair-handoff")]
pub(crate) mod dead_end_fixture {
    use super::*;
    use crate::borg_flow_kill::BorgKill;
    use crate::borg_headers::borg_trait_h::{BI_AMMO_POWER, BI_AMMO_TVAL, BI_FOOD, BI_FRACT, BI_LIGHT, BI_SHOTS};
    use crate::borg_io::borg_inkey;
    use crate::headers::list_terrain_h::{FEAT_FLOOR, FEAT_GRANITE};
    use crate::headers::list_object_flags_h::OF_THROWING;
    use crate::headers::list_tvals_h::{TV_ARROW, TV_SCROLL, TV_SHOT};

    const SEEN: u16 = 0x08 | crate::borg_cave_view::BORG_VIEW;
    const START: loc = loc { x: 40, y: 20 };
    const WAY: loc = loc { x: 41, y: 20 };
    const EYE: loc = loc { x: 42, y: 20 };

    pub(super) fn put(st: &mut BorgState, at: loc, feat: u32) {
        st.cave.grid_mut(at.x, at.y).feat = feat as u8;
    }

    /// The pocket: granite around (40,20), the way out (41,20) and the eye's
    /// grid floor, everything in view.
    pub(super) fn cave(st: &mut BorgState) {
        crate::borg_cave::borg_init_cave(st);
        for y in 1..40 {
            for x in 1..60 {
                put(st, loc { x, y }, FEAT_GRANITE);
            }
        }
        for at in [START, WAY, EYE, loc { x: 43, y: 20 }] {
            put(st, at, FEAT_FLOOR);
            st.cave.grid_mut(at.x, at.y).info |= SEEN;
        }
        // The corridor goes on past the eye into the unexplored level.
        put(st, loc { x: 44, y: 20 }, crate::headers::list_terrain_h::FEAT_NONE);
        st.borg.c = START;
        st.borg.time.now = 100;
        st.borg.time.level = 20;
        st.borg.goal.recalling = 0;
        st.borg.mon = Default::default();
        let pack = usize::from(engine::z_info().pack_size);
        st.items.items[..pack].fill(crate::borg_item::blank_item());
        let bow = (crate::borg_item::inven_wield() + 1) as usize;
        let quiver = crate::borg_item::quiver_start() as usize;
        st.items.items[bow] = crate::borg_item::blank_item();
        st.items.items[quiver] = crate::borg_item::blank_item();
        st.borg.has.fill(0);
        st.danger = Default::default();
        st.kills.cnt = 0;
        st.kills.nxt = 1;
        st.stairs.less.num = 0;
        st.stairs.more.num = 0;
        crate::borg_io::borg_flush_keys(st);
        for (t, v) in [
            (BI_CURHP, 72),
            (BI_MAXHP, 72),
            (BI_CLEVEL, 5),
            (BI_CDEPTH, 5),
            (BI_LIGHT, 2),
            (BI_FOOD, 3),
            (BI_FRACT, 0),
            (BI_APHASE, 0),
            (BI_RECALL, 0),
            (BI_AMMO_TVAL, 0),
            (BI_AMMO_POWER, 0),
            (BI_SHOTS, 0),
        ] {
            st.borg.trait_[t as usize] = v;
        }
        st.borg.trait_[BI_MAXDEPTH as usize] = 6;
    }

    pub(super) fn monster(st: &mut BorgState, name: &[u8], at: loc) -> usize {
        let r_idx = (1..usize::from(engine::r_max()))
            .find(|&r| engine::race_name(r) == name)
            .expect("fixture race exists in the engine");
        let i = st.kills.nxt as usize;
        st.kills.kills[i] = BorgKill {
            r_idx: r_idx as u16,
            known: true,
            awake: true,
            pos: at,
            speed: 110,
            moves: 10,
            power: 11,
            when: st.borg.time.now,
            ..BorgKill::BLANK
        };
        put(st, at, FEAT_FLOOR);
        let g = st.cave.grid_mut(at.x, at.y);
        g.kill = i as u8;
        g.info |= SEEN;
        st.kills.nxt += 1;
        st.kills.cnt += 1;
        i
    }

    pub(super) fn phase_scroll(st: &mut BorgState) {
        let item = &mut st.items.items[0];
        item.tval = TV_SCROLL as u8;
        item.sval = st.item_val.sv_scroll_phase_door as u8;
        item.iqty = 1;
        item.aware = true;
        st.borg.trait_[BI_APHASE as usize] = 1;
    }

    fn bow(st: &mut BorgState) {
        let bow = (crate::borg_item::inven_wield() + 1) as usize;
        let quiver = crate::borg_item::quiver_start() as usize;
        st.items.items[bow].iqty = 1;
        let kind = (1..engine::k_max())
            .find(|&i| engine::kind(i).tval as u32 == TV_ARROW)
            .expect("an arrow kind in the engine");
        let arrow = &mut st.items.items[quiver];
        arrow.kind = kind as u32;
        arrow.sval = engine::kind(kind).sval as u8;
        arrow.tval = TV_ARROW as u8;
        arrow.iqty = 20;
        arrow.value = 1;
        arrow.dd = 1;
        arrow.ds = 4;
        arrow.aware = true;
        arrow.ident = true;
        st.borg.trait_[BI_AMMO_TVAL as usize] = TV_ARROW as i32;
        st.borg.trait_[BI_AMMO_POWER as usize] = 2;
        st.borg.trait_[BI_SHOTS as usize] = 10;
    }

    /// #1728's kept ammunition: Rounded Pebbles in the quiver, no launcher
    /// wielded, thrown by hand (`attack_throw_unlaunched_ammo`).
    fn pebbles(st: &mut BorgState) {
        let kind = (1..engine::k_max())
            .find(|&i| engine::kind(i).tval as u32 == TV_SHOT && engine::flag_has(&engine::kind(i).flags, OF_THROWING as i32))
            .expect("a throwing shot kind in the engine");
        let k = engine::kind(kind);
        let pebble = &mut st.items.items[crate::borg_item::quiver_start() as usize];
        pebble.kind = kind as u32;
        pebble.tval = TV_SHOT as u8;
        pebble.sval = k.sval as u8;
        pebble.flags = k.flags;
        pebble.iqty = 19;
        pebble.weight = 4;
        pebble.value = 1;
        pebble.dd = 1;
        pebble.ds = 2;
        pebble.aware = true;
        pebble.ident = true;
        st.borg.trait_[BI_AMMO_TVAL as usize] = 0;
    }

    fn scroll(st: &mut BorgState, slot: usize, sval: i32) {
        let kind = (1..engine::k_max())
            .find(|&i| {
                let kind = engine::kind(i);
                kind.tval as u32 == TV_SCROLL && i32::from(kind.sval) == sval
            })
            .expect("fixture kind is in the engine");
        let item = &mut st.items.items[slot];
        item.kind = kind as u32;
        item.tval = TV_SCROLL as u8;
        item.sval = sval as u8;
        item.iqty = 1;
        item.aware = true;
        item.ident = true;
    }

    pub(super) fn take_keys(st: &mut BorgState) -> Vec<u32> {
        let keys = st.io.queued_keys().to_vec();
        for _ in &keys {
            borg_inkey(st, true);
        }
        keys
    }

    fn read_keys(keys: &[u32]) -> bool {
        keys.contains(&u32::from(b'r'))
    }

    /// The moves after the targeting keys `*` `p`.
    fn aim(keys: &[u32]) -> Vec<u8> {
        let p = keys.iter().position(|&k| k == u32::from(b'p')).expect("the attack targets");
        keys[p + 1..]
            .iter()
            .take_while(|&&k| (u32::from(b'1')..=u32::from(b'9')).contains(&k) && k != u32::from(b'5'))
            .map(|&k| k as u8)
            .collect()
    }

    pub(crate) fn run(st: &mut BorgState, case: &str) -> ! {
        assert_eq!(p(Param::caution_walk_away_dead_end), 1, "run with the shipped profile");
        assert_eq!(p(Param::caution_walk_away_immobile), 1, "run with the shipped profile");
        assert!(st.item_val.sv_scroll_phase_door > 0);
        match case {
            // Conditions 1-3 hold: a Phase Door scroll is read, with no enemy
            // adjacent and the eye out of reach of the Borg.
            "no-missile" => {
                cave(st);
                monster(st, b"floating eye", EYE);
                assert!(in_walk_away_reach(st, WAY.x, WAY.y));
                assert!(!in_walk_away_reach(st, START.x, START.y));
                phase_scroll(st);
                assert!(walk_away_dead_end(st), "the rule reads Phase Door");
                let keys = take_keys(st);
                assert!(read_keys(&keys), "keys {keys:?}");
            }
            // With a launcher and arrows the rule stays out, and the ordinary
            // attack shoots at the eye from out of its reach.
            "missile" => {
                cave(st);
                monster(st, b"floating eye", EYE);
                phase_scroll(st);
                bow(st);
                assert!(!walk_away_dead_end(st), "an attack results: the rule stays out");
                assert!(take_keys(st).is_empty());
                assert!(crate::borg_fight_attack::borg_attack(st, false), "the ordinary attack acts");
                let keys = take_keys(st);
                assert_eq!(aim(&keys), b"66", "shot at the eye: keys {keys:?}");
                assert_eq!(st.borg.c, START, "from out of its reach");
                // The next think, a miss without a message: the attack skips
                // one round (`missed_before`), and the rule still stays out.
                st.borg.time.now += 1;
                st.kills.kills[1].when = st.borg.time.now;
                st.fight_attack.successful_target = -12;
                assert!(!walk_away_dead_end(st), "a shot pending: the rule stays out");
                assert!(take_keys(st).is_empty());
            }
            // A mobile threat in view with a missile (#736: its danger at
            // least `attack_mobile_threat_percent` of the HP: a hasted kobold
            // two grids away, 10 HP):
            // the attack takes the kobold first; it acts every think, never
            // standing still. With the kobold gone it shoots the eye.
            "mobile-threat" => {
                cave(st);
                st.borg.trait_[BI_CURHP as usize] = 10;
                for x in 36..40 {
                    put(st, loc { x, y: 20 }, FEAT_FLOOR);
                    st.cave.grid_mut(x, 20).info |= SEEN;
                }
                monster(st, b"floating eye", EYE);
                let kobold = monster(st, b"kobold", loc { x: 38, y: 20 });
                // Hasted: it reaches the Borg this turn.
                st.kills.kills[kobold].speed = 130;
                phase_scroll(st);
                bow(st);
                let danger = crate::borg_danger::borg_danger_one_kill(st, START.y, START.x, 1, kobold as i32, true, false);
                assert!(danger * 100 >= p(Param::attack_mobile_threat_percent) * 10, "the kobold is a threat: danger {danger}");
                assert!(!walk_away_dead_end(st), "an attack results: the rule stays out");
                assert!(crate::borg_fight_attack::borg_attack(st, false), "the ordinary attack acts");
                let keys = take_keys(st);
                assert_eq!(aim(&keys), b"44", "the kobold first: keys {keys:?}");
                // The arrows hit and killed it: the hit message (borg_update's
                // `target_worked`) leaves the next shot allowed.
                crate::borg_flow_kill::borg_delete_kill(st, kobold as i32);
                st.fight_attack.successful_target = 2;
                st.borg.time.now += 1;
                st.kills.kills[1].when = st.borg.time.now;
                assert!(!walk_away_dead_end(st), "the eye is shot: the rule stays out");
                assert!(crate::borg_fight_attack::borg_attack(st, false), "the ordinary attack acts");
                let keys = take_keys(st);
                assert_eq!(aim(&keys), b"66", "then the eye: keys {keys:?}");
            }
            // No line of fire (the eye's grid is out of view) from the dead
            // end's nearest firing grid, where the Borg stands: the missile is
            // unusable, condition 3 holds, Phase Door is read.
            "no-line-of-fire" => {
                cave(st);
                monster(st, b"floating eye", EYE);
                st.cave.grid_mut(EYE.x, EYE.y).info &= !crate::borg_cave_view::BORG_VIEW;
                phase_scroll(st);
                bow(st);
                assert!(crate::borg_fight_attack::borg_attack_estimate(st).is_none_or(|d| d <= 0));
                assert!(walk_away_dead_end(st), "the rule reads Phase Door");
                let keys = take_keys(st);
                assert!(read_keys(&keys), "keys {keys:?}");
            }
            // Owner, 2026-12-03 ("walk to a firing square"): a bow, the
            // Borg round a corner at (36,22) with no line of fire. It steps
            // through the dead end, never into the eye's reach, to (40,20),
            // the grid with a line of fire nearest the eye, and shoots.
            "walk-to-fire" => {
                cave(st);
                for at in [loc { x: 36, y: 20 }, loc { x: 37, y: 20 }, loc { x: 38, y: 20 }, loc { x: 39, y: 20 }, loc { x: 36, y: 21 }, loc { x: 36, y: 22 }] {
                    put(st, at, FEAT_FLOOR);
                    st.cave.grid_mut(at.x, at.y).info |= SEEN;
                }
                let eye = monster(st, b"floating eye", EYE);
                phase_scroll(st);
                st.borg.c = loc { x: 36, y: 22 };
                st.cave.grid_mut(EYE.x, EYE.y).info &= !crate::borg_cave_view::BORG_VIEW;
                // Without a missile there is nothing to walk to: Phase Door.
                assert!(!crate::borg_ranged::carries_missile(st));
                assert!(walk_away_dead_end(st), "no missile: the rule reads Phase Door");
                let keys = take_keys(st);
                assert!(read_keys(&keys), "Phase Door, no walk: keys {keys:?}");
                phase_scroll(st);
                bow(st);
                assert!(crate::borg_ranged::carries_missile(st));
                let mut steps = 0;
                while st.borg.c != (loc { x: 40, y: 20 }) {
                    steps += 1;
                    assert!(steps <= 6, "the walk ends");
                    // Out of view until the Borg has a line of fire.
                    st.cave.grid_mut(EYE.x, EYE.y).info &= !crate::borg_cave_view::BORG_VIEW;
                    assert!(walk_away_dead_end(st), "a step toward a firing grid, at {:?}", st.borg.c);
                    let keys = take_keys(st);
                    assert_eq!(keys.len(), 1, "one step: {keys:?}");
                    assert!(!read_keys(&keys), "no Phase Door while a firing grid is ahead");
                    let d = keys[0] as i32 - i32::from(b'0');
                    st.borg.c.x += (d - 1) % 3 - 1;
                    st.borg.c.y += if d >= 7 { -1 } else if d >= 4 { 0 } else { 1 };
                    assert!(!in_walk_away_reach(st, st.borg.c.x, st.borg.c.y), "never next to the eye: {:?}", st.borg.c);
                    st.borg.time.now += 1;
                    st.kills.kills[eye].when = st.borg.time.now;
                }
                st.cave.grid_mut(EYE.x, EYE.y).info |= crate::borg_cave_view::BORG_VIEW;
                assert!(!walk_away_dead_end(st), "an attack results: the rule stays out");
                assert!(crate::borg_fight_attack::borg_attack(st, false), "the ordinary attack acts");
                let keys = take_keys(st);
                assert_eq!(aim(&keys), b"66", "shot at the eye: keys {keys:?}");
            }
            // Owner, 2026-12-03: Deep Descent is a death sentence. Through
            // the dungeon think, a Scroll of Deep Descent, the only item, is
            // discarded (#470), never read, and it is no escape: with it in
            // the pack the melee is the last resort.
            "deep-descent" => {
                cave(st);
                let eye = monster(st, b"floating eye", EYE);
                let sval = st.item_val.sv_scroll_deep_descent;
                assert!(sval > 0);
                // The whole think runs: no equipment either, so nothing but
                // the scroll asks for an action.
                st.items.items.fill(crate::borg_item::blank_item());
                scroll(st, 0, sval);
                assert!(!dead_end_escapes_left(st), "Deep Descent is no escape");
                assert!(crate::borg_think_dungeon::borg_think_dungeon(st), "the think acts");
                let keys = take_keys(st);
                assert!(keys.contains(&u32::from(b'k')), "discarded: keys {keys:?}");
                assert!(!read_keys(&keys), "never read: keys {keys:?}");
                st.borg.time.now += 1;
                st.kills.kills[eye].when = st.borg.time.now;
                assert!(walk_away_dead_end(st), "no escape left: melee as the last resort");
                assert_eq!(take_keys(st), vec![u32::from(b'6')], "a step to the way out, no read");
            }
            // Review of #1734, finding 2: the melee approach lands on a
            // staircase in the eye's reach (down: the Borg has been deeper);
            // the walk-away step takes it.
            "stair-melee" => {
                cave(st);
                let eye = monster(st, b"floating eye", EYE);
                put(st, WAY, FEAT_MORE);
                assert!(walk_away_dead_end(st), "no escape left: melee as the last resort");
                assert_eq!(take_keys(st), vec![u32::from(b'6')], "the approach onto the staircase");
                st.borg.c = WAY;
                st.borg.time.now += 1;
                st.kills.kills[eye].when = st.borg.time.now;
                assert!(walk_away_step(st), "the staircase first");
                assert_eq!(take_keys(st), vec![u32::from(b'>')]);
            }
            // Re-review of #1734, finding 2: #1728's quivered pebbles, no
            // launcher, round the corner: no missile by the ranged coverage,
            // yet the attack throws them, so the Borg walks to the firing
            // grid, never into the reach, and throws.
            "pebbles" => {
                cave(st);
                for at in [loc { x: 36, y: 20 }, loc { x: 37, y: 20 }, loc { x: 38, y: 20 }, loc { x: 39, y: 20 }, loc { x: 36, y: 21 }, loc { x: 36, y: 22 }] {
                    put(st, at, FEAT_FLOOR);
                    st.cave.grid_mut(at.x, at.y).info |= SEEN;
                }
                let eye = monster(st, b"floating eye", EYE);
                phase_scroll(st);
                pebbles(st);
                st.borg.c = loc { x: 36, y: 22 };
                assert!(!crate::borg_ranged::carries_missile(st), "no launcher: no ranged coverage");
                assert!(crate::borg_fight_attack::carries_unlaunched_throw(st), "kept pebbles to throw");
                let mut steps = 0;
                while st.borg.c != (loc { x: 40, y: 20 }) {
                    steps += 1;
                    assert!(steps <= 6, "the walk ends");
                    st.cave.grid_mut(EYE.x, EYE.y).info &= !crate::borg_cave_view::BORG_VIEW;
                    assert!(walk_away_dead_end(st), "a step toward a firing grid, at {:?}", st.borg.c);
                    let keys = take_keys(st);
                    assert_eq!(keys.len(), 1, "one step: {keys:?}");
                    assert!(!read_keys(&keys), "no Phase Door while a firing grid is ahead");
                    let d = keys[0] as i32 - i32::from(b'0');
                    st.borg.c.x += (d - 1) % 3 - 1;
                    st.borg.c.y += if d >= 7 { -1 } else if d >= 4 { 0 } else { 1 };
                    assert!(!in_walk_away_reach(st, st.borg.c.x, st.borg.c.y), "never next to the eye: {:?}", st.borg.c);
                    st.borg.time.now += 1;
                    st.kills.kills[eye].when = st.borg.time.now;
                }
                st.cave.grid_mut(EYE.x, EYE.y).info |= crate::borg_cave_view::BORG_VIEW;
                assert!(!walk_away_dead_end(st), "an attack results: the rule stays out");
                assert!(crate::borg_fight_attack::borg_attack(st, false), "the ordinary attack acts");
                let keys = take_keys(st);
                assert!(keys.contains(&u32::from(b'v')), "a throw: keys {keys:?}");
                assert_eq!(aim(&keys), b"66", "at the eye: keys {keys:?}");
            }
            // Re-review of #1734, finding 3: the grids tried belong to one
            // blocker's search. Phase Door ends it; a fresh search tries the
            // nearest grid again; the eye's record is deleted
            // (`borg_delete_kill`, re-review at 8ecb58fa) and a second eye
            // takes the same slot (as `borg_new_kill` reuses it): the
            // search starts anew.
            "new-blocker" => {
                cave(st);
                let eye = monster(st, b"floating eye", EYE);
                phase_scroll(st);
                bow(st);
                st.cave.grid_mut(EYE.x, EYE.y).info &= !crate::borg_cave_view::BORG_VIEW;
                assert!(walk_away_dead_end(st), "no shot: Phase Door");
                assert!(read_keys(&take_keys(st)));
                assert_eq!(st.borg.dead_end_no_shot, (None, Vec::new()), "the order acted: the search ended");
                // Phase Door landed back inside: a fresh search tries START.
                phase_scroll(st);
                st.borg.time.now += 1;
                st.kills.kills[eye].when = st.borg.time.now;
                let _ = dead_end_firing_step(st, &dead_end_here(st).expect("the dead end"));
                assert_eq!(st.borg.dead_end_no_shot.1, vec![START], "tried for the first eye");
                let record = st.kills.kills[eye];
                crate::borg_flow_kill::borg_delete_kill(st, eye as i32);
                assert_eq!(st.borg.dead_end_no_shot, (None, Vec::new()), "the blocker forgotten: the search ended");
                // A second eye in the same slot, at the same grid.
                st.kills.kills[eye] = record;
                st.cave.grid_mut(EYE.x, EYE.y).kill = eye as u8;
                st.kills.cnt += 1;
                let de = dead_end_here(st).expect("the dead end, past the second eye");
                assert_eq!(de.blocker, eye, "the slot is reused");
                let _ = dead_end_firing_step(st, &de);
                assert_eq!(st.borg.dead_end_no_shot.1, vec![START], "only START, tried anew");
            }
            // Re-review of #1734 at 8ecb58fa: the dungeon think's ordinary
            // attack acts and returns before the rule is asked; the search
            // ends there.
            "attack-resets" => {
                cave(st);
                let eye = monster(st, b"floating eye", EYE);
                st.items.items.fill(crate::borg_item::blank_item());
                bow(st);
                st.cave.grid_mut(EYE.x, EYE.y).info &= !crate::borg_cave_view::BORG_VIEW;
                let _ = dead_end_firing_step(st, &dead_end_here(st).expect("the dead end"));
                assert_eq!(st.borg.dead_end_no_shot.1, vec![START], "tried while the eye is out of view");
                st.cave.grid_mut(EYE.x, EYE.y).info |= crate::borg_cave_view::BORG_VIEW;
                st.borg.time.now += 1;
                st.kills.kills[eye].when = st.borg.time.now;
                assert!(crate::borg_think_dungeon::borg_think_dungeon(st), "the think acts");
                let keys = take_keys(st);
                assert_eq!(aim(&keys), b"66", "the ordinary attack shoots the eye: keys {keys:?}");
                assert_eq!(st.borg.dead_end_no_shot, (None, Vec::new()), "the attack acted: the search ended");
            }
            // Review of #1734, finding 3: the nearest firing grid (40,20)
            // finds no shot; the walk tries the other angle, (40,22), at
            // the same distance, and shoots from there.
            "second-angle" => {
                cave(st);
                for at in [loc { x: 39, y: 21 }, loc { x: 40, y: 22 }, loc { x: 41, y: 21 }] {
                    put(st, at, FEAT_FLOOR);
                    st.cave.grid_mut(at.x, at.y).info |= SEEN;
                }
                let eye = monster(st, b"floating eye", EYE);
                phase_scroll(st);
                bow(st);
                st.cave.grid_mut(EYE.x, EYE.y).info &= !crate::borg_cave_view::BORG_VIEW;
                let mut steps = 0;
                while st.borg.c != (loc { x: 40, y: 22 }) {
                    steps += 1;
                    assert!(steps <= 4, "the walk ends");
                    assert!(walk_away_dead_end(st), "a step toward the other angle, at {:?}", st.borg.c);
                    let keys = take_keys(st);
                    assert_eq!(keys.len(), 1, "one step: {keys:?}");
                    let d = keys[0] as i32 - i32::from(b'0');
                    st.borg.c.x += (d - 1) % 3 - 1;
                    st.borg.c.y += if d >= 7 { -1 } else if d >= 4 { 0 } else { 1 };
                    assert!(!in_walk_away_reach(st, st.borg.c.x, st.borg.c.y), "never next to the eye: {:?}", st.borg.c);
                    st.borg.time.now += 1;
                    st.kills.kills[eye].when = st.borg.time.now;
                }
                assert_eq!(st.borg.dead_end_no_shot.1, vec![START], "the nearest grid was tried");
                st.cave.grid_mut(EYE.x, EYE.y).info |= crate::borg_cave_view::BORG_VIEW;
                assert!(!walk_away_dead_end(st), "an attack results: the rule stays out");
                assert!(crate::borg_fight_attack::borg_attack(st, false), "the ordinary attack acts");
                let keys = take_keys(st);
                assert_eq!(aim(&keys), b"99", "shot at the eye: keys {keys:?}");
            }
            // Review of #1734, finding 3: rubble on the way out blocks every
            // ray from the dead end: with a bow, condition 3 holds.
            "no-ray" => {
                cave(st);
                monster(st, b"floating eye", EYE);
                put(st, WAY, crate::headers::list_terrain_h::FEAT_RUBBLE);
                phase_scroll(st);
                bow(st);
                assert!(crate::borg_ranged::carries_missile(st));
                assert!(walk_away_dead_end(st), "no grid with a line of fire: Phase Door");
                let keys = take_keys(st);
                assert!(read_keys(&keys), "keys {keys:?}");
            }
            // A staircase in the pocket: no dead end, nothing changes.
            "clean-way" => {
                cave(st);
                monster(st, b"floating eye", EYE);
                put(st, loc { x: 39, y: 20 }, FEAT_MORE);
                phase_scroll(st);
                assert!(!walk_away_dead_end(st), "a way out: the rule stays out");
                assert!(take_keys(st).is_empty());
            }
            // No missile and no escape (owner, 2026-12-03: melee as soon as
            // the escapes run out): with the eye alone, a step to the way
            // out, then a blow; another monster in view ends the melee.
            "melee" => {
                cave(st);
                let eye = monster(st, b"floating eye", EYE);
                assert!(walk_away_dead_end(st), "no escape left: melee as the last resort");
                assert_eq!(take_keys(st), vec![u32::from(b'6')], "a step to the way out");
                st.borg.c = WAY;
                st.borg.time.now += 10;
                st.kills.kills[eye].when = st.borg.time.now;
                assert!(walk_away_dead_end(st), "next to the eye: a blow");
                assert_eq!(take_keys(st), vec![u32::from(b'+'), u32::from(b'6')]);
                assert!(dead_end_melee_holds(st, eye), "walk_away_step does not step away");
                st.borg.time.now += 10;
                st.kills.kills[eye].when = st.borg.time.now;
                put(st, loc { x: 41, y: 21 }, FEAT_FLOOR);
                monster(st, b"kobold", loc { x: 41, y: 21 });
                assert!(!walk_away_dead_end(st), "another monster: the melee ends");
                assert!(st.borg.mon.dead_end_melee.is_none());
                assert!(take_keys(st).is_empty());
            }
            _ => panic!("unknown dead-end fixture: {case}"),
        }
        println!("#1727 dead-end fixture passed: {case}");
        std::process::exit(0);
    }
}

/// borg-reborn-rs (#1762, review of #1764): native fixtures for the slow
/// walk-away step's hit and run (`BORG_TEST_SLOW_WALK_AWAY`,
/// `engine/tests/test_slow_walk_away.py`), with the engine's own races and
/// energy table and the shipped profile. The Borg (speed 110, no missile)
/// stands at (40,20) in a lit room; creeping copper coins (speed 100) step
/// from (42,20) to (41,20), next to it. The look, the step and the danger
/// are the Borg's; the engine's scheduler is not run (the owner's goal is
/// to avoid most hits, not all: `two_turns`).
#[cfg(feature = "test-stair-handoff")]
pub(crate) mod slow_fixture {
    use super::dead_end_fixture::{cave, monster, phase_scroll, put, take_keys};
    use super::*;
    use crate::headers::list_terrain_h::FEAT_FLOOR;

    const START: loc = loc { x: 40, y: 20 };
    const FAR: loc = loc { x: 42, y: 20 };
    const NEXT: loc = loc { x: 41, y: 20 };
    const SEEN: u16 = 0x08 | crate::borg_cave_view::BORG_VIEW;

    /// The dead-end pocket opened into a room, (36..=44, 17..=23), so there
    /// is a square to step back to.
    fn room(st: &mut BorgState) {
        cave(st);
        for y in 17..=23 {
            for x in 36..=44 {
                put(st, loc { x, y }, FEAT_FLOOR);
                st.cave.grid_mut(x, y).info |= SEEN;
            }
        }
    }

    fn coins(st: &mut BorgState, at: loc) -> usize {
        st.borg.trait_[BI_SPEED as usize] = 110;
        let i = monster(st, b"creeping copper coins", at);
        st.kills.kills[i].speed = 100;
        i
    }

    /// Kill `i` steps from its grid to `to`.
    fn step(st: &mut BorgState, i: usize, to: loc) {
        let from = st.kills.kills[i].pos;
        st.cave.grid_mut(from.x, from.y).kill = 0;
        st.kills.kills[i].pos = to;
        st.cave.grid_mut(to.x, to.y).kill = i as u8;
    }

    fn blow(keys: &[u32]) -> bool {
        keys.first() == Some(&u32::from(b'+'))
    }

    pub(crate) fn run(st: &mut BorgState, case: &str) -> ! {
        assert_eq!(p(Param::caution_walk_away_slow), 1, "run with the shipped profile");
        assert_eq!(p(Param::caution_walk_away_slow_hit), 1, "run with the shipped profile");
        assert_eq!(p(Param::caution_walk_away_slow_timing), 1, "run with the shipped profile");
        assert_eq!(p(Param::caution_walk_away_slow_first), 1, "run with the shipped profile");
        match case {
            // It steps in: a blow, priced 0 for the next action only in the
            // look around; the next think, the step back.
            "hit-and-run" => {
                room(st);
                let c = coins(st, FAR);
                assert!(walk_away_slow(st, usize::from(st.kills.kills[c].r_idx)));
                slow_walk_away_look(st);
                step(st, c, NEXT);
                slow_walk_away_look(st);
                assert!(slow_arrived(st, c), "it stepped in since the last look");
                st.borg.mon.slow_timing_now = true;
                let now = crate::borg_danger::borg_danger_one_kill(st, START.y, START.x, 1, c as i32, true, false);
                st.borg.mon.slow_timing_now = false;
                let full = crate::borg_danger::borg_danger_one_kill(st, START.y, START.x, 1, c as i32, true, false);
                assert_eq!(now, 0, "the look around: it cannot act first");
                assert!(full > 0, "every other caller: the full danger ({full})");
                assert!(walk_away_step(st));
                assert_eq!(take_keys(st), vec![u32::from(b'+'), u32::from(b'6')], "a blow at it");
                slow_walk_away_look(st);
                assert!(!slow_arrived(st, c), "it did not move again");
                assert!(walk_away_step(st));
                let keys = take_keys(st);
                assert!(!blow(&keys) && keys.len() == 1, "the step back: keys {keys:?}");
                assert!(!st.borg.goal.leaving, "hit and run: no leaving for want of a missile");
            }
            // Finding 1: hasted, it is as fast as the Borg's two turns
            // allow no more: the step back, no blow.
            "hasted" => {
                room(st);
                let c = coins(st, FAR);
                st.kills.kills[c].observed_fast = true;
                slow_walk_away_look(st);
                step(st, c, NEXT);
                slow_walk_away_look(st);
                assert!(walk_away_step(st));
                let keys = take_keys(st);
                assert!(!blow(&keys), "hasted: the step back, keys {keys:?}");
            }
            // Finding 4: the record of the coins seen at range is forgotten
            // and its slot goes to other coins seen next to the Borg: first
            // contact, the step back.
            "reused-slot" => {
                room(st);
                let c = coins(st, FAR);
                slow_walk_away_look(st);
                crate::borg_flow_kill::borg_delete_kill(st, c as i32);
                st.kills.nxt = c as i16;
                let d = coins(st, NEXT);
                assert_eq!(c, d, "the same slot");
                slow_walk_away_look(st);
                assert!(!slow_arrived(st, d), "a forgotten record: no arrival");
                assert!(walk_away_step(st));
                let keys = take_keys(st);
                assert!(!blow(&keys), "first contact: the step back, keys {keys:?}");
            }
            // Re-review of #1764, finding 2: coins seen in slot 1, then a new
            // level (a trapdoor) where other coins stand next to the Borg in
            // slot 1: first contact, the step back.
            "new-level" => {
                room(st);
                let c = coins(st, FAR);
                slow_walk_away_look(st);
                crate::borg_update::new_level(st);
                // The fixture's room resets the Borg's monster memory; the
                // look stays as `new_level` left it.
                let (seen, len, turn) = (st.borg.mon.slow_seen, st.borg.mon.slow_seen_len, st.borg.mon.slow_seen_turn);
                room(st);
                (st.borg.mon.slow_seen, st.borg.mon.slow_seen_len, st.borg.mon.slow_seen_turn) = (seen, len, turn);
                let d = coins(st, NEXT);
                assert_eq!(c, d, "the same slot on the new level");
                slow_walk_away_look(st);
                assert!(!slow_arrived(st, d), "a new level: no arrival");
                assert!(walk_away_step(st));
                let keys = take_keys(st);
                assert!(!blow(&keys), "first contact: the step back, keys {keys:?}");
            }
            // Second re-review of #1764: the escapes `borg_defend` scores read
            // the full danger. A charged Staff of Destruction, no teleport:
            // with the next action's danger 0 (a slow monster that has just
            // stepped in) and a full danger far past the avoidance, the
            // dispatcher uses the staff; with both 0 it does nothing.
            "defend-escape" => {
                room(st);
                let kind = (1..engine::k_max())
                    .find(|&i| {
                        let k = engine::kind(i);
                        k.tval as u32 == crate::headers::list_tvals_h::TV_STAFF && i32::from(k.sval) == st.item_val.sv_staff_destruction
                    })
                    .expect("a Staff of Destruction in the engine");
                let staff = &mut st.items.items[0];
                staff.kind = kind as u32;
                staff.tval = crate::headers::list_tvals_h::TV_STAFF as u8;
                staff.sval = engine::kind(kind).sval as u8;
                staff.iqty = 1;
                staff.pval = 5;
                staff.aware = true;
                staff.ident = true;
                st.borg.avoidance = 30;
                st.borg.trait_[BI_CURHP as usize] = 10;
                st.borg.trait_[BI_ATELEPORT as usize] = 0;
                st.borg.trait_[BI_AESCAPE as usize] = 0;
                assert!(!crate::borg_fight_defend::borg_defend_with(st, 0, 0), "no danger: no defence");
                assert!(take_keys(st).is_empty());
                assert!(crate::borg_fight_defend::borg_defend_with(st, 0, 3000), "the full danger: the escape");
                let keys = take_keys(st);
                assert_eq!(keys.get(3), Some(&u32::from(b'u')), "the staff is used, after the repeat count of one (0152): keys {keys:?}");
            }
            // Finding 5: in the pocket, no square to step back to: no hit
            // and run; the cornered path (cure, Phase Door, the last resort).
            "cornered" => {
                cave(st);
                let c = coins(st, FAR);
                phase_scroll(st);
                slow_walk_away_look(st);
                step(st, c, NEXT);
                slow_walk_away_look(st);
                assert!(slow_arrived(st, c));
                // The cornered path: Phase Door if it reads, otherwise the
                // think goes on to the last-resort blow (`walk_away_cornered`);
                // the granite pocket has no known landing, so here the latter.
                let acted = walk_away_step(st);
                let keys = take_keys(st);
                assert!(!blow(&keys), "no hit and run, keys {keys:?}");
                assert!(
                    (acted && keys.contains(&u32::from(b'r'))) || (!acted && st.borg.mon.walk_away_cornered.is_some()),
                    "the cornered path decides: acted {acted}, keys {keys:?}"
                );
            }
            _ => panic!("unknown slow walk-away fixture: {case}"),
        }
        println!("#1762 slow walk-away fixture passed: {case}");
        std::process::exit(0);
    }
}

#[cfg(test)]
mod surround_asks_tests {
    use super::surround_asks;

    /// Half-Troll Paladin 1647850739, game turn 9,783: danger 16 of HP 53
    /// with the cut at 66% of an avoidance of 53 (34).
    #[test]
    fn the_breeders_cut_holds_a_small_danger_and_keeps_a_large_one() {
        assert!(!surround_asks(16, Some(34)), "seven lice against two open grids, danger 16");
        assert!(!surround_asks(34, Some(34)), "at the cut");
        assert!(surround_asks(35, Some(34)), "over the cut");
    }

    #[test]
    fn without_the_breeders_cut_any_danger_asks() {
        assert!(surround_asks(1, None));
        assert!(!surround_asks(0, None), "no danger, no retreat");
    }
}

#[cfg(test)]
mod trail_route_tests {
    use super::drop_trail_route;
    use crate::state::BorgState;
    use crate::borg_flow::GOAL_DARK;

    /// PR 1776 review (finding 1): the trail cancels its own route, and only
    /// while no other route was committed since.
    #[test]
    fn the_trails_own_route_is_cancelled_and_another_is_left() {
        let mut st = BorgState::default();
        st.flow.commits = 7;
        st.borg.goal.type_0 = GOAL_DARK as i16;
        st.borg.breeder_trail_route = Some(7);
        drop_trail_route(&mut st);
        assert_eq!(st.borg.goal.type_0, 0, "the trail's route is dropped");
        assert_eq!(st.borg.breeder_trail_route, None);

        st.flow.commits = 8; // someone else committed a route since
        st.borg.goal.type_0 = GOAL_DARK as i16;
        st.borg.breeder_trail_route = Some(7);
        drop_trail_route(&mut st);
        assert_eq!(st.borg.goal.type_0, GOAL_DARK as i16, "another route is not the trail's to cancel");
        assert_eq!(st.borg.breeder_trail_route, None);
    }
}

#[cfg(test)]
mod on_kill_grid_tests {
    use super::on_kill_grid;
    use crate::headers::z_type_h::loc;

    #[test]
    fn one_step_away_is_not_arrival() {
        let at = loc { x: 10, y: 20 };
        assert!(on_kill_grid(at, at));
        assert!(!on_kill_grid(loc { x: 11, y: 20 }, at), "adjacent: the step onto the kill grid is still taken");
        assert!(!on_kill_grid(loc { x: 11, y: 21 }, at), "diagonal too");
    }
}

