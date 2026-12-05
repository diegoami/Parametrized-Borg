//! Physical capabilities shared by purchases, dispositions and replay.
//!
//! Rows are engine facts, not borg_power bonuses. The eight legacy needs
//! remain intact for historical replay. New records carry these curves and
//! per-copy supply vectors, including every secondary effect.
use std::collections::{BTreeMap, BTreeSet};
use crate::borg_headers::{borg_h::*, borg_trait_h::*};
use crate::borg_town_dispose::{KitItem, Place};
use crate::borg_town_stock::{Stock, BORG_BLACK_MARKET};
use crate::borg_town_utility::{Journey, UNIT};
use crate::borg_headers::borg_item_h::borg_item;
use crate::headers::list_tvals_h::*;
use crate::headers::list_effects_h::*;
use crate::headers::list_player_timed_h::*;
use crate::state::BorgState;
use crate::engine;
use crate::params::{value as param, Param};

pub const PACK: i64 = 8;
pub const HOME: i64 = 9;
const LIGHT: usize = 0;
const FOOD: usize = 1;
pub(crate) const HEAL: usize = 2;
pub(crate) const POISON: usize = 3;
pub(crate) const PHASE: usize = 4;
pub(crate) const RECALL: usize = 5;
const ATTACK: usize = 6;
pub(crate) const TELEPORT: usize = 7;
const LEVEL: usize = 8;
const OTHER: usize = 9;
const DIG: usize = 10;
const TRAPS: usize = 11;
const MONSTERS: usize = 12;
pub(crate) const INVISIBLE: usize = 13;
const MAP: usize = 14;
const ILLUMINATE: usize = 15;
const SPEED: usize = 16;
const FIRE: usize = 17;
const COLD: usize = 18;
const RESPOIS: usize = 19;
const ACID: usize = 20;
const ELEC: usize = 21;
const BUFF: usize = 22;
const MANA: usize = 23;
const EXPERIENCE: usize = 24;
const CURSE: usize = 25;
const ENCHANT: usize = 26;
const RECHARGE: usize = 27;
pub(crate) const CONFUSION: usize = 28;
pub(crate) const BLIND: usize = 29;
const FEAR: usize = 30;
const GLYPH: usize = 31;
const STATS: usize = 32;
const BOOKS: usize = 38;
const BANISH: usize = 47;
const DESTROY: usize = 48;
const WOUNDS: usize = 49;
const IDENTIFY: usize = 50;
const GAIN_EXPERIENCE: usize = 51;
const RECHARGE_TARGET: usize = 52;
const ACQUIRE: usize = 53;
const CUT: usize = 54;
const STUN: usize = 55;
const CONTROL: usize = 56;
const RANGER_MISSILES: usize = 57;
/// borg-reborn-rs (#491): the healing reserve. Every HP a supply heals counts
/// here as well as in HEAL; up to `town_heal_reserve_hp_percent` of max HP
/// it is worth the healing curve's first HP each (linear), past it nothing
/// more than the curve. Zero weight when the parameter is 0.
const HEAL_RESERVE: usize = 58;
/// borg-reborn-rs (#712): flasks of oil kept to throw, apart from the shared
/// ATTACK curve that launcher ammunition saturates. Each flask kept to throw
/// counts one unit here as well as its damage in ATTACK (as an arrow counts
/// in RANGER_MISSILES). Zero weight unless `town_oil_apart`.
const THROWN_OIL: usize = 59;
/// borg-reborn-rs (#716, owner): shots past the Ranger reserve's soft cap
/// (`town_ranger_arrows_max`, the requirement row's negative demand) on a
/// diminishing curve: C's shot curve, weight and demand scaled by
/// `town_ranger_arrows_curve_scale_percent` (as healing's). Any number is
/// worth something, each less than the last. Only the shots past the cap
/// count here. Zero weight unless both are set.
const EXTRA_SHOTS: usize = 60;
/// borg-reborn-rs (#761, owner: "we need to value phase doors much more,
/// especially for rangers"): the first `town_phase_reserve` Phase Doors as a
/// requirement, on top of the PHASE curve (whose first scroll is worth about
/// a third of the trip's escape weight, so 1-gold arrows and 20-gold potions
/// outbid it). Each is worth `town_phase_reserve_percent` of the trip's
/// escape weight; nothing past the reserve. Zero weight when the reserve is 0.
pub(crate) const PHASE_RESERVE: usize = 61;
const RANGED_RESERVE: usize = 62;
/// borg-reborn-rs (#859, owner): with `town_recall_curve_scale_percent` on,
/// the first `town_recall_reserve` Words of Recall as a requirement on top of
/// the RECALL curve, as PHASE_RESERVE is on top of PHASE.
pub(crate) const RECALL_RESERVE: usize = 63;
/// borg-reborn-rs (#863, owner: "being prepared to a variety of situations"):
/// with `town_prepared_percent` on, one small diminishing row per situation's
/// remedy, fed one unit per copy by whatever supplies the situation's
/// capability, so the first copies of each remedy are worth more than the
/// 21st of a volume kind. They sit on top of the condition-present curves.
const PREP_POISON: usize = 64;
const PREP_CURSE: usize = 65;
const PREP_INVISIBLE: usize = 66;
const PREP_CONFUSION: usize = 67;
const PREP_FEAR: usize = 68;
/// borg-reborn-rs (#863, owner: "make staple objects start losing value ...";
/// "it must be a decaying curve"; "Food and Light start decaying from 4,
/// phase door, flasks and CLW from 6, CSW from 4, CCW 2 ... class
/// dependent"): a staple's knee rows carry no supplies and no value, only a
/// knee. weight = decay percent + 128 x the units of one copy, demand = minus
/// the knee in the row's units (a positive demand: no knee). The copies past
/// the knee count for the decay percent of the copy before, so the amount the
/// curve sees is `decayed` (the 8th copy of 7 free keeps 80 percent, the 9th
/// 64, ...). Phase Door, oil, food and light: one row on their capability.
/// Each healing potion has a row of its own, fed one copy (`UNIT`) per potion
/// (Cure Light, Serious and Critical Wounds know their own knees), whose
/// units are the healing units one copy adds to the shared HEAL curve.
const STAPLE_CLW: usize = 69;
const STAPLE_CSW: usize = 70;
const STAPLE_CCW: usize = 71;
const STAPLE_PHASE: usize = 72;
const STAPLE_OIL: usize = 73;
const STAPLE_FOOD: usize = 74;
const STAPLE_LIGHT: usize = 75;
const RESTORE_LIFE_RESERVE: usize = STAPLE_LIGHT + 1;
/// borg-reborn-rs (#987): the first `town_first_cure` healing potions as a
/// requirement, each worth `town_first_cure_percent` of the trip's escape
/// weight, nothing past them. With the Phase Door reserve at 150 percent of
/// that weight a scroll, the first Cure Light Wounds (at most the healing
/// curve's first HP plus a full heal on the healing reserve) is worth less
/// than every reserved Phase Door, so a low-gold start bought no cure. Above
/// the reserve's percent, the first cures come before it. The row only exists
/// with `town_first_cure` above 0.
const FIRST_CURE: usize = RESTORE_LIFE_RESERVE + 1;
// The first-cure row must stay the last of the rows the model holds without the
// device rows: the model without it stops before it (`observe`), so a row appended
// after it would drop out of the off model. The device rows (#895) follow it and
// exist only with `town_device_percent`, padded like the first-cure row.

/// borg-reborn-rs (#1556, owner: "free pack slots from overlapping supplies to
/// cover missing fundamental needs"; on the list, 2026-11-29: "Recall: Yes. Phase
/// Door: No. Light Reserves: Yes. Food: Yes. And anything that is considered
/// fundamental for the DL you are supposed to visit with your CL"): the rows a
/// pack slot is freed for, when they are short and a source of them needs a
/// slot: the prepared Cure Critical Wounds row, the Recall reserve, the light
/// reserve, food, and the depth gate's consumables (`GATE_ROWS`). Each is read
/// only while it has weight and a target.
const FUNDAMENTAL: [usize; 11] = [PREP_CCW, RECALL_RESERVE, LIGHT, FOOD,
    GATE, GATE + 1, GATE + 2, GATE + 3, GATE + 4, GATE + 5, GATE + 6];
/// The healing potions' rows.
const HEAL_KINDS: [usize; 3] = [STAPLE_CLW, STAPLE_CSW, STAPLE_CCW];
/// borg-reborn-rs (#895, owner: "we are going to need space for other
/// devices"): with `town_device_percent` on, one requirement row per situation a
/// wand, staff or rod answers, counted in charges (`UNIT` each): a ranged attack,
/// an escape (a Staff of Teleportation), detection (Detect Invisible, Detect
/// Evil, Mapping) and monster control (Slow, Hold, Confuse Monster). The first N
/// charges together are worth `town_device_percent` of the trip weight, so a
/// learned, charged device is kept and bought as variety, not only as one more
/// source on a shared curve (an attack wand competes with arrows and oil).
const DEV_ATTACK: usize = FIRST_CURE + 1;
const DEV_ESCAPE: usize = DEV_ATTACK + 1;
const DEV_DETECT: usize = DEV_ESCAPE + 1;
const DEV_CONTROL: usize = DEV_DETECT + 1;
/// borg-reborn-rs (#1134, owner: "make the town planner start buying CCW and
/// cure poison in the same way that they buy detect invisible"): with
/// `town_prepared_ccw` above 0, a prepared row of its own fed one copy per
/// Potion of Cure Critical Wounds. Held only while it (or a row after it) is
/// on, so the model keeps its shape (and the play) with it off.
pub(crate) const PREP_CCW: usize = DEV_CONTROL + 1;
/// borg-reborn-rs (#1137, owner: "40 just Neutralize Poison"): with
/// `town_prepared_neutralize` above 0, a prepared row of its own fed one copy
/// per Potion of Neutralize Poison, so its percent raises that potion alone,
/// not every poison cure on the shared poison row (Resist Poison, Mushroom of
/// Purging, CCW). Held, as the CCW row, only while a dear row is on.
pub(crate) const PREP_NEUTRALIZE: usize = PREP_CCW + 1;
/// borg-reborn-rs (#1103; review of #1112, F1): one copy of a restoring
/// mushroom (Vigor, Purging) while nothing is drained, a requirement of one on
/// a row of its own, weighted by `town_restore_stat_percent`. It is not counted
/// on the stat rows: a mushroom that restores a drain cannot raise a healthy
/// stat, and a second copy adds nothing.
const RESTORE_STAT_RESERVE: usize = PREP_NEUTRALIZE + 1;
/// #1162: up to two full confusion cures, with extra purchase value only for CSW.
const CSW_RESERVE: usize = RESTORE_STAT_RESERVE + 1;
/// Situation capabilities a device supplies -> its device row. Invisible
/// detection is not here: a Staff of Detect Invisible already fills the prepared
/// Detect Invisible row, one copy a charge (`town_prepared_invisible`), so a
/// second row would count it twice (review of #898, F2). Teleport Other
/// (`OTHER`) is grouped with the control devices: it keeps a monster away.
const DEVICE_ROWS: [(usize, usize); 6] = [(ATTACK, DEV_ATTACK), (TELEPORT, DEV_ESCAPE),
    (MONSTERS, DEV_DETECT), (MAP, DEV_DETECT), (CONTROL, DEV_CONTROL), (OTHER, DEV_CONTROL)];
/// A capability with a knee of its own -> its row.
const STAPLES: [(usize, usize); 4] = [(PHASE, STAPLE_PHASE), (THROWN_OIL, STAPLE_OIL),
    (FOOD, STAPLE_FOOD), (LIGHT, STAPLE_LIGHT)];
const KNEE_UNIT: i64 = 128;
fn knee_row(decay: i64, per_copy: i64) -> i64 { per_copy.max(1) * KNEE_UNIT + decay.clamp(0, 100) }

/// A knee row, unpacked (#863; review F2). `per_copy` means two things, by
/// which rows read it, and the rows are never read the other way: on a
/// `STAPLES` row it is the units of one copy on the capability's own curve
/// (`Model::value` steps by it); on a `HEAL_KINDS` row, which counts potions
/// (`UNIT` each), it is the HEAL units one potion adds to the shared curve
/// (`Model::heal_loss` scales by it and steps by whole potions).
struct Knee { free: i64, per_copy: i64, decay: i64 }

/// None: the row is off (a positive demand, which is what an unset row holds).
fn knee_of(row: &[i64; 5]) -> Option<Knee> {
    if row[2] >= 0 { return None; }
    Some(Knee { free: -row[2], per_copy: row[1] / KNEE_UNIT, decay: row[1] % KNEE_UNIT })
}
/// The amount a curve sees for `amount` units: the first `free` as they are,
/// each further copy of `copy` units worth `decay` percent of the copy before.
fn decayed(amount: i64, free: i64, copy: i64, decay: i64) -> i64 {
    if copy <= 0 || amount <= free { return amount; }
    const ONE: i64 = 1_000_000;
    let (mut seen, mut at, mut keep) = (free, free, ONE);
    for _ in 0..200 {
        if at >= amount { break; }
        let next = (at + copy).min(amount);
        keep = (keep * decay / 100).max(1);
        seen += (next - at) * keep / ONE;
        at = next;
    }
    seen + (amount - at) * keep / ONE
}
/// Situation capability -> its prepared row.
const PREPARED: [(usize, usize); 5] = [(POISON, PREP_POISON), (CURSE, PREP_CURSE),
    (INVISIBLE, PREP_INVISIBLE), (CONFUSION, PREP_CONFUSION), (FEAR, PREP_FEAR)];
const CLASS_RANGER: i32 = 7;
const CLASS_MAGE: i32 = 1;
const CLASS_DRUID: i32 = 2;
const CLASS_PRIEST: i32 = 3;
const CLASS_NECROMANCER: i32 = 4;

/// #1103 (review of #1112, F2): whether an undrained stat of this value counts
/// toward the reserve of a restoring mushroom (Vigor, Purging): the kind is one the
/// Borg eats, and the stat is below 18/100 (the stat rows' own rule).
pub(crate) fn restore_reserved(reserve_kind: bool, stat: i32) -> bool { reserve_kind && stat < 18 + 100 }

/// borg-reborn-rs (#1103, owner: buy "the potions to gain stats" the Borg uses):
/// whether this class drinks the Potion of Brawn, Intellect, Contemplation,
/// Nimbleness or Toughness for `stat` (0 strength .. 4 constitution), which
/// gain that stat and lose another at random. The rule is `borg_junk`'s
/// (`borg_test_stuff`, the `sv_potion_inc_*2` kinds): a class that does not
/// want to risk the other stat never drinks it, so it is worth nothing to
/// buy. The five 8000-gold potions (Strength...) and Augmentation are drunk
/// at once by every class (`borg_use_things`) and are not asked here.
pub(crate) fn drinks_second_stat_potion(class: i32, stat: usize) -> bool {
    let caster = matches!(class, CLASS_MAGE | CLASS_DRUID | CLASS_NECROMANCER);
    match stat {
        0 => !caster,
        1 => matches!(class, CLASS_MAGE | CLASS_NECROMANCER),
        2 => matches!(class, CLASS_PRIEST | CLASS_DRUID),
        3 => !matches!(class, CLASS_MAGE | CLASS_PRIEST | CLASS_DRUID | CLASS_NECROMANCER),
        _ => true,
    }
}
/// borg-reborn-rs (#1371): the stat (0 strength .. 4 constitution) of a
/// gain-one/lose-one potion (Brawn, Intellect, Contemplation, Nimbleness,
/// Toughness: `object.txt`, `RESTORE_STAT`, `GAIN_STAT`, `LOSE_RANDOM_STAT`).
pub(crate) fn second_stat_kind(st: &BorgState, sval: i32) -> Option<usize> {
    second_stat_kind_of(&st.item_val, sval)
}

fn second_stat_kind_of(iv: &crate::borg_item_val::ItemValState, sval: i32) -> Option<usize> {
    [iv.sv_potion_inc_str2, iv.sv_potion_inc_int2, iv.sv_potion_inc_wis2, iv.sv_potion_inc_dex2, iv.sv_potion_inc_con2]
        .iter().position(|&kind| kind >= 0 && kind == sval)
}

/// borg-reborn-rs (#1371): the one rule for buying, keeping and drinking
/// the gain-one/lose-one potions is on.
pub(crate) fn stat_trade_policy() -> bool { param(Param::town_stat_trade_policy) != 0 }

/// borg-reborn-rs (#1371): a stat value on the engine's table scale, in
/// tenths of a table step. The tables (`adj_*`) are indexed by
/// `player-calcs.c:calc_bonuses`'s `ind`: `v - 3` below 18, and
/// `15 + (v - 18) / 10` from 18; a point below 18 is a step, a point of
/// 18/xx a tenth of one. The base value never passes 18/100
/// (`player.c:player_stat_inc:149`).
pub(crate) fn stat_tenths(v: i32) -> i64 {
    let v = i64::from(v.clamp(3, 18 + 100));
    if v < 18 { (v - 3) * 10 } else { 150 + (v - 18) }
}

/// borg-reborn-rs (#1371): the gain of `GAIN_STAT` from base value `v`, in
/// tenths, summed over the engine's equally likely rolls, and their number
/// (`player.c:player_stat_inc:145-169`): +1 below 18; from 18 to 18/89,
/// `randint1(g) + g / 2` with `g = ((118 - v) / 2 + 3) / 2`, at most 18/99;
/// 18/90 or more becomes 18/100; nothing at 18/100.
pub(crate) fn stat_gain_tenths(v: i32) -> (i64, i64) {
    if v >= 18 + 100 { return (0, 1); }
    if v < 18 { return (stat_tenths(v + 1) - stat_tenths(v), 1); }
    if v >= 18 + 90 { return (stat_tenths(18 + 100) - stat_tenths(v), 1); }
    let g = (((18 + 100 - v) / 2 + 3) / 2).max(1);
    let sum = (1..=g).map(|r| stat_tenths((v + r + g / 2).min(18 + 99)) - stat_tenths(v)).sum();
    (sum, i64::from(g))
}

/// borg-reborn-rs (#1371): the loss of a permanent `player_stat_dec` from
/// base value `v`, in tenths (`player.c:player_stat_dec:187-196`): 10
/// points above 18/10, down to 18 from 18/01 to 18/10, a point from 4 to
/// 18, nothing at 3. Sustains do not stop it (`effect-handler-general.c:
/// effect_handler_LOSE_RANDOM_STAT:852-869` calls it directly).
pub(crate) fn stat_loss_tenths(v: i32) -> i64 {
    let after = if v > 18 + 10 { v - 10 } else if v > 18 { 18 } else if v > 3 { v - 1 } else { v };
    stat_tenths(v) - stat_tenths(after)
}

/// borg-reborn-rs (#1371): whether drinking the gain-one/lose-one potion of
/// `stat` is worth it at base stats `stats` (strength .. constitution): the
/// expected weighted gain reaches `margin` percent of the expected weighted
/// loss. `LOSE_RANDOM_STAT` takes one of the other four stats, each with
/// chance 1/4 (`effect_handler_LOSE_RANDOM_STAT:854-858`). `weights` are
/// percent per stat. A capped stat gains nothing and is never worth it.
pub(crate) fn stat_trade_worth(stats: [i32; 5], stat: usize, weights: [i64; 5], margin: i64) -> bool {
    let (gain, rolls) = stat_gain_tenths(stats[stat]);
    if gain <= 0 { return false; }
    let loss: i64 = (0..5).filter(|&s| s != stat).map(|s| weights[s].max(0) * stat_loss_tenths(stats[s])).sum();
    // gain / rolls * w >= margin / 100 * loss / 4
    400 * gain * weights[stat].max(0) >= margin.max(0) * rolls * loss
}

/// borg-reborn-rs (#1371): whether this character buys, keeps and drinks the
/// gain-one/lose-one potion of `stat`: a class that drinks it
/// (`drinks_second_stat_potion`, `borg_junk`'s table) and a trade that is
/// worth it (`stat_trade_worth`), with the weights `town_stat_trade_weight_*`
/// and the margin `town_stat_trade_margin_percent` (per class with
/// `__<class>`). The stats are the permanent ones, `player->stat_max`
/// (review of #1372): the potion restores the stat it gains before
/// `GAIN_STAT` (`RESTORE_STAT`, `effect_handler_RESTORE_STAT`), so the gain
/// starts from the maximum, and `LOSE_RANDOM_STAT` lowers the maximum of
/// another (`player_stat_dec` with `permanent`). A temporary drain changes
/// neither. The restoration itself is not priced: the engine undoes a drain
/// at the next level-up and a Restore potion does it for less.
pub(crate) fn second_stat_potion_wanted(st: &BorgState, stat: usize) -> bool {
    let stats = engine::player_notice().stat_max.map(i32::from);
    second_stat_potion_wanted_at(st.borg.tr(BI_CLASS), stats, stat)
}

/// `second_stat_potion_wanted` at the given permanent stats (strength ..
/// constitution), without the game state.
pub(crate) fn second_stat_potion_wanted_at(class: i32, stats: [i32; 5], stat: usize) -> bool {
    if !drinks_second_stat_potion(class, stat) { return false; }
    let weights = [
        param(Param::town_stat_trade_weight_str), param(Param::town_stat_trade_weight_int),
        param(Param::town_stat_trade_weight_wis), param(Param::town_stat_trade_weight_dex),
        param(Param::town_stat_trade_weight_con),
    ].map(i64::from);
    stat_trade_worth(stats, stat, weights, i64::from(param(Param::town_stat_trade_margin_percent)))
}

/// borg-reborn-rs (#1371): the gain-one/lose-one potion `sval` is a kind
/// this character will not drink at these permanent stats.
fn stat_trade_refused_at(
    iv: &crate::borg_item_val::ItemValState, class: i32, stats: [i32; 5], tval: u32, sval: i32,
) -> bool {
    tval == TV_POTION
        && second_stat_kind_of(iv, sval).is_some_and(|stat| !second_stat_potion_wanted_at(class, stats, stat))
}

/// borg-reborn-rs (#1371): under town_stat_trade_policy, a gain-one/lose-one
/// potion this character will not drink (`second_stat_potion_wanted`).
fn stat_trade_refused(st: &BorgState, tval: u32, sval: i32) -> bool {
    stat_trade_policy() && refused_stat_trade_kind(st, tval, sval)
}

/// borg-reborn-rs (#1375): one rule for kinds this character refuses to
/// carry, switched on by `town_refused_kind_policy` (and, for the potions of
/// #1371, `town_stat_trade_policy`): the shop's offers (`supplies_of_kind`),
/// the pack and Home (`unwanted_home_item`, `borg_town_home::classify`) and
/// the floor (`refused_take_kind`) ask it. A kind is refused when it is
/// `WORTHLESS` (#443; Monster Confusion without `caution_cornered`), a
/// gain-one/lose-one potion the character will not drink (#1371), or, for an
/// Unlight class (the Necromancer, the only `PF_UNLIGHT` class in class.txt),
/// a Wooden Torch or a Scroll of Light (#1273). It does not read the stack's
/// knowledge: a caller asks it of a known kind.
/// borg-reborn-rs (#1572): under `town_weapon_enchant_targets`, also a
/// weapon-enchant scroll (To-Hit, To-Dam, *Enchant Weapon*) while nothing in
/// the kit is a target the enchanter would read it on.
pub(crate) fn refused_kind(st: &BorgState, tval: u32, sval: i32) -> bool {
    worthless(tval, sval)
        || stat_trade_refused(st, tval, sval)
        || (param(Param::town_refused_kind_policy) != 0
            && unlight_refused(st.borg.tr(BI_CLASS), &st.item_val, tval, sval))
        || covered_cure_kind(st, tval, sval)
        || untargeted_weapon_enchant(st, tval, sval)
}

/// borg-reborn-rs (#1557): the afflictions a durable protection prevents, so
/// a cure carried for them has no use: blindness, confusion and fear by the
/// object flag `PROT_BLIND`, `PROT_CONF` and `PROT_FEAR`, and poisoning by a
/// permanent poison resistance (`player_timed.txt`: `fail:1:PROT_BLIND`,
/// `fail:1:PROT_CONF`, `fail:1:PROT_FEAR`, `fail:2:POIS`). Every source of the
/// four checks the failure (`player-timed.c:player_inc_check:925-974`; no
/// `TIMED_INC_NO_RES` names them in `lib/gamedata/`). Stun is not here: a trap
/// stuns through `PROT_STUN` (`trap.txt`: `TIMED_INC_NO_RES:STUN`), and cuts
/// have no protection. The flags are the race's and class's
/// (`player.c:player_flags:303-313`, the warrior's `BRAVERY_30` included) and
/// the worn gear's, read again at every call, so taking off the gear brings
/// the cure back. Not `BI_RBLIND`: the trait also counts perfect saves with
/// light and dark resistance (`borg_trait`), which the engine does not.
/// Not `BI_RPOIS` either (review of #1565, #1145): a worn item that is not
/// fully known can carry the engine's exposure marker, a known poison
/// resistance of 1 written by `equip_learn_element`
/// (`obj-knowledge.c:2131-2160`) while the rune is unknown, with no real
/// resistance behind it. So poison counts as covered only by the race's own
/// resistance (`player->race->el_info`) or a worn item's whose resistance is
/// real: the item is fully known (`item.ident`: its `el_info` is the
/// object's, `borg_item_analyze`), or the player knows the poison rune
/// (`engine::player_knows_element_rune`; re-review of #1565: an item with the
/// rune known and another property still unknown), and not while a worn item
/// shows a poison vulnerability.
/// Temporary protection (`OPP_POIS`, `OPP_CONF`) does not count. An
/// affliction already on the character keeps its cure.
/// [poison, confusion, blindness, fear]; all false with `town_covered_cures` 0.
pub(crate) fn covered_afflictions(st: &BorgState) -> [bool; 4] {
    use crate::headers::list_object_flags_h::{OF_PROT_BLIND, OF_PROT_CONF, OF_PROT_FEAR};
    if param(Param::town_covered_cures) == 0 { return [false; 4]; }
    let race = engine::player_flags();
    let start = crate::borg_item::inven_wield() as usize;
    let end = (crate::borg_item::quiver_start() as usize).min(st.items.items.len());
    let durable = |flag: u32| engine::flag_has(&race, flag as i32)
        || st.items.items.get(start..end).is_some_and(|worn| worn.iter()
            .any(|i| i.iqty > 0 && engine::flag_has(&i.flags, flag as i32)));
    let free = |timed: u32| engine::player_timed(timed) <= 0;
    let pois = crate::headers::list_elements_h::ELEM_POIS;
    let worn = st.items.items.get(start..end).unwrap_or(&[]);
    let rune = engine::player_knows_element_rune(pois);
    let resists_poison = verified_poison_resistance(engine::player_race_res_level(pois),
        worn.iter().filter(|i| i.iqty > 0).map(|i| (i.ident || rune, i.el_info[pois as usize].res_level)));
    [resists_poison && free(TMD_POISONED),
     durable(OF_PROT_CONF) && free(TMD_CONFUSED),
     durable(OF_PROT_BLIND) && free(TMD_BLIND),
     durable(OF_PROT_FEAR) && free(TMD_AFRAID)]
}

/// borg-reborn-rs (review of #1565): poison resistance the engine really
/// grants, from the race's level and each worn item's (real, level), where
/// real means the item is fully known or the poison rune is: the race's or a
/// real item's above 0, and no worn item below 0. Any other item adds nothing
/// (its 1 may be the exposure marker) but its known vulnerability still
/// counts.
fn verified_poison_resistance(race: i16, worn: impl Iterator<Item = (bool, i16)>) -> bool {
    let mut resist = race > 0;
    for (ident, level) in worn {
        if level < 0 { return false; }
        if ident && level > 0 { resist = true; }
    }
    resist
}

/// The timed effect `timed` is one `covered_afflictions` names as covered.
fn covered_timed(covered: [bool; 4], timed: u32) -> bool {
    match timed {
        TMD_POISONED => covered[0], TMD_CONFUSED => covered[1],
        TMD_BLIND => covered[2], TMD_AFRAID => covered[3], _ => false,
    }
}

/// borg-reborn-rs (#1557): the effect is a role the planner no longer values:
/// a cure (`CURE` or `TIMED_DEC`) of a covered affliction, or the timed
/// telepathy of a Second Sight mushroom (`object.txt`: `TIMED_INC:TELEPATHY`,
/// the only kind that grants it), which the core never eats for: both of its
/// use sites cure blindness (`borg_item_use`, `item_use_second_sight`).
/// `telepathy_idle` is `town_covered_cures` on.
fn idle_role(covered: [bool; 4], telepathy_idle: bool, effect: u32, subtype: i32) -> bool {
    match effect {
        EF_CURE | EF_TIMED_DEC => subtype >= 0 && covered_timed(covered, subtype as u32),
        EF_TIMED_INC => telepathy_idle && subtype >= 0 && subtype as u32 == TMD_TELEPATHY,
        _ => false,
    }
}

/// borg-reborn-rs (#1557): a kind whose only roles are cures of covered
/// afflictions (with the idle telepathy and a mushroom's or potion's few
/// points of food, `NOURISH:INC_BY`, which buys nothing): a Second Sight
/// mushroom with `PROT_BLIND`, a Potion of Boldness with `PROT_FEAR`, a
/// Potion of Neutralize Poison with poison resistance. Any other effect (the
/// healing of a Cure Light Wounds, the mana of a Clear Mind, the cures still
/// uncovered) keeps the kind. A pure function of the effect list.
fn covered_only(effects: &[(u16, i32)], covered: [bool; 4]) -> bool {
    let cures = effects.iter().any(|&(e, sub)| matches!(u32::from(e), EF_CURE | EF_TIMED_DEC)
        && idle_role(covered, true, u32::from(e), sub));
    cures && effects.iter().all(|&(e, sub)| idle_role(covered, true, u32::from(e), sub)
        || (u32::from(e) == EF_NOURISH && sub == 0))
}

/// borg-reborn-rs (#1557): the potion or mushroom kind (`tval`, `sval`) is
/// refused because current protection covers every role it has
/// (`covered_only`): the shop's offers, a pack or Home copy (sold or dropped
/// in town with `town_home_reject_unwanted`) and the floor (with
/// `town_refused_kind_policy`) follow `refused_kind`. Always false with
/// `town_covered_cures` 0.
fn covered_cure_kind(st: &BorgState, tval: u32, sval: i32) -> bool {
    use std::sync::OnceLock;
    static KINDS: OnceLock<Vec<(u32, i32, Vec<(u16, i32)>)>> = OnceLock::new();
    if param(Param::town_covered_cures) == 0 || !matches!(tval, TV_POTION | TV_MUSHROOM) { return false; }
    let covered = covered_afflictions(st);
    if !covered.iter().any(|&c| c) { return false; }
    KINDS.get_or_init(|| (1..engine::k_max()).filter_map(|k| {
        let kind = engine::kind(k);
        let t = kind.tval as u32;
        matches!(t, TV_POTION | TV_MUSHROOM).then(|| (t, i32::from(kind.sval),
            engine::kind_effect_values(k, 0).into_iter().map(|(e, sub, _)| (e, sub)).collect()))
    }).collect())
        .iter().find(|(t, s, _)| (*t, *s) == (tval, sval))
        .is_some_and(|(_, _, effects)| covered_only(effects, covered))
}

/// borg-reborn-rs (#1572): a weapon-enchant scroll (object.txt: Enchant
/// Weapon To-Hit, `ENCHANT:TOHIT`; To-Dam, `ENCHANT:TODAM`; *Enchant
/// Weapon*, `ENCHANT:TOBOTH`) with no target in the current weapon, launcher,
/// swap weapon or ammo: the town neither buys nor keeps one for a possible
/// later upgrade, and a copy in the pack or Home is sold or dropped. Only the
/// target is read, not the gates that delay a read (blindness, confusion, the
/// level timer, light), so a scroll with a target is kept until it can be
/// read. *Enchant Weapon* is judged at the target it grants, as if held
/// (review of #1575), to hit or to dam.
/// borg-reborn-rs (#1579): and the armour scrolls (Enchant Armour,
/// `ENCHANT:TOAC`; *Enchant Armour*, judged as if held) while no worn armour
/// is a target of `borg_enchant_to_a`, so a weapon target that turns the
/// shared enchantment row on gives them no value.
fn untargeted_weapon_enchant(st: &BorgState, tval: u32, sval: i32) -> bool {
    use crate::borg_item_enchant::{armour_enchant_target, star_weapon_enchant_target, weapon_enchant_target};
    param(Param::town_weapon_enchant_targets) != 0
        && weapon_enchant_without_target(&st.item_val, tval, sval, |scroll| match scroll {
            WeaponScroll::ToHit => weapon_enchant_target(st, true),
            WeaponScroll::ToDam => weapon_enchant_target(st, false),
            WeaponScroll::Star => star_weapon_enchant_target(st),
            WeaponScroll::Armour => armour_enchant_target(st, false),
            WeaponScroll::StarArmour => armour_enchant_target(st, true),
        })
}

/// borg-reborn-rs (#1572, #1579): the enchant scroll kinds.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum WeaponScroll { ToHit, ToDam, Star, Armour, StarArmour }

/// borg-reborn-rs (#1572): `untargeted_weapon_enchant` with the target test
/// given (`target(kind)`); any other kind is not refused here.
fn weapon_enchant_without_target(
    iv: &crate::borg_item_val::ItemValState, tval: u32, sval: i32, target: impl Fn(WeaponScroll) -> bool,
) -> bool {
    if tval != TV_SCROLL || sval < 0 { return false; }
    let kind = if sval == iv.sv_scroll_enchant_weapon_to_hit { WeaponScroll::ToHit }
        else if sval == iv.sv_scroll_enchant_weapon_to_dam { WeaponScroll::ToDam }
        else if sval == iv.sv_scroll_star_enchant_weapon { WeaponScroll::Star }
        else if sval == iv.sv_scroll_enchant_armor { WeaponScroll::Armour }
        else if sval == iv.sv_scroll_star_enchant_armor { WeaponScroll::StarArmour }
        else { return false };
    !target(kind)
}

/// borg-reborn-rs (#1572, review of #1575, #1579): is the shared enchantment
/// row worth anything? C's test is the three need traits; under
/// `town_weapon_enchant_targets` it is the enchanters' own targets
/// (`targets`: a plain or star scroll's, weapon or armour), so a swap weapon
/// that is the only target gives its scroll a value and a need with no
/// target gives none. Each scroll kind is refused without its own target
/// (`untargeted_weapon_enchant`), so the row a weapon target turns on gives
/// an armour scroll nothing, and the other way round.
fn enchant_row_wanted(needs: [i32; 3], policy: bool, targets: impl FnOnce() -> bool) -> bool {
    let [armour, to_hit, to_dam] = needs;
    if !policy { return armour + to_hit + to_dam > 0; }
    targets()
}

/// borg-reborn-rs (#1375): an Unlight class (class.txt: `PF_UNLIGHT`, the
/// Necromancer only; `borg_light::CLASS_NECROMANCER`) does not use a Wooden
/// Torch or a Scroll of Light, the kinds `borg_town_shadow` leaves out of its
/// shop candidates and `borg_flow_take::unwanted_light_scroll` leaves on the
/// floor.
fn unlight_refused(class: i32, iv: &crate::borg_item_val::ItemValState, tval: u32, sval: i32) -> bool {
    class == crate::borg_light::CLASS_NECROMANCER
        && ((tval == TV_LIGHT && sval == iv.sv_light_torch)
            || (tval == TV_SCROLL && sval == iv.sv_scroll_light))
}

/// borg-reborn-rs (#1372 review): a kind the shipped dungeon policies still
/// use, so it is worth a walk although the town would not keep it: Treasure
/// Detection with `item_use_idle` (#1250), and the junk potions thrown with
/// `attack_throw_junk_potions` (#1253).
fn used_in_the_dungeon(st: &BorgState, tval: u32, sval: i32) -> bool {
    (param(Param::item_use_idle) != 0 && tval == TV_SCROLL && sval == st.item_val.sv_scroll_treasure_detection)
        || (param(Param::attack_throw_junk_potions) != 0 && tval == TV_POTION
            && crate::borg_junk::throwable_junk_potion_kind(sval))
}

/// borg-reborn-rs (#1371, #1375): a floor object of a known kind the Borg
/// refuses to carry is not worth a walk: the town would only sell or drop it.
/// The refused gain-one/lose-one potions count under `town_stat_trade_floor`;
/// the rest of `refused_kind` counts under `town_refused_kind_policy`, except
/// a kind a dungeon policy still uses (`used_in_the_dungeon`, review of
/// #1372). Only this walk is skipped: a stack stepped on while going elsewhere
/// is picked up by the engine's `pickup_always`; a refused potion is then
/// dropped on a quiet dungeon turn (`borg_junk::borg_discard_refused_stack`)
/// and anything else goes to the town's disposal.
pub(crate) fn refused_take_kind(st: &BorgState, kidx: usize) -> bool {
    if kidx == 0 { return false; }
    let kind = engine::kind(kidx);
    if !kind.aware { return false; }
    let (tval, sval) = (kind.tval as u32, i32::from(kind.sval));
    (stat_trade_floor() && refused_stat_trade_kind(st, tval, sval))
        || (param(Param::town_refused_kind_policy) != 0
            && refused_kind(st, tval, sval) && !used_in_the_dungeon(st, tval, sval))
}

/// borg-reborn-rs (#1371): the one place the floor rules ask: a refused
/// gain-one/lose-one potion kind, at the permanent stats.
pub(crate) fn refused_stat_trade_kind(st: &BorgState, tval: u32, sval: i32) -> bool {
    tval == TV_POTION && second_stat_kind(st, sval).is_some()
        && stat_trade_refused_at(&st.item_val, st.borg.tr(BI_CLASS),
            engine::player_notice().stat_max.map(i32::from), tval, sval)
}

/// borg-reborn-rs (#1371, review of #1372): the floor and dungeon rules for
/// the refused stat-trade potions are on (needs `town_stat_trade_policy`).
pub(crate) fn stat_trade_floor() -> bool {
    stat_trade_policy() && param(Param::town_stat_trade_floor) != 0
}

const COUNT: usize = NAMES.len();
/// borg-reborn-rs (food floor): the food items the core requires to be
/// prepared for any level (`borg_prepared`: "5 Food").
const READY_FOOD: i64 = 5;
/// borg-reborn-rs (#455 review): one Ration of Food's nutrition in the
/// food floor's unit (object.txt: Ration of Food, NOURISH:INC_BY 30).
pub(crate) const RATION_NUTRITION: i64 = 30;
/// borg-reborn-rs (#451): the "Hungry" grade of the FOOD timer is 15 percent
/// (player_timed.txt, `grade:y:15:Hungry`); `BI_ISHUNGRY` is food below
/// `PY_FOOD_HUNGRY`, and the core reads a Remove Hunger scroll then. A
/// `NOURISH:INC_TO` food (Remove Hunger 50, Honey-cake and Draught 60,
/// Waybread 75: object.txt) is worth what it adds from there.
pub(crate) const HUNGRY_PERCENT: i64 = 15;

/// borg-reborn-rs (review of #1474, P1): the tail percents a plan was scored
/// with, held in the model's own data so a town record carries them and a
/// replay scores the same plan the same way whatever the process's settings.
/// A policy row, not a capability: weight = the Cure Critical Wounds row's
/// tail percent (already 0 while its gate holds), carried = the other prepared
/// rows', Home = the device, healing and single-need rows'. Absent (an older
/// record, or every tail off): all 0.
pub(crate) const TAIL_POLICY: usize = CSW_RESERVE + 1;
/// borg-reborn-rs (#1504, owner, 2026-11-29: "increase the value of multi cure
/// devices"): a ware that answers several afflictions (poison, confusion,
/// blindness, fear, cuts, stun) supplies one unit of this row for each one
/// after the first, so its value is more than the sum of its rows. A requirement
/// of `MULTICURE_TARGET` units worth `town_multicure_percent` of the trip weight
/// each, so it has a ceiling, and it is paid only once the dear rows are
/// (`town_prepared_dear_after_recall`): after Recall and the staples. It is
/// after the policy row, so a record scored before it keeps every row where it
/// was; held only while `town_multicure_percent` is above 0.
pub(crate) const MULTI_CURE: usize = TAIL_POLICY + 1;
/// borg-reborn-rs (#1503, owner: "increase the value of all objects, also armor"):
/// the percent the weight of gear (the power of armor, weapons, rings: `Need::Power`)
/// is raised by, from the purse the plan was made at (`town_wealth_gear_from`,
/// `_percent`). A policy row after the multi-cure row, so it travels in the model
/// and a replay values the gear as the plan did: weight = the percent, nothing
/// else. Absent (an older record, or the percent 0): 0. The row's other columns hold
/// the extra copies the purse added to a buying target, in units, so the retention
/// rules can keep the base: demand = UNIT plus the Phase Door reserve's, carried = Cure Critical
/// Wounds, Home = the confusion and fear remedy rows (`Model::hard_target`).
pub(crate) const WEALTH_POLICY: usize = MULTI_CURE + 1;
/// borg-reborn-rs (#1556, owner: "anything that is considered fundamental for the
/// DL you are supposed to visit with your CL"): the consumables the depth gate of
/// the planned trip still lacks (`borg_prepared::consumable_shortfalls` at the
/// journey's depth), frozen in the model so a replay sees what the plan saw: one
/// row per requirement (`GATE_ROWS`, in the order of
/// `borg_prepared::CONSUMABLE_REQUIREMENTS`; review of 7c8caf28, P2: one shared row
/// let a food source fill the cures' need). Each source that counts toward a
/// requirement (a ware, a pack or a Home stack) supplies its row `UNIT` a copy.
/// weight = what one missing copy is worth (the trip weight), demand = minus the
/// copies missing, carried = copies added in this plan, Home = 1 while the plan
/// values the row (`Model::value_gate`: only once a slot is made or held for it),
/// else 0. Unvalued it is nothing to the solver (`Model::gain`); it is never a
/// reserve floor or a grouping bit. Absent with `town_overlap_make_way` off;
/// padded (weight 0) where nothing is missing.
pub(crate) const GATE: usize = WEALTH_POLICY + 1;
const GATE_COUNT: usize = 7;
fn gate_row(id: usize) -> bool { (GATE..GATE + GATE_COUNT).contains(&id) }
/// borg-reborn-rs (#1556, review of 7c8caf28, P2): whether a stack can act now,
/// a marker on every stack (weight 0, so no capability and no value): `ACTS_NOW`
/// a consumable or a staff or wand with a charge, `ROD_READY` a rod not charging,
/// `IDLE` a device that cannot act now. Only a stack that acts now covers another
/// in the make-way rule's overlap check, and a rod only another rod: the urgent
/// blindness and confusion routines use a Staff of Curing and have no rod path.
pub(crate) const ACTION: usize = GATE + GATE_COUNT;
pub(crate) const ACTS_NOW: i64 = 1;
pub(crate) const ROD_READY: i64 = 2;
pub(crate) const IDLE: i64 = 3;
/// borg-reborn-rs (#1556, re-review of 75fc7129, P1): the copies a shop offers
/// before the live adapter's weight cap (`borg_town_live::shopping_weight_capacity`,
/// with `town_shop_overloaded` 2), a marker on a ware the cap cut (weight 0: no
/// capability, no value), so the make-way rule can free weight for it and the
/// exchange's purchase is offered those copies; the solver's weight limit and the
/// executor's still bound what is bought. Recorded with the model, so a replay
/// sees the same offer.
pub(crate) const OFFER: usize = ACTION + 1;
/// borg-reborn-rs (#1688, review of #1692, P2): a device stack's split, a marker
/// (weight 0: no capability, no value) on a wand, staff or rod whose device rows
/// count devices (`counts_devices`): its copies, its usable charges (a wand or
/// staff: the stack's charges; a rod: the rods not charging) and which device
/// rows count devices (`device_stack`). `Model::units` reads it to give the
/// device rows what the engine's split gives `n` copies, not `n` times one copy.
/// Recorded with the model, so a replay sees the same split.
pub(crate) const DEVICE_STACK: usize = OFFER + 1;
/// borg-reborn-rs (#1763, owner: Detect Invisible as the same staple as
/// Neutralize Poison): the first `town_first_invisible` copies of anything that
/// reveals invisible monsters (a Scroll of Detect Invisible, a staff's or rod's
/// charges), a requirement worth `town_first_invisible_percent` of the trip's
/// escape weight each, from the first visit, with no tail (#1433). Absent while
/// it is off, so a model without it keeps its shape (and a recorded plan its rows).
pub(crate) const FIRST_INVISIBLE: usize = DEVICE_STACK + 1;
/// borg-reborn-rs (#1763): every row a Detect Invisible read supplies.
pub(crate) const INVISIBLE_ROWS: [usize; 3] = [INVISIBLE, PREP_INVISIBLE, FIRST_INVISIBLE];
/// borg-reborn-rs (#1763, re-review of baa0a50e): the potion-before-scroll
/// rule's own mark (`town_neutralize_before_invisible`), a row appended after
/// the first-Detect-Invisible row and never valued: its demand is
/// `NEUTRALIZE_FIRST_MARK` only in a model built with the rule. A model with
/// the first-copy row and the rule off has no mark.
pub(crate) const NEUTRALIZE_FIRST: usize = FIRST_INVISIBLE + 1;
pub(crate) const NEUTRALIZE_FIRST_MARK: i64 = UNIT + 1;
const _: () = assert!(NEUTRALIZE_FIRST + 1 == NAMES.len());
const _: () = assert!(GATE_COUNT == crate::borg_prepared::CONSUMABLE_REQUIREMENTS.len());
/// The most extra afflictions the bonus pays for: a Staff or Rod of Curing
/// (blindness, cuts, poison, stun, confusion) answers five, four after the first.
const MULTICURE_TARGET: i64 = 4;
/// The afflictions a ware can answer that count toward `MULTI_CURE`.
const AFFLICTIONS: [usize; 6] = [POISON, CONFUSION, BLIND, FEAR, CUT, STUN];
/// Added to the policy row's demand by a plan scored after #1433 (owner,
/// 2026-11-29): Detect Invisible takes no tail past its minimum. A row without it
/// (a plan recorded before) scores Detect Invisible with the shared tail, as
/// then, so a replay does not change an old plan's values.
pub(crate) const INVISIBLE_UNTAILED: i64 = 1 << 40;
pub const NAMES: [&str; 101] = ["light turns", "nutrition", "healing HP", "poison cure", "phase", "Recall",
    "ranged damage", "teleport", "level escape", "teleport other", "digging", "trap/door detection",
    "monster detection", "invisible detection", "mapping", "illumination", "speed", "resist fire",
    "resist cold", "resist poison", "resist acid", "resist electricity", "combat buff", "mana",
    "restore experience", "remove curse", "enchantment", "recharging", "confusion cure", "blindness cure",
    "fear cure", "glyph", "strength", "intelligence", "wisdom", "dexterity", "constitution", "charisma",
    "book 0", "book 1", "book 2", "book 3", "book 4", "book 5", "book 6", "book 7", "book 8",
    "banishment", "destruction", "wound/stun cure", "identify runes", "gain experience", "recharge target", "equipment opportunity", "cut reduction", "stun reduction", "monster control", "Ranger usable shots", "healing reserve", "thrown oil", "extra shots", "phase reserve", "ranged reserve", "recall reserve",
    "prepared: poison cure", "prepared: remove curse", "prepared: detect invisible", "prepared: confusion cure", "prepared: fear cure", "staple: Cure Light Wounds", "staple: Cure Serious Wounds", "staple: Cure Critical Wounds", "staple: Phase Door", "staple: oil", "staple: food", "staple: light", "restore life reserve", "first cure",
    "device: attack charges", "device: escape charges", "device: detection charges", "device: control charges",
    "prepared: Cure Critical Wounds", "prepared: Neutralize Poison", "restore stat reserve", "CSW reserve", "tail policy", "multi-cure bonus", "wealth policy",
    "gate: Recall", "gate: food", "gate: fuel", "gate: teleports", "gate: cures", "gate: Cure Critical Wounds",
    "gate: Cure Serious or Critical Wounds", "action now",
    "offer before the weight cap", "device stack", "first: Detect Invisible",
    "policy: Neutralize Poison before Detect Invisible"];

/// Curves: [capability, weight in utility thousandths, demand, carried, Home].
/// Supplies: [scope (shop 0..7, pack 8, Home 9), slot, capability, units/copy].
/// All dynamic class/level/effect facts are frozen here for engine-free replay.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Model {
    pub available: Vec<[i64;3]>,
    pub packing: Option<crate::borg_town_packing::Packing>,
    pub curves: Vec<[i64; 5]>,
    pub supplies: Vec<[i64; 4]>,
}

/// borg-reborn-rs (#716): the extra shots past the soft cap, which the
/// Ranger reserve's requirement row holds as its negative demand (no cap, no
/// extra value): the curve counts the shots past it.
fn extra_gain(m: &Model, r: &[i64; 5], n: i64) -> i64 {
    let Some(reserve) = m.curves.get(RANGER_MISSILES) else { return 0 };
    if reserve[2] >= 0 { return 0; }
    let cap = -reserve[2];
    let past = |a: i64| (a - cap).max(0);
    coverage(r, past((r[3] + n).max(0))) - coverage(r, past(r[3]))
}

fn coverage(row: &[i64; 5], amount: i64) -> i64 { coverage_with(row, amount, [0; 4]) }

/// `coverage` with the model's tail percents (`Model::tails`).
fn coverage_with(row: &[i64; 5], amount: i64, tails: [i32; 4]) -> i64 {
    if amount <= 0 || row[1] <= 0 { return 0; }
    if row[0] == CSW_RESERVE as i64 {
        let first = amount.min(UNIT);
        let second = (amount - first).min(UNIT);
        return row[1] * first / UNIT + (row[1] / 4) * second / UNIT;
    }
    if row[2] < 0 {
        let target = -row[2];
        let reserved = row[1] * amount.min(target) / target;
        // Extra light has a smaller diminishing return above the reserve.
        // Other negative-demand rows are satisfied once, such as a cure.
        if matches!(row[0] as usize, LIGHT | RESTORE_LIFE_RESERVE) && amount > target {
            let extra = amount - target;
            return reserved + (row[1] / 4).saturating_mul(extra) / (target + extra);
        }
        // borg-reborn-rs (owner, 2026-11-29: Cure Critical Wounds "works as
        // Word of Recall"): copies past the row's requirement are worth
        // something, each less than the last, never a ceiling.
        if let Some(percent) = prepared_tail_percent(row[0], tails[0], tails[1], tails[3]) {
            return reserved + prepared_tail(row[1], target, amount, percent);
        }
        // borg-reborn-rs (owner, 2026-11-29: "and for these no minimum"): the
        // other rows with a target are not a ceiling either.
        if requirement_tail_row(row[0]) {
            return reserved + prepared_tail(row[1], target, amount, tails[2]);
        }
        return reserved;
    }
    row[1].saturating_mul(amount) / amount.saturating_add(row[2].max(1))
}

impl Model {
    /// The coverage of `amount` on a curve (#863): the amount the curve sees
    /// is `decayed` when the capability has a knee row (Phase Door, oil, food,
    /// light). Without it, `coverage`.
    fn value(&self, id: usize, r: &[i64; 5], amount: i64) -> i64 {
        let knee = STAPLES.iter().find(|&&(cap, _)| cap == id).and_then(|&(_, row)| self.curves.get(row)).and_then(knee_of);
        match knee {
            Some(k) => coverage_with(r, decayed(amount, k.free, k.per_copy, k.decay), self.tails()),
            None => coverage_with(r, amount, self.tails()),
        }
    }
    /// The tail percents the plan is scored with (review of #1474, P1): the
    /// policy row's, [Cure Critical Wounds, the other prepared rows, the rest,
    /// Detect Invisible]; all 0 when the model has none. Detect Invisible's is the
    /// shared one, unless the row carries `INVISIBLE_UNTAILED` (#1433): a plan
    /// recorded before that change took the shared tail on it, and replays so.
    pub(crate) fn tails(&self) -> [i32; 4] {
        let at = |v: i64| i32::try_from(v.clamp(0, 10_000)).unwrap_or(0);
        self.curves.get(TAIL_POLICY).map_or([0; 4], |r| {
            [at(r[1]), at(r[3]), at(r[4]), if r[2] >= INVISIBLE_UNTAILED { 0 } else { at(r[3]) }]
        })
    }
    /// borg-reborn-rs (#1511, review of 2ebe873d, P2): the copies of a row the purse
    /// added to its buying target (`WEALTH_POLICY`: the escape, healing and cures
    /// extras, in units). They are valued, not a mandatory carry floor, so every
    /// retention rule (`row_keep`, the Home floor, the discard and exploration
    /// checks) reads `hard_target`, the row's own requirement without them.
    fn wealth_extra_units(&self, id: usize) -> i64 {
        let Some(r) = self.curves.get(WEALTH_POLICY) else { return 0 };
        match id {
            PHASE_RESERVE => r[2] - UNIT, // UNIT = none: a default row's demand
            PREP_CCW => r[3],
            PREP_CONFUSION | PREP_FEAR => r[4],
            _ => 0,
        }.max(0)
    }
    /// The units a requirement row holds as a hard floor: its target less what the
    /// purse added (`wealth_extra_units`).
    pub(crate) fn hard_target(&self, id: usize) -> i64 {
        self.curves.get(id).map_or(0, |r| (-r[2] - self.wealth_extra_units(id)).max(0))
    }
    /// borg-reborn-rs (#1556): the fundamental requirement rows (`FUNDAMENTAL`)
    /// the pack holds less of than their hard target, lowest id first.
    pub(crate) fn short_fundamentals(&self) -> Vec<usize> {
        let mut short: Vec<usize> = FUNDAMENTAL.iter().copied().filter(|&id| self.missing(id) > 0).collect();
        short.sort_unstable();
        short
    }
    /// borg-reborn-rs (#1556): the copies of the source at `scope`/`slot` (a
    /// shop ware, a pack or a Home stack) that fill the short rows it supplies,
    /// at most `most`; 0 when it supplies none of them.
    pub(crate) fn fundamental_copies(&self, scope: i64, slot: i64, short: &[usize], most: i64) -> i64 {
        self.units(scope, slot, 1).into_iter().filter(|&(id, n)| n > 0 && short.contains(&id))
            .map(|(id, n)| (self.missing(id) + n - 1) / n).max().unwrap_or(0).min(most.max(0))
    }
    /// borg-reborn-rs (#1556): the units a fundamental row still lacks: its hard
    /// target less the pack's; for a gate row, the copies the gate lacks as frozen,
    /// less those this plan adds.
    fn missing(&self, id: usize) -> i64 {
        let Some(r) = self.curves.get(id) else { return 0 };
        if r[1] <= 0 || r[2] >= 0 { return 0; }
        if gate_row(id) { (-r[2] - r[3]).max(0) } else { (self.hard_target(id) - r[3]).max(0) }
    }
    /// The worth of `amount` units on a gate row: its weight a copy, up to the
    /// copies missing.
    fn gate_worth(r: &[i64; 5], amount: i64) -> i64 {
        r[1].saturating_mul(amount.clamp(0, (-r[2]).max(0))) / UNIT
    }
    /// borg-reborn-rs (#1556): what the gate's missing copies `copies` of the
    /// source at `scope`/`slot` fill are worth to the make-way rule, whether or not
    /// the plan values the rows yet; 0 without them.
    pub(crate) fn gate_bonus(&self, scope: i64, slot: i64, copies: i64) -> i64 {
        self.units(scope, slot, copies.max(0)).into_iter().filter(|&(id, n)| gate_row(id) && n > 0)
            .map(|(id, n)| { let r = &self.curves[id]; Self::gate_worth(r, r[3] + n) - Self::gate_worth(r, r[3]) })
            .sum()
    }
    /// borg-reborn-rs (#1556, review of 7c8caf28, P1): from now on the gate rows
    /// count in `gain`, so the purchases and the Home withdrawals of this plan see
    /// what a slot made or held for them is for.
    pub(crate) fn value_gate(&mut self) {
        for id in GATE..(GATE + GATE_COUNT).min(self.curves.len()) { self.curves[id][4] = 1; }
    }
    /// borg-reborn-rs (#1556, re-review of 75fc7129, P1): mark the copies a ware
    /// offers before the weight cap (`OFFER`); nothing when the row is absent.
    pub(crate) fn mark_offer(&mut self, shop: u8, slot: u8, copies: i32) {
        if self.curves.len() > OFFER && copies > 0 {
            self.supplies.push([i64::from(shop), i64::from(slot), OFFER as i64, i64::from(copies)]);
        }
    }
    /// The copies marked by `mark_offer`, 0 when none.
    pub(crate) fn offer(&self, shop: u8, slot: u8) -> i32 {
        self.units(i64::from(shop), i64::from(slot), 1).into_iter().find(|&(id, _)| id == OFFER)
            .map_or(0, |(_, n)| i32::try_from(n).unwrap_or(0))
    }
    /// borg-reborn-rs (#1556, review of 7c8caf28, P2): whether the stack at
    /// `scope`/`slot` can act now (`ACTION`); a stack without the marker (a model
    /// built before it) acts now.
    fn action(&self, scope: i64, slot: i64) -> i64 {
        self.units(scope, slot, 1).into_iter().find(|&(id, _)| id == ACTION).map_or(ACTS_NOW, |(_, n)| n)
    }
    /// borg-reborn-rs (#1556, review of 7c8caf28, P2): whether the stack at `by`
    /// stands in for the one at `of` in the overlap check: it acts now, or both are
    /// rods and it is ready. A charging rod, an empty staff or wand covers nothing,
    /// and a rod never covers a staff, a wand or a consumable.
    pub(crate) fn covers(&self, by: (i64, i64), of: (i64, i64)) -> bool {
        match self.action(by.0, by.1) {
            ACTS_NOW => true,
            ROD_READY => self.action(of.0, of.1) != ACTS_NOW,
            _ => false,
        }
    }
    /// borg-reborn-rs (#1556): the capabilities a stack supplies: positive units on
    /// a row with weight. A row worth nothing (the recharge marker of a staff, a
    /// condition-present curve while the condition is absent) is no capability.
    pub(crate) fn capabilities(&self, scope: i64, slot: i64) -> BTreeSet<usize> {
        self.units(scope, slot, 1).into_iter()
            .filter(|&(id, n)| n > 0 && self.curves.get(id).is_some_and(|r| r[1] > 0))
            .map(|(id, _)| id).collect()
    }
    /// borg-reborn-rs (#1556): the dungeon's make way. While a fundamental row is
    /// short, of the pack stacks `eligible` (slot, copies) may give up, the one
    /// whose every capability another occupied pack slot (`occupied`) also
    /// supplies, that supplies none of the short rows, with the least loss; ties
    /// to the lower slot. None when nothing is short or no stack is covered.
    pub(crate) fn redundant_pack_stack(&self, eligible: &[(usize, i64)], occupied: &[usize]) -> Option<usize> {
        let short = self.short_fundamentals();
        if short.is_empty() { return None; }
        eligible.iter().filter_map(|&(slot, qty)| {
            let caps = self.capabilities(PACK, slot as i64);
            if caps.is_empty() || caps.iter().any(|id| short.contains(id)) { return None; }
            let covered = caps.iter().all(|cap| occupied.iter().any(|&other| other != slot
                && self.covers((PACK, other as i64), (PACK, slot as i64))
                && self.capabilities(PACK, other as i64).contains(cap)));
            covered.then(|| (self.loss_of(PACK, slot as i64, qty), slot))
        }).min().map(|(_, slot)| slot)
    }
    /// borg-reborn-rs (#1556): what the pack loses without `qty` copies of the
    /// stack at `scope`/`slot` (`keep`, without a `KitItem`).
    pub(crate) fn loss_of(&self, scope: i64, slot: i64, qty: i64) -> i64 {
        -self.gain(&self.units(scope, slot, -qty))
    }
    /// The percent the weight of gear is raised by (`WEALTH_POLICY`); 0 when the
    /// model has no such row.
    pub(crate) fn gear_percent(&self) -> i64 {
        self.curves.get(WEALTH_POLICY).map_or(0, |r| r[1].clamp(0, 100_000))
    }
    /// The healing units the decay takes off `copies` (in `UNIT`s per copy) of
    /// each healing potion: what a pack of 40 Cure Light Wounds adds to the
    /// HEAL curve is less than 40 times one. `after` adds the units of a
    /// change by row.
    fn heal_loss(&self, change: Option<&BTreeMap<usize, i64>>) -> i64 {
        HEAL_KINDS.iter().filter_map(|&row| {
            let curve = self.curves.get(row)?;
            let knee = knee_of(curve)?;
            // The row counts potions: step by one potion (`UNIT`), then price the
            // potions the decay takes off in the HEAL units one potion adds.
            let held = (curve[3] + change.and_then(|c| c.get(&row)).copied().unwrap_or(0)).max(0);
            Some(knee.per_copy * (held - decayed(held, knee.free, UNIT, knee.decay)) / UNIT)
        }).sum()
    }
    pub fn units(&self, scope: i64, slot: i64, count: i64) -> Vec<(usize, i64)> {
        let rows: Vec<(usize, i64)> = self.supplies.iter().filter(|r| r[0] == scope && r[1] == slot)
            .map(|r| (r[2] as usize, r[3])).collect();
        stack_units(&rows, count)
    }
    pub fn gain(&self, units: &[(usize, i64)]) -> i64 {
        let mut sum = BTreeMap::<usize, i64>::new();
        for &(id, n) in units { *sum.entry(id).or_default() += n; }
        sum.iter().map(|(&id, &n)| {
            let r = &self.curves[id];
            if id == RECHARGE && self.curves[RECHARGE_TARGET][3] == 0 { return 0; }
            // A healing potion's staple row only counts copies for `heal_loss`.
            if HEAL_KINDS.contains(&id) { return 0; }
            // #1556: a gate row counts only while the plan values it (`value_gate`).
            if gate_row(id) {
                if r[4] == 0 { return 0; }
                return Self::gate_worth(r, (r[3] + n).max(0)) - Self::gate_worth(r, r[3]);
            }
            if id == EXTRA_SHOTS { return extra_gain(self, r, n); }
            if id == HEAL {
                let (before, after) = ((r[3] - self.heal_loss(None)).max(0), ((r[3] + n).max(0) - self.heal_loss(Some(&sum))).max(0));
                return coverage(r, after) - coverage(r, before);
            }
            // borg-reborn-rs (#1504, review of f5969fed, P2): the multi-cure bonus is
            // earned once, wherever the device is, so a purchase is scored against
            // the pack plus the Home; the two columns stay separate (a transfer moves
            // units between them and leaves the total, `take` and `reserve` below).
            let held = if id == MULTI_CURE { r[3] + r[4] } else { r[3] };
            self.value(id, r, (held + n).max(0)) - self.value(id, r, held)
        }).sum()
    }
    /// borg-reborn-rs (#1763): whether a copy of the ware at `shop`/`slot`
    /// supplies row `id`.
    pub(crate) fn serves(&self, shop: u8, slot: u8, id: usize) -> bool {
        self.units(i64::from(shop), i64::from(slot), 1).iter().any(|&(cap, n)| cap == id && n > 0)
    }
    /// borg-reborn-rs (#1763, owner: "Dropping neutralize poison? That is
    /// definitely not what I want"): the potion-before-scroll rule applies to
    /// this model. It is on only in a model built with
    /// `town_neutralize_before_invisible`, which marks the appended
    /// `NEUTRALIZE_FIRST` row: a record from before #1763, the earlier play,
    /// and the first-copy row with the rule off replay unchanged (review of
    /// 4388a96e, F1; re-review of baa0a50e).
    /// Then a Detect Invisible row is valued (the #831 curve, the prepared row
    /// or the first-copy row) while the pack is short of Neutralize Poison:
    /// below a first-copy requirement or, on the curve, without a potion. The
    /// pack only (review of 4388a96e, F2): a potion left at Home is not carried
    /// on the trip; `step` counts one the plan takes.
    pub(crate) fn invisible_before_neutralize(&self) -> bool {
        if self.curves.get(NEUTRALIZE_FIRST).is_none_or(|r| r[2] != NEUTRALIZE_FIRST_MARK) { return false; }
        let Some(np) = self.curves.get(PREP_NEUTRALIZE) else { return false };
        let di = INVISIBLE_ROWS.iter().any(|&id| self.curves.get(id).is_some_and(|row| row[1] > 0));
        let want = if np[2] < 0 { -np[2] } else { UNIT };
        di && np[1] > 0 && np[3] < want
    }
    /// borg-reborn-rs (#1763): this model with every Detect Invisible row
    /// unvalued, for the re-solve that keeps the potion first.
    pub(crate) fn without_invisible(&self) -> Model {
        let mut m = self.clone();
        for id in INVISIBLE_ROWS { if let Some(row) = m.curves.get_mut(id) { row[1] = 0; } }
        m
    }
    pub fn ware(&self, shop: u8, slot: u8, count: i32) -> i64 {
        self.gain(&self.units(i64::from(shop), i64::from(slot), i64::from(count)))
    }
    pub fn ranged_reserve_copies(&self, shop: u8, slot: u8, picked: i32) -> Option<i32> {
        let row = self.curves.get(RANGED_RESERVE)?;
        let short = -row[2] - row[3];
        if short <= 0 { return None; }
        let per_copy = self.units(i64::from(shop), i64::from(slot), 1)
            .into_iter().find_map(|(id, n)| (id == RANGED_RESERVE).then_some(n))?;
        Some(picked.min(((short + per_copy - 1) / per_copy) as i32))
    }
    pub fn scope(it: &KitItem) -> i64 { if it.place == Place::Pack { PACK } else { HOME } }
    /// The opt-in fuel curve uses negative demand for its reserve. Home
    /// and other excess fuel cannot justify storing the last carried supply.
    pub fn protects_fuel(&self, it: &KitItem) -> bool {
        let Some(row) = self.curves.get(LIGHT) else { return false; };
        if row[1] <= 0 || row[2] >= 0 { return false; }
        self.units(Self::scope(it), i64::from(it.slot), i64::from(it.qty)).iter()
            .any(|&(id, turns)| id == LIGHT && turns > 0 && row[3] - turns < -row[2])
    }
    /// borg-reborn-rs (#1151): the copies of this stack one weighted reserve
    /// row (negative demand) still needs once the other carried supply is
    /// counted. The copy's own units come from the model, except for light:
    /// the model spreads a flask stack's refuelling bottles over the whole
    /// stack, so the floor counts the physical fuel of a copy
    /// (`KitItem::fuel`), when it is known and the stack supplies light.
    fn row_keep(&self, id: usize, it: &KitItem) -> i32 {
        if gate_row(id) { return 0; }
        let Some(row) = self.curves.get(id) else { return 0; };
        if row[1] <= 0 || row[2] >= 0 { return 0; }
        let units_of = |n: i64| -> i64 {
            self.units(Self::scope(it), i64::from(it.slot), n).iter().filter(|&&(cap, _)| cap == id).map(|&(_, u)| u).sum()
        };
        let qty = i64::from(it.qty);
        let modeled = units_of(1);
        // The multi-cure bonus is earned on the pack plus the Home (`gain`), so a stored
        // device covers it here too (review of 0498d529, P2).
        let held = if id == MULTI_CURE { row[3] + row[4] } else { row[3] };
        // #1433 (review of #1478, P2): an early Cure Critical Wounds target (from
        // DL5, before the gate's DL10) is bought and valued, not a mandatory carry
        // floor: the hard target is the copies the row already protected, counted
        // across the whole pack (the other stacks subtracted from it), not per stack.
        let target = match (id == PREP_CCW).then(|| self.ccw_hard_cap()).flatten() {
            Some(cap) => self.hard_target(id).min(i64::from(cap) * UNIT),
            None => self.hard_target(id),
        };
        // #1718 (post-merge review of #1692, P2): a device row's stack whose
        // split is not linear (`DEVICE_STACK`: two staves sharing one charge, a
        // rod stack partly charging) keeps the fewest copies whose leaving ones
        // take no more than the row can spare, as `units` splits them; one
        // copy's units times the stack would keep none.
        if (DEV_ATTACK..=DEV_CONTROL).contains(&id) {
            let stack = units_of(qty);
            if stack != modeled * qty {
                if stack <= 0 { return 0; }
                let other = held - stack;
                if other >= target { return 0; }
                return (0..=qty).find(|&kept| other + stack - units_of(qty - kept) >= target).unwrap_or(qty) as i32;
            }
        }
        if modeled <= 0 { return 0; }
        let per_copy = if id == LIGHT && it.fuel > 0 { it.fuel } else { modeled };
        let other = held - modeled * qty;
        let missing = (target - other).max(0);
        ((missing + per_copy - 1) / per_copy).clamp(0, qty) as i32
    }
    /// #1433 (review of #1478, P2): how many Cure Critical Wounds copies stay a
    /// hard floor while the target is the early one, from the policy row's demand
    /// (`UNIT` = no early target: all of them, as before; `UNIT + 1 + n` = n).
    fn ccw_hard_cap(&self) -> Option<i32> {
        let d = self.curves.get(TAIL_POLICY)?[2] % INVISIBLE_UNTAILED;
        (d > UNIT).then(|| i32::try_from((d - UNIT - 1).clamp(0, 99)).unwrap_or(0))
    }
    /// borg-reborn-rs (#1151): the copies of a fuel stack the light reserve
    /// still needs; the copies past them can go. `protects_fuel` asks the
    /// same of the whole stack, on the modeled units. A CL17 Mage with 34
    /// torches and a 20,000-turn reserve kept all of them (four would do) at
    /// -12 speed.
    /// The dispositions read `reserve_keep`, which includes this row.
    #[cfg(test)]
    pub fn fuel_keep(&self, it: &KitItem) -> i32 {
        self.row_keep(LIGHT, it)
    }
    /// borg-reborn-rs (#1151, review of #1155): the copies of this stack
    /// every weighted reserve row still needs (the light, Phase Door, Restore
    /// Life and ranged reserves, a first cure, a spell book): what may never
    /// be treated as excess.
    pub fn reserve_keep(&self, it: &KitItem) -> i32 {
        (0..self.curves.len()).map(|id| self.row_keep(id, it)).max().unwrap_or(0)
    }
    /// borg-reborn-rs (#1151): the copies of a curse-removing ware the Borg
    /// would read now, while it has a curse it wants removed (the CURSE row
    /// has weight: `BI_FIRST_CURSED`): what the row still lacks, in copies.
    /// Zero when there is no curse or the ware does not remove one.
    pub fn decurse_copies(&self, shop: u8, slot: u8) -> i32 {
        let Some(row) = self.curves.get(CURSE) else { return 0; };
        if row[1] <= 0 || row[2] >= 0 { return 0; }
        let per_copy: i64 = self.units(i64::from(shop), i64::from(slot), 1).iter()
            .filter(|&&(id, _)| id == CURSE).map(|&(_, n)| n).sum();
        if per_copy <= 0 { return 0; }
        let missing = (-row[2] - row[3]).max(0);
        ((missing + per_copy - 1) / per_copy).min(i64::from(i32::MAX)) as i32
    }
    /// Copies this pack stack must retain after counting other carried stacks.
    pub fn restore_life_keep(&self, item: &KitItem) -> i32 {
        let Some(row) = self.curves.get(RESTORE_LIFE_RESERVE) else { return 0; };
        if row[2] >= 0 || !self.units(Self::scope(item), i64::from(item.slot), 1)
            .contains(&(RESTORE_LIFE_RESERVE, UNIT)) {
            return 0;
        }
        ((-row[2] - row[3]) / UNIT + i64::from(item.qty)).clamp(0, i64::from(item.qty)) as i32
    }

    /// Copies of one kind needed to meet the live kit's explicit reserve
    /// rows, after crediting the other carried ways to meet each reserve.
    pub(crate) fn home_stock_floor(&self, item: &KitItem, held: i32) -> i32 {
        self.units(Self::scope(item), i64::from(item.slot), 1).into_iter()
            .filter_map(|(id, per_copy)| {
                let row = self.curves.get(id)?;
                if gate_row(id) || row[1] == 0 || row[2] >= 0 { return None; }
                let carried = if id == MULTI_CURE { row[3] + row[4] } else { row[3] };
                let other = (carried - i64::from(held) * per_copy).max(0);
                let missing = (self.hard_target(id) - other).max(0);
                Some(((missing + per_copy - 1) / per_copy).min(i64::from(i32::MAX)) as i32)
            }).max().unwrap_or(0)
    }

    pub fn keep(&self, it: &KitItem) -> i64 {
        -self.gain(&self.units(Self::scope(it), i64::from(it.slot), -i64::from(it.qty)))
    }
    pub fn take(&self, it: &KitItem) -> i64 {
        let mut units = self.units(Self::scope(it), i64::from(it.slot), i64::from(it.qty));
        // A withdrawal from the Home moves the device, it does not add one: the
        // multi-cure bonus is unchanged (#1504, review of f5969fed, P2).
        if it.place != Place::Pack { units.retain(|&(id, _)| id != MULTI_CURE); }
        self.gain(&units)
    }
    pub fn reserve(&self, it: &KitItem, sign: i64, discount: i64) -> i64 {
        // Not the multi-cure bonus: moving a device to or from the Home leaves the total
        // it is earned on unchanged (#1504, review of f5969fed, P2).
        self.units(Self::scope(it), i64::from(it.slot), i64::from(it.qty)).into_iter().filter(|(id, _)| !HEAL_KINDS.contains(id) && *id != MULTI_CURE && !gate_row(*id)).map(|(id, n)| {
            let r = &self.curves[id];
            let from = r[4];
            let to = (from + sign * n).max(0);
            (self.value(id, r, to) - self.value(id, r, from)) * discount / UNIT
        }).sum()
    }
    pub fn change(&mut self, it: &KitItem, sign: i64) {
        for (id, n) in self.units(Self::scope(it), i64::from(it.slot), sign * i64::from(it.qty)) {
            self.curves[id][3] = (self.curves[id][3] + n).max(0);
        }
    }
    pub fn change_home(&mut self, it: &KitItem, sign: i64) {
        for (id, n) in self.units(Self::scope(it), i64::from(it.slot), sign * i64::from(it.qty)) {
            // #1556: a gate row's Home column is its valued flag.
            if gate_row(id) { continue; }
            self.curves[id][4] = (self.curves[id][4] + n).max(0);
        }
    }
    /// The capabilities a ware supplies, one bit each, for grouping wares that
    /// close the same need (`shared_groups`). 128 bits (#863 review F1): ids
    /// reach 75 and a 64-bit mask folded every id from 63 up onto one bit, which
    /// merged unrelated groups (a fear remedy and a poison remedy) and made the
    /// solver choose one option for both. Bit 63 stays the packing-room sentinel,
    /// as in #864 (the Recall reserve, id 63, shares it as it did).
    pub fn mask(&self, shop: u8, slot: u8) -> u128 {
        self.units(i64::from(shop), i64::from(slot), 1).iter().filter(|&&(id, _)| !gate_row(id) && id != ACTION && id != OFFER).fold(0, |m, &(id, _)| m | (1u128 << id))
    }
    pub fn valid(&self) -> bool {
        self.available.iter().all(|r| (0..=7).contains(&r[0]) && (0..=255).contains(&r[1]) && (0..=255).contains(&r[2]))
            && (53..=COUNT).contains(&self.curves.len()) && self.packing.as_ref().is_none_or(|p| p.valid()) && self.curves.iter().enumerate().all(|(i, r)| r[0] == i as i64 && r[1] >= 0 && r[3] >= 0 && r[4] >= 0)
            && self.supplies.iter().all(|r| (0..=HOME).contains(&r[0]) && r[1] >= 0 && (0..self.curves.len() as i64).contains(&r[2]) && r[3] > 0)
    }
}

/// Context for the pure effect classifier; engine facts are obtained once.
struct Context<'a> {
    st: &'a BorgState,
    journey: Journey,
    lantern: bool,
    light_goal: i64,
    light_reserve: i64,
    restore_life_reserve: i64,
    restore_stat: bool,
    ranged_reserve: i64,
    readiness: Option<crate::borg_ranged::Need>,
    launcher_reserve: i64,
}

pub(crate) fn ranged_shopping() -> bool { param(Param::town_ranged_readiness) != 0 }

fn timed_cap(timed: u32) -> Option<usize> {
    match timed {
        TMD_FAST | TMD_SPRINT => Some(SPEED),
        TMD_OPP_FIRE => Some(FIRE), TMD_OPP_COLD => Some(COLD), TMD_OPP_POIS => Some(RESPOIS),
        TMD_OPP_ACID => Some(ACID), TMD_OPP_ELEC => Some(ELEC),
        // borg-reborn-rs (#486): not TMD_BOLD. A Bold timed effect is no buff
        // the core uses: the core takes Boldness only to cure fear (a Potion of
        // Boldness is CURE:AFRAID, priced through FEAR; borg_caution and
        // borg_recover quaff it when afraid), and the hunger list drinks wine
        // as food. The only kind with TIMED_INC:BOLD in object.txt is the
        // Pint of Fine Wine (no activation or class spell grants it), whose
        // buff value bought 14-21 pints a game that were never drunk for it.
        TMD_HERO | TMD_SHERO | TMD_BLESSED | TMD_SHIELD | TMD_STONESKIN | TMD_PROTEVIL
            | TMD_INVULN | TMD_ATT_ACID | TMD_ATT_ELEC | TMD_ATT_FIRE | TMD_ATT_COLD
            | TMD_ATT_POIS | TMD_ATT_EVIL | TMD_ATT_DEMON | TMD_ATT_VAMP | TMD_POWERSHOT => Some(BUFF),
        TMD_SINVIS => Some(INVISIBLE), TMD_TELEPATHY => Some(MONSTERS),
        _ => None,
    }
}

/// RANDOM/SELECT alternatives are mutually exclusive. Use the guaranteed
/// component-wise service rather than adding incompatible branches.
#[cfg(test)] // borg-reborn-rs (#400): only the effect-table tests use it.
fn effect_supply(effects: &[(u16, i32, i64)], hp: i64, service_turns: i64) -> Vec<(usize, i64)> {
    effect_supply_for_consumer(effects, hp, service_turns, false)
}

pub(crate) fn effect_supply_for_consumer(effects: &[(u16, i32, i64)], hp: i64, service_turns: i64, confusion: bool) -> Vec<(usize, i64)> {
    let mut sum = BTreeMap::<usize, i64>::new();
    let mut i = 0;
    while i < effects.len() {
        let e = effects[i];
        if matches!(u32::from(e.0), EF_RANDOM | EF_SELECT) {
            let n = (e.2.max(0) as usize).min(effects.len() - i - 1);
            let branches: Vec<BTreeMap<usize, i64>> = effects[i+1..i+1+n].iter()
                .map(|&b| effect_supply_linear(&[b], hp, service_turns, confusion).into_iter().collect()).collect();
            if let Some(first) = branches.first() {
                for &id in first.keys() {
                    let amount = branches.iter().map(|b| *b.get(&id).unwrap_or(&0)).min().unwrap_or(0);
                    *sum.entry(id).or_default() += amount;
                }
            }
            i += n + 1;
        } else {
            for (id, n) in effect_supply_linear(&[e], hp, service_turns, confusion) { *sum.entry(id).or_default() += n; }
            i += 1;
        }
    }
    sum.into_iter().filter(|&(_, n)| n > 0).collect()
}

/// borg-reborn-rs (#491, owner: "budget healing speed"): the healing units of
/// one HEAL_HP use. The HP it restores (capped at max HP), weighted by how
/// fast it brings the character back to max HP: one that heals at least
/// `speed_percent` of max HP in one swallow counts in full; a smaller one
/// counts `heal x heal / (speed_percent of max HP)`, so a Cure Light Wounds
/// (20 HP) is worth less the more HP the character has. 0 = HP alone.
fn heal_units(amount: i64, hp: i64, speed_percent: i64) -> i64 {
    let heal = amount.max(1).min(hp.max(1));
    // The full-value heal in hundredths of an HP, so no rounding moves it.
    let full = hp.max(1) * speed_percent.clamp(0, 100);
    if full > heal * 100 { heal * heal * UNIT * 100 / full } else { heal * UNIT }
}

/// borg-reborn-rs (#487): what a healing use puts in the reserve: the real
/// HP with `town_heal_reserve_real_hp`, else the speed-weighted HP.
fn reserve_heal(speed_weighted: i64, real: i64, real_hp: bool) -> i64 {
    if real_hp { real } else { speed_weighted }
}

fn reduction_cap(subtype: u32) -> Option<usize> {
    match subtype { TMD_POISONED => Some(POISON), TMD_CONFUSED => Some(CONFUSION),
        TMD_BLIND => Some(BLIND), TMD_AFRAID => Some(FEAR), TMD_CUT => Some(CUT),
        TMD_STUN => Some(STUN), _ => None }
}

/// A conservative independent-rod schedule. Initial ready rods come from
/// native ceil(timeout/cooldown); do not average away a ready rod. Each use
/// costs an action. Charge is allocated to at most that many charging rods.
fn rod_uses(quantity: i64, timeout: i64, cooldown: i64, horizon: i64) -> i64 {
    let q = quantity.clamp(1, 255);
    let cool = cooldown.max(1);
    let first_ready = rod_ready_after(q, timeout, cool);
    let mut timeout = timeout.saturating_sub(first_ready.saturating_mul(q)).max(0);
    let mut uses = 0;
    // Forecast subsequent charges with the native average cooldown.
    for _ in first_ready..horizon {
        let charging = (timeout as u64).div_ceil(cool as u64).min(q as u64) as i64;
        if charging < q { uses += 1; timeout += cool; }
        let charging = (timeout as u64).div_ceil(cool as u64).min(q as u64) as i64;
        timeout -= charging.min(timeout);
    }
    uses
}

/// Effects with contextual relevance, in physical units. Metadata/control
/// effects do not earn utility by themselves. Harmful effects never do.
fn effect_supply_linear(effects: &[(u16, i32, i64)], hp: i64, service_turns: i64, confusion: bool) -> Vec<(usize, i64)> {
    use crate::headers::list_projections_h::*;
    let mut out = BTreeMap::<usize, i64>::new();
    // borg-reborn-rs (#487): the real HP restored, for the healing reserve.
    let mut real_heal = 0;
    for &(effect, subtype, amount) in effects {
        if u32::from(effect) == EF_HEAL_HP {
            real_heal += heal_units(amount, hp, 0);
        }
        let n = amount.max(1) * UNIT;
        let service = service_turns.max(1) * UNIT;
        let role = match u32::from(effect) {
            // borg-reborn-rs (#451): INC_TO (subtype 3) fills to `amount` percent of a full stomach
            // (effect_handler_NOURISH). Read when hungry (HUNGRY_PERCENT) it gives the difference.
            EF_NOURISH if subtype == 3 && amount > HUNGRY_PERCENT => Some((FOOD, (amount - HUNGRY_PERCENT) * UNIT)),
            EF_NOURISH if subtype == 3 => None,
            EF_NOURISH if subtype != 1 && amount > 0 => Some((FOOD, n)), // A decreasing food effect is not nourishment.
            EF_HEAL_HP => Some((HEAL, heal_units(amount, hp, i64::from(param(Param::town_heal_speed_percent))))),
            EF_CURE => reduction_cap(subtype as u32).map(|cap| (cap, n)),
            EF_TIMED_DEC if amount > 0 => reduction_cap(subtype as u32).map(|cap| (cap, n)),
            // borg-reborn-rs (#452): a speed effect is one emergency use, not
            // `amount` turns of buff. The potion's +10 speed (object.txt,
            // Potion of Speed: TIMED_INC:FAST, 20+2d10 turns) is a reserve
            // the core drinks in a dangerous fight (borg_defend_aux_speed),
            // priced like the escapes (exposure), per potion. Counted in turns against
            // the whole trip it was one percent of the demand and was sold.
            EF_TIMED_INC | EF_TIMED_INC_NO_RES | EF_TIMED_SET => timed_cap(subtype as u32)
                .map(|cap| (cap, if cap == SPEED { UNIT } else { n })),
            EF_TELEPORT => Some((TELEPORT, UNIT)), EF_TELEPORT_LEVEL => Some((LEVEL, UNIT)),
            EF_TELEPORT_TO => Some((OTHER, UNIT)), EF_RECALL => Some((RECALL, UNIT)),
            EF_RESTORE_MANA => Some((MANA, n)), EF_RESTORE_EXP => Some((EXPERIENCE, UNIT)),
            EF_GAIN_EXP => Some((GAIN_EXPERIENCE, UNIT)),
            EF_IDENTIFY => Some((IDENTIFY, UNIT)),
            EF_ACQUIRE => Some((ACQUIRE, n)),
            EF_RESTORE_STAT | EF_GAIN_STAT if (0..5).contains(&subtype) => Some((STATS + subtype as usize, UNIT)),
            EF_REMOVE_CURSE => Some((CURSE, n)), EF_ENCHANT | EF_BRAND_WEAPON | EF_BRAND_AMMO | EF_BRAND_BOLTS => Some((ENCHANT, UNIT)),
            EF_RECHARGE => Some((RECHARGE, UNIT)),
            EF_MAP_AREA | EF_LIGHT_LEVEL => Some((MAP, service)), EF_LIGHT_AREA => Some((ILLUMINATE, service)),
            EF_DETECT_TRAPS | EF_DETECT_DOORS | EF_DETECT_STAIRS => Some((TRAPS, service)),
            EF_DETECT_EVIL | EF_DETECT_VISIBLE_MONSTERS | EF_DETECT_LIVING_MONSTERS | EF_DETECT_SOUL | EF_READ_MINDS => Some((MONSTERS, service)),
            EF_DETECT_INVISIBLE_MONSTERS => Some((INVISIBLE, service)),
            EF_DETECT_OBJECTS | EF_SENSE_OBJECTS | EF_DETECT_GOLD | EF_SENSE_GOLD | EF_DETECT_ORE | EF_PROBE => Some((MAP, service)),
            EF_GLYPH => Some((GLYPH, UNIT)), EF_BANISH | EF_MASS_BANISH => Some((BANISH, UNIT)),
            EF_DESTRUCTION | EF_EARTHQUAKE => Some((DESTROY, UNIT)),
            EF_BOLT | EF_BEAM | EF_BOLT_OR_BEAM | EF_BOLT_AWARE | EF_BOLT_STATUS | EF_BOLT_STATUS_DAM
                | EF_LINE | EF_BALL | EF_TOUCH | EF_TOUCH_AWARE | EF_PROJECT_LOS | EF_PROJECT_LOS_AWARE
                | EF_SPOT | EF_SPHERE | EF_BREATH | EF_ARC | EF_SHORT_BEAM | EF_SWARM | EF_STRIKE
                | EF_STAR | EF_STAR_BALL | EF_MON_TIMED_INC => match subtype as u32 {
                    PROJ_AWAY_ALL | PROJ_AWAY_EVIL | PROJ_AWAY_UNDEAD | PROJ_AWAY_SPIRIT => Some((OTHER, UNIT)),
                    PROJ_KILL_WALL => Some((DIG, UNIT)),
                    // M13 repairs the Confuse Monster wand lookup. Enable
                    // its control only for the matching wand consumer; the
                    // Confuse Monsters staff and Stun Monster wand stay out.
                    PROJ_MON_CONF if confusion => Some((CONTROL, UNIT)),
                    PROJ_MON_SLOW | PROJ_MON_HOLD | PROJ_SLEEP_ALL
                        | PROJ_SLEEP_EVIL | PROJ_TURN_ALL => Some((CONTROL, UNIT)),
                    // Native elemental damage occupies 0..=24. DARK_WEAK,
                    // terrain creation/destruction and monster-aiding types
                    // are deliberately not generic damage or buff fallbacks.
                    0..=24 | PROJ_LIGHT_WEAK | PROJ_MON_DRAIN | PROJ_MON_CRUSH
                        | PROJ_DISP_ALL | PROJ_DISP_EVIL | PROJ_DISP_UNDEAD if amount > 0 => Some((ATTACK, amount * UNIT)),
                    _ => None,
                },
            EF_WONDER => None, // no guaranteed damage for a random special handler
            _ => None,
        };
        if let Some((cap, units)) = role { *out.entry(cap).or_default() += units; }
    }
    // borg-reborn-rs (#491): the same HP also fill the healing reserve.
    // borg-reborn-rs (#487, owner): with `town_heal_reserve_real_hp` the
    // reserve counts the real HP restored; healing speed weights only the
    // healing curve (which kind is worth more), not how many potions fill
    // the reserve. Speed-weighted, a Cure Light Wounds counted about 5.6 HP
    // at 108 max HP and the reserve took dozens of them.
    if let Some(&heal) = out.get(&HEAL) {
        out.insert(HEAL_RESERVE, reserve_heal(heal, real_heal, param(Param::town_heal_reserve_real_hp) != 0));
    }
    out.into_iter().collect()
}

/// borg-reborn-rs (#649): the average damage of a thrown throwing object,
/// in `UNIT`s, as the engine computes it (`ranged_damage`,
/// `player-attack.c:554-582`): the dice's average times `2 + weight / 12`
/// (integer division, weight in tenths of a pound), and three times that
/// for an exploding object (`make_ranged_throw`, `player-attack.c:1296`).
/// A flask of oil (1d4, weight 20, `EXPLODE | THROWING`) does 22.5; the
/// planner counted 2.5, so a sling shot (5) looked twice as good.
fn thrown_damage(dd: i64, ds: i64, weight: i64, explode: bool) -> i64 {
    let dice = dd * (ds + 1) * UNIT / 2;
    let throw = dice * (2 + weight.max(0) / 12);
    (if explode { throw * 3 } else { throw }).max(UNIT)
}

fn oil_supply(quantity: i64, fuel_bottles: i64, damage: i64, fuel: i64) -> Vec<(usize, i64)> {
    let mut out = Vec::new();
    let n = quantity.max(1);
    if fuel_bottles > 0 && fuel > 0 { out.push((LIGHT, fuel * UNIT * fuel_bottles / n)); }
    if n > fuel_bottles {
        out.push((ATTACK, damage * (n - fuel_bottles) / n));
        // borg-reborn-rs (#712): each flask kept to throw, on its own curve.
        if param(Param::town_oil_apart) != 0 { out.push((THROWN_OIL, UNIT * (n - fuel_bottles) / n)); }
    }
    out
}

/// borg-reborn-rs (reviews of #1670): one carried oil stack, as
/// `oil_removed` reads it: its pack slot, its copies, the fuel a bottle
/// holds, and its per-copy supply rows (`oil_supply`'s average).
struct OilStack {
    slot: usize,
    quantity: i64,
    fuel: i64,
    rows: Vec<(usize, i64)>,
}

/// borg-reborn-rs (reviews of #1670): the units `copies` bottles of
/// `stacks[at]` take when they leave. Whole bottles go to the lantern's fuel
/// before throwing, over all the oil carried (`oil_supply`'s allocation),
/// and the fuel is allocated again after the drop: with `F` fuel bottles of
/// `Q` carried, `F` stays while `Q - copies >= F`, so the bottles cost
/// throwing first, from any stack, and fuel only past every throwing bottle.
/// A stack's fuel bottles are its light units over one bottle's fuel; a fuel
/// bottle carries only light, a throwing bottle only the other rows.
fn oil_removed(stacks: &[OilStack], at: usize, copies: i64) -> Vec<(usize, i64)> {
    let fuel_bottles = |o: &OilStack| {
        let light = o.rows.iter().find(|&&(cap, _)| cap == LIGHT).map_or(0, |&(_, per)| per);
        let per_bottle = o.fuel.max(0) * UNIT;
        if per_bottle > 0 { ((light * o.quantity.max(1) + per_bottle / 2) / per_bottle).clamp(0, o.quantity.max(0)) } else { 0 }
    };
    let held: i64 = stacks.iter().map(|o| o.quantity.max(0)).sum();
    let fuel: i64 = stacks.iter().map(fuel_bottles).sum();
    let n = copies.clamp(0, stacks[at].quantity.max(0));
    let burnt = fuel - fuel.min(held - n);
    let thrown = n - burnt;
    // One throwing bottle's rows, from a stack that has throwing bottles.
    let throwing = stacks.iter().find_map(|o| {
        let t = o.quantity - fuel_bottles(o);
        (t > 0).then(|| o.rows.iter().filter(|r| r.0 != LIGHT).map(|&(cap, per)| (cap, per * o.quantity / t)).collect::<Vec<_>>())
    }).unwrap_or_default();
    let mut out: Vec<(usize, i64)> = throwing.into_iter().map(|(cap, per)| (cap, per * thrown)).collect();
    if burnt > 0 { out.push((LIGHT, burnt * stacks[at].fuel.max(0) * UNIT)); }
    out
}

// Called only after native launcher compatibility and curse checks. Each
// arrow contributes both damage and one reliable shot, separate objectives.
fn missile_supply(class: i32, damage: i64) -> Vec<(usize, i64)> {
    let mut out = vec![(ATTACK, damage)];
    if missiles_percent(class, param(Param::town_missiles_percent)) > 0 {
        out.push((RANGER_MISSILES, UNIT));
        // borg-reborn-rs (#716): the same shot, counted past the soft cap.
        out.push((EXTRA_SHOTS, UNIT));
    }
    out
}

/// borg-reborn-rs (#666, owner): the reserve of shots for the class's
/// launcher, in percent of `borg_town_w_ranger_missiles`:
/// `town_missiles_percent` (per class, by shooting skill); -1 = C, the
/// Ranger's reserve only (100 for a Ranger, 0 for the others).
pub(crate) fn missiles_percent(class: i32, setting: i32) -> i64 {
    if setting < 0 { if class == CLASS_RANGER { 100 } else { 0 } } else { i64::from(setting) }
}

/// borg-reborn-rs (#666, owner): "projectile buying is more important if they
/// cannot get flasks of oil or wands". With at least `OTHER_RANGED_ENOUGH`
/// flasks of oil and attack-wand charges carried, the shots' reserve weighs
/// `town_missiles_other_ranged_percent` (100 = no change).
const OTHER_RANGED_ENOUGH: i64 = 5;
fn missiles_other_ranged(weight: i64, other_ranged: i64, percent: i32) -> i64 {
    if other_ranged >= OTHER_RANGED_ENOUGH { scale_percent(weight, percent) } else { weight }
}

/// The flasks of oil and the charges of attack wands in the pack.
fn other_ranged(st: &BorgState) -> i64 {
    let iv = &st.item_val;
    st.items.items.iter().take(crate::borg_item::inven_wield() as usize).filter(|i| i.iqty != 0).map(|i| {
        let tval = u32::from(i.tval);
        let sval = i32::from(i.sval);
        if tval == TV_FLASK && sval == iv.sv_flask_oil { i64::from(i.iqty) }
        else if tval == TV_WAND && i.aware && (sval == iv.sv_wand_magic_missile || sval == iv.sv_wand_stinking_cloud) { i64::from(i.pval).max(0) }
        else { 0 }
    }).sum()
}

/// borg-reborn-rs (#487, #520): the healing curve's scale:
/// `town_heal_curve_scale_percent`, the class's own value when it has one.
pub(crate) fn heal_curve_scale_percent(_class: i32) -> i32 {
    // borg-reborn-rs (#520): the class's own value, if any, comes through
    // `param` (town_heal_curve_scale_percent@<class> or the class file).
    param(Param::town_heal_curve_scale_percent)
}

/// borg-reborn-rs (#487, #520): the healing reserve:
/// `town_heal_reserve_hp_percent`, the class's own value when it has one
/// (0 is a reserve of none).
pub(crate) fn heal_reserve_hp_percent(_class: i32) -> i32 {
    // borg-reborn-rs (#520): the class's own value, if any, comes through
    // `param` (town_heal_reserve_hp_percent@<class> or the class file).
    param(Param::town_heal_reserve_hp_percent)
}

/// borg-reborn-rs (#443, owner 2026-11-16): consumables the Borg avoids
/// stocking, from a source audit of every kind in object.txt against the
/// core's use sites (not bookkeeping: counting, home notice, buy lists).
/// Excluded: foods (any known food is eaten, borg_eat_food_any) and potions
/// whose use-up is their benefit (stat gain, Experience, Infravision,
/// borg_junk). Harmful kinds are here too. Idle use of Treasure Detection
/// spends carried copies without assigning them stock value (#1250).
const WORTHLESS: &[(u32, &str)] = &[
    (TV_SCROLL, "Door Destruction"), (TV_SCROLL, "Dispel Undead"),
    (TV_SCROLL, "Treasure Detection"), (TV_SCROLL, "Summon Monster"), (TV_SCROLL, "Summon Undead"),
    (TV_SCROLL, "*Destruction*"), (TV_SCROLL, "Aggravate Monster"), (TV_SCROLL, "Curse Weapon"),
    (TV_SCROLL, "Curse Armour"), (TV_SCROLL, "Darkness"), (TV_SCROLL, "Trap Creation"),
    // borg-reborn-rs (#470): never read, never kept (borg_junk discards it).
    (TV_SCROLL, "Deep Descent"),
    (TV_MUSHROOM, "Second Sight"), (TV_MUSHROOM, "Emergency"), (TV_MUSHROOM, "Terror"),
    (TV_MUSHROOM, "Debility"), (TV_MUSHROOM, "Sprinting"), (TV_MUSHROOM, "Turbulence"),
    (TV_MUSHROOM, "Shadows"),
    (TV_POTION, "Poison"), (TV_POTION, "*Enlightenment*"), (TV_POTION, "Surprise"),
    (TV_POTION, "Salt Water"), (TV_POTION, "Dragon Breath"),
    (TV_WAND, "Stone to Mud"), (TV_WAND, "Stun Monster"), (TV_WAND, "Polymorph"), (TV_WAND, "Darkness"),
    (TV_WAND, "Clone Monster"), (TV_WAND, "Disable Traps"), (TV_WAND, "Dragon's Breath"),
    (TV_WAND, "Heal Monster"), (TV_WAND, "Haste Monster"),
    (TV_STAFF, "Summoning"), (TV_STAFF, "Haste Monsters"), (TV_STAFF, "Darkness"),
    (TV_STAFF, "Earthquakes"), (TV_STAFF, "Confuse Monsters"), (TV_STAFF, "Cure Light Wounds"),
    (TV_STAFF, "Starlight"),
    (TV_ROD, "Treasure Location"), (TV_ROD, "Probing"), (TV_ROD, "Restoration"),
    (TV_ROD, "Polymorph"), (TV_ROD, "Disable Traps"),
];

/// borg-reborn-rs (#1507-#1510): the kinds of `WORTHLESS` that have a use rule
/// behind a switch, each worthless only while the switch is 0: the core uses
/// them, so the planner may buy and keep them and a carried or Home copy is not
/// sold or dropped as unwanted (#1049). The rest of the audit's kinds (the
/// Staffs of Starlight and Earthquakes, the Potion of Dragon Breath, the Rods
/// of Treasure Location and Probing, the Wand of Stone to Mud, the mushrooms
/// of Terror, Sprinting, Debility and Shadows) have no rule and stay there
/// (docs/handover/2026-11-29-1507-attack-wares.md).
const LIFTED: &[(u32, &str, Param)] = &[
    (TV_STAFF, "Cure Light Wounds", Param::item_use_cure_light_staff),
    (TV_MUSHROOM, "Second Sight", Param::item_use_second_sight),
    (TV_MUSHROOM, "Emergency", Param::item_use_emergency_mushroom),
    (TV_ROD, "Restoration", Param::item_use_restoration_rod),
    (TV_WAND, "Dragon's Breath", Param::attack_dragons_breath_wand),
    (TV_SCROLL, "Dispel Undead", Param::attack_dispel_undead_scroll),
];

/// `LIFTED`'s kind (`tval`, `sval`) has its switch on. The junk policy does
/// not discard such a kind as harmful (#1656).
pub(crate) fn lifted(tval: u32, sval: i32) -> bool {
    use std::sync::OnceLock;
    static KINDS: OnceLock<Vec<(u32, i32, Param)>> = OnceLock::new();
    KINDS.get_or_init(|| LIFTED.iter()
        .map(|&(t, name, p)| (t, engine::lookup_sval(t as i32, name), p))
        .filter(|&(_, s, _)| s >= 0).collect())
        .iter().any(|&(t, s, p)| (t, s) == (tval, sval) && param(p) != 0)
}

/// borg-reborn-rs (#1374): the kind is a Potion of *Enlightenment* (not the
/// plain Enlightenment, `item_val.sv_potion_enlightenment`): `object.txt`
/// restores and gains Intelligence and Wisdom besides mapping the level.
pub(crate) fn star_enlightenment_sval() -> i32 {
    use std::sync::OnceLock;
    static SVAL: OnceLock<i32> = OnceLock::new();
    *SVAL.get_or_init(|| engine::lookup_sval(TV_POTION as i32, "*Enlightenment*"))
}

fn is_star_enlightenment(tval: u32, sval: i32) -> bool {
    tval == TV_POTION && sval >= 0 && sval == star_enlightenment_sval()
}

/// borg-reborn-rs (#1374): the Potion of *Enlightenment* would change
/// Intelligence or Wisdom for good: one is below 18/100 (`player_stat_inc`)
/// or drained below its maximum (`RESTORE_STAT`). Otherwise its mapping and
/// detection are all it is worth, and the town's planner does not buy or keep
/// it for that (`worthless`); a dungeon level is where it is drunk.
pub(crate) fn star_enlightenment_gains() -> bool {
    let p = engine::player_notice();
    star_enlightenment_gains_at(p.stat_max.map(i32::from), p.stat_cur.map(i32::from))
}

/// `star_enlightenment_gains` at the given maximum and current stats
/// (strength .. constitution).
pub(crate) fn star_enlightenment_gains_at(max: [i32; 5], cur: [i32; 5]) -> bool {
    [1, 2].iter().any(|&s| max[s] < 18 + 100 || cur[s] < max[s])
}

/// borg-reborn-rs (#1373): `PY_MAX_EXP` (player.h): the experience the engine
/// stops granting at.
const PY_MAX_EXP: i32 = 99_999_999;

/// borg-reborn-rs (#1373): a Potion of Experience still adds experience
/// (`effect_handler_GAIN_EXP`: nothing at `PY_MAX_EXP`, whatever the level).
pub(crate) fn experience_potion_useful() -> bool {
    engine::player_notice().exp < PY_MAX_EXP
}

fn worthless(tval: u32, sval: i32) -> bool {
    use std::sync::OnceLock;
    static KINDS: OnceLock<Vec<(u32, i32)>> = OnceLock::new();
    (KINDS.get_or_init(|| WORTHLESS.iter()
        .map(|&(t, name)| (t, engine::lookup_sval(t as i32, name)))
        .filter(|&(_, s)| s >= 0).collect())
        .contains(&(tval, sval))
        // borg-reborn-rs (#1507-#1510): a kind the core now uses.
        && !lifted(tval, sval)
        // borg-reborn-rs (#1374): *Enlightenment* is drunk on purpose
        // (`borg_use_things`) while a stat can gain, so it has the value of
        // its stat gains; when both are capped and undrained it stays
        // worthless, so the planner does not pay for its mapping in town.
        && !(param(Param::item_use_star_enlightenment) != 0 && is_star_enlightenment(tval, sval)
            && star_enlightenment_gains()))
        // borg-reborn-rs (#504): the cornered mode reads Monster Confusion;
        // without it the core never does.
        || (param(Param::caution_cornered) == 0
            && tval == TV_SCROLL
            && sval >= 0
            && sval == engine::lookup_sval(TV_SCROLL as i32, "Monster Confusion"))
}

/// #1049: apply the purchase model's deliberate exclusions to known
/// items in the pack and Home as well. A temporary lack of demand for a
/// useful effect does not make it an unwanted kind.
/// borg-reborn-rs (#1371, #1375): the kinds `refused_kind` names, so a copy
/// bought before, found or identified later (a refused gain-one/lose-one
/// potion, an Unlight class's Light scroll) is sold or dropped, and cleared
/// from Home.
pub(crate) fn unwanted_home_item(st: &BorgState, item: &borg_item) -> bool {
    param(Param::town_home_reject_unwanted) != 0
        && item.kind != 0 && item.aware && item.flavour_aware
        && (refused_kind(st, u32::from(item.tval), i32::from(item.sval))
            // borg-reborn-rs (#1540): a known light-only light, ego or not.
            // (#1589: a light that gives a lit class no light is deposited at
            // Home under #1573 and stays there, so it is not cleared here.)
            || crate::borg_light::unlight_dead_weight(st, item))
}

/// borg-reborn-rs (#761, owner): what a ware supplies, with the flavour-unseen
/// shop wares (`{unseen}`: a Potion or Scroll whose flavour the player has not
/// seen) scaled by `town_unseen_percent`. Phase Door has its own
/// coefficients (`town_phase_*`) and is not scaled. 100 = today.
fn supplies(item: &borg_item, ctx: &Context, origin: (i64, usize)) -> Vec<(usize, i64)> {
    let mut out = supplies_of_kind(item, ctx, origin);
    if let Some(readiness) = ctx.readiness {
        let end = if origin.0 == PACK { origin.1 } else { crate::borg_item::inven_wield() as usize };
        let oil = if crate::borg_ranged::Need::is_oil(ctx.st, item) {
            crate::borg_ranged::Need::preceding_oil(ctx.st, end)
        } else { 0 };
        let offer = origin.0 < PACK;
        let quivered_without_launcher = origin.0 > HOME
            && matches!(u32::from(item.tval), TV_ARROW | TV_BOLT | TV_SHOT)
            && !readiness.missile(ctx.st, item);
        let uses = if quivered_without_launcher { 0 } else { readiness.item(ctx.st, item, oil, offer) };
        if uses > 0 {
            let stack = if offer { 1 } else { i64::from(item.iqty) };
            out.push((RANGED_RESERVE, i64::from(uses) * UNIT / stack));
            if ctx.launcher_reserve > 0 && matches!(u32::from(item.tval), TV_ARROW | TV_BOLT | TV_SHOT)
                && readiness.missile(ctx.st, item)
            {
                out.push((RANGER_MISSILES, UNIT));
            }
        }
    }
    let percent = param(Param::town_unseen_percent);
    if percent == 100 || item.flavour_aware || origin.0 >= 7 { return out; }
    unseen_scaled(out, percent)
}

/// borg-reborn-rs (#761): a flavour-unseen ware's supplies at `percent`,
/// Phase Door's (its own coefficients) as they are. A row that scales to zero
/// is dropped: the model keeps no zero-unit supply row (`Model::valid` asks
/// `r[3] > 0`), and a kept one stopped the town replay of 425904011 with
/// "invalid capability facts" (review of #778).
fn unseen_scaled(out: Vec<(usize, i64)>, percent: i32) -> Vec<(usize, i64)> {
    out.into_iter().map(|(cap, n)| if matches!(cap, PHASE | PHASE_RESERVE | RANGED_RESERVE | RESTORE_LIFE_RESERVE | RESTORE_STAT_RESERVE) { (cap, n) } else { (cap, scale_percent(n, percent)) }).filter(|&(_, n)| n > 0).collect()
}

/// borg-reborn-rs (#1004): the look-ahead for a book in scope `scope`: the
/// parameter for an owned book (the pack, `PACK`, or the home, `HOME`), 0 for
/// a shop's (scopes 0..=7), so purchases are valued as before.
fn book_lookahead(scope: i64, levels: i32) -> i32 {
    if matches!(scope, PACK | HOME) { levels } else { 0 }
}

/// borg-reborn-rs (#1004): does a class spell make its book worth keeping?
/// Castable now (its level reached, its mana within the max SP), as before;
/// or, with `ahead` > 0, learnt within `ahead` levels, on the level alone:
/// the mana is not compared, so a wide window can keep a book whose spell
/// costs more than the class's SP when it is learnt. Ranger and Rogue first spells arrive at CL3 and CL5.
fn book_spell_counts(slevel: i32, smana: i32, level: i32, maxsp: i32, ahead: i32) -> bool {
    (slevel <= level && smana <= maxsp) || (ahead > 0 && slevel <= level.saturating_add(ahead))
}

fn supplies_of_kind(item: &borg_item, ctx: &Context, origin: (i64, usize)) -> Vec<(usize, i64)> {
    if item.iqty == 0 || item.kind == 0 { return Vec::new(); }
    let tval = u32::from(item.tval);
    // A shop teaches its kind on purchase; carried unknown flavours/devices
    // must not exploit diagnostic hidden kind data.
    if !item.aware { return Vec::new(); }
    let st = ctx.st;
    let qty = i64::from(item.iqty).max(1);
    let mut effects = engine::kind_effect_values(item.kind as usize, ctx.journey.level as i32);
    if tval == TV_SCROLL && i32::from(item.sval) == st.item_val.sv_scroll_phase_door {
        // TELEPORT(10) is not full Teleportation. A Phase Door also counts
        // toward the reserve (#761).
        return vec![(PHASE, UNIT), (PHASE_RESERVE, UNIT)];
    }
    if tval == TV_FLASK {
        // borg-reborn-rs (#649): the engine's thrown damage, not the dice alone.
        let damage = thrown_damage(i64::from(item.dd), i64::from(item.ds), i64::from(item.weight),
            engine::flag_has(&item.flags, crate::headers::list_object_flags_h::OF_EXPLODE as i32));
        let fuel = i64::from(item.pval).max(0);
        let light = &st.items.items[(crate::borg_item::inven_wield() + 5) as usize];
        let usable_oil = i32::from(item.sval) == st.item_val.sv_flask_oil && !item.cursed;
        let needed = if ctx.lantern && fuel > 0 && (ctx.light_reserve == 0 || usable_oil) {
            ((ctx.light_goal - i64::from(light.timeout)).max(0) as u64).div_ceil(fuel as u64) as i64
        } else { 0 };
        // Allocate whole bottles to fuel before ammunition. A bottle cannot
        // supply both uses. Shop options are prospective single copies; live
        // execution buys one then refreshes the allocation. Held stacks use
        // an average per-copy vector whose whole-stack sum is conserved.
        let end = if origin.0 == PACK { origin.1 } else { crate::borg_item::inven_wield() as usize };
        let prior: i64 = st.items.items.iter().take(end).filter(|i| i.aware && u32::from(i.tval) == TV_FLASK)
            .map(|i| i64::from(i.iqty)).sum();
        let quantity = if origin.0 < PACK { 1 } else { qty };
        // borg-reborn-rs (#682): a class's oil scale weights each throw.
        let damage = damage * i64::from(param(Param::town_oil_curve_scale_percent)) / 100;
        let fuel_bottles = (needed - prior).clamp(0, quantity);
        let mut supply = oil_supply(quantity, fuel_bottles, damage, fuel);
        if ctx.readiness.is_none() && ctx.ranged_reserve > 0 && i32::from(item.sval) == st.item_val.sv_flask_oil
            && !item.cursed && fuel_bottles < quantity
        {
            supply.push((RANGED_RESERVE, (quantity - fuel_bottles) * UNIT / quantity));
        }
        return supply;
    }
    if matches!(tval, TV_ARROW | TV_BOLT | TV_SHOT) {
        if st.borg.tr(BI_AMMO_TVAL) != i32::from(item.tval) || item.cursed { return Vec::new(); }
        let damage = (crate::borg_ranged::missile_damage_twice(item, st.borg.tr(BI_BTODAM)) * UNIT / 2).max(UNIT)
            * i64::from(st.borg.tr(BI_AMMO_POWER)).max(1);
        let mut supply = missile_supply(st.borg.tr(BI_CLASS), damage);
        if ctx.readiness.is_none() && ctx.ranged_reserve > 0 { supply.push((RANGED_RESERVE, UNIT)); }
        return supply;
    }
    if tval == TV_LIGHT {
        if ctx.light_reserve > 0 && item.cursed { return Vec::new(); }
        // borg-reborn-rs (#1589): its fuel is no light reserve for a class it gives no light.
        if !crate::borg_light::counts_as_light(st, item) { return Vec::new(); }
        // Supply rows are per copy. Kit and equipment quantities are applied in observe.
        return if item.timeout > 0 { vec![(LIGHT, i64::from(item.timeout) * UNIT)] } else { Vec::new() };
    }
    if tval == TV_DIGGING { return vec![(DIG, UNIT)]; }
    if engine::tval_is_book_k(item.kind as usize) {
        for b in 0..engine::class_num_books().min(9) {
            let book = engine::class_book(b);
            if book.tval != i32::from(item.tval) || book.sval != i32::from(item.sval) { continue; }
            // borg-reborn-rs (#1004): an owned book (pack or home) also counts
            // when a spell of it is learnt within town_book_lookahead_levels.
            let ahead = book_lookahead(origin.0, param(Param::town_book_lookahead_levels));
            let usable = (0..book.num_spells).map(|s| engine::class_book_spell(b, s))
                .filter(|s| book_spell_counts(s.slevel, s.smana, ctx.journey.level as i32, st.borg.tr(BI_MAXSP), ahead)).count();
            if usable > 0 { return vec![(BOOKS + b as usize, UNIT)]; }
        }
        return Vec::new();
    }
    if !matches!(tval, TV_POTION | TV_SCROLL | TV_FOOD | TV_MUSHROOM | TV_WAND | TV_ROD | TV_STAFF) { return Vec::new(); }
    // borg-reborn-rs (#443): the core has no code to use these on purpose,
    // so they are worth nothing to the planner until it does.
    // borg-reborn-rs (#1371, #1375): and what the character refuses
    // (`refused_kind`) for every origin: the planner neither buys it nor
    // keeps it. Under town_stat_trade_policy that covers the
    // gain-one/lose-one potions, learned flavour or not.
    if refused_kind(st, tval, i32::from(item.sval)) {
        return Vec::new();
    }
    // borg-reborn-rs (#1103): a stat potion that gains one stat and loses another
    // is drunk only by the classes `borg_junk` lets (`drinks_second_stat_potion`).
    if tval == TV_POTION && !stat_trade_policy() && origin.0 <= BORG_BLACK_MARKET as i64 && param(Param::town_second_stat_potions_by_class) > 0 {
        let iv = &st.item_val;
        let sval = i32::from(item.sval);
        let class = st.borg.tr(BI_CLASS);
        if [iv.sv_potion_inc_str2, iv.sv_potion_inc_int2, iv.sv_potion_inc_wis2, iv.sv_potion_inc_dex2, iv.sv_potion_inc_con2]
            .iter().enumerate().any(|(stat, &kind)| kind == sval && !drinks_second_stat_potion(class, stat))
        {
            return Vec::new();
        }
    }
    // borg-reborn-rs (food counting): only what borg_trait counts in BI_FOOD
    // feeds the core (its readiness checks). A Remove Hunger scroll counted
    // as food let the planner sell the rations the core then missed
    // ("restock food < 3"); the core seldom read it (6 of 253 bought).
    // borg-reborn-rs (#451): now borg_trait counts the scroll beside the
    // rations under this plan (with_remove_hunger). The core considers
    // readable scrolls alongside neutral food, so the scroll supplies
    // nutrition, as much as it adds to a hungry stomach. No other
    // non-food kind does: a potion's nourishment (Cure Light Wounds and the
    // like, 1) is not a meal.
    let hunger_scroll = tval == TV_SCROLL && i32::from(item.sval) == st.item_val.sv_scroll_satisfy_hunger;
    if !matches!(tval, TV_FOOD | TV_MUSHROOM) && !hunger_scroll {
        effects.retain(|&(e, _, _)| u32::from(e) != EF_NOURISH);
    }
    // Drinks that nourish almost nothing (wine, whisky, liquor, miruvor:
    // 3-5 nutrition, object.txt) are not food to the planner. Counted, the
    // food floor bought a pint of wine for its few nutrition points, then
    // stored it at the Home as not worth its pack slot, every visit.
    effects.retain(|&(e, sub, amount)| u32::from(e) != EF_NOURISH || sub == 1 || amount >= 10);
    // Poisonous/hallucinatory nourishment must not be sold as safe food.
    if effects.iter().any(|&(e, sub, _)| matches!(u32::from(e), EF_TIMED_INC | EF_TIMED_INC_NO_RES) && matches!(sub as u32, TMD_POISONED | TMD_CONFUSED | TMD_IMAGE | TMD_PARALYZED)) {
        effects.retain(|&(e, _, _)| u32::from(e) != EF_NOURISH);
    }
    // borg-reborn-rs (#1103; review of #1112, F1, F2): a Vigor or Purging mushroom
    // the Borg eats when a stat is drained (`borg_use_things`, `borg_caution`) is
    // one copy on the restore-stat reserve row while nothing is drained, if it
    // would restore a stat below 18/100. The stat rows keep their own rule (a
    // restoration counts only for a drained stat), so the reserve is never counted
    // as a permanent gain.
    let sval = i32::from(item.sval);
    let reserve_kind = ctx.restore_stat && tval == TV_MUSHROOM
        && (sval == st.item_val.sv_mush_restoring || sval == st.item_val.sv_mush_purging);
    let restore_reserve = effects.iter().any(|&(e, sub, _)| u32::from(e) == EF_RESTORE_STAT && (0..5).contains(&sub)
        && restore_reserved(reserve_kind, st.borg.tr(BI_CSTR + sub as u32)));
    // borg-reborn-rs (#1557): a cure of an affliction current protection
    // prevents, and the Second Sight's telepathy, supply nothing; the rest of
    // the item (healing, an uncovered cure, mana) keeps its rows. Its prepared
    // rows follow (`PREPARED` below), and so does the multi-cure bonus.
    let covered = covered_afflictions(st);
    let telepathy_idle = param(Param::town_covered_cures) != 0;
    effects.retain(|&(e, sub, _)| !idle_role(covered, telepathy_idle, u32::from(e), sub));
    effects.retain(|&(e, sub, _)| {
        if (0..5).contains(&sub) {
            if u32::from(e) == EF_RESTORE_STAT { return st.borg.tr(BI_ISFIXSTR + sub as u32) > 0; }
            if u32::from(e) == EF_GAIN_STAT { return st.borg.tr(BI_CSTR + sub as u32) < 18 + 100; }
        }
        true
    });
    for (e, subtype, amount) in &mut effects {
        if reduction_cap(*subtype as u32).is_some() {
            let timer = i64::from(engine::player_timed(*subtype as u32)).max(0);
            if u32::from(*e) == EF_CURE { *amount = timer.max(1); }
            if u32::from(*e) == EF_TIMED_DEC { *amount = (*amount).max(0).min(timer); }
        }
        if u32::from(*e) == EF_RESTORE_MANA && *amount == 0 { *amount = i64::from(st.borg.tr(BI_MAXSP)); }
    }
    let confusion = tval == TV_WAND && i32::from(item.sval) == st.item_val.sv_wand_confuse_monster;
    let mut out = effect_supply_for_consumer(&effects, ctx.journey.hp, i64::from(st.cfg(BORG_TOWN_SUPPORT_TURNS)).max(1), confusion);
    // borg-reborn-rs (#1763, owner: "What if I have other gear to ... cure
    // poison"): the Neutralize Poison row is fed by the potion itself or, on the
    // curve, by every poison cure (a Cure Critical Wounds, a Mushroom of
    // Purging, a staff's or rod's charges), as Detect Invisible's curve counts
    // every read that reveals invisible monsters. A covered poison supplies
    // nothing (the cure was dropped from `effects` above).
    let np_potion = tval == TV_POTION && i32::from(item.sval) == st.item_val.sv_potion_cure_poison && !covered[0];
    let feeds_neutralize = if neutralize_curve_on() && first_neutralize_count() == 0 {
        out.iter().any(|&(id, n)| id == POISON && n > 0)
    } else { np_potion };
    // borg-reborn-rs (#863): a copy that answers a situation is also one
    // copy on that situation's prepared row (a device: one per charge).
    if prepared_on(st) {
        for (cap, row) in PREPARED {
            if out.iter().any(|&(id, _)| id == cap) { out.push((row, UNIT)); }
        }
        // borg-reborn-rs (#1134): a Cure Critical Wounds is one copy on its own row.
        if prepared_ccw_on(st) && tval == TV_POTION && i32::from(item.sval) == st.item_val.sv_potion_cure_critical {
            out.push((PREP_CCW, UNIT));
        }
        // borg-reborn-rs (#1137): a Neutralize Poison is one copy on its own row
        // (and still one on the shared poison row, as a CCW is).
        if (prepared_neutralize_on(st) && np_potion) || (neutralize_row_on() && feeds_neutralize) {
            out.push((PREP_NEUTRALIZE, UNIT));
        }
    } else if neutralize_row_on() && feeds_neutralize {
        // borg-reborn-rs (#1763): before the variety logic starts (DL1), the
        // Neutralize Poison curve (or first-copy row) still counts its copies; a Borg whose
        // poison is covered (`covered_afflictions`) needs none.
        out.push((PREP_NEUTRALIZE, UNIT));
    }
    // borg-reborn-rs (#863): each healing potion is one copy on its own
    // staple row, whose knee and decay are the kind's (the three share the
    // HEAL curve).
    if staple_on(st) && tval == TV_POTION && out.iter().any(|&(id, _)| id == HEAL) {
        let sval = i32::from(item.sval);
        let row = if sval == st.item_val.sv_potion_cure_light { Some(STAPLE_CLW) }
            else if sval == st.item_val.sv_potion_cure_serious { Some(STAPLE_CSW) }
            else if sval == st.item_val.sv_potion_cure_critical { Some(STAPLE_CCW) } else { None };
        if let Some(row) = row { out.push((row, UNIT)); }
    }
    // borg-reborn-rs (#987): a healing potion is one copy on the first-cure row.
    if first_cure_count() > 0 && tval == TV_POTION && out.iter().any(|&(id, _)| id == HEAL) {
        out.push((FIRST_CURE, UNIT));
    }
    // borg-reborn-rs (#1763): a copy (a charge) that reveals invisible monsters
    // is one copy on the first-Detect-Invisible row.
    if first_invisible_count() > 0 && out.iter().any(|&(id, n)| id == INVISIBLE && n > 0) {
        out.push((FIRST_INVISIBLE, UNIT));
    }
    let uses = if tval == TV_WAND || tval == TV_STAFF { i64::from(item.pval).max(0) * UNIT / qty }
        else if tval == TV_ROD {
            // MINIMISE/AVERAGE are pure; the rod's physical cooldown is not a level gate.
            let turns = engine::kind_recharge_average(item.kind as usize).max(1);
            rod_uses(qty, i64::from(item.timeout), i64::from(turns), ctx.journey.turns) * UNIT / qty
        } else { UNIT };
    for (_, units) in &mut out { *units = *units * uses / UNIT; }
    // borg-reborn-rs (#666, owner): a device is worth `town_devices_percent`
    // of what it supplies (per class, by device skill; 100 = as computed).
    if matches!(tval, TV_WAND | TV_ROD | TV_STAFF) {
        for (_, units) in &mut out { *units = scale_percent(*units, param(Param::town_devices_percent)); }
        // borg-reborn-rs (#895): a learned device's charges, once per situation
        // it answers, on that situation's device row.
        if device_on(st) {
            let charges = scale_percent(uses, param(Param::town_devices_percent));
            let attack = device_attack(&effects, ctx.journey.hp, i64::from(st.cfg(BORG_TOWN_SUPPORT_TURNS)).max(1), confusion);
            let mut rows: Vec<usize> = DEVICE_ROWS.iter().filter(|&&(cap, row)| out.iter().any(|&(id, units)| id == cap && units > 0)
                && (row != DEV_ATTACK || attack)).map(|&(_, row)| row).collect();
            rows.sort_unstable(); rows.dedup();
            // borg-reborn-rs (#1688, `town_device_detect_devices`; #1694,
            // `town_device_rows_devices`): a charged device is one device on a
            // row that counts devices, whatever its charges.
            for &row in &rows { out.push((row, if counts_devices(row) { UNIT } else { charges })); }
            // #1688 (review of #1692, P2): what the engine's split gives a part of
            // the stack, for `Model::units`: a wand's or staff's charges, a rod's
            // ready count now (the forecast stays on the shared curves).
            let counted: Vec<usize> = rows.iter().copied().filter(|&row| counts_devices(row)).collect();
            if !counted.is_empty() {
                let usable = if tval == TV_ROD {
                    let cooldown = i64::from(engine::kind_recharge_average(item.kind as usize));
                    qty - charging_rods(qty, i64::from(item.timeout), cooldown)
                } else { i64::from(item.pval).max(0) };
                out.push((DEVICE_STACK, device_stack(qty, usable, tval == TV_ROD, &counted)));
            }
        }
    }
    // borg-reborn-rs (#1504): a device or mushroom that answers several
    // afflictions is worth a bonus for each after the first (`MULTI_CURE`). A
    // potion is not counted: Cure Critical Wounds has rows of its own, which
    // this bonus must not outbid.
    if multicure_on() && multicure_kind(st, tval, sval) {
        let extra = multicure_extra(&out);
        if extra > 0 { out.push((MULTI_CURE, extra * UNIT)); }
    }
    out.retain(|&(_, units)| units > 0);
    if restore_reserve { out.push((RESTORE_STAT_RESERVE, UNIT)); }
    // borg-reborn-rs (#859): a Recall supply also counts toward the reserve.
    if param(Param::town_recall_curve_scale_percent) > 0 {
        if let Some(&(_, units)) = out.iter().find(|&&(id, _)| id == RECALL) { out.push((RECALL_RESERVE, units)); }
    }
    out.extend(restore_life_supply(item, st.item_val.sv_potion_restore_life, ctx.restore_life_reserve,
        origin.0, st.borg.tr(BI_GOLD), param(Param::town_restore_life_min_gold)));
    if matches!(tval, TV_WAND | TV_STAFF) && item.pval > 0 {
        let maximum = engine::kind_value_average(engine::kind(item.kind as usize).charge).max(1);
        if i64::from(item.pval) < i64::from(maximum) * qty { out.push((RECHARGE_TARGET, UNIT)); }
    }
    out
}

/// A purse floor gates only preventive buying. Owned stock (including Home)
/// still counts toward the reserve, and the experience effect is independent.
fn restore_life_supply(item: &borg_item, sval: i32, reserve: i64, scope: i64, gold: i32, min_gold: i32) -> Option<(usize, i64)> {
    (reserve > 0 && (scope > BORG_BLACK_MARKET as i64 || gold >= min_gold) && crate::borg_item_use::is_restore_life(item, sval))
        .then_some((RESTORE_LIFE_RESERVE, UNIT))
}

/// borg-reborn-rs (#1655): the weight of the one-digger DIG row: what the
/// first digger was worth on the earlier curve (`coverage` of one unit with a
/// positive demand), so only the copies past the first lose their value.
fn digger_row_weight(ordinary: i64, support_demand: i64) -> i64 {
    coverage(&[DIG as i64, ordinary, support_demand.max(1), 0, 0], UNIT)
}

fn initial_curves(
    previous_count: usize, ordinary: i64, demand: i64, drained: bool, reserve: i64, restore_weight: i64,
) -> Vec<[i64; 5]> {
    // #987: the Restore Life row, not COUNT: the first-cure row after it
    // exists only with `town_first_cure` (`observe`).
    let count = if reserve > 0 { RESTORE_LIFE_RESERVE + 1 } else { previous_count };
    let mut curves: Vec<_> = (0..count).map(|id| [id as i64, ordinary, demand, 0, 0]).collect();
    curves[EXPERIENCE] = [EXPERIENCE as i64, if drained { restore_weight } else { 0 }, -UNIT, 0, 0];
    if reserve > 0 {
        curves[RESTORE_LIFE_RESERVE] = [
            RESTORE_LIFE_RESERVE as i64, reserve * restore_weight / 4, -reserve * UNIT, 0, 0,
        ];
    }
    curves
}

fn ranged_reserves(configured: i64, readiness: i64, launcher_needs_reserve: bool) -> (i64, i64) {
    let launcher = if launcher_needs_reserve { (readiness + 1) / 2 } else { 0 };
    (configured.max(readiness), launcher)
}

/// Physical supply curves use the same forecast, gold opportunity cost and
/// capacity constraints as the core town model. No consumable calls borg_power.
pub fn observe(st: &BorgState, stock: &Stock, kit: &[KitItem], journey: Journey, gold_after_urgent: i64) -> Model {
    observe_supplies(st, stock, Some(kit), journey, gold_after_urgent)
}

/// Reuse the town reserve curves without reading shop or Home stock. Index
/// the quiver by slot as well, so its copies can compete with pack surplus.
pub(crate) fn carried_supplies(st: &BorgState) -> Model {
    resupply_model(st, &Stock::default())
}

pub(crate) fn resupply_model(st: &BorgState, stock: &Stock) -> Model {
    observe_supplies(st, stock, None, Journey::of(st), i64::from(st.borg.tr(BI_GOLD)))
}

/// #1486: the Cure Critical Wounds row (its weight and demand) of the model the
/// live planner builds for this state, for the native fixtures.
#[cfg(feature = "test-stair-handoff")]
pub(crate) fn ccw_row_for_test(st: &BorgState) -> Option<(i64, i64)> {
    resupply_model(st, &Stock::default()).curves.get(PREP_CCW).map(|row| (row[1], row[2]))
}

impl Model {
    fn exploration_target(&self, cap: usize) -> Option<i64> {
        // A low purse can rule out a purchase without making carried
        // Recall or a free copy from Home expendable.
        if cap == RECALL {
            let target = i64::from(param(Param::town_recall_reserve)) * UNIT;
            return (target > 0).then_some(target);
        }
        let row = self.curves.get(cap)?;
        if row[1] <= 0 { return None; }
        match cap {
            LIGHT | FOOD => Some(row[2].abs()),
            HEAL_RESERVE | PHASE_RESERVE | RANGED_RESERVE | RANGER_MISSILES if row[2] < 0 => Some(self.hard_target(cap)),
            TELEPORT | LEVEL => Some(UNIT),
            _ => None,
        }
    }

    /// A whole-stack drop or a weight trim cannot spend the trip's reserves.
    pub(crate) fn keeps_exploration_supply(&self, slot: usize, copies: u8) -> bool {
        copies > 0 && self.units(PACK, slot as i64, i64::from(copies)).into_iter().any(|(cap, units)| {
            units > 0 && self.exploration_target(cap)
                .is_some_and(|target| self.curves[cap][3] - units < target)
        })
    }

    /// borg-reborn-rs (reviews of #1670): the units `copies` copies of a
    /// pack slot take with them when they leave. A held oil stack's rows are
    /// an average over the stack (`oil_supply`), and the lantern's fuel is
    /// allocated over all the oil carried, in pack order; after a drop the
    /// next inventory pass allocates it again. So the copies that leave cost
    /// throwing bottles, from any carried oil stack, before they cost fuel
    /// (`oil_removed`). Any other slot: `units`.
    pub(crate) fn removed_units(&self, st: &BorgState, slot: usize, copies: i64) -> Vec<(usize, i64)> {
        let is_oil = |item: &crate::borg_headers::borg_item_h::borg_item| item.iqty > 0
            && u32::from(item.tval) == TV_FLASK && i32::from(item.sval) == st.item_val.sv_flask_oil;
        if is_oil(&st.items.items[slot]) {
            // The pack and the quiver, in item order, as the allocation counts.
            let (pack, quiver) = (crate::borg_item::inven_wield() as usize, crate::borg_item::quiver_start() as usize..crate::borg_item::quiver_end() as usize);
            let stacks: Vec<OilStack> = (0..pack).chain(quiver).filter(|&i| i < st.items.items.len()).filter_map(|i| {
                let item = &st.items.items[i];
                let rows = self.units(PACK, i as i64, 1);
                (is_oil(item) && !rows.is_empty())
                    .then(|| OilStack { slot: i, quantity: i64::from(item.iqty), fuel: i64::from(item.pval), rows })
            }).collect();
            if let Some(index) = stacks.iter().position(|o| o.slot == slot) {
                return oil_removed(&stacks, index, copies);
            }
        }
        self.units(PACK, slot as i64, copies)
    }

    /// borg-reborn-rs (review of #1670): `removal_loss_of` for one slot, the
    /// copies leaving as `removed_units` takes them.
    pub(crate) fn removed_loss(&self, st: &BorgState, slot: usize, copies: i64) -> i64 {
        let units: Vec<_> = self.removed_units(st, slot, copies).into_iter().map(|(cap, n)| (cap, -n)).collect();
        if units.is_empty() { return 0; }
        (-self.gain(&units)).max(0)
    }

    /// borg-reborn-rs (review of #1670): `keeps_exploration_supply`, the
    /// copies leaving as `removed_units` takes them.
    pub(crate) fn removed_breaks_exploration(&self, st: &BorgState, slot: usize, copies: i64) -> bool {
        copies > 0 && self.removed_units(st, slot, copies).into_iter().any(|(cap, units)| {
            units > 0 && self.exploration_target(cap)
                .is_some_and(|target| self.curves[cap][3] - units < target)
        })
    }

    /// borg-reborn-rs (#1652): `keeps_exploration_supply` for several stacks
    /// removed together: `(slot, copies)`, their units summed per supply.
    pub(crate) fn keeps_exploration_supplies(&self, removed: &[(usize, i64)]) -> bool {
        let mut sum = BTreeMap::<usize, i64>::new();
        for &(slot, copies) in removed {
            for (cap, units) in self.units(PACK, slot as i64, copies.max(0)) { *sum.entry(cap).or_default() += units; }
        }
        sum.into_iter().any(|(cap, units)| units > 0 && self.exploration_target(cap)
            .is_some_and(|target| self.curves[cap][3] - units < target))
    }

    /// borg-reborn-rs (#1652): what removing these `(slot, copies)` together
    /// costs on the supply curves, never below zero.
    pub(crate) fn removal_loss_of(&self, removed: &[(usize, i64)]) -> i64 {
        let units: Vec<_> = removed.iter().flat_map(|&(slot, copies)| self.units(PACK, slot as i64, copies.max(0)))
            .map(|(cap, n)| (cap, -n)).collect();
        if units.is_empty() { return 0; }
        (-self.gain(&units)).max(0)
    }

    /// This ware can cover one of the missing supplies. The caller moves
    /// one unit and observes the new kit before relaxing the limit again.
    pub(crate) fn supplies_shortfall(&self, shop: u8, slot: u8) -> bool {
        self.units(i64::from(shop), i64::from(slot), 1).into_iter().any(|(cap, units)| {
            units > 0 && self.exploration_target(cap)
                .is_some_and(|target| self.curves[cap][3] < target)
        })
    }

    /// Stock and target in the same units, for one safely removable copy.
    /// Use an independent target for staples that have one, then check the
    /// shared reserves for any other effect the copy would take with it.
    pub(crate) fn discard_surplus(&self, st: &BorgState, slot: usize) -> Option<(i64, i64)> {
        self.discard_copies(st, slot, 1)
    }

    /// borg-reborn-rs (#1473, review of #1476): the most copies, up to
    /// `most`, that `discard_surplus`'s targets and reserves let go together.
    pub(crate) fn removable_copies(&self, st: &BorgState, slot: usize, most: i64) -> i64 {
        (1..=most.max(0)).rev().find(|&copies| self.discard_copies(st, slot, copies).is_some()).unwrap_or(0)
    }

    /// `discard_surplus` for `copies` copies at once.
    fn discard_copies(&self, st: &BorgState, slot: usize, copies: i64) -> Option<(i64, i64)> {
        let item = &st.items.items[slot];
        if item.iqty == 0 || !item.aware || !item.flavour_aware
            || item.cursed || item.art_idx != 0 || item.ego_idx != 0 || item.weight <= 0 {
            return None;
        }
        let tval = u32::from(item.tval);
        let sval = i32::from(item.sval);
        let supplies = self.units(PACK, slot as i64, 1);
        let supply = |cap| supplies.iter().find(|&&(id, _)| id == cap).map_or(0, |&(_, n)| n);
        let demand = |cap| self.curves.get(cap).map_or(0, |row: &[i64; 5]| if row[2] < 0 { self.hard_target(cap) } else { row[2].abs() });
        let pack = crate::borg_item::inven_wield() as usize;
        let quiver = crate::borg_item::quiver_start() as usize;
        let carried = || st.items.items[..pack].iter().chain(&st.items.items[quiver..])
            .filter(|it| it.aware && !it.cursed);
        let count_kind = || carried().filter(|it| it.kind == item.kind).map(|it| i64::from(it.iqty)).sum::<i64>();
        let coverage = |cap: usize| (self.curves[cap][3], demand(cap), supply(cap));
        let oil = tval == TV_FLASK && sval == st.item_val.sv_flask_oil;
        let (held, target, per_copy) = match tval {
            TV_LIGHT if sval == st.item_val.sv_light_torch && self.curves[LIGHT][1] > 0 => coverage(LIGHT),
            TV_FLASK if oil => {
                let fuel = self.supplies.iter().filter(|r| r[0] == PACK && r[2] == LIGHT as i64
                    && st.items.items[r[1] as usize].kind == item.kind)
                    .map(|r| r[3] * i64::from(st.items.items[r[1] as usize].iqty)).sum::<i64>();
                // The model spreads the fuel bottles over the stack. Keep
                // those bottles plus the independent throwing-oil target.
                let fuel = if item.pval > 0 {
                    (fuel + i64::from(item.pval) * UNIT / 2) / (i64::from(item.pval) * UNIT)
                } else { 0 };
                let staple = i64::from(param(Param::town_staple_oil));
                let target = if staple > 0 { staple } else { demand(THROWN_OIL) / UNIT };
                (count_kind(), fuel + target.max(demand(RANGED_RESERVE) / UNIT), 1)
            }
            TV_SHOT | TV_ARROW | TV_BOLT if i32::from(item.tval) == st.borg.tr(BI_AMMO_TVAL)
                && st.borg.tr(BI_AMMO_POWER) > 0 && item.ident && item.to_h == 0 && item.to_d == 0 => {
                let reserve = param(Param::town_quiver_trim_reserve).max(param(Param::town_ranger_arrows_max));
                let ammo = carried().filter(|it| it.tval == item.tval).map(|it| i64::from(it.iqty)).sum();
                (ammo, i64::from(reserve).max(demand(RANGED_RESERVE) / UNIT), 1)
            }
            TV_POTION if supply(HEAL_RESERVE) > 0 => {
                if let Some(row) = HEAL_KINDS.into_iter().find(|&row| supply(row) > 0 && demand(row) >= UNIT) {
                    coverage(row)
                } else {
                    coverage(HEAL_RESERVE)
                }
            }
            TV_SCROLL if supply(PHASE_RESERVE) > 0 => {
                let (held, target, units) = coverage(PHASE_RESERVE);
                (held, target.max(demand(STAPLE_PHASE)), units)
            }
            TV_SCROLL if supply(RECALL_RESERVE) > 0 => {
                (count_kind(), i64::from(param(Param::town_recall_reserve)).max(1), 1)
            }
            TV_SCROLL if supply(TELEPORT) > 0 || supply(LEVEL) > 0 => {
                (count_kind(), i64::from(param(Param::caution_reserve_escape_count)).max(1), 1)
            }
            TV_FOOD | TV_MUSHROOM | TV_SCROLL if supply(FOOD) > 0 => coverage(FOOD),
            // borg-reborn-rs (#1688, owner: count devices, not charges; with
            // `town_device_detect_devices`): the copies of a detection device
            // past the first of its kind are spares, priced like any other
            // (their charges' worth on the shared detection curves, and the
            // row's requirement tail past its one device); the first copy is
            // the requirement, its charges the town's to refill. #1694
            // (`town_device_rows_devices`): the same for the attack, escape and
            // control rows, when every device row it feeds counts devices. Read
            // on the whole stack (GLM reviews of #1692 and #1695, P3): a pooled
            // stack whose one copy holds no charge still feeds its rows, and a
            // copy leaving it takes none (`stack_units`, checked by the target
            // check below).
            TV_STAFF | TV_WAND | TV_ROD if device_spare(&self.units(PACK, slot as i64, i64::from(item.iqty))) => (count_kind(), 1, 1),
            // borg-reborn-rs (#1681, `junk_spare_books`): the copies of a
            // spellbook past its requirement row's target (one per book: the
            // class book the Borg reads). A spare is worth a requirement tail,
            // not nothing, so the cuts price it; alone it seldom reaches a
            // band (3 lb), together with others it can (`junk_shed_group`).
            TV_MAGIC_BOOK | TV_PRAYER_BOOK | TV_NATURE_BOOK | TV_SHADOW_BOOK | TV_OTHER_BOOK
                if crate::borg_junk::spare_books() && supplies.iter().any(|&(cap, n)| n > 0 && (BOOKS..BOOKS + 9).contains(&cap)) => {
                let cap = supplies.iter().find(|&&(cap, n)| n > 0 && (BOOKS..BOOKS + 9).contains(&cap)).map_or(BOOKS, |&(cap, _)| cap);
                coverage(cap)
            }
            // borg-reborn-rs (#1681, `junk_shed_unvalued`): a potion, scroll
            // or food of no staple that serves only requirements (a negative
            // demand: a target, nothing past it) and whose leaving copies the
            // curves value at nothing: an Identify Rune backlog, while no
            // item needs its runes learnt or past the one copy that would.
            // The stack keeps one copy, the rest is surplus. A kind no row
            // knows, or one on a curve (a Potion of Speed, even where its
            // weight is 0), is not judged here.
            TV_POTION | TV_SCROLL | TV_FOOD | TV_MUSHROOM if crate::borg_junk::shed_unvalued() && self.requirements_only(&supplies)
                && self.removed_loss(st, slot, copies) == 0 => (i64::from(item.iqty), 1, 1),
            _ => return None,
        };
        if target <= 0 || per_copy <= 0 || copies < 1 || held - per_copy * copies < target {
            return None;
        }
        // #1688 (review of #1692): the copies leaving as the engine splits
        // them (`units`: a device's charges and ready rods), not `copies`
        // times one copy.
        if self.units(PACK, slot as i64, copies).into_iter().any(|(cap, units)| {
            let row = self.curves[cap];
            // Removal spends throwing bottles first, even when the model
            // attributed a fractional share of fuel to every bottle.
            !(oil && cap == LIGHT) && row[1] > 0 && row[2] < 0 && row[3] - units < self.hard_target(cap)
        }) {
            return None;
        }
        Some((held - target, target))
    }

    /// borg-reborn-rs (#1681): `units` serve at least one capability, and
    /// every one they serve is a requirement (negative demand) or a gate row,
    /// whose worth stops at its target; the markers and policy rows (no
    /// capability) are left out.
    fn requirements_only(&self, units: &[(usize, i64)]) -> bool {
        let rows: Vec<usize> = units.iter().map(|&(cap, _)| cap)
            .filter(|&cap| ![ACTION, OFFER, TAIL_POLICY, WEALTH_POLICY].contains(&cap)).collect();
        !rows.is_empty() && rows.iter().all(|&cap| gate_row(cap) || self.curves.get(cap).is_some_and(|row| row[2] < 0))
    }

    /// borg-reborn-rs (#1681, `junk_shed_unvalued`): of the copies of a pack
    /// slot the targets let go (`removable_copies`), the most, up to `most`,
    /// whose leaving costs nothing on the supply curves (`removed_loss` 0); 0
    /// when none, or with the switch off. The loss only grows with the
    /// copies, so every smaller count costs nothing too. Such copies are shed
    /// first while the load costs speed, together, even when they reach no
    /// lower band alone.
    pub(crate) fn unvalued_copies(&self, st: &BorgState, slot: usize, most: i64) -> i64 {
        if !crate::borg_junk::shed_unvalued() { return 0; }
        let most = self.removable_copies(st, slot, most);
        (1..=most).rev().find(|&n| self.removed_loss(st, slot, n) == 0).unwrap_or(0)
    }

    /// borg-reborn-rs (#1473): what removing one copy of this pack or
    /// quiver slot costs on the supply curves (the negative of the gain its
    /// units add), never below zero. The weight disposal compares it per pound.
    pub(crate) fn removal_loss(&self, slot: usize) -> i64 {
        let units: Vec<_> = self.units(PACK, slot as i64, 1).into_iter().map(|(cap, n)| (cap, -n)).collect();
        if units.is_empty() { return 0; }
        (-self.gain(&units)).max(0)
    }

    /// borg-reborn-rs (#1473): a copy the trip relies on and the shops may
    /// not replace on the same visit: Word of Recall, a teleport or level
    /// escape, Cure Critical Wounds (an intermittent Alchemist ware). A Phase
    /// Door supplies only PHASE and its reserve. Cure Critical Wounds is
    /// known by its kind (review of #1476): its staple row exists only from
    /// `town_variety_min_depth`.
    pub(crate) fn protected_supply(&self, st: &BorgState, slot: usize) -> bool {
        let item = &st.items.items[slot];
        let ccw = item.iqty > 0 && item.aware && u32::from(item.tval) == TV_POTION
            && i32::from(item.sval) == st.item_val.sv_potion_cure_critical;
        ccw || self.protected_units(slot)
    }

    /// The supply rows that make a copy protected.
    /// borg-reborn-rs (#1681, owner: group cuts may drop Phase Door, not
    /// escapes, Recall or cures): a pack slot a group cut leaves alone: Word of
    /// Recall, a teleport or level escape, or a healing potion (any healing or
    /// healing-reserve row, Cure Critical Wounds included).
    pub(crate) fn group_keeps(&self, slot: usize) -> bool {
        self.units(PACK, slot as i64, 1).iter().any(|&(cap, n)| n > 0
            && (matches!(cap, RECALL | RECALL_RESERVE | TELEPORT | LEVEL | HEAL | HEAL_RESERVE) || HEAL_KINDS.contains(&cap)))
    }

    fn protected_units(&self, slot: usize) -> bool {
        self.units(PACK, slot as i64, 1).iter()
            .any(|&(cap, n)| n > 0 && matches!(cap, RECALL | RECALL_RESERVE | TELEPORT | LEVEL | STAPLE_CCW))
    }
}

fn observe_supplies(st: &BorgState, stock: &Stock, kit: Option<&[KitItem]>, journey: Journey, gold_after_urgent: i64) -> Model {
    let t = |id| i64::from(st.borg.tr(id)).max(0);
    let cfg = |id| i64::from(st.cfg(id)).clamp(0, 1_000_000);
    let exposure = journey.exposure();
    let ordinary = cfg(BORG_TOWN_W_SUPPORT) * exposure;
    let risk = |id| cfg(id) * exposure;
    let support_demand = (journey.turns * UNIT / cfg(BORG_TOWN_SUPPORT_TURNS).max(1)).max(UNIT);
    let light_slot = crate::borg_item::inven_wield() as usize + 5;
    let light = st.items.items.get(light_slot).copied().unwrap_or_else(crate::borg_item::blank_item);
    let lantern = light.iqty > 0 && u32::from(light.tval) == TV_LIGHT && i32::from(light.sval) == st.item_val.sv_light_lantern
        && !engine::flag_has(&light.flags, crate::headers::list_object_flags_h::OF_NO_FUEL as i32)
        // borg-reborn-rs (#1589): oil is no light reserve for a lantern that gives the class no light.
        && crate::borg_light::counts_as_light(st, &light);
    let readiness = ranged_shopping()
        .then(|| crate::borg_ranged::Need::for_depth(st, journey.depth, journey));
    let base_ranged_reserve = i64::from(param(Param::town_ranged_reserve));
    let readiness_target = readiness.map_or(0, |need| {
        i64::from(need.backup_target(need.coverage(st, None).recoverable()))
    });
    let missile_percent = missiles_percent(st.borg.tr(BI_CLASS), param(Param::town_missiles_percent));
    // In classes without a missile reserve, finish equipping a working
    // launcher with a small stack. The rest of the ranged budget can go
    // to any useful damage source.
    let (ranged_reserve, launcher_reserve) = ranged_reserves(base_ranged_reserve, readiness_target,
        missile_percent == 0 && t(BI_AMMO_POWER) > 0);
    let light_reserve = i64::from(param(Param::town_light_reserve_turns));
    // borg-reborn-rs (#1110): more light while breadth-first exploration applies.
    let light_goal = crate::borg_light::fuel_goal(st, journey);
    let restore_life_reserve = i64::from(restore_life_reserve(st));
    let restore_stat = restore_stat_on(st);
    let ctx = Context { st, journey, lantern, light_goal, light_reserve, ranged_reserve, restore_life_reserve, restore_stat, readiness, launcher_reserve };
    // Keep the historical facts shape when the reserve is disabled.
    // #859: the Recall reserve's row only exists with the Recall curve on.
    let recall_on = param(Param::town_recall_curve_scale_percent) > 0;
    let prepared = prepared_on(st);
    let staples = staple_on(st);
    let devices = device_on(st);
    let previous_count = if prepared || staples { STAPLE_LIGHT + 1 } else if recall_on {
        RECALL_RESERVE + 1
    } else if ranged_reserve > 0 { RECALL_RESERVE } else { RANGED_RESERVE };
    let curves = initial_curves(previous_count, ordinary, support_demand,
        t(BI_ISFIXEXP) > 0 || t(BI_ISFIXLEV) > 0, restore_life_reserve, cfg(BORG_TOWN_W_RESTORE) * UNIT);
    // borg-reborn-rs (#987): with `town_first_cure` the model holds every row;
    // the rows the model would not hold without it carry no weight, so on is
    // off plus the first-cure row.
    let first_cure = first_cure_count();
    let mut curves = curves;
    // borg-reborn-rs (#895): the same with the device rows (`town_device_percent`).
    // Preserve the existing row counts when the restore-stat reserve is off.
    // borg-reborn-rs (#1763): the first-Detect-Invisible row is the last row, so
    // with it on the model holds every row (the markers and gates stay weight 0
    // until they are set).
    let full = if neutralize_before_invisible_on() { NEUTRALIZE_FIRST + 1 }
        else if first_invisible_count() > 0 { FIRST_INVISIBLE + 1 }
        else if multicure_on() { MULTI_CURE + 1 }
        else if restore_stat { RESTORE_STAT_RESERVE + 1 }
        else if prepared_ccw_on(st) || prepared_neutralize_on(st) || neutralize_row_on() { PREP_NEUTRALIZE + 1 }
        else if first_cure > 0 || devices { DEV_CONTROL + 1 } else { 0 };
    while curves.len() < full { curves.push([curves.len() as i64, 0, UNIT, 0, 0]); }
    let count = curves.len();
    let mut model = Model { available: available_rows(&stock.candidates),
        packing: Some(crate::borg_town_packing::Packing::of(st, stock)), curves, supplies: Vec::new() };
    let mut curve = |id: usize, weight: i64, demand: i64| { model.curves[id][1] = weight; model.curves[id][2] = demand; };
    // borg-reborn-rs (#761, owner): a class's own light weight, in percent of
    // borg_town_w_light (100 = today).
    let light_demand = if light_reserve > 0 { -light_goal } else { light_goal };
    curve(LIGHT, scale_percent(cfg(BORG_TOWN_W_LIGHT) * UNIT, param(Param::town_light_percent)), light_demand * UNIT);
    // Nutrition is the game's food-value unit (food_value=100), not an equal
    // copy whitelist. One ration's nutrition (RATION_NUTRITION, 30) supports
    // food_turns actions.
    // borg-reborn-rs (food floor): never plan for fewer rations than the
    // core needs to be prepared for any level (borg_prepared "5 Food",
    // restock "food < 3"). borg-reborn-rs (#451): the core counts each
    // Remove Hunger scroll as one of the five (with_remove_hunger) and no
    // food the stores sell supplies more than the scroll's 35 nutrition (a
    // ration 30), so the planner's floor of 150 (five rations) is never met
    // with fewer than five of them, the core's five.
    // Sized to the trip alone, a short early trip
    // asked for about one ration, so the planner sold the starting rations
    // and the core then bounced between DL1 and town for "restock food".
    // Below the floor, food is a requirement (negative demand: worth its
    // weight linearly up to five rations, nothing past them), so it is
    // bought up to the floor and never sold below it, but not hoarded.
    // borg-reborn-rs (#761, owner): a class's own food weight, in percent of
    // borg_town_w_food (100 = today).
    let w_food = scale_percent(cfg(BORG_TOWN_W_FOOD), param(Param::town_food_percent));
    // borg-reborn-rs (#1110): more food while breadth-first exploration
    // applies: the trip's rations and the five-ration floor alike.
    let food_percent = crate::borg_flow_dark::bfs_supply_percent(st, false);
    let (food_weight, food_demand) =
        food_curve(w_food, journey.turns * UNIT / cfg(BORG_TOWN_FOOD_TURNS).max(1), food_percent);
    curve(FOOD, food_weight, food_demand);
    // borg-reborn-rs (#491, owner: "we can never have enough healing").
    // `town_heal_curve_scale_percent` stretches the diminishing healing curve:
    // weight and demand scale together, so its first HP is worth the same
    // (slope weight / demand = w_bleeding / max HP) and it reaches half its
    // value at scale x today's demand (100 = today).
    // #487 (owner): a class may override the scale and the reserve.
    let class = st.borg.tr(BI_CLASS);
    let scale = i64::from(heal_curve_scale_percent(class));
    curve(HEAL, risk(BORG_TOWN_W_BLEEDING) * scale / 100, journey.hp * exposure * scale / 100);
    // Up to `town_heal_reserve_hp_percent` of max HP of healing, each HP is
    // also worth that first-HP value, independent of the trip's exposure, on
    // top of the curve. A requirement (negative demand, like food's floor):
    // linear up to the reserve, nothing more past it, so healing is bought
    // first and never sold below it (0 = off).
    // borg-reborn-rs (#840 remedy b): at least the kit's cure reserve, in HP.
    let reserve = (journey.hp * i64::from(heal_reserve_hp_percent(class)) * UNIT / 100)
        .max(i64::from(crate::borg_kit::start_cure_reserve_hp()) * UNIT);
    curve(HEAL_RESERVE, if reserve > 0 { cfg(BORG_TOWN_W_BLEEDING) * reserve / journey.hp.max(1) } else { 0 }, -reserve.max(UNIT));
    curve(WOUNDS, 0, UNIT); // historical combined status ID is retained for replay
    for (cap, timed) in [(CUT, TMD_CUT), (STUN, TMD_STUN)] {
        let timer = i64::from(engine::player_timed(timed)).max(0);
        curve(cap, if timer > 0 { cfg(BORG_TOWN_W_BLEEDING) * UNIT } else { 0 }, -(timer * UNIT).max(UNIT));
    }
    curve(CONTROL, ordinary, exposure.max(UNIT));
    curve(POISON, if t(BI_ISPOISONED) > 0 { cfg(BORG_TOWN_W_POISON) * UNIT } else { 0 },
        -(i64::from(engine::player_timed(TMD_POISONED)).max(1) * UNIT));
    // borg-reborn-rs (#682, owner): Phase Door's curve stretched per class, as
    // healing's: weight and demand scale together (100 = today).
    let phase_scale = i64::from(param(Param::town_phase_curve_scale_percent));
    curve(PHASE, risk(BORG_TOWN_W_ESCAPE) * phase_scale / 100, exposure * phase_scale / 100);
    // borg-reborn-rs (#761): the first `town_phase_reserve` Phase Doors are a
    // requirement (as Recall's reserve): each worth `town_phase_reserve_percent`
    // of the trip's escape weight, nothing past them (0 = off, today).
    // borg-reborn-rs (#840 remedy b): at least the kit's Phase Door reserve.
    let wealth_escape = if param(Param::town_phase_reserve) > 0 {
        wealth_extra(gold_after_urgent, Param::town_wealth_escape_from, Param::town_wealth_escape_copies)
    } else { 0 };
    // The extras the plan really added, in units, for the retention rules
    // (`Model::hard_target`): [escape, healing, cures].
    let mut applied = [i64::from(wealth_escape) * UNIT, 0, 0];
    let phase_base = i64::from(param(Param::town_phase_reserve).max(crate::borg_kit::start_phase_reserve())).max(0);
    let phase_reserve = phase_base + i64::from(wealth_escape);
    if phase_reserve > 0 {
        curve(PHASE_RESERVE, scale_percent(risk(BORG_TOWN_W_ESCAPE), param(Param::town_phase_reserve_percent)) * phase_reserve,
            -(phase_reserve * UNIT));
    } else {
        curve(PHASE_RESERVE, 0, UNIT);
    }
    if ranged_reserve > 0 {
        // Oil kept to throw and matching missiles fill the same requirement.
        let unit_weight = risk(BORG_TOWN_W_ESCAPE).max(risk(BORG_TOWN_W_ATTACK)).max(UNIT);
        curve(RANGED_RESERVE, unit_weight * ranged_reserve, -(ranged_reserve * UNIT));
    }
    // borg-reborn-rs (#557): `town_recall_reserve` scrolls are a requirement
    // (worth the full trip weight each, nothing past them) at any depth: the
    // walk it saves is always worth less than the full weight (the journey
    // includes the exploring), so a shallow Borg otherwise never buys one and
    // walks home, and the walk can fail (priest-1055640847).
    // borg-reborn-rs (#557, owner): `town_recall_value_percent` scales what
    // the walk a scroll saves is worth (100 = as computed).
    let walk_value = recall_value_scaled(cfg(BORG_TOWN_W_TRIP) * UNIT * journey.walk / journey.turns.max(journey.walk).max(1));
    let recall_reserve = recall_reserve_for_budget(gold_after_urgent);
    // borg-reborn-rs (#859, owner: "use the trip weight"):
    // `town_recall_curve_scale_percent` on (> 0) values every scroll on a
    // diminishing curve on the trip weight, never zero, with the reserve a
    // requirement on top of it (RECALL_RESERVE, as Phase Door's). 0 = #557.
    // With the curve on, the trip weight grows with the trip's exposure, as
    // healing's and the escapes' do (#859): deeper and longer, a scroll is
    // worth more, never less than before.
    let recall_scale = param(Param::town_recall_curve_scale_percent);
    let trip_weight = if recall_scale > 0 { cfg(BORG_TOWN_W_TRIP) * exposure.max(UNIT) } else { cfg(BORG_TOWN_W_TRIP) * UNIT };
    let ((weight, demand), reserve_row) = recall_curve(trip_weight, walk_value, recall_reserve, recall_scale);
    curve(RECALL, weight, demand);
    if let Some((weight, demand)) = reserve_row { curve(RECALL_RESERVE, weight, demand); }
    // borg-reborn-rs (#863, owner: "the point is being prepared to a variety of
    // situations"): below the Recall curve's reserve row, one small
    // diminishing row per situation's remedy, on the trip weight: the first
    // copy of each is worth more than the 21st of a volume kind, past a
    // couple of copies each is worth little. The condition-present curves
    // (poisoned, cursed, ...) stay as they are on top. 0 = off.
    if count > RECALL_RESERVE && !recall_on { curve(RECALL_RESERVE, 0, UNIT); }
    if prepared {
        // borg-reborn-rs (#863, owner: "if I have 20 CLW I would have say 4
        // detect invisible and 2 remove curse"): each remedy's own copies.
        let trip_weight = cfg(BORG_TOWN_W_TRIP) * exposure.max(UNIT);
        let percent = param(Param::town_prepared_percent);
        // borg-reborn-rs (#1134): the poison remedy and the CCW row may have a
        // percent of their own (0 = the shared one): a row prices a copy, not
        // a gold piece, so at the shared percent a 15 gold scroll beats a 75
        // gold Neutralize Poison and a 200 gold Cure Critical Wounds.
        // borg-reborn-rs (#1137, owner: "when he is rich enough to get a WoR he
        // starts buying antipoison and CCW"): with `town_prepared_dear_after_recall`
        // the dear rows count only once the purse (after the urgent needs)
        // reaches the Recall floor (`buy_recall_from_gold`) and the Recall
        // reserve (`town_recall_reserve`, at least one) is carried; before,
        // they are worth nothing and an own percent falls back to the shared
        // one, so the gold goes to Recall and the staples first. Recall's own
        // gate, so a CCW at 112 percent of the trip weight never outbids a
        // missing reserve scroll (100 percent). 0 = no gate.
        let dear = dear_rows_paid(param(Param::town_prepared_dear_after_recall) > 0,
            gold_after_urgent, i64::from(crate::borg_store_buy::recall_purchase_floor()),
            t(BI_RECALL), i64::from(param(Param::town_recall_reserve)));
        let own = |p: Param| { let v = param(p); if v > 0 && dear { v } else { percent } };
        // borg-reborn-rs (#1503): a purse to spare wants more copies of the
        // protection remedies (`wealth_extra`), valued, not a carry floor.
        let rich = wealth_extra(gold_after_urgent, Param::town_wealth_cures_from, Param::town_wealth_cures_copies);
        applied[2] = i64::from(rich) * UNIT;
        for (row, copies, row_percent) in [(PREP_POISON, Param::town_prepared_poison, own(Param::town_prepared_poison_percent)),
            (PREP_CURSE, Param::town_prepared_curse, percent),
            (PREP_INVISIBLE, Param::town_prepared_invisible, percent), (PREP_CONFUSION, Param::town_prepared_confusion, percent),
            (PREP_FEAR, Param::town_prepared_fear, percent)] {
            // Not the poison row (see `wealth_category`): the confusion and fear remedies only.
            let more = if matches!(row, PREP_CONFUSION | PREP_FEAR) { rich } else { 0 };
            // borg-reborn-rs (#1763, owner: "no floor"): 0 copies is no row
            // (only `town_prepared_invisible` and `town_prepared_poison` may be 0).
            if param(copies) + more <= 0 { curve(row, 0, UNIT); continue; }
            let (weight, demand) = prepared_row(trip_weight, row_percent, param(copies) + more);
            curve(row, weight, demand);
        }
        if count > PREP_NEUTRALIZE {
            for (row, copies, row_percent) in [(PREP_CCW, Param::town_prepared_ccw, Param::town_prepared_ccw_percent),
                (PREP_NEUTRALIZE, Param::town_prepared_neutralize, Param::town_prepared_neutralize_percent)] {
                // borg-reborn-rs (#1763): `town_first_neutralize` replaces the gated row.
                if row == PREP_NEUTRALIZE && neutralize_row_on() { continue; }
                let copies = param(copies);
                // borg-reborn-rs (#1438): the copies the next depth band's gate
                // wants are a requirement of the trip, not a luxury, so they are
                // bought before the Borg is rich enough for the dear rows.
                let floor = if row == PREP_CCW { ccw_gate_floor(st, &journey) } else { 0 };
                let (weight, demand) = if floor > 0 {
                    let percent = if param(row_percent) > 0 { param(row_percent) } else { percent };
                    prepared_row(trip_weight, percent, copies.max(floor))
                } else if copies > 0 && dear {
                    // borg-reborn-rs (#1503): a purse to spare wants more Cure
                    // Critical Wounds (`wealth_extra`), valued, not a carry floor.
                    let more = if row == PREP_CCW {
                        wealth_extra(gold_after_urgent, Param::town_wealth_healing_from, Param::town_wealth_healing_copies)
                    } else { 0 };
                    if row == PREP_CCW { applied[1] = i64::from(more) * UNIT; }
                    prepared_row(trip_weight, own(row_percent), copies + more)
                } else { (0, UNIT) };
                curve(row, weight, demand);
            }
        }
    }
    // borg-reborn-rs (#895, owner: "we are going to need space for other
    // devices"): the device rows, in charges, as requirements on the trip weight.
    let device_floor = i64::from(param(Param::town_device_escape_min_gold));
    if devices {
        let trip_weight = cfg(BORG_TOWN_W_TRIP) * exposure.max(UNIT);
        let percent = param(Param::town_device_percent);
        for (row, charges) in [(DEV_ATTACK, Param::town_device_attack), (DEV_ESCAPE, Param::town_device_escape),
            (DEV_DETECT, Param::town_device_detect), (DEV_CONTROL, Param::town_device_control)] {
            // borg-reborn-rs (#1688, #1694): a row that counts devices
            // (`counts_devices`) asks for one charged device, not charges.
            let wanted = if counts_devices(row) { 1 } else { param(charges) };
            let (weight, demand) = device_row(trip_weight, percent, wanted);
            curve(row, weight, demand);
        }
    } else if count > DEV_CONTROL {
        for row in [DEV_ATTACK, DEV_ESCAPE, DEV_DETECT, DEV_CONTROL] { curve(row, 0, UNIT); }
    }
    // borg-reborn-rs (#1103; review of #1112, F1): the restore-stat reserve, one
    // copy worth `town_restore_stat_percent` of one stat's restore weight.
    if restore_stat {
        curve(RESTORE_STAT_RESERVE, scale_percent(cfg(BORG_TOWN_W_RESTORE) * UNIT, param(Param::town_restore_stat_percent)), -UNIT);
    }
    // borg-reborn-rs (#863, owner: "make staple objects start losing value
    // from [a few] copies, compared to the objects that are not in the
    // starter's shopping list"; "it must be a decaying curve"; "Food and Light
    // start decaying from 4, phase door, flasks and CLW from 6, CSW from 4, CCW
    // 2, but again it might be class dependent"): each staple has its own
    // free copies (`town_staple_*`, 0 = no decay for it, per class with
    // @<class>) and all share `town_staple_decay_percent`. A healing copy is
    // the potion's HP (object.txt: Cure Light Wounds 20, Serious 40, Critical
    // 60) in the HEAL curve's speed-weighted units, a food copy a Ration
    // (RATION_NUTRITION), a light copy `borg_town_light_turns`. With a lantern
    // spare torches are not light, so the light row stays off.
    if staples {
        let decay = i64::from(param(Param::town_staple_decay_percent));
        let speed = i64::from(param(Param::town_heal_speed_percent));
        let free = |p: Param| i64::from(param(p));
        let row = |copies: i64, units: i64| if copies > 0 { (knee_row(decay, units), -(copies * units).max(1)) } else { (0, UNIT) };
        let kinds = [(STAPLE_CLW, free(Param::town_staple_clw), heal_units(20, journey.hp, speed)),
            (STAPLE_CSW, free(Param::town_staple_csw), heal_units(40, journey.hp, speed)),
            (STAPLE_CCW, free(Param::town_staple_ccw), heal_units(60, journey.hp, speed))];
        for (id, copies, heal) in kinds {
            // The row counts potions (UNIT each); its knee is in those units.
            let (w, _) = row(copies, heal);
            curve(id, w, if copies > 0 { -(copies * UNIT) } else { UNIT });
        }
        for (id, copies, units) in [(STAPLE_PHASE, free(Param::town_staple_phase), UNIT),
            (STAPLE_OIL, free(Param::town_staple_oil), UNIT),
            (STAPLE_FOOD, free(Param::town_staple_food), RATION_NUTRITION * UNIT),
            (STAPLE_LIGHT, if lantern { 0 } else { free(Param::town_staple_light) }, cfg(BORG_TOWN_LIGHT_TURNS).max(1) * UNIT)] {
            let (w, d) = row(copies, units);
            let d = if id == STAPLE_FOOD { food_knee_demand(d, food_demand) } else { d };
            curve(id, w, d);
        }
    } else if count > STAPLE_LIGHT {
        // Unset rows hold the default weight and demand: a knee must be off.
        for id in HEAL_KINDS.into_iter().chain(STAPLES.iter().map(|&(_, row)| row)) { curve(id, 0, UNIT); }
    }
    // borg-reborn-rs (#987): the first `town_first_cure` healing potions, each
    // worth `town_first_cure_percent` of the trip's escape weight (the Phase
    // Door reserve's unit), nothing past them.
    if first_cure > 0 {
        curve(FIRST_CURE, scale_percent(risk(BORG_TOWN_W_ESCAPE), param(Param::town_first_cure_percent)) * first_cure,
            -(first_cure * UNIT));
    }
    // borg-reborn-rs (#1763, owner: a poison cure is a staple, "in a lesser
    // quantity but it should be there"): the first `town_first_neutralize`
    // Potions of Neutralize Poison, each worth `town_first_neutralize_percent`
    // of the trip's escape weight (the first cure's unit), from the first visit:
    // no `town_variety_min_depth` and no Recall gate. It takes the
    // Neutralize Poison row, so the gated #1137 row is not read while it is on.
    let first_neutralize = first_neutralize_count();
    if first_neutralize > 0 {
        curve(PREP_NEUTRALIZE, scale_percent(risk(BORG_TOWN_W_ESCAPE), param(Param::town_first_neutralize_percent)) * first_neutralize,
            -(first_neutralize * UNIT));
    } else if neutralize_curve_on() {
        // borg-reborn-rs (#1763, owner: "No neutralize potions floor, just the
        // curve"): every Potion of Neutralize Poison on a diminishing curve, as
        // Detect Invisible's (#831), from the first visit and with no gate:
        // `town_neutralize_curve_percent` of the trip's escape weight is the
        // curve's first value per potion, half its most at
        // `town_neutralize_curve_count` potions. Nothing is required.
        // borg-reborn-rs (#1763, re-review of 58fe5448): a repeatable poison
        // cure (a worn activation, a spell the poison response casts) leaves a
        // potion only a backup's worth, `town_neutralize_repeatable_percent`.
        let percent = scale_percent(i64::from(param(Param::town_neutralize_curve_percent)),
            if repeatable_poison_cure(st) { param(Param::town_neutralize_repeatable_percent) } else { 100 });
        let (w, d) = invisible_curve(i64::from(param(Param::town_neutralize_curve_count)),
            scale_percent(risk(BORG_TOWN_W_ESCAPE), i32::try_from(percent).unwrap_or(i32::MAX)), UNIT).unwrap_or((0, UNIT));
        curve(PREP_NEUTRALIZE, w, d);
    }
    // borg-reborn-rs (#1763, owner: Detect Invisible as the same staple): the
    // first `town_first_invisible` copies, each worth
    // `town_first_invisible_percent` of the trip's escape weight, from the first
    // visit; nothing to a Borg that sees invisible (BI_SINV) or casts a spell
    // that reveals invisible monsters. Its own curve (#831) and, from
    // `town_variety_min_depth`, its prepared row stay as they are.
    if neutralize_before_invisible_on() { curve(NEUTRALIZE_FIRST, 0, NEUTRALIZE_FIRST_MARK); }
    let first_invisible = first_invisible_count();
    if first_invisible > 0 {
        let sees = t(crate::borg_headers::borg_trait_h::BI_SINV) > 0 || crate::borg_magic::detects_invisible(st);
        let weight = if sees { 0 } else { scale_percent(risk(BORG_TOWN_W_ESCAPE), param(Param::town_first_invisible_percent)) * first_invisible };
        curve(FIRST_INVISIBLE, weight, -(first_invisible * UNIT));
    }
    let damage_scale = journey.level * 2 + 4;
    curve(ATTACK, risk(BORG_TOWN_W_ATTACK), damage_scale * journey.turns * UNIT / cfg(BORG_TOWN_ATTACK_TURNS).max(1));
    // Reliable bow ammunition is a separate reserve for Rangers. Oil, devices
    // and spells supply damage but cannot replenish usable missile shots.
    // borg-reborn-rs (#666): every class by its own percent (shooting skill),
    // less when it carries flasks or attack-wand charges.
    let missiles_weight = scale_percent(risk(BORG_TOWN_W_RANGER_MISSILES), missile_percent as i32);
    let missiles_weight = missiles_other_ranged(missiles_weight, other_ranged(st), param(Param::town_missiles_other_ranged_percent));
    // borg-reborn-rs (#716, owner: "they do not need that many arrows"): with
    // `town_ranger_arrows_max` the reserve is a requirement, as Recall's: each
    // arrow up to the cap is worth the same, past it nothing. C's curve grows
    // with the trip and never stops paying (half value at turns / missile
    // turns), so 1-gold arrows piled up to 150-200 and their weight sent
    // Phase Door to the Home. 0 = C.
    // Past the cap (owner: "a soft cap at 50 and then a curve for additional
    // arrows utility", "a curve coefficient like we defined for healing ...
    // the more he carries the less value they have"), shots count on
    // EXTRA_SHOTS: C's shot curve (the reserve's weight, the trip's demand)
    // with weight and demand scaled by `town_ranger_arrows_curve_scale_percent`.
    let arrows_max = i64::from(param(Param::town_ranger_arrows_max));
    let arrows_scale = i64::from(param(Param::town_ranger_arrows_curve_scale_percent));
    let c_demand = (journey.turns * UNIT / cfg(BORG_TOWN_RANGER_MISSILE_TURNS).max(1)).max(UNIT);
    if launcher_reserve > 0 {
        curve(RANGER_MISSILES, risk(BORG_TOWN_W_RANGER_MISSILES) * launcher_reserve,
            -(launcher_reserve * UNIT));
    } else if arrows_max > 0 {
        curve(RANGER_MISSILES, missiles_weight, -(arrows_max * UNIT));
    } else {
        curve(RANGER_MISSILES, missiles_weight, c_demand);
    }
    let extra_on = arrows_max > 0 && arrows_scale > 0;
    curve(EXTRA_SHOTS, if extra_on { missiles_weight * arrows_scale / 100 } else { 0 },
          if extra_on { (c_demand * arrows_scale / 100).max(1) } else { UNIT });
    // borg-reborn-rs (#712): flasks kept to throw, on a curve of their own
    // that shots and wands cannot fill: a stack of sling shots saturated
    // ATTACK, so the flasks' marginal damage was worth almost nothing and the
    // weight repair stored them at the Home. Weighted as ATTACK (and by the
    // class's oil scale, #682); half its value at `town_oil_flasks` flasks.
    // 0 weight (C) unless `town_oil_apart`.
    let thrown_weight = if param(Param::town_oil_apart) != 0 {
        scale_percent(risk(BORG_TOWN_W_ATTACK), param(Param::town_oil_curve_scale_percent))
    } else { 0 };
    curve(THROWN_OIL, thrown_weight, i64::from(param(Param::town_oil_flasks)).max(1) * UNIT);
    // borg-reborn-rs (#452): Speed is an escape-like reserve, per potion
    // (see effect_supply_linear), not a buff against the trip's turns.
    for id in [TELEPORT, LEVEL, OTHER, SPEED] { curve(id, risk(BORG_TOWN_W_ESCAPE), exposure); }
    for cap in [TRAPS, MONSTERS] { curve(cap, ordinary, journey.turns * UNIT); }
    // borg-reborn-rs (#663, owner): Magic Mapping, Detect Invisible and Light
    // are "something you never buy": a read counted as borg_town_support_turns
    // of service, so each was worth about a Phase Door and they took a quarter
    // of the gold. A carried or found copy keeps a small value (kept, not sold).
    for cap in [MAP, ILLUMINATE] { curve(cap, low_value(ordinary), journey.turns * UNIT); }
    // borg-reborn-rs (#831, owner: "Scrolls of Detect Invisible are not so
    // worthless after all ... especially for Blackguards and those who do not
    // have a spell to detect invisible"; "3 is already too big a reserve ...
    // no reserve, better value and a curve that depends on class"): with
    // `town_invisible_count` > 0 the reads are worth a diminishing curve, as
    // Phase Door's and the flasks', not a requirement: `invisible_percent` of the trip's escape weight is the
    // curve's first value per read (a read's realised first value is that times
    // half / (half + 1)), the curve
    // reaches half its value at `town_invisible_count` reads, and it
    // competes with the rest of the purse (nothing is bought first, nothing
    // is kept past what the next purchase is worth). 0 = #663's low value.
    let (invisible_weight, invisible_demand) = invisible_curve(
        i64::from(param(Param::town_invisible_count)),
        scale_percent(risk(BORG_TOWN_W_ESCAPE), invisible_percent(st)),
        cfg(BORG_TOWN_SUPPORT_TURNS).max(1) * UNIT,
    ).map(|(w, d)| {
        // borg-reborn-rs (#1763, owner: "If I have already many phase doors or
        // flasks, it is time to buy a DI scroll"; then "no floor"): the reads
        // are worth `town_invisible_curve_percent` of the #831 curve, so a
        // scroll comes before the next of many flasks or Phase Doors, with no
        // copy required.
        (scale_percent(w, param(Param::town_invisible_curve_percent)), d)
    }).unwrap_or((low_value(ordinary), journey.turns * UNIT));
    curve(INVISIBLE, invisible_weight, invisible_demand);
    curve(MANA, if t(BI_MAXSP) > 0 { risk(BORG_TOWN_W_MAGIC) } else { 0 }, t(BI_MAXSP).max(1) * exposure);
    curve(IDENTIFY, if t(BI_ALL_NEED_ID) > 0 { cfg(BORG_TOWN_W_KNOWLEDGE) * UNIT } else { 0 }, -UNIT);
    // borg-reborn-rs (#1373): with the intentional drink, an Experience potion
    // is worth nothing once the engine grants none (`PY_MAX_EXP`).
    let exp_useful = param(Param::item_use_drink_experience) == 0 || experience_potion_useful();
    curve(GAIN_EXPERIENCE, if exp_useful { cfg(BORG_TOWN_W_RESTORE) * UNIT } else { 0 }, -UNIT);
    curve(ACQUIRE, cfg(BORG_TOWN_W_POWER) * exposure, journey.advancement * UNIT);
    // borg-reborn-rs (#487, owner): a digger only clears rubble (the engine
    // swaps it in; a weapon digs rubble too, slower). Below
    // `town_digger_min_gold` gold no digging is valued, so the first visits
    // do not spend a third to half of the purse on a Shovel (0 = off).
    if i64::from(st.borg.tr(BI_GOLD)) < i64::from(param(Param::town_digger_min_gold)) {
        curve(DIG, 0, support_demand);
    } else if param(Param::town_digger_one) != 0 {
        // borg-reborn-rs (#1655, `town_digger_one`): one digging tool is
        // enough (#1464's `digger_keep_best` releases every other one). The
        // row's demand scaled with the trip's turns, so a CL37 Mage's plan
        // bought seven Shovels that the spare policy dropped at once, in a
        // loop. A requirement of one digger, worth what the first one was.
        curve(DIG, digger_row_weight(ordinary, support_demand), -UNIT);
    }
    curve(CURSE, if t(BI_FIRST_CURSED) > 0 { cfg(BORG_TOWN_W_RESTORE) * UNIT } else { 0 }, -UNIT);
    // borg-reborn-rs (#1572, review of #1575): the weapon part follows the enchanter's targets.
    let enchant_wanted = enchant_row_wanted(
        [t(BI_NEED_ENCHANT_TO_A), t(BI_NEED_ENCHANT_TO_H), t(BI_NEED_ENCHANT_TO_D)].map(|n| n as i32),
        param(Param::town_weapon_enchant_targets) != 0,
        || {
            use crate::borg_item_enchant::{armour_enchant_target, star_weapon_enchant_target, weapon_enchant_target};
            weapon_enchant_target(st, true) || weapon_enchant_target(st, false) || star_weapon_enchant_target(st)
                || armour_enchant_target(st, false) || armour_enchant_target(st, true)
        },
    );
    curve(ENCHANT, if enchant_wanted { cfg(BORG_TOWN_W_SUPPORT) * UNIT } else { 0 }, UNIT);
    curve(RECHARGE, cfg(BORG_TOWN_W_SUPPORT) * UNIT, -UNIT);
    curve(RECHARGE_TARGET, 0, UNIT);
    for (cap, resistance) in [(FIRE, BI_RFIRE), (COLD, BI_RCOLD), (RESPOIS, BI_RPOIS), (ACID, BI_RACID), (ELEC, BI_RELEC)] {
        // Temporary resistance still stacks with permanent resistance in combat;
        // halve its priority rather than deleting its capability.
        curve(cap, ordinary / if t(resistance) > 0 { 2 } else { 1 }, journey.turns * UNIT);
    }
    // borg-reborn-rs (#452): SPEED left this loop (the escape reserve above).
    curve(BUFF, ordinary, journey.turns * UNIT);
    // borg-reborn-rs (#516): not afraid, fear cures (a Potion of Boldness)
    // are worth only up to town_fear_cure_count in the pack (0 = the curve).
    let fear_cap = i64::from(param(Param::town_fear_cure_count));
    // borg-reborn-rs (#837, owner): while not confused, the first
    // `town_confusion_cure_reserve` confusion cures are a requirement (as
    // Recall's reserve): a full cure (CURE:CONFUSED: Cure Serious or Critical
    // Wounds, Clear Mind, a Curing staff) is one unit. Not confused, the timer
    // is 0, so a Cure Light Wounds (TIMED_DEC, clamped to the timer in
    // `item_supplies`) supplies none (review of #843, F1).
    let confusion_reserve = i64::from(param(Param::town_confusion_cure_reserve)).max(0);
    for (cap, condition) in [(CONFUSION, BI_ISCONFUSED), (BLIND, BI_ISBLIND), (FEAR, BI_ISAFRAID)] {
        if cap == CONFUSION && confusion_reserve > 0 && t(condition) == 0 {
            curve(cap, scale_percent(cfg(BORG_TOWN_W_RESTORE) * UNIT, param(Param::town_confusion_cure_reserve_percent)) * confusion_reserve,
                -(confusion_reserve * UNIT));
            continue;
        }
        // borg-reborn-rs (#663, owner): a fear cure (Boldness) is worth very
        // little while not afraid.
        let calm = if cap == FEAR { low_value(ordinary) } else { ordinary };
        curve(cap, if t(condition) > 0 { cfg(BORG_TOWN_W_RESTORE) * UNIT } else { calm }, if t(condition) > 0 {
            let timed = match cap { CONFUSION => TMD_CONFUSED, BLIND => TMD_BLIND, _ => TMD_AFRAID };
            -(i64::from(engine::player_timed(timed)).max(1) * UNIT)
        } else if cap == FEAR && fear_cap > 0 { -fear_cap * UNIT } else { exposure });
    }
    for stat in 0..5 {
        let drained = t(BI_ISFIXSTR + stat as u32) > 0;
        curve(STATS + stat, if drained || t(BI_CSTR + stat as u32) < 18 + 100 { cfg(BORG_TOWN_W_RESTORE) * UNIT } else { 0 }, -UNIT);
    }
    for cap in BOOKS..BOOKS + 9 { curve(cap, cfg(BORG_TOWN_W_MAGIC) * UNIT, -UNIT); }
    // Per-item physical supply facts are independent of the quantities held.
    // borg-reborn-rs (#895, owner: a Staff of Teleportation only with spare gold;
    // review of #898, F10): below the gold floor a Staff of Teleportation on offer
    // supplies nothing, neither its device row nor the shared TELEPORT curve, so a
    // poor Borg does not buy one at all; one already carried is never touched
    // (its supplies come from the kit below), so it is never sold for a small purse.
    let staff_gated = devices && escape_gated(device_floor, gold_after_urgent, carried_escape_charges(st));
    // borg-reborn-rs (#1556): what the depth gate of the planned trip still lacks,
    // and the sources that count toward it (`GATE`).
    let gate = if crate::borg_town_utility::make_way_enabled() {
        crate::borg_prepared::consumable_shortfalls(st, i32::try_from(journey.depth).unwrap_or(i32::MAX))
    } else { Vec::new() };
    let marking = crate::borg_town_utility::make_way_enabled();
    let mut gate_rows: Vec<[i64; 4]> = Vec::new();
    let mut gate_source = |item: &borg_item, supply: &[(usize, i64)], scope: i64, slot: i64| {
        if !marking { return; }
        for i in gate_counts(st, item, supply, &gate) { gate_rows.push([scope, slot, (GATE + i) as i64, UNIT]); }
        gate_rows.push([scope, slot, ACTION as i64, action_code(st, item)]);
    };
    for c in &stock.candidates {
        let item = &st.store.shops[usize::from(c.shop)].ware[usize::from(c.slot)];
        let mut supply = supplies(item, &ctx, (i64::from(c.shop), usize::from(c.slot)));
        if staff_gated && u32::from(item.tval) == TV_STAFF && i32::from(item.sval) == st.item_val.sv_staff_teleportation {
            supply = without_escape(supply);
        }
        gate_source(item, &supply, i64::from(c.shop), i64::from(c.slot));
        for (cap, n) in supply {
            model.supplies.push([i64::from(c.shop), i64::from(c.slot), cap as i64, n]);
        }
    }
    for it in kit.into_iter().flatten() {
        let item = if it.place == Place::Pack { &st.items.items[usize::from(it.slot)] }
            else { &st.store.shops[crate::borg_store::BORG_HOME].ware[usize::from(it.slot)] };
        let supply = supplies(item, &ctx, (Model::scope(it), usize::from(it.slot)));
        gate_source(item, &supply, Model::scope(it), i64::from(it.slot));
        for &(cap, n) in &supply {
            model.supplies.push([Model::scope(it), i64::from(it.slot), cap as i64, n]);
        }
        // #1688: held as the stack's split gives it (`stack_units`).
        for (cap, n) in stack_units(&supply, i64::from(it.qty)) {
            model.curves[cap][if it.place == Place::Pack { 3 } else { 4 }] += n;
        }
    }
    // borg-reborn-rs (#1655, `town_digger_one`): the kit leaves the active
    // swaps out (`borg_town_shadow::kit_of`, #1315), so a digger carried as
    // the weapon swap (`swap_digger_tunnel`) was no DIG supply and the plan
    // bought a Shovel that `digger_keep_best` dropped at once. The swap's
    // digging counts as carried; it is no supply row, so no disposition
    // sells or stores it.
    if let Some(kit) = kit.filter(|_| param(Param::town_digger_one) != 0) {
        let pack_end = crate::borg_item::inven_wield() as usize;
        for slot in (0..pack_end).filter(|&slot| crate::borg_junk::is_swap(st, slot as i32)) {
            let item = &st.items.items[slot];
            if item.iqty == 0 || kit.iter().any(|it| it.place == Place::Pack && usize::from(it.slot) == slot) { continue; }
            let dig: i64 = supplies(item, &ctx, (PACK, slot)).into_iter().filter(|&(cap, _)| cap == DIG).map(|(_, n)| n).sum();
            model.curves[DIG][3] += dig * i64::from(item.iqty);
        }
    }
    let pack_end = crate::borg_item::inven_wield() as usize;
    let quiver = crate::borg_item::quiver_start() as usize;
    let start = if kit.is_some() { pack_end } else { 0 };
    for (slot, item) in st.items.items.iter().enumerate().skip(start).filter(|(_, i)| i.iqty > 0) {
        let origin = if slot < pack_end { PACK } else { HOME + 1 };
        let supply = supplies(item, &ctx, (origin, slot));
        if kit.is_none() && slot < pack_end { gate_source(item, &supply, PACK, slot as i64); }
        for (cap, n) in stack_units(&supply, i64::from(item.iqty)) { model.curves[cap][3] += n; }
        for (cap, n) in supply {
            if kit.is_none() && (slot < pack_end || slot >= quiver) {
                model.supplies.push([PACK, slot as i64, cap as i64, n]);
            }
        }
    }
    use crate::headers::list_object_flags_h::OF_NO_FUEL;
    let fuel_free = engine::player_has(crate::headers::list_player_flags_h::PF_UNLIGHT)
        || light.iqty > 0 && engine::flag_has(&light.flags, OF_NO_FUEL as i32)
        || t(BI_LIGHT) > 0 && light.iqty == 0;
    if fuel_free {
        model.curves[LIGHT][1] = 0;
    }
    // borg-reborn-rs (#380, #400): a learned spell never zeroes a physical
    // item's value. Mana is finite and shared, a spell can fail or be
    // unusable (blind, confused, out of mana), and broad capability classes
    // conflate different effects (treasure sensing is not mapping, Detect
    // Monsters misses invisible races). Scrolls, devices and potions keep
    // their supply value next to the spells.
    let csw_weight = scale_percent(cfg(BORG_TOWN_W_RESTORE) * UNIT, param(Param::town_csw_reserve_percent));
    let food_floor = scale_percent(READY_FOOD * RATION_NUTRITION * UNIT, food_percent);
    let required_fuel = if fuel_free { 0 } else { light_goal };
    if csw_weight > 0 && t(BI_ISCONFUSED) == 0 {
        // An urgent Recall or a Recall that can be bought within its normal
        // budget comes before this optional purchase.
        let recall_due = crate::borg_town_utility::recall_urgent(st)
            || recall_on && t(BI_RECALL) < recall_reserve && stock.candidates.iter().any(|c| {
                c.qty > 0 && c.price > 0
                    && crate::borg_town_budget::is_recall_scroll(st, c.tval, c.sval)
            });
        // #1550 (owner, 2026-11-29: "yes add it too"): the base Phase Door reserve,
        // not the purse's extra copies, as the multi-cure gate (`phase_covered`).
        if csw_staples_covered(&model, required_fuel, food_floor, phase_base) && !recall_due {
            add_csw_reserve(&mut model, stock, st.item_val.sv_potion_cure_serious, csw_weight);
        }
    }
    // borg-reborn-rs (#1503, owner: "make it so that ALL objects increase in value,
    // also the ones you buy at the black market, and maybe weapons and armors too,
    // so that he might decide to buy something that is expensive"): every row's
    // weight rises with the purse (`scale_for_wealth`), so a ware of any kind, from
    // any shop, clears the pack slot and the weight it costs. Before the policy rows,
    // which hold percents, not weights.
    let ramp = |from: Param, percent: Param| wealth_ramp(gold_after_urgent, i64::from(param(from)), i64::from(param(percent)));
    scale_for_wealth(&mut model, [
        ramp(Param::town_wealth_healing_from, Param::town_wealth_healing_percent),
        ramp(Param::town_wealth_cures_from, Param::town_wealth_cures_percent),
        ramp(Param::town_wealth_escape_from, Param::town_wealth_escape_percent),
        ramp(Param::town_wealth_protection_from, Param::town_wealth_protection_percent),
        ramp(Param::town_wealth_speed_from, Param::town_wealth_speed_percent),
        ramp(Param::town_wealth_stats_from, Param::town_wealth_stats_percent),
        ramp(Param::town_wealth_upkeep_from, Param::town_wealth_upkeep_percent),
        ramp(Param::town_wealth_all_from, Param::town_wealth_all_percent),
    ]);
    // borg-reborn-rs (review of #1474, P1, P2): the tail percents this plan is
    // scored with, in a policy row appended last, after everything that reads
    // the row count (`count`) and the Cure Serious Wounds reserve (which is
    // pushed at a fixed index), so it changes no other row. The Cure Critical
    // Wounds tail waits for the Recall gate (`dear_rows_paid`). With every tail
    // off the row is absent, as before.
    let dear_now = dear_rows_paid(param(Param::town_prepared_dear_after_recall) > 0,
        gold_after_urgent, i64::from(crate::borg_store_buy::recall_purchase_floor()),
        t(BI_RECALL), i64::from(param(Param::town_recall_reserve)));
    let tails = [ccw_tail_percent(dear_now, param(Param::town_prepared_ccw_tail_percent), param(Param::town_prepared_tail_percent)),
        param(Param::town_prepared_tail_percent), param(Param::town_requirement_tail_percent)];
    // #1433 (review of #1478, P2): while the Cure Critical Wounds target is the
    // early one (a trip above the gate's own depth), only the copies the prepared
    // row protected before (when its gate is paid) stay a hard carry floor.
    let ccw_hard = if ccw_floor_early(st, &journey) {
        Some(if dear_now { i64::from(param(Param::town_prepared_ccw)).max(0) } else { 0 })
    } else { None };
    if tails.iter().any(|&p| p > 0) || ccw_hard.is_some() {
        set_row(&mut model, [TAIL_POLICY as i64, i64::from(tails[0]), ccw_hard.map_or(UNIT, |h| UNIT + 1 + h) + INVISIBLE_UNTAILED,
            i64::from(tails[1]), i64::from(tails[2])]);
    }
    // borg-reborn-rs (#1504): the multi-cure bonus, worth nothing until the dear
    // rows are paid, so Recall, the staples and Cure Critical Wounds come first.
    // The weight is in the model, so a recorded plan replays as scored.
    // borg-reborn-rs (#1503): the gear weight's rise with the purse, in the model.
    let gear = wealth_ramp(gold_after_urgent, i64::from(param(Param::town_wealth_gear_from)), i64::from(param(Param::town_wealth_gear_percent)));
    // The Phase Door part of the gate is the base reserve, read in `finish_policy_rows`
    // (#1550), not the purse's wealth-adjusted `phase_reserve`.
    let multicure = multicure_on().then(|| (
        scale_percent(cfg(BORG_TOWN_W_TRIP) * exposure.max(UNIT), param(Param::town_multicure_percent)),
        dear_now && light_food_covered(&model, required_fuel, food_floor)));
    finish_policy_rows(&mut model, gear, applied, multicure);
    if marking {
        for (i, name) in crate::borg_prepared::CONSUMABLE_REQUIREMENTS.iter().enumerate() {
            let missing = gate.iter().filter(|&&(n, _)| n == *name).map(|&(_, m)| i64::from(m)).max().unwrap_or(0);
            let weight = if missing > 0 { cfg(BORG_TOWN_W_TRIP) * exposure.max(UNIT) } else { 0 };
            set_row(&mut model, [(GATE + i) as i64, weight, if missing > 0 { -missing * UNIT } else { UNIT }, 0, 0]);
        }
        set_row(&mut model, [ACTION as i64, 0, UNIT, 0, 0]);
        set_row(&mut model, [OFFER as i64, 0, UNIT, 0, 0]);
        model.supplies.extend(gate_rows);
    }
    // #1688: the device stack marker's row (weight 0), only when a marker was written.
    if model.supplies.iter().any(|r| r[2] == DEVICE_STACK as i64) {
        set_row(&mut model, [DEVICE_STACK as i64, 0, UNIT, 0, 0]);
    }
    debug_assert!(model.valid());
    model
}

/// borg-reborn-rs (#1556): whether a stack counts toward one of the depth gate's
/// missing consumables (`borg_prepared::consumable_shortfalls`), by what the gate
/// counts: Word of Recall (`BI_RECALL`: a Recall supply), food (`BI_FOOD`: a food
/// supply), fuel (`BI_AFUEL`: a light supply that is not the worn light), teleports
/// (`teleport_uses`: a teleport supply), and the cure counts (`BI_ACLW`, `BI_ACSW`,
/// `BI_ACCW`: the potions themselves).
fn gate_counts(st: &BorgState, item: &borg_item, supply: &[(usize, i64)], gate: &[(&'static str, i32)]) -> Vec<usize> {
    if gate.is_empty() || item.iqty == 0 { return Vec::new(); }
    let has = |cap: usize| supply.iter().any(|&(id, n)| id == cap && n > 0);
    let potion = |svals: &[i32]| u32::from(item.tval) == TV_POTION && svals.contains(&i32::from(item.sval));
    let iv = &st.item_val;
    crate::borg_prepared::CONSUMABLE_REQUIREMENTS.iter().enumerate().filter(|&(_, name)| {
        gate.iter().any(|&(n, _)| n == *name) && match *name {
            "recall" => has(RECALL),
            "food" => has(FOOD),
            "fuel" => has(LIGHT),
            "teleports" => has(TELEPORT),
            "prepared_cure_min" => potion(&[iv.sv_potion_cure_light, iv.sv_potion_cure_serious, iv.sv_potion_cure_critical]),
            "cure_serious_or_critical" => potion(&[iv.sv_potion_cure_serious, iv.sv_potion_cure_critical]),
            "cure_critical" => potion(&[iv.sv_potion_cure_critical]),
            _ => false,
        }
    }).map(|(i, _)| i).collect()
}

/// borg-reborn-rs (#1556, review of 7c8caf28, P2): whether a stack can act now
/// (`ACTION`). A device is ready by the runtime's own signals
/// (`borg_item_use::device_ready_now`, re-review of 6870cb44, P2: a rod stack with
/// one rod ready is ready); a ready rod is `ROD_READY`, a ready staff or wand acts
/// now, a device that is not ready is `IDLE`; anything else (a potion, a scroll,
/// food) acts now.
fn action_code(st: &BorgState, item: &borg_item) -> i64 {
    let tval = u32::from(item.tval);
    if !matches!(tval, TV_ROD | TV_STAFF | TV_WAND) { return ACTS_NOW; }
    if !crate::borg_item_use::device_ready_now(st, item) { return IDLE; }
    if tval == TV_ROD { ROD_READY } else { ACTS_NOW }
}

/// borg-reborn-rs (#1503, #1504): the last rows of the model, in the order that matters
/// (review of 510b124c, P2): the wealth policy row first, so the Cure Critical Wounds
/// target the multi-cure gate reads (`ccw_covered`, through `hard_target`) is the base
/// target without the purse's extras, then the multi-cure row. `multicure` is the unit
/// value of an extra affliction and whether the Recall gate, the light and the food are
/// covered; the Phase Door reserve is read here, on its base target (`phase_covered`,
/// #1550), as Cure Critical Wounds is.
///
/// The bonus is earned on the pack plus the Home (`Model::gain`): a device stored at the
/// Home covers it, so a duplicate earns nothing, and the columns stay separate so a
/// withdrawal is neither a gain nor applied twice. It waits for the staples and the
/// Cure Critical Wounds target (review of 0498d529, P2); what is already owned keeps its
/// value below that gate (`multicure_row`).
fn finish_policy_rows(model: &mut Model, gear: i64, applied: [i64; 3], multicure: Option<(i64, bool)>) {
    if gear > 0 || applied.iter().any(|&u| u > 0) {
        set_row(model, [WEALTH_POLICY as i64, gear, UNIT + applied[0], applied[1], applied[2]]);
    }
    if let Some((unit, gated)) = multicure {
        let covered = gated && ccw_covered(model) && phase_covered(model);
        let (weight, demand) = multicure_row(unit, covered, model.curves[MULTI_CURE][3] + model.curves[MULTI_CURE][4]);
        model.curves[MULTI_CURE][1] = weight;
        model.curves[MULTI_CURE][2] = demand;
    }
}

/// borg-reborn-rs (#1503, owner: "it annoys seeing borgs sitting on 100k dollars
/// and not covering their needs"; a draft he asked to refine): with a purse to
/// spare the budget never binds, so a higher weight changes nothing once a
/// requirement row is met; what a rich Borg lacks is a longer list of copies it
/// wants. So the count rises with the purse, not the weight: the copies of Cure
/// Critical Wounds (healing), the Phase Door reserve (escape) and each prepared
/// remedy (protection: poison, confusion, fear), up to `copies` more, by
/// `wealth_copies`.
fn wealth_extra(gold: i64, from: Param, copies: Param) -> i32 {
    wealth_copies(gold, i64::from(param(from)), i64::from(param(copies)))
}

/// The extra copies a purse of `gold` earns: 0 up to `from`, then `copies` times
/// x*x / (1 + x*x), x the gold past `from` in units of `from`, rounded: half of
/// them at twice `from`, nine tenths at four times, never more than `copies`.
fn wealth_copies(gold: i64, from: i64, copies: i64) -> i32 {
    i32::try_from(wealth_ramp(gold, from, copies)).unwrap_or(0)
}

/// `max` times the ramp x^k / (1 + x^k), rounded, with `k` = `town_wealth_curve_power`
/// (2 shipped), 0 up to `from` or with either 0.
pub(crate) fn wealth_ramp(gold: i64, from: i64, max: i64) -> i64 {
    wealth_ramp_k(gold, from, max, param(Param::town_wealth_curve_power))
}

/// The ramp for a given steepness `k` (1..=4): x is the gold past `from` over
/// `from`, and the curve is `max` times x^k / (1 + x^k). Half of `max` at twice
/// `from` whatever `k` (x = 1); `k` only sets how sharply it turns there. k = 1 rises
/// at once and saturates slowly, k = 2 (shipped) starts gently and saturates
/// quickly, k = 4 is flat, then steep around twice `from`, then flat again. The
/// table is in docs/CALIBRATION.md.
pub(crate) fn wealth_ramp_k(gold: i64, from: i64, max: i64, k: i32) -> i64 {
    if from <= 0 || max <= 0 || gold <= from { return 0; }
    // x in thousandths, bounded at a thousand times the threshold: beyond it the share
    // is within a thousandth of the maximum for any k, and x^4 stays far inside i128
    // (a 1 gold threshold and a purse of 200,000,001 overflowed it, review of f5969fed).
    let x = ((i128::from(gold) - i128::from(from)) * 1000 / i128::from(from)).min(1_000_000);
    let k = k.clamp(1, 4);
    let mut xk = 1000_i128;
    for _ in 0..k { xk = xk * x / 1000; }
    let ramp = xk * 1000 / (xk + 1000);
    ((i128::from(max) * ramp + 500) / 1000) as i64
}

/// The need categories whose weights rise with the purse, each on its own ramp
/// (`scale_for_wealth`); the last takes every other row.
const WEALTH_CATEGORIES: usize = 8;

/// borg-reborn-rs (#1503): a capability row's wealth category, in the order they
/// start to matter: 0 healing (restore life levels included), 1 affliction cures
/// (poison, confusion, blindness, fear, cuts, stun, Remove Curse and the prepared
/// remedy rows), 2 escape (Recall and the teleports included), 3 protection (the
/// resists and the combat buff), 4 speed, 5 the stat potions, 6 upkeep (enchantment,
/// identification, recharging, gain experience, the restore-stat reserve, books,
/// banishment, destruction), 7 every other row (light, food, detection, and so on;
/// the Black Market's wares are in whichever their effect puts them). None for a
/// knee row (`STAPLES`, `HEAL_KINDS`: their weight encodes a decay) and the policy
/// rows.
fn wealth_category(id: usize) -> Option<usize> {
    if id >= TAIL_POLICY || STAPLES.iter().any(|&(_, row)| row == id) || HEAL_KINDS.contains(&id) { return None; }
    Some(match id {
        HEAL | HEAL_RESERVE | WOUNDS | PREP_CCW | FIRST_CURE | CSW_RESERVE | EXPERIENCE | RESTORE_LIFE_RESERVE => 0,
        // Not the poison remedy rows (`PREP_POISON`, `PREP_NEUTRALIZE`): the owner asked
        // for fewer poison cures once covered (#1503), and with the purse's weight on
        // them a 100,000 gold purse paid 17.7 percent of the trip weight for a fourth
        // Neutralize Poison, up from 4.8 (review of f5969fed). They have no wealth
        // category until a paired Zoo run shows rich Borgs do not bring cures home unused.
        PREP_POISON | PREP_NEUTRALIZE => return None,
        POISON | CONFUSION | BLIND | FEAR | CUT | STUN | CURSE | PREP_CURSE | PREP_CONFUSION | PREP_FEAR => 1,
        PHASE | PHASE_RESERVE | RECALL | RECALL_RESERVE | TELEPORT | LEVEL | OTHER | DEV_ESCAPE => 2,
        FIRE | COLD | RESPOIS | ACID | ELEC | BUFF => 3,
        SPEED => 4,
        i if (STATS..STATS + 5).contains(&i) => 5,
        ENCHANT | IDENTIFY | RECHARGE | RECHARGE_TARGET | GAIN_EXPERIENCE | RESTORE_STAT_RESERVE | BANISH | DESTROY => 6,
        i if (BOOKS..BOOKS + 9).contains(&i) => 6,
        _ => 7,
    })
}

/// borg-reborn-rs (#1503): raise the weight of every capability row by its
/// category's percent (`wealth_category`). A rich Borg's budget never binds, so a
/// higher weight matters against the pack slot and the weight a ware costs, which
/// is what keeps an expensive ware out.
fn scale_for_wealth(model: &mut Model, percents: [i64; WEALTH_CATEGORIES]) {
    for id in 0..model.curves.len().min(TAIL_POLICY) {
        let Some(category) = wealth_category(id) else { continue };
        let percent = percents[category];
        if percent > 0 && model.curves[id][1] > 0 {
            model.curves[id][1] = model.curves[id][1].saturating_mul(100 + percent) / 100;
        }
    }
}

/// Put `row` at its own index: pad a model that stops short of it with the
/// default rows, or overwrite the default row a longer model already holds (one
/// with the multi-cure row has every row up to it).
fn set_row(model: &mut Model, row: [i64; 5]) {
    let at = row[0] as usize;
    while model.curves.len() < at { model.curves.push([model.curves.len() as i64, 0, UNIT, 0, 0]); }
    if model.curves.len() == at { model.curves.push(row); } else { model.curves[at] = row; }
}

/// borg-reborn-rs (#1504): the multi-cure row's weight and demand. `unit` is one
/// extra affliction's value (`town_multicure_percent` of the trip weight). Once the
/// dear rows are paid the row wants `MULTICURE_TARGET` extras. Before, it wants
/// none more, but what is carried (the pack or the Home, in units) stays worth
/// its full value and is a requirement the disposals keep: buying a device spends
/// the purse below the gate, and a bonus that vanished then would make the Borg
/// sell or drop what it had just bought. A further device adds nothing there.
fn multicure_row(unit: i64, dear: bool, carried: i64) -> (i64, i64) {
    let target = if dear { MULTICURE_TARGET * UNIT } else { carried.clamp(0, MULTICURE_TARGET * UNIT) };
    if target <= 0 { return (0, -MULTICURE_TARGET * UNIT); }
    (unit.saturating_mul(target) / UNIT, -target)
}

/// borg-reborn-rs (#1504): the wares the core uses on an affliction, so a bonus
/// never pays for one it would not use: a Rod or Staff of Curing and of Healing
/// (`borg_recover`, `borg_caution`, `borg_poison`), the Mushrooms of Fast Recovery
/// and Clear Mind (`borg_eat` there). A Staff of Cure Light Wounds and the Mushroom
/// of Second Sight have no use code, so they are not counted.
fn multicure_kind(st: &BorgState, tval: u32, sval: i32) -> bool {
    let v = &st.item_val;
    match tval {
        TV_ROD => sval == v.sv_rod_curing || sval == v.sv_rod_healing,
        TV_STAFF => sval == v.sv_staff_curing || sval == v.sv_staff_healing,
        TV_MUSHROOM => sval == v.sv_mush_fast_recovery || sval == v.sv_mush_cure_mind,
        _ => false,
    }
}

/// borg-reborn-rs (#1503, owner, 2026-11-29: the Phase Door, Word of Recall and
/// Detect Invisible curves must stop "even if they have 100k au"): the most copies
/// of a kind the planner will carry, or None. The curves are diminishing and never
/// reach nothing, and gold left unspent is worth nothing (`borg_town_w_gold` 0), so a
/// rich Borg bought until the pack or the weight stopped it. A reserve is never cut:
/// the cap is at least the kind's own reserve or prepared copies.
fn purchase_cap(st: &BorgState, tval: u32, sval: i32) -> Option<i32> {
    if tval != TV_SCROLL { return None; }
    let v = &st.item_val;
    let (cap, floor) = if sval == v.sv_scroll_phase_door {
        (param(Param::town_phase_max), param(Param::town_phase_reserve).max(crate::borg_kit::start_phase_reserve())
            + if param(Param::town_phase_reserve) > 0 {
                wealth_extra(i64::from(st.borg.tr(BI_GOLD)), Param::town_wealth_escape_from, Param::town_wealth_escape_copies)
            } else { 0 })
    } else if sval == v.sv_scroll_word_of_recall {
        (param(Param::town_recall_max), param(Param::town_recall_reserve))
    } else if sval == v.sv_scroll_detect_invis {
        (param(Param::town_invisible_max), param(Param::town_prepared_invisible))
    } else if sval == v.sv_scroll_teleport || sval == v.sv_scroll_teleport_level {
        // borg-reborn-rs (#1503, owner: teleports are escapes too): each of the two
        // escape scrolls (Teleportation, Teleport Level) up to the cap, never fewer
        // than the escape reserve the Borg keeps (`caution_reserve_escape_count`).
        (param(Param::town_teleport_max), param(Param::caution_reserve_escape_count))
    } else { return None };
    cap_with_floor(cap, floor)
}

/// The cap, at least the reserve under it; None while it is off (0).
fn cap_with_floor(cap: i32, floor: i32) -> Option<i32> { (cap > 0).then(|| cap.max(floor)) }

/// The copies of a ware a shop may still sell under `cap`, the pack holding `carried`.
fn room_under_cap(cap: Option<i32>, carried: i32, qty: i32) -> i32 {
    cap.map_or(qty, |cap| qty.min((cap - carried).max(0)))
}

/// The model's `available` column from the candidates: what the live solver is
/// given and what a replay reads back, so the two see the same stock.
fn available_rows(candidates: &[crate::borg_town_stock::Candidate]) -> Vec<[i64; 3]> {
    candidates.iter().map(|c| [i64::from(c.shop), i64::from(c.slot), i64::from(c.qty)]).collect()
}

/// borg-reborn-rs (#1511, review of 2ebe873d, P1): put the purchase caps on the
/// candidates themselves, before the live solver and the model are built from them,
/// so the live shopping and a replay of its record choose from the same stock. A
/// shop's ware only; the Home's copies (shop 7) are the Borg's own.
pub(crate) fn cap_stock(st: &BorgState, stock: &mut Stock) {
    cap_candidates(&mut stock.candidates, |c| purchase_cap(st, u32::from(c.tval), i32::from(c.sval)));
}

/// `cap_stock` with the cap of a ware given (`purchase_cap`), for the tests. Several
/// shops selling one kind each leave the same room, so the first takes it: a later
/// shop's copies of the kind are offered only what the earlier ones left.
fn cap_candidates(candidates: &mut [crate::borg_town_stock::Candidate], cap_of: impl Fn(&crate::borg_town_stock::Candidate) -> Option<i32>) {
    let mut taken: BTreeMap<(u8, u8), i32> = BTreeMap::new();
    for c in candidates.iter_mut() {
        if usize::from(c.shop) == crate::borg_store::BORG_HOME { continue; }
        let Some(cap) = cap_of(c) else { continue };
        let used = taken.entry((c.tval, c.sval)).or_insert(0);
        c.qty = room_under_cap(Some(cap), c.stack_count + *used, c.qty);
        *used += c.qty;
    }
}

/// borg-reborn-rs (#1574, owner, 2026-11-29: "as long as you have the money, you just
/// buy all CCW and forget about CLW, CSW, Cure poison potions unless you cannot cover
/// your needs"): the healing tiers of a visit. Cure Critical Wounds (object.txt: heal
/// 60, cures blindness, cuts, poison, stun, amnesia and confusion) covers what Cure
/// Serious Wounds (heal 40, blindness, cuts, confusion), Cure Light Wounds (heal 20,
/// blindness, cuts and confusion reduced) and Neutralize Poison do.
///
/// Both tiers read the gold left (owner, 2026-11-30: "what is left"): the purse after
/// the urgent needs and the gold reserve (`Budget::gold`), less what the basics still
/// cost after the urgent purchases (`basics_cost`). The reserve is the prepared Cure
/// Critical Wounds row's target in copies (`town_prepared_ccw` and the purse's extra
/// copies; at least one). A lesser kind gives way entirely only when the better
/// potions, carried or acquirable this visit under the solver's own limits (the gold
/// left, the Black Market budget, the weight and the pack slots past the departure
/// room, a Home move: `acquirable`), cover the reserve; the carried lesser stacks that
/// must go for them to fit are named (`discard`), and only their room is counted.
/// Otherwise the lesser kinds keep the copies any feasible plan fills the reserve with.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct CureTier {
    /// The potion svals whose offers are limited to `allow`.
    pub(crate) capped: Vec<i32>,
    /// (candidate index, copies) of the capped kinds' offers the visit may take; an
    /// offer of a capped kind not listed gets none.
    pub(crate) allow: Vec<(usize, i32)>,
    /// The pack slots of the carried lesser stacks that go so the replacement fits.
    pub(crate) discard: Vec<u8>,
}

impl CureTier {
    pub(crate) fn any(&self) -> bool { !self.capped.is_empty() }

    /// The copies the candidate `i` (of a potion of `sval`) may give, or None when its
    /// kind is not capped.
    pub(crate) fn allowed(&self, i: usize, tval: u32, sval: i32) -> Option<i32> {
        (tval == TV_POTION && self.capped.contains(&sval))
            .then(|| self.allow.iter().filter(|&&(j, _)| j == i).map(|&(_, n)| n).sum())
    }
}

/// A carried stack of a lesser kind.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
struct LesserStack { slot: u8, sval: i32, weight: i64 }

/// The facts the tier is decided from.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
struct TierFacts {
    /// The gold left.
    left: i64,
    /// What the Black Market may take of it.
    market: i64,
    /// The weight left past the departure room (tenth-pounds).
    weight: i64,
    /// The pack slots free past the departure room (negative: short of it).
    slots: i32,
    /// The carried lesser stacks, the least worth first: CLW, Neutralize Poison, CSW.
    lesser: Vec<LesserStack>,
    /// The Home moves left; each Home stack withdrawn takes one.
    home_moves: i32,
    /// The reserve, in potions.
    target: i32,
    carried_ccw: i32,
    carried_csw: i32,
}

/// The potion svals the tier reads.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
struct TierKinds { ccw: i32, csw: i32, clw: i32, neutralize: i32 }

/// The tier of a visit with `budget` to spend; off (both thresholds 0) it is empty.
/// `unlimited_weight`: the weight does not bind (overloaded shopping, and the
/// exploration restock, which buys past the allowance). A Home candidate stands for its
/// whole stack (the planner's own Home candidates carry 1 for "available").
pub(crate) fn cure_tier(st: &BorgState, stock: &Stock, budget: &crate::borg_town_budget::Budget,
                        trip: &crate::borg_town_usefulness::Trip, unlimited_weight: bool) -> CureTier {
    let ccw_from = i64::from(param(Param::town_ccw_only_gold));
    let clw_from = i64::from(param(Param::town_no_clw_gold));
    if ccw_from <= 0 && clw_from <= 0 { return CureTier::default(); }
    let v = &st.item_val;
    let urgent: Vec<&crate::borg_town_stock::Candidate> = budget.urgent.iter()
        .filter_map(|purchase| stock.candidates.get(purchase.candidate)).collect();
    let left = budget.gold - basics_cost(st, stock, trip, &urgent);
    let market = crate::borg_town_budget::black_market_budget(left, budget.black_market_reserve,
        budget.black_market_percentage, i64::from(st.cfg(BORG_TOWN_PLAN + 9)));
    let model = resupply_model(st, &Stock::default());
    let target = model.curves.get(PREP_CCW).map_or(0, |r| (-r[2]).max(0) / UNIT);
    let pack = &st.items.items[..crate::borg_item::inven_wield() as usize];
    let carried = |sval: i32| pack.iter()
        .filter(|it| it.iqty > 0 && it.aware && u32::from(it.tval) == TV_POTION && i32::from(it.sval) == sval)
        .map(|it| i32::from(it.iqty)).sum::<i32>();
    let order = [v.sv_potion_cure_light, v.sv_potion_cure_poison, v.sv_potion_cure_serious];
    let mut lesser: Vec<LesserStack> = pack.iter().enumerate()
        .filter(|(_, it)| it.iqty > 0 && it.aware && u32::from(it.tval) == TV_POTION && order.contains(&i32::from(it.sval)))
        .map(|(slot, it)| LesserStack { slot: slot as u8, sval: i32::from(it.sval), weight: i64::from(it.weight) * i64::from(it.iqty) })
        .collect();
    lesser.sort_by_key(|s| (order.iter().position(|&o| o == s.sval), s.slot));
    let room = crate::borg_town_utility::departure_room();
    let facts = TierFacts {
        left, market,
        weight: if unlimited_weight { i64::MAX } else { budget.weight - room.weight },
        slots: budget.pack_slots - room.slots,
        lesser,
        home_moves: if crate::borg_town_home_budget::moves_left(st) { crate::borg_town_home_budget::moves_remaining(st).max(0) } else { 0 },
        target: i32::try_from(target).unwrap_or(i32::MAX).max(1),
        carried_ccw: carried(v.sv_potion_cure_critical),
        carried_csw: carried(v.sv_potion_cure_serious),
    };
    let mut whole = stock.clone();
    for c in whole.candidates.iter_mut().filter(|c| usize::from(c.shop) == crate::borg_store::BORG_HOME && c.qty > 0) {
        c.qty = i32::from(st.store.shops[crate::borg_store::BORG_HOME].ware[usize::from(c.slot)].iqty);
    }
    let kinds = TierKinds { ccw: v.sv_potion_cure_critical, csw: v.sv_potion_cure_serious,
        clw: v.sv_potion_cure_light, neutralize: v.sv_potion_cure_poison };
    cure_tier_of(&whole, &facts, ccw_from, clw_from, kinds)
}

/// `cure_tier` with its facts given, for the tests.
fn cure_tier_of(stock: &Stock, f: &TierFacts, ccw_from: i64, clw_from: i64, k: TierKinds) -> CureTier {
    let ccw_tier = ccw_from > 0 && f.left >= ccw_from;
    if !ccw_tier && !(clw_from > 0 && f.left >= clw_from) { return CureTier::default(); }
    let n = f.target.max(1);
    let base = Pools { gold: f.left, market: f.market, weight: f.weight, slots: f.slots, home: f.home_moves };
    // The better kinds, and the lesser stacks that may go for them.
    let better: &[i32] = if ccw_tier { &[k.ccw] } else { &[k.ccw, k.csw] };
    let carried_better = f.carried_ccw + if ccw_tier { 0 } else { f.carried_csw };
    let eligible: Vec<LesserStack> = f.lesser.iter().copied()
        .filter(|s| ccw_tier || s.sval == k.clw).collect();
    // The fewest stacks whose going lets the better kinds cover the reserve and leaves
    // the room the purchase needs; among as many, the least worth first (review of
    // 24a9dbdc, P2, 1: any set, not only a prefix of the order). Every set of k stacks
    // frees k slots, and the k heaviest the most weight, so they show whether k can
    // do; then each stack, the least worth first, is kept in the set when the set can
    // still be completed with the heaviest of the rest (review of badd525b, P3: no
    // enumeration of the subsets, no cutoff).
    let fits = |freed: &[LesserStack]| {
        let mut pools = Pools { slots: base.slots + freed.len() as i32,
            weight: base.weight.saturating_add(freed.iter().map(|s| s.weight).sum()), ..base };
        let got: i32 = better.iter().map(|&sval| {
            acquirable(stock, sval, (n - carried_better).max(0), &mut pools).copies
        }).sum::<i32>();
        // `acquirable` keeps every slot it opens within the pools.
        carried_better + got >= n && pools.slots >= 0
    };
    let heaviest = |from: &[LesserStack], count: usize| {
        let mut by_weight = from.to_vec();
        by_weight.sort_by_key(|s| std::cmp::Reverse(s.weight));
        by_weight.truncate(count);
        by_weight
    };
    if let Some(size) = (0..=eligible.len()).find(|&k| fits(&heaviest(&eligible, k))) {
        let mut chosen: Vec<LesserStack> = Vec::new();
        for (i, &s) in eligible.iter().enumerate() {
            if chosen.len() == size { break; }
            let mut trial = chosen.clone();
            trial.push(s);
            let rest = heaviest(&eligible[i + 1..], size - trial.len());
            if trial.len() + rest.len() == size && fits(&[trial.clone(), rest].concat()) { chosen = trial; }
        }
        let capped = if ccw_tier { vec![k.csw, k.clw, k.neutralize] } else { vec![k.clw] };
        return CureTier { capped, allow: Vec::new(), discard: chosen.iter().map(|s| s.slot).collect() };
    }
    // Not covered: nothing carried goes. The lesser kinds keep the copies of every
    // feasible plan on today's room (review of 48e12f72, P2, 3: two CSW can fill the
    // reserve in the slot one CCW would take): CCW, then CSW, then CLW; CSW, then CLW;
    // CLW alone.
    let capped = if ccw_tier { vec![k.csw, k.clw] } else { vec![k.clw] };
    let plans: [&[i32]; 3] = [&[k.ccw, k.csw, k.clw], &[k.csw, k.clw], &[k.clw]];
    let mut best: Option<(i32, usize, Vec<(usize, i32)>)> = None;
    for (p, plan) in plans.iter().enumerate() {
        let mut pools = base;
        let mut have = f.carried_ccw + f.carried_csw;
        let mut allow = Vec::new();
        for &sval in plan.iter() {
            let got = acquirable(stock, sval, (n - have).max(0), &mut pools);
            have += got.copies;
            if sval != k.ccw { allow.extend(got.picks); }
        }
        // The first plan that fills the most: CCW first when it does as well.
        if best.as_ref().is_none_or(|(most, _, _)| have.min(n) > *most) { best = Some((have.min(n), p, allow)); }
    }
    let Some((_, plan, allow)) = best else { return CureTier::default() };
    // Review of 24a9dbdc (P2, 3): a plan without CCW (or CSW) fills more in the room
    // left, so none is taken (a Home withdrawal would run first and fill that room).
    // Review of badd525b (P2): every cure kind the winning plan skips is capped too.
    let mut capped = capped;
    for &kind in &[k.ccw, k.csw, k.clw] {
        if !plans[plan].contains(&kind) && !capped.contains(&kind) { capped.push(kind); }
    }
    let allow = allow.into_iter().filter(|(i, _)| stock.candidates.get(*i)
        .is_some_and(|c| capped.contains(&i32::from(c.sval)))).collect();
    CureTier { capped, allow, discard: Vec::new() }
}

/// What the visit can still spend on the better potions.
#[derive(Clone, Copy, Debug)]
struct Pools { gold: i64, market: i64, weight: i64, slots: i32, home: i32 }

/// The copies `acquirable` found, and the offers they come from.
#[derive(Debug, Default)]
struct Acquired { copies: i32, picks: Vec<(usize, i32)> }

/// The copies of a potion of `sval`, at most `want`, the visit can acquire from the
/// pools, cheapest first (the Home's are free, one Home move per stack); the pools
/// pay for them. A copy that does not stack into a carried one opens a slot, once.
fn acquirable(stock: &Stock, sval: i32, want: i32, pools: &mut Pools) -> Acquired {
    let mut offers: Vec<(usize, &crate::borg_town_stock::Candidate)> = stock.candidates.iter().enumerate()
        .filter(|(_, c)| u32::from(c.tval) == TV_POTION && i32::from(c.sval) == sval && c.qty > 0)
        .collect();
    offers.sort_by_key(|(_, c)| (c.price, c.shop, c.slot));
    let mut got = Acquired::default();
    // #1621 (A4·23): a slot is opened once per stack class (`Candidate::class`:
    // the wares that stack together, and a Home stack of its own, whose note
    // keeps it from stacking with another), not once per kind: two Home stacks
    // of one kind marked differently take two pack slots.
    let mut opened: Vec<u16> = Vec::new();
    for (i, c) in offers {
        if got.copies >= want { break; }
        let home = usize::from(c.shop) == crate::borg_store::BORG_HOME;
        if home && pools.home <= 0 { continue; }
        let opens = if opened.contains(&c.class) { 0 } else { c.slots_cost.max(0) };
        if opens > pools.slots { continue; }
        let price = if home { 0 } else { i64::from(c.price.max(0)) };
        let by = |pool: i64, each: i64| if each <= 0 { i64::from(i32::MAX) } else { (pool / each).max(0) };
        let mut n = i64::from(c.qty.min(want - got.copies)).min(by(pools.weight, i64::from(c.weight)));
        n = n.min(by(pools.gold, price));
        if c.is_black_market() { n = n.min(by(pools.market, price)); }
        if n <= 0 { continue; }
        pools.gold -= n * price;
        if c.is_black_market() { pools.market -= n * price; }
        pools.weight = pools.weight.saturating_sub(n * i64::from(c.weight));
        pools.slots -= opens;
        if opens > 0 { opened.push(c.class); }
        if home { pools.home -= 1; }
        got.copies += n as i32;
        got.picks.push((i, n as i32));
    }
    got
}

/// borg-reborn-rs (#1574; reviews of df3b50ff and 30a5f200): what the basics still
/// lacking cost at the cheapest shop, after the urgent purchases (`urgent`, already paid
/// from `Budget::gold`): the Phase Door and Recall reserves, the trip's food
/// (`borg_town_food_trip` rations against `BI_FOOD`), and the light's fuel to the light
/// goal (`fuel_goal`): torches for a lit torch, Flasks of Oil for a lantern.
fn basics_cost(st: &BorgState, stock: &Stock, trip: &crate::borg_town_usefulness::Trip,
               urgent: &[&crate::borg_town_stock::Candidate]) -> i64 {
    let v = &st.item_val;
    let bought = |tval: u32, sval: i32| urgent.iter()
        .filter(|c| u32::from(c.tval) == tval && i32::from(c.sval) == sval).count() as i32;
    let ware_fuel = |c: &crate::borg_town_stock::Candidate|
        i64::from(st.store.shops[usize::from(c.shop)].ware[usize::from(c.slot)].timeout.max(0));
    let phase_reserve = param(Param::town_phase_reserve).max(crate::borg_kit::start_phase_reserve());
    let food = (trip.food_trip - st.borg.tr(BI_FOOD) - bought(TV_FOOD, v.sv_food_ration)).max(0);
    let goal = crate::borg_light::fuel_goal(st, Journey::of(st));
    let urgent_torch: i64 = urgent.iter().filter(|c| u32::from(c.tval) == TV_LIGHT && i32::from(c.sval) == v.sv_light_torch)
        .map(|c| ware_fuel(c)).sum();
    let fuel = if let Some(turns) = crate::borg_light::torch_fuel_turns(st) {
        let short = (goal - i64::from(turns) - urgent_torch).max(0);
        cheapest(stock, TV_LIGHT, v.sv_light_torch, |c| {
            let each = ware_fuel(c);
            (each > 0).then(|| (short + each - 1) / each * i64::from(c.price))
        })
    } else if let Some(turns) = crate::borg_light::lantern_fuel_turns(st) {
        let each = i64::from(crate::borg_light::FLASK_TURNS);
        let flasks = ((goal - i64::from(turns) + each - 1) / each).max(0) - i64::from(bought(TV_FLASK, v.sv_flask_oil));
        cheapest(stock, TV_FLASK, v.sv_flask_oil, |c| Some(flasks.max(0) * i64::from(c.price)))
    } else { 0 };
    let reserve = |sval: i32, copies: i32| staple_shortfall_cost(stock, TV_SCROLL, sval, copies - bought(TV_SCROLL, sval));
    reserve(v.sv_scroll_phase_door, phase_reserve)
        + reserve(v.sv_scroll_word_of_recall, param(Param::town_recall_reserve))
        + cheapest(stock, TV_FOOD, v.sv_food_ration, |c| Some(i64::from(food) * i64::from(c.price)))
        + fuel
}

/// The least of `cost` over the shops offering the kind (not the Home); 0 when none.
fn cheapest(stock: &Stock, tval: u32, sval: i32, cost: impl Fn(&crate::borg_town_stock::Candidate) -> Option<i64>) -> i64 {
    stock.candidates.iter()
        .filter(|c| usize::from(c.shop) != crate::borg_store::BORG_HOME
            && u32::from(c.tval) == tval && i32::from(c.sval) == sval && c.qty > 0)
        .filter_map(cost).min().unwrap_or(0)
}

/// What the copies a reserve still lacks cost at the cheapest shop offering the kind
/// (the pack's copies are the candidate's `stack_count`); 0 when none is offered.
fn staple_shortfall_cost(stock: &Stock, tval: u32, sval: i32, reserve: i32) -> i64 {
    cheapest(stock, tval, sval, |c| Some(i64::from((reserve - c.stack_count).max(0)) * i64::from(c.price)))
}

/// #1574: the capped kinds' offers keep only the copies `allow` gives them, at a shop
/// or the Home (a Home candidate's 1 stays 1 while any copy is allowed: the copies are
/// the Home stack's `home_room` carry, `tier_kit`); the urgent purchases (`urgent`,
/// candidate indices) stay, as a need the character has now.
pub(crate) fn tier_stock(stock: &mut Stock, tier: &CureTier, urgent: &[usize]) {
    for (i, c) in stock.candidates.iter_mut().enumerate() {
        if urgent.contains(&i) { continue; }
        if let Some(allowed) = tier.allowed(i, u32::from(c.tval), i32::from(c.sval)) { c.qty = c.qty.min(allowed); }
    }
}

/// #1574 (review of 48e12f72, P2, 1 and 2): the kit side of the tier. The carried
/// stacks the tier names go (`home_unwanted`, sold or dropped), and a Home stack of a
/// capped kind carries no more than its allowance (`home_room`'s carry, which the
/// withdrawal reads), so a Home move takes only the copies the tier left open.
pub(crate) fn tier_kit(st: &BorgState, stock: &Stock, tier: &CureTier, kit: &mut [KitItem]) {
    for k in kit.iter_mut() {
        match k.place {
            Place::Pack => {
                let it = &st.items.items[usize::from(k.slot)];
                if tier.discard.contains(&k.slot) && it.kind == k.kind && it.aware && !k.unknown_flavour {
                    k.home_unwanted = true;
                }
            }
            Place::Home => {
                let Some(i) = stock.candidates.iter().position(|c| usize::from(c.shop) == crate::borg_store::BORG_HOME && c.slot == k.slot) else { continue };
                let c = &stock.candidates[i];
                if let (Some(allowed), Some(room)) = (tier.allowed(i, u32::from(c.tval), i32::from(c.sval)), k.home_room.as_mut()) {
                    room[0] = room[0].min(allowed);
                }
            }
        }
    }
}

/// borg-reborn-rs (#1504, review of 0498d529, P2): the Cure Critical Wounds row's own
/// target (without the purse's extras) is carried, or the row is off.
fn ccw_covered(model: &Model) -> bool {
    let target = model.hard_target(PREP_CCW);
    target == 0 || model.curves[PREP_CCW][3] >= target
}

/// borg-reborn-rs (#1504): whether the multi-cure row exists.
fn multicure_on() -> bool { param(Param::town_multicure_percent) > 0 }

/// The afflictions past the first that a ware's supplies answer, at most
/// `MULTICURE_TARGET`.
fn multicure_extra(out: &[(usize, i64)]) -> i64 {
    let answered = AFFLICTIONS.iter().filter(|&&cap| out.iter().any(|&(id, units)| id == cap && units > 0)).count() as i64;
    (answered - 1).clamp(0, MULTICURE_TARGET)
}

/// borg-reborn-rs (#1550): the Phase Door reserve's own target (without the purse's
/// extra copies, `hard_target`) is carried, and at least one scroll, as
/// `csw_staples_covered` asks of a reserve that is off. With `town_wealth_escape_copies`
/// a rich Borg's reserve of three can be raised (to six at 3, the value it shipped
/// before #1550); those optional spares do not hold back the multi-cure bonus. The
/// Cure Serious Wounds reserve's gate reads the same base (`phase_base`).
fn phase_covered(model: &Model) -> bool {
    model.curves[PHASE][3] >= model.hard_target(PHASE_RESERVE).max(UNIT)
}

fn light_food_covered(model: &Model, light_goal: i64, food_floor: i64) -> bool {
    model.curves[LIGHT][3] >= light_goal * UNIT && model.curves[FOOD][3] >= food_floor
}

fn csw_staples_covered(model: &Model, light_goal: i64, food_floor: i64, phase_reserve: i64) -> bool {
    light_food_covered(model, light_goal, food_floor)
        && model.curves[PHASE][3] >= phase_reserve.max(1) * UNIT
}

/// Credit full cures in the pack, and give a shopping bonus to CSW alone.
fn add_csw_reserve(model: &mut Model, stock: &Stock, csw_sval: i32, weight: i64) {
    let carried: i64 = model.curves[CONFUSION][3];
    set_row(model, [CSW_RESERVE as i64, weight, -2 * UNIT, carried, 0]);
    let pack_cures: Vec<_> = model.supplies.iter()
        .filter(|row| row[0] == PACK && row[2] == CONFUSION as i64)
        .map(|row| [PACK, row[1], CSW_RESERVE as i64, row[3]])
        .collect();
    model.supplies.extend(pack_cures);
    for c in &stock.candidates {
        if c.qty > 0 && c.price > 0 && u32::from(c.tval) == TV_POTION && i32::from(c.sval) == csw_sval {
            let units = model.units(i64::from(c.shop), i64::from(c.slot), 1);
            if let Some((_, supply)) = units.into_iter().find(|&(cap, _)| cap == CONFUSION) {
                model.supplies.push([i64::from(c.shop), i64::from(c.slot), CSW_RESERVE as i64, supply]);
            }
        }
    }
}

/// Optional engine-backed coverage diagnostic. These are hypothetical KNOWN
/// single items, never live inventory or receipts. It runs once per process,
/// after character birth, and mutates no player/Borg/game-RNG state.
pub fn audit(st: &BorgState, journey: Journey, model: &Model) {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::io::Write;
    static DONE: AtomicBool = AtomicBool::new(false);
    let Ok(path) = std::env::var("BORG_TOWN_CAPABILITY_AUDIT") else { return; };
    if DONE.swap(true, Ordering::Relaxed) { return; }
    let Ok(mut file) = std::fs::File::create(path) else { return; };
    let light_slot = crate::borg_item::inven_wield() as usize + 5;
    let light = st.items.items.get(light_slot).copied().unwrap_or_else(crate::borg_item::blank_item);
    let light_reserve = i64::from(param(Param::town_light_reserve_turns));
    let ctx = Context { st, journey, restore_life_reserve: i64::from(restore_life_reserve(st)), restore_stat: restore_stat_on(st), light_goal: crate::borg_light::fuel_goal(st, journey), light_reserve, ranged_reserve: i64::from(param(Param::town_ranged_reserve)), readiness: None, launcher_reserve: 0,
        lantern: light.iqty > 0 && i32::from(light.sval) == st.item_val.sv_light_lantern
        && !engine::flag_has(&light.flags, crate::headers::list_object_flags_h::OF_NO_FUEL as i32) };
    let _ = writeln!(file, "{{\"hypothetical_known_items\":1,\"class\":{},\"level\":{},\"curves\":{:?}}}", st.borg.tr(BI_CLASS), journey.level, model.curves);
    for kind in 1..usize::from(engine::z_info().k_max) {
        let k = engine::kind(kind);
        if k.name.is_null() { continue; }
        let mut item = crate::borg_item::blank_item();
        item.kind = kind as u32;
        item.tval = k.tval as u8; item.sval = k.sval as u8;
        item.iqty = 1; item.aware = true; item.flavour_aware = true;
        item.dd = k.dd as u8; item.ds = k.ds as u8;
        item.pval = engine::kind_value_average(k.pval) as i16;
        item.flags = k.flags;
        if matches!(k.tval as u32, TV_WAND | TV_STAFF) { item.pval = engine::kind_value_average(k.charge) as i16; }
        if k.tval as u32 == TV_LIGHT {
            item.timeout = if k.sval == st.item_val.sv_light_torch { engine::z_info().fuel_torch } else { engine::z_info().fuel_lamp } as i16;
        }
        let units = supplies(&item, &ctx, (0, 0));
        let units_json = units.iter().map(|(id, n)| format!("[{id},{n}]")).collect::<Vec<_>>().join(",");
        let _ = writeln!(file, "{{\"kind\":{},\"name\":{:?},\"tval\":{},\"sval\":{},\"supplies\":[{}],\"gain\":{},\"gear\":{}}}",
            kind, String::from_utf8_lossy(engine::kind_name(kind)), k.tval, k.sval, units_json,
            model.gain(&units), i32::from(crate::borg_inventory::borg_wield_slot(&item) >= 0));
    }
}

/// Merge intersecting capabilities, so substitute devices/consumables do
/// not each claim the same shortage. Preserve pure options plus a bounded
/// deterministic mixed path; the surrogate is not a global exact optimum.
#[cfg(test)]
pub fn shared_groups(groups: Vec<crate::borg_town_solve::Group>, input: &crate::borg_town_record::StepInput,
                     candidates: &[crate::borg_town_stock::Candidate], model: &Model, limits: &crate::borg_town_solve::Limits,
                     economics: (i64, i64, i64)) -> Vec<crate::borg_town_solve::Group> {
    shared_groups_with(groups, input, candidates, model, limits, economics, None)
}

/// `shared_groups`, with the carry cost (#1577): the options carry no linear
/// weight charge (the solver prices the whole basket's load), and each
/// group's chain of options is extended by its gain less the speed its own
/// weight would cost on the kit.
pub(crate) fn shared_groups_with(groups: Vec<crate::borg_town_solve::Group>, input: &crate::borg_town_record::StepInput,
                     candidates: &[crate::borg_town_stock::Candidate], model: &Model, limits: &crate::borg_town_solve::Limits,
                     economics: (i64, i64, i64), load: Option<&crate::borg_town_carry::Load>) -> Vec<crate::borg_town_solve::Group> {
    let (space, carry, knowledge) = economics;
    let alone = |c: &crate::borg_town_solve::Choice| load.map_or(0, |l| l.cost(c.weight, c.picks.iter().copied()));
    let market_budget = crate::borg_town_budget::black_market_budget(limits.gold, input.black_market_reserve, input.black_market_percentage, input.params[9]);
    use crate::borg_town_solve::{Choice, Group, GroupKey};
    let facts: BTreeMap<_, _> = input.facts.iter().map(|f| ((f.shop, f.slot), f)).collect();
    let mut out = Vec::new();
    let mut gear = BTreeMap::<usize,i64>::new();
    if input.revision >= 9 {
        for g in groups.iter().filter(|g| matches!(g.key, GroupKey::Slot(_))) {
            for o in g.options.iter().skip(1) {
                for &(i,n) in &o.picks {
                    let c = &candidates[i];
                    let learn = if facts.get(&(c.shop,c.slot)).is_some_and(|f| f.serves & (1 << 5) != 0) { knowledge * UNIT } else { 0 };
                    gear.insert(i, o.value - model.ware(c.shop,c.slot,n) - learn);
                }
            }
        }
    }
    let mut sets: Vec<(u128, Vec<Group>)> = Vec::new();
    for group in groups {
        if input.revision < 9 && matches!(group.key, GroupKey::Slot(_)) { out.push(group); continue; }
        let mut mask = 0;
        for option in &group.options {
            for &(i, _) in &option.picks { let c = &candidates[i]; mask |= model.mask(c.shop, c.slot);
                if model.packing.as_ref().is_some_and(|p| p.room(c.class).is_some()) { mask |= 1u128 << 63; } }
        }
        if mask == 0 { out.push(group); continue; }
        let mut joined = vec![group];
        let mut again = true;
        while again {
            again = false;
            let mut i = 0;
            while i < sets.len() {
                if sets[i].0 & mask != 0 {
                    let (m, mut gs) = sets.remove(i); mask |= m; joined.append(&mut gs); again = true;
                } else { i += 1; }
            }
        }
        sets.push((mask, joined));
    }
    let value = |picks: Vec<(usize, i32)>| {
        let mut choice = Choice { picks, ..Choice::default() };
        let mut units = Vec::new();
        let mut slots = BTreeSet::new();
        let mut learned = BTreeSet::new();
        for &(i, count) in &choice.picks {
            let c = &candidates[i];
            choice.cost += i64::from(count) * i64::from(c.price);
            choice.weight += i64::from(count) * i64::from(c.weight);
            if c.slots_cost > 0 { slots.insert(c.class); }
            units.extend(model.units(i64::from(c.shop), i64::from(c.slot), i64::from(count)));
            if facts.get(&(c.shop, c.slot)).is_some_and(|f| f.serves & (1 << crate::borg_town_utility::index(crate::borg_town_usefulness::Need::Knowledge)) != 0) { learned.insert(c.kind); }
        }
        choice.slots = slots.len() as i32;
        if let Some(p) = &model.packing { p.reprice(&mut choice, candidates); }
        // #1652: the copies of ammunition past the first quiver allocation and
        // the class reserve are worth the class's percent.
        let gain = match model.packing.as_ref().and_then(|p| p.extra_copies(&choice.picks, candidates)) {
            Some((extra, percent)) => {
                let full = crate::borg_town_packing::Packing::full_value_picks(&choice.picks, candidates, extra);
                let base: Vec<_> = full.iter().flat_map(|&(i, n)| { let c = &candidates[i]; model.units(i64::from(c.shop), i64::from(c.slot), i64::from(n)) }).collect();
                crate::borg_town_quiver::scaled_value(model.gain(&base), model.gain(&units), percent)
            }
            None => model.gain(&units),
        };
        choice.value = gain + choice.picks.iter().map(|&(i,_)| gear.get(&i).copied().unwrap_or(0)).sum::<i64>()
            + learned.len() as i64 * knowledge * UNIT
            - crate::borg_town_utility::burden(space, choice.slots, if load.is_some() { 0 } else { choice.weight }, limits.pack_slots, carry);
        choice
    };
    for (mask, groups) in sets {
        let mut options = vec![Choice::default()];
        for g in &groups { for option in g.options.iter().skip(1) { options.push(value(option.picks.clone())); } }
        let mut positions = vec![0; groups.len()];
        loop {
            let picks = |pos: &[usize]| groups.iter().zip(pos).flat_map(|(g, &o)| g.options[o].picks.clone()).collect();
            let current = value(picks(&positions));
            let mut best: Option<(usize, usize, Choice)> = None;
            for (gi, g) in groups.iter().enumerate() {
                let alternatives: Vec<usize> = if input.revision >= 9 && matches!(g.key, GroupKey::Slot(_)) {
                    (1..g.options.len()).filter(|&oi| oi != positions[gi]).collect()
                } else { vec![positions[gi] + 1] };
                for oi in alternatives {
                if oi >= g.options.len() { continue; }
                let previous = positions[gi];
                positions[gi] = oi;
                let next = value(picks(&positions));
                positions[gi] = previous;
                let gain = next.value - current.value - (alone(&next) - alone(&current));
                let bm: i64 = next.picks.iter().filter(|&&(i, _)| candidates[i].is_black_market())
                    .map(|&(i, n)| i64::from(candidates[i].price) * i64::from(n)).sum();
                if gain <= 0 || next.cost > limits.gold || next.weight > limits.weight || next.slots > limits.pack_slots || bm > market_budget { continue; }
                let price = (next.cost - current.cost).max(1);
                if best.as_ref().is_none_or(|(_, _, b)| i128::from(gain) * i128::from((b.cost - current.cost).max(1)) > i128::from(b.value - current.value) * i128::from(price)) { best = Some((gi, oi, next)); }
                }
            }
            let Some((gi, oi, next)) = best else { break; };
            positions[gi] = oi;
            options.push(next);
        }
        out.push(Group { key: GroupKey::Need(mask.trailing_zeros() as u8), options });
    }
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn readiness_keeps_the_configured_reserve_floor_and_helps_empty_launchers() {
        assert_eq!(super::ranged_reserves(8, 0, true), (8, 0));
        assert_eq!(super::ranged_reserves(8, 6, true), (8, 3));
        assert_eq!(super::ranged_reserves(0, 6, false), (6, 0));
        assert_eq!(super::ranged_reserves(0, 3, true), (3, 2));
    }
    use super::*;

    /// #1655: with `town_digger_one` the DIG row is a requirement of one
    /// digger. The first digger keeps the value it had on the trip-scaled
    /// curve (a CL37 trip: seven support periods); a second to seventh add
    /// nothing, so the plan never buys the copies `digger_keep_best` drops.
    #[test]
    fn one_digger_keeps_its_first_value_and_values_no_more() {
        let ordinary = 120_000 * UNIT;
        let demand = 7 * UNIT;
        let earlier = [DIG as i64, ordinary, demand, 0, 0];
        let one = [DIG as i64, digger_row_weight(ordinary, demand), -UNIT, 0, 0];
        assert_eq!(coverage(&one, UNIT), coverage(&earlier, UNIT));
        assert!(coverage(&earlier, 7 * UNIT) > coverage(&earlier, UNIT), "the earlier row valued seven");
        for n in 2..=7 {
            assert_eq!(coverage(&one, n * UNIT), coverage(&one, UNIT), "{n} diggers");
        }
        assert!(!requirement_tail_row(DIG as i64), "no tail past the one digger");
    }

    /// #1557: the object.txt effects (effect, subtype) of the kinds the rule
    /// weighs: Second Sight, Boldness, Neutralize Poison, Clear Mind, Cure
    /// Light and Critical Wounds, Fast Recovery.
    fn kinds_1557() -> [(&'static str, Vec<(u16, i32)>); 7] {
        let e = |x: u32| x as u16;
        let nourish = (e(EF_NOURISH), 0);
        [("Second Sight", vec![(e(EF_CURE), TMD_BLIND as i32), (e(EF_TIMED_INC), TMD_TELEPATHY as i32), nourish]),
         ("Boldness", vec![(e(EF_CURE), TMD_AFRAID as i32)]),
         ("Neutralize Poison", vec![(e(EF_CURE), TMD_POISONED as i32)]),
         ("Clear Mind", vec![(e(EF_RESTORE_MANA), 0), (e(EF_CURE), TMD_CONFUSED as i32), (e(EF_CURE), TMD_AFRAID as i32),
             (e(EF_CURE), TMD_IMAGE as i32), (e(EF_TIMED_INC), TMD_OPP_CONF as i32), nourish]),
         ("Cure Light Wounds", vec![(e(EF_HEAL_HP), 0), (e(EF_CURE), TMD_BLIND as i32), (e(EF_TIMED_DEC), TMD_CUT as i32),
             (e(EF_TIMED_DEC), TMD_CONFUSED as i32), nourish]),
         ("Cure Critical Wounds", vec![(e(EF_HEAL_HP), 0), (e(EF_CURE), TMD_BLIND as i32), (e(EF_CURE), TMD_CUT as i32),
             (e(EF_CURE), TMD_POISONED as i32), (e(EF_CURE), TMD_STUN as i32), (e(EF_CURE), TMD_AMNESIA as i32),
             (e(EF_CURE), TMD_CONFUSED as i32), nourish]),
         ("Fast Recovery", vec![(e(EF_HEAL_HP), 0), (e(EF_CURE), TMD_STUN as i32), (e(EF_CURE), TMD_CUT as i32),
             (e(EF_CURE), TMD_POISONED as i32), (e(EF_CURE), TMD_BLIND as i32), nourish])]
    }

    /// #1557: `kinds_1557` is object.txt's effect list for each kind.
    #[test]
    fn covered_cures_kinds_match_object_txt() {
        let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../engine/angband/lib/gamedata/object.txt")).unwrap();
        let name = |e: u16| match u32::from(e) {
            EF_CURE => "CURE", EF_TIMED_DEC => "TIMED_DEC", EF_TIMED_INC => "TIMED_INC", EF_NOURISH => "NOURISH",
            EF_HEAL_HP => "HEAL_HP", EF_RESTORE_MANA => "RESTORE_MANA", _ => "?" };
        for (kind, fx) in kinds_1557() {
            let block = text.split("\nname:").find(|b| b.starts_with(&format!("{kind}\ntype:mushroom"))
                || b.starts_with(&format!("{kind}\ntype:potion"))).unwrap_or_else(|| panic!("{kind}"));
            let effects: Vec<&str> = block.lines().filter_map(|l| l.strip_prefix("effect:"))
                .map(|l| l.split(':').next().unwrap()).collect();
            assert_eq!(effects, fx.iter().map(|&(e, _)| name(e)).collect::<Vec<_>>(), "{kind}");
        }
    }

    /// Review of #1565: an exposure marker on unidentified gear is not
    /// poison resistance.
    #[test]
    fn covered_cures_poison_needs_verified_resistance() {
        assert!(!verified_poison_resistance(0, [(false, 1)].into_iter()), "the exposure marker");
        assert!(verified_poison_resistance(0, [(true, 1)].into_iter()),
            "a fully known item, or one whose poison rune the player knows");
        assert!(verified_poison_resistance(1, std::iter::empty()), "the race");
        assert!(!verified_poison_resistance(1, [(false, -1)].into_iter()), "a known vulnerability cancels it");
        assert!(!verified_poison_resistance(0, std::iter::empty()));
    }

    /// #1557: which kinds are refused under which protection
    /// ([poison, confusion, blindness, fear]).
    #[test]
    fn covered_cures_refuse_only_kinds_with_no_role_left() {
        let refused = |covered: [bool; 4]| kinds_1557().into_iter()
            .filter(|(_, fx)| covered_only(fx, covered)).map(|(name, _)| name).collect::<Vec<_>>();
        assert!(refused([false; 4]).is_empty(), "an unprotected character refuses none");
        assert_eq!(refused([false, false, true, false]), vec!["Second Sight"], "a Dwarf (PROT_BLIND)");
        assert_eq!(refused([false, false, false, true]), vec!["Boldness"], "PROT_FEAR");
        assert_eq!(refused([true, false, false, false]), vec!["Neutralize Poison"], "poison resistance");
        assert_eq!(refused([true; 4]), vec!["Second Sight", "Boldness", "Neutralize Poison"],
            "Clear Mind keeps its mana, the wound potions their healing, Fast Recovery its healing");
        // Taking the protection off (the flags are re-read) brings the kind back.
        assert!(refused([false, true, false, true]).iter().all(|&n| n == "Boldness"));
    }

    /// #1557: a multi-effect item loses only the covered roles.
    #[test]
    fn covered_cures_keep_the_other_roles() {
        let kept = |name: &str, covered: [bool; 4], telepathy: bool| {
            let fx = kinds_1557().into_iter().find(|(n, _)| *n == name).unwrap().1;
            fx.into_iter().filter(|&(e, sub)| !idle_role(covered, telepathy, u32::from(e), sub)).collect::<Vec<_>>()
        };
        let e = |x: u32| x as u16;
        let blind = [false, false, true, false];
        assert_eq!(kept("Cure Light Wounds", blind, true).len(), 4, "only CURE:BLIND goes");
        assert!(!kept("Cure Light Wounds", blind, true).contains(&(e(EF_CURE), TMD_BLIND as i32)));
        assert!(kept("Cure Light Wounds", blind, true).contains(&(e(EF_TIMED_DEC), TMD_CONFUSED as i32)),
            "an uncovered cure stays");
        assert_eq!(kept("Clear Mind", [false, true, false, true], true).len(), 4, "mana, hallucination, OPP_CONF, food");
        assert_eq!(kept("Second Sight", [false; 4], true).len(), 2, "unprotected: the cure stays, the telepathy goes");
        assert_eq!(kept("Second Sight", [false; 4], false).len(), 3, "switch off: as before");
        assert_eq!(kept("Fast Recovery", [true; 4], true).len(), 4, "stun and cut stay: no protection covers them here");
    }

    fn model() -> Model {
        Model { available: Vec::new(), packing: None, curves: (0..COUNT).map(|i| [i as i64, 100 * UNIT, UNIT, 0, 0]).collect(), supplies: Vec::new() }
    }
    fn item(place: Place, slot: u8, count: i32) -> KitItem {
        KitItem { home_role: Default::default(), home_room: None, keep_last_book: false, gate_reserve: None, protect_disposal: false, home_unwanted: false, home_limited: false, joins_pack: false, place, slot, kind: 1, qty: count, weight: 10, need: -1, reduction: 0,
            power: 0, proceeds: 0, sell_shop: 0, unknown: false, unknown_flavour: false, just_bought: false, cursed_spare: false, fuel: 0, serves: 0, wear: [0, 0], pinned: false }
    }
    /// #1473: a copy's removal loss follows its curves, and Recall, Cure
    /// Critical Wounds and a teleport escape are protected; Phase Door is not.
    /// Reviews of #1670: four of 20 flasks are lantern fuel; the first 16
    /// to leave are throwing bottles, so dropping five takes no fuel. And the
    /// fuel is reallocated over every oil stack carried: four of a stack of
    /// six, all fuel bottles, cost no fuel while another stack has 20.
    #[test]
    fn oil_leaves_throwing_bottles_first() {
        let (fuel, damage) = (7500, 300 * UNIT);
        let stack = |slot, q, fuel_bottles| OilStack { slot, quantity: q, fuel, rows: oil_supply(q, fuel_bottles, damage, fuel) };
        let light = |v: &[(usize, i64)]| v.iter().find(|r| r.0 == LIGHT).map_or(0, |r| r.1);
        let attack = |v: &[(usize, i64)]| v.iter().find(|r| r.0 == ATTACK).map_or(0, |r| r.1);
        let one = [stack(0, 20, 4)];
        let five = oil_removed(&one, 0, 5);
        assert_eq!((light(&five), attack(&five)), (0, damage * 5), "five throwing bottles, no fuel");
        // The average would have charged one fuel bottle.
        assert_eq!(light(&one[0].rows) * 5, fuel * UNIT);
        let eighteen = oil_removed(&one, 0, 18);
        assert_eq!((light(&eighteen), attack(&eighteen)), (2 * fuel * UNIT, 16 * damage));
        let all = oil_removed(&one, 0, 20);
        for (cap, per) in &one[0].rows { assert_eq!(all.iter().find(|r| r.0 == *cap).map_or(0, |r| r.1), per * 20); }
        // Two stacks: six flasks, four of them fuel, then 20 throwing.
        let two = [stack(0, 6, 4), stack(1, 20, 0)];
        let four = oil_removed(&two, 0, 4);
        assert_eq!((light(&four), attack(&four)), (0, 4 * damage), "the fuel moves to the second stack");
        // Every bottle of the second stack: 20 throwing bottles, still no fuel.
        let twenty = oil_removed(&two, 1, 20);
        assert_eq!((light(&twenty), attack(&twenty)), (0, 20 * damage));
        // A single all-fuel stack: its bottles are fuel.
        let lamp = [stack(0, 3, 3)];
        assert_eq!(light(&oil_removed(&lamp, 0, 2)), 2 * fuel * UNIT);
    }

    /// #1681: the Gnome Mage of #1677 carried 18 Remove Hunger scrolls (35
    /// nutrition each read Hungry) against a food floor of 150 and 21 Identify
    /// Rune with no item to learn. The copies past a requirement's target cost
    /// nothing on the curves, so `junk_shed_unvalued` sheds them first; one
    /// more eats into the target and costs.
    #[test]
    fn copies_past_a_requirement_cost_nothing() {
        let mut m = model();
        m.curves[FOOD] = [FOOD as i64, 500 * UNIT, -150 * UNIT, 18 * 35 * UNIT, 0];
        m.supplies = vec![[PACK, 0, FOOD as i64, 35 * UNIT], [PACK, 0, ACTION as i64, ACTS_NOW]];
        // 630 held, 150 needed: 13 scrolls leave 175, 14 leave 140.
        assert_eq!(m.removal_loss_of(&[(0, 13)]), 0);
        assert!(m.removal_loss_of(&[(0, 14)]) > 0, "the fourteenth eats into the floor");
        // Identify Rune: a requirement of one copy, weighted 0 while no item
        // needs its runes learnt, and a weight once one does: either way the
        // copies past the first are worth nothing (no tail percent recorded).
        for weight in [0, 300 * UNIT] {
            m.curves[IDENTIFY] = [IDENTIFY as i64, weight, -UNIT, 21 * UNIT, 0];
            m.supplies = vec![[PACK, 1, IDENTIFY as i64, UNIT], [PACK, 1, ACTION as i64, ACTS_NOW]];
            assert_eq!(m.removal_loss_of(&[(1, 20)]), 0, "weight {weight}");
            assert_eq!(m.removal_loss_of(&[(1, 21)]) > 0, weight > 0, "the last copy, weight {weight}");
        }
    }

    /// #1681: only a kind that serves requirements is judged by its zero loss.
    /// A Potion of Speed is on a curve: even where the curve weighs nothing it
    /// is not "unvalued", so it is never shed as surplus by this rule.
    #[test]
    fn only_requirements_make_a_kind_unvalued() {
        let mut m = model();
        m.curves[IDENTIFY] = [IDENTIFY as i64, 0, -UNIT, 21 * UNIT, 0];
        m.curves[SPEED] = [SPEED as i64, 0, 1661, 0, 0];
        let marker = (ACTION, ACTS_NOW);
        assert!(m.requirements_only(&[(IDENTIFY, UNIT), marker]));
        assert!(!m.requirements_only(&[(SPEED, UNIT), marker]), "a curve, at weight 0");
        assert!(!m.requirements_only(&[(IDENTIFY, UNIT), (SPEED, UNIT), marker]), "a curve beside a requirement");
        assert!(!m.requirements_only(&[marker]), "a marker alone serves nothing");
        assert!(!m.requirements_only(&[]));
        assert!(m.requirements_only(&[(GATE, UNIT)]), "a gate row stops at its target");
    }

    /// #1688 (owner: count devices, not charges): the #1677 Mage's two Staves
    /// of Detect Evil, 3 charges each. Counted in charges against a target of
    /// 5, the second staff holds part of the requirement and its removal costs
    /// the row's weight; counted in devices (one wanted, each charged staff one),
    /// the second is a spare whose loss is its charges on the shared curve.
    #[test]
    fn a_second_detection_device_is_a_spare() {
        let (weight, charges) = device_row(50 * 1000, 24, 5);
        let detect = |m: &mut Model, demand: i64, each: i64| {
            m.curves[DEV_DETECT] = [DEV_DETECT as i64, weight, demand, 2 * each, 0];
            m.curves[MONSTERS] = [MONSTERS as i64, 1000, 20 * UNIT, 6 * UNIT, 0];
            m.supplies = vec![[PACK, 0, MONSTERS as i64, 3 * UNIT], [PACK, 0, DEV_DETECT as i64, each]];
        };
        let mut m = model();
        detect(&mut m, charges, 3 * UNIT);
        let by_charges = m.removal_loss_of(&[(0, 1)]);
        let (_, one) = device_row(50 * 1000, 24, 1);
        detect(&mut m, one, UNIT);
        let by_devices = m.removal_loss_of(&[(0, 1)]);
        let curve_only = { m.curves[DEV_DETECT][1] = 0; m.removal_loss_of(&[(0, 1)]) };
        assert_eq!(by_devices, curve_only, "the second staff costs only its charges on the curve");
        assert!(by_charges >= by_devices + weight / 5, "counted in charges it held part of the target: {by_charges} {by_devices}");
        // The first device is still the requirement.
        m.curves[DEV_DETECT][1] = weight;
        assert!(m.removal_loss_of(&[(0, 2)]) >= curve_only + weight);
    }

    /// #1694: a device is a spare only when every device row it feeds counts
    /// devices; a wand on the detection row alone follows that row's switch.
    #[test]
    fn a_device_is_a_spare_only_on_rows_that_count_devices() {
        let detect_only = |row| row_counts_devices(row, true, false);
        assert!(spare_device(&[(MONSTERS, UNIT), (DEV_DETECT, UNIT)], detect_only));
        assert!(!spare_device(&[(ATTACK, UNIT), (DEV_ATTACK, UNIT)], detect_only), "attack still counts charges");
        assert!(!spare_device(&[(DEV_DETECT, UNIT), (DEV_CONTROL, UNIT)], detect_only), "one row still counts charges");
        assert!(!spare_device(&[(MONSTERS, UNIT)], detect_only), "no device row");
        assert!(!spare_device(&[(DEV_ATTACK, 0)], |_| true), "an empty device feeds nothing");
        let all = |row| row_counts_devices(row, true, true);
        assert!(spare_device(&[(DEV_DETECT, UNIT), (DEV_CONTROL, UNIT)], all));
        assert!(spare_device(&[(TELEPORT, UNIT), (DEV_ESCAPE, UNIT)], all));
        assert!(all(DEV_ATTACK) && !all(MONSTERS));
        assert!(!row_counts_devices(DEV_ESCAPE, true, false) && row_counts_devices(DEV_ESCAPE, false, true));
    }

    /// Review of #1692 (P2): the requirement takes what the engine's split gives.
    /// Two Staves of Detect Evil at the Home share one charge: withdrawing one
    /// moves `1 * 1 / 2 = 0` charges (obj-util.c:distribute_charges:960-1014), so it fills
    /// no device requirement, where both do. A fully cooling Rod of Treasure
    /// Location fills none now, though its forecast stays on the shared curve; a
    /// rod stack's part takes the cooling ones first. Removal from the pack follows
    /// the same split (`Model::keep`).
    #[test]
    fn a_device_requirement_takes_the_engine_split() {
        let mut m = model();
        let (weight, demand) = device_row(50 * 1000, 24, 1);
        m.curves[DEV_DETECT] = [DEV_DETECT as i64, weight, demand, 0, 0];
        m.curves[MONSTERS] = [MONSTERS as i64, 0, UNIT, 0, 0];
        let staves = device_stack(2, 1, false, &[DEV_DETECT]);
        m.supplies = vec![[HOME, 0, MONSTERS as i64, 500], [HOME, 0, DEV_DETECT as i64, UNIT], [HOME, 0, DEVICE_STACK as i64, staves]];
        assert_eq!(m.units(HOME, 0, 1), vec![(MONSTERS, 500)], "one staff takes no charge and no device");
        assert_eq!(m.take(&item(Place::Home, 0, 1)), 0, "an empty staff is no detection device");
        assert_eq!(m.units(HOME, 0, 2), vec![(MONSTERS, 1000), (DEV_DETECT, UNIT)], "both take the charge");
        assert_eq!(m.take(&item(Place::Home, 0, 2)), weight);
        // Six charges over two staves: either one is charged.
        m.supplies[2][3] = device_stack(2, 6, false, &[DEV_DETECT]);
        assert_eq!(m.take(&item(Place::Home, 0, 1)), weight);
        // Rods: three in the stack, two charging. One or two moved take the
        // charging ones; the third is ready.
        let rods = device_stack(3, 1, true, &[DEV_DETECT]);
        assert_eq!([1, 2, 3].map(|n| stack_devices(rods, n)), [0, 0, 1]);
        m.supplies = vec![[PACK, 0, MONSTERS as i64, 2000], [PACK, 0, DEV_DETECT as i64, UNIT],
            [PACK, 0, DEVICE_STACK as i64, device_stack(1, 0, true, &[DEV_DETECT])]];
        assert_eq!(m.units(PACK, 0, 1), vec![(MONSTERS, 2000)], "a cooling rod: the forecast, no device now");
        assert_eq!(charging_rods(3, 0, 50), 0);
        assert_eq!(charging_rods(3, 51, 50), 2, "a started cooldown counts");
        assert_eq!(charging_rods(3, 1000, 50), 3, "never past the stack");
        // Removal: leaving copies take the split as moving ones do.
        m.supplies = vec![[PACK, 0, DEV_DETECT as i64, UNIT], [PACK, 0, DEVICE_STACK as i64, device_stack(2, 1, false, &[DEV_DETECT])]];
        assert_eq!(m.units(PACK, 0, -2), vec![(DEV_DETECT, -UNIT)]);
        assert_eq!(m.units(PACK, 0, -1), vec![], "one staff leaving takes no charge");
        // A row the marker does not count stays per copy.
        m.supplies = vec![[PACK, 0, DEV_ATTACK as i64, 4 * UNIT], [PACK, 0, DEVICE_STACK as i64, device_stack(2, 1, false, &[DEV_DETECT])]];
        assert_eq!(m.units(PACK, 0, 2), vec![(DEV_ATTACK, 8 * UNIT)]);
    }

    /// Review of #1695 (P2): the attack and control rows take the engine's split
    /// through the planner as the detection row does. Two Wands of Magic Missile
    /// at the Home share one charge: withdrawing one leaves the charge at Home and
    /// fills no attack requirement; both do. A fully cooling Rod of Fire Bolts
    /// fills none now, its forecast stays on the shared attack curve. A pooled
    /// stack whose one copy is empty: that copy feeds no device row, but the
    /// whole stack does, which is what the spare arm reads (GLM review, P3).
    #[test]
    fn attack_and_control_devices_take_the_engine_split() {
        let mut m = model();
        let (weight, demand) = device_row(50 * 1000, 24, 1);
        for row in [DEV_ATTACK, DEV_CONTROL] { m.curves[row] = [row as i64, weight, demand, 0, 0]; }
        m.curves[ATTACK] = [ATTACK as i64, 0, UNIT, 0, 0];
        let rows = [DEV_ATTACK, DEV_ESCAPE, DEV_CONTROL];
        m.supplies = vec![[HOME, 0, ATTACK as i64, 700], [HOME, 0, DEV_ATTACK as i64, UNIT],
            [HOME, 0, DEVICE_STACK as i64, device_stack(2, 1, false, &rows)]];
        assert_eq!(m.take(&item(Place::Home, 0, 1)), 0, "an empty wand fills no attack requirement");
        assert_eq!(m.take(&item(Place::Home, 0, 2)), weight);
        let one = m.units(HOME, 0, 1);
        assert!(!spare_device(&one, |row| row_counts_devices(row, true, true)), "the empty copy feeds no device row");
        let whole = m.units(HOME, 0, 2);
        assert!(spare_device(&whole, |row| row_counts_devices(row, true, true)), "the whole stack does");
        // A Wand of Hold Monster: one charge each, so either copy is a device.
        m.supplies = vec![[HOME, 1, DEV_CONTROL as i64, UNIT], [HOME, 1, DEVICE_STACK as i64, device_stack(2, 2, false, &rows)]];
        assert_eq!(m.take(&item(Place::Home, 1, 1)), weight);
        // A Rod of Fire Bolts, cooling: the forecast on the shared curve, no device now.
        m.supplies = vec![[PACK, 2, ATTACK as i64, 3000], [PACK, 2, DEV_ATTACK as i64, UNIT],
            [PACK, 2, DEVICE_STACK as i64, device_stack(1, 0, true, &rows)]];
        assert_eq!(m.units(PACK, 2, 1), vec![(ATTACK, 3000)]);
    }

    /// #1718 (post-merge review of #1692, P2): the reserve floor follows the
    /// engine's split. Two Staves of Detect Evil sharing one charge are the one
    /// device the row wants: one copy leaving takes no charge, both take it, so
    /// one copy is the floor (one copy's units, 0, times two kept none). A rod
    /// stack of three, two charging: the leaving ones take the charging rods
    /// first, so one is kept. Linear stacks keep the formula.
    #[test]
    fn a_device_reserve_floor_takes_the_engine_split() {
        let mut m = model();
        let (weight, demand) = device_row(50 * 1000, 24, 1);
        m.curves[DEV_DETECT] = [DEV_DETECT as i64, weight, demand, UNIT, 0];
        m.supplies = vec![[PACK, 0, DEV_DETECT as i64, UNIT], [PACK, 0, DEVICE_STACK as i64, device_stack(2, 1, false, &[DEV_DETECT])]];
        let staves = item(Place::Pack, 0, 2);
        assert_eq!(m.units(PACK, 0, 1), vec![], "one copy alone supplies no device");
        assert_eq!(m.reserve_keep(&staves), 1, "one staff stays, the empty one can go");
        // Another charged detection device carried: the stack is free to go.
        m.curves[DEV_DETECT][3] = 2 * UNIT;
        assert_eq!(m.reserve_keep(&staves), 0);
        // Rods: three, two charging.
        m.curves[DEV_DETECT][3] = UNIT;
        m.supplies[1][3] = device_stack(3, 1, true, &[DEV_DETECT]);
        assert_eq!(m.reserve_keep(&item(Place::Pack, 0, 3)), 1);
        // Six charges over two staves: linear, either one is the device.
        m.curves[DEV_DETECT][3] = 2 * UNIT;
        m.supplies[1][3] = device_stack(2, 6, false, &[DEV_DETECT]);
        assert_eq!(m.reserve_keep(&staves), 1);
        // The attack row of #1695: two Wands of Magic Missile sharing one charge.
        m.curves[DEV_ATTACK] = [DEV_ATTACK as i64, weight, demand, UNIT, 0];
        m.supplies = vec![[PACK, 1, DEV_ATTACK as i64, UNIT], [PACK, 1, DEVICE_STACK as i64, device_stack(2, 1, false, &[DEV_ATTACK])]];
        assert_eq!(m.reserve_keep(&item(Place::Pack, 1, 2)), 1);
    }

    /// #1681 (owner): a group cut may take Phase Door, not Recall, escapes or cures.
    #[test]
    fn group_cuts_keep_escapes_recall_and_cures() {
        let mut m = model();
        m.supplies = vec![
            [PACK, 0, RECALL as i64, UNIT], [PACK, 1, PHASE as i64, UNIT], [PACK, 1, PHASE_RESERVE as i64, UNIT],
            [PACK, 2, HEAL as i64, 20 * UNIT], [PACK, 3, STAPLE_CCW as i64, UNIT], [PACK, 4, TELEPORT as i64, UNIT],
            [PACK, 5, LEVEL as i64, UNIT], [PACK, 6, BOOKS as i64, UNIT], [PACK, 7, FOOD as i64, 30 * UNIT],
        ];
        assert_eq!([0, 1, 2, 3, 4, 5, 6, 7].map(|slot| m.group_keeps(slot)), [true, false, true, true, true, true, false, false]);
    }

    #[test]
    fn removal_loss_and_protected_supplies() {
        let mut m = model();
        m.supplies = vec![
            [PACK, 0, RECALL as i64, UNIT], [PACK, 0, RECALL_RESERVE as i64, UNIT],
            [PACK, 1, PHASE as i64, UNIT], [PACK, 1, PHASE_RESERVE as i64, UNIT],
            [PACK, 2, STAPLE_CCW as i64, UNIT],
            [PACK, 3, TELEPORT as i64, UNIT],
            [HOME, 4, RECALL as i64, UNIT],
        ];
        assert_eq!([0, 1, 2, 3, 4, 5].map(|slot| m.protected_units(slot)), [true, false, true, true, false, false]);
        // Held: 4 Recall on a heavier curve than 4 Phase Door.
        m.curves[RECALL] = [RECALL as i64, 400 * UNIT, 4 * UNIT, 4 * UNIT, 0];
        m.curves[PHASE] = [PHASE as i64, 50 * UNIT, 4 * UNIT, 4 * UNIT, 0];
        let (recall, phase) = (m.removal_loss(0), m.removal_loss(1));
        assert!(phase > 0 && recall > phase, "recall {recall}, phase {phase}");
        assert_eq!(m.removal_loss(5), 0, "a slot with no supply costs nothing");
        // Nothing held: removing a copy cannot go below zero.
        m.curves[PHASE][3] = 0;
        m.curves[PHASE_RESERVE][3] = 0;
        assert_eq!(m.removal_loss(1), 0);
    }

    #[test]
    fn csw_preference_waits_for_staples() {
        let mut m = model();
        let light_goal = 20_000;
        let food_floor = 150 * UNIT;
        let phase_reserve = 6;
        m.curves[LIGHT][3] = light_goal * UNIT;
        m.curves[FOOD][3] = food_floor;
        m.curves[PHASE][3] = phase_reserve * UNIT;
        assert!(csw_staples_covered(&m, light_goal, food_floor, phase_reserve));
        for row in [LIGHT, FOOD, PHASE] {
            m.curves[row][3] -= UNIT;
            assert!(!csw_staples_covered(&m, light_goal, food_floor, phase_reserve));
            m.curves[row][3] += UNIT;
        }
        m.curves[LIGHT][1] = 0;
        m.curves[LIGHT][3] = 0;
        assert!(!csw_staples_covered(&m, light_goal, food_floor, phase_reserve));
        assert!(csw_staples_covered(&m, 0, food_floor, phase_reserve));
        m.curves[PHASE][3] = 0;
        assert!(!csw_staples_covered(&m, 0, food_floor, 0));
    }

    #[test]
    fn csw_preference_counts_carried_full_cures_and_caps_the_bonus() {
        use crate::borg_town_stock::Candidate;

        let mut m = model();
        m.curves.truncate(PHASE_RESERVE + 1);
        m.curves[CONFUSION][1] = 0;
        m.supplies = vec![[4, 0, CONFUSION as i64, UNIT], [4, 1, CONFUSION as i64, UNIT]];
        let csw = Candidate { shop: 4, slot: 0, kind: 1, tval: TV_POTION as u8, sval: 20,
            price: 70, qty: 3, weight: 4, slots_cost: 1, stack_count: 0, class: 1 };
        let ccw = Candidate { slot: 1, kind: 2, sval: 21, price: 200, class: 2, ..csw };
        let stock = Stock { candidates: vec![csw, ccw], ..Stock::default() };
        let weight = 100 * UNIT;

        let mut empty = m.clone();
        add_csw_reserve(&mut empty, &stock, 20, weight);
        assert!(empty.valid());
        assert_eq!(empty.ware(4, 0, 1), weight);
        assert_eq!(empty.ware(4, 0, 2), weight + weight / 4);
        assert_eq!(empty.ware(4, 0, 3), empty.ware(4, 0, 2));
        assert_eq!(empty.ware(4, 1, 1), 0);

        m.curves[CONFUSION][3] = UNIT;
        m.supplies.push([PACK, 0, CONFUSION as i64, UNIT]);
        add_csw_reserve(&mut m, &stock, 20, weight);
        assert_eq!(m.ware(4, 0, 1), weight / 4);
        assert_eq!(m.ware(4, 0, 2), weight / 4);
        assert_eq!(m.gain(&m.units(PACK, 0, -1)), -weight);
    }

    #[test]
    fn alchemist_restore_life_purchase_and_retention_follow_need_and_stock() {
        use crate::borg_town_record::{action, first_action, step, StepInput, PARAMS};
        use crate::borg_town_solve::Limits;
        use crate::borg_town_stock::Candidate;

        let potion = Candidate { shop: 4, slot: 0, kind: 1, tval: TV_POTION as u8, sval: 16,
            price: 400, qty: 1, weight: 4, slots_cost: 1, stack_count: 0, class: 1 };
        let decide = |drained, reserve, stocked, gold: i32, carried: i32| {
            let kit = if carried > 0 {
                vec![KitItem { sell_shop: 4, proceeds: 100, ..item(Place::Pack, 0, carried) }]
            } else { Vec::new() };
            let candidates = if stocked { vec![potion.clone()] } else { Vec::new() };
            let mut potion_item = crate::borg_item::blank_item();
            potion_item.tval = potion.tval;
            potion_item.sval = potion.sval;
            potion_item.aware = true;
            potion_item.iqty = 1;
            let mut m = Model {
                available: candidates.iter().map(|c| [i64::from(c.shop), i64::from(c.slot), i64::from(c.qty)]).collect(),
                packing: None, curves: initial_curves(STAPLE_LIGHT + 1, 0, UNIT, drained, reserve, 100 * UNIT),
                supplies: Vec::new(),
            };
            let effects = [(EF_RESTORE_EXP as u16, 0, 0)];
            let supply = |scope| effect_supply_linear(&effects, 386, 100, false).into_iter()
                .chain(restore_life_supply(&potion_item, i32::from(potion.sval), reserve, scope, gold, 1000));
            if stocked {
                m.supplies.extend(supply(4).map(|(cap, units)| [4, 0, cap as i64, units]));
            }
            if carried > 0 {
                for (cap, units) in supply(PACK) {
                    m.curves[cap][3] = i64::from(carried) * units;
                    m.supplies.push([PACK, 0, cap as i64, units]);
                }
            }
            assert_eq!(restore_life_supply(&potion_item, i32::from(potion.sval), reserve, 7, gold, 1000).is_some(), reserve > 0);
            assert_eq!(m.curves.get(RESTORE_LIFE_RESERVE).map(|row| row[2]), (reserve > 0).then_some(-reserve * UNIT));
            let mut settings = [0; PARAMS];
            settings[(BORG_TOWN_W_SPACE - BORG_TOWN_PLAN) as usize] = 25;
            settings[(BORG_TOWN_HOME_DISCOUNT - BORG_TOWN_PLAN) as usize] = 500;
            let mut traits = [0; BI_MAX as usize];
            traits[BI_CARRY as usize] = 100;
            let input = StepInput { carry: None, departure: false, shop_overloaded: false, storing: None, revision: 12, capability: Some(&m), utility: true,
                black_market_reserve: 0, black_market_percentage: -1, candidates,
                facts: &[], tryon: &[], limits: Limits { gold: i64::from(gold), pack_slots: 4, weight: 100 },
                urgent: vec![], params: settings, traits: &traits, power: 0, carried: &[],
                cure_spell: false, reads_now: false, kit: &kit, home_slots: 10 };
            let output = step(&input);
            first_action(&input.candidates, &input.urgent, &output, input.facts, input.kit)
        };

        for gold in [400, 999] {
            assert_eq!(decide(false, 1, true, gold, 0).0, action::LEAVE);
            assert_eq!(decide(false, 2, true, gold, 1).0, action::LEAVE);
            assert_eq!(decide(true, 1, true, gold, 0).0, action::BUY);
        }
        let (code, location, _, _) = decide(false, 1, true, 1000, 0);
        assert_eq!((code, location), (action::BUY, [4, 0, 1, 400]));
        assert_eq!(decide(true, 0, true, 399, 0).0, action::LEAVE);
        assert_eq!(decide(true, 0, false, 787_811, 0).0, action::LEAVE);
        assert_eq!(decide(false, 0, true, 787_811, 0).0, action::LEAVE);
        assert_eq!(decide(false, 0, false, 787_811, 1).0, action::SELL);
        assert_eq!(decide(false, 1, false, 400, 1).0, action::LEAVE);
    }

    /// #516 (review of #563): the fear-cure cap's value curve. With the cap
    /// at 2 (demand -2 units) one potion is worth half the weight, two the
    /// whole weight, and a third adds nothing, where the diminishing curve
    /// gave each potion a small, never-zero value.
    #[test]
    fn ranger_soft_cap_then_a_diminishing_curve() {
        // #716: 50 shots as a requirement, then a curve that never stops.
        let w = 600 * UNIT;
        let mut m = Model { available: Vec::new(), packing: None, curves: (0..COUNT).map(|i| [i as i64, 0, UNIT, 0, 0]).collect(), supplies: Vec::new() };
        m.curves[RANGER_MISSILES] = [RANGER_MISSILES as i64, w, -50 * UNIT, 0, 0];
        m.curves[EXTRA_SHOTS] = [EXTRA_SHOTS as i64, w * 75 / 100, 18 * UNIT, 0, 0];
        let at = |m: &mut Model, a: i64| { m.curves[RANGER_MISSILES][3] = a * UNIT; m.curves[EXTRA_SHOTS][3] = a * UNIT;
            m.gain(&[(RANGER_MISSILES, UNIT), (EXTRA_SHOTS, UNIT)]) };
        let under = at(&mut m, 0);
        assert_eq!(under, w / 50, "a shot under the cap: the requirement's share");
        let (first, later, far) = (at(&mut m, 50), at(&mut m, 80), at(&mut m, 300));
        assert!(first > later && later > far && far > 0, "past the cap: less and less, never nothing");
        m.curves[RANGER_MISSILES][2] = 30 * UNIT; // no cap (C's curve): no extra value
        m.curves[RANGER_MISSILES][3] = 0;
        assert_eq!(m.gain(&[(EXTRA_SHOTS, UNIT)]), 0);
    }

    /// #761, #1103: unseen flavour can discount the effect's utility but
    /// does not turn the wares counted in discrete reserves into partial copies.
    #[test]
    fn unseen_scaling_keeps_discrete_reserve_units() {
        let exact = [(PHASE, UNIT), (PHASE_RESERVE, UNIT), (RANGED_RESERVE, UNIT),
            (RESTORE_LIFE_RESERVE, UNIT), (RESTORE_STAT_RESERVE, UNIT)];
        let mut out = exact.to_vec();
        out.push((HEAL, 20 * UNIT));
        let mut half = exact.to_vec();
        half.push((HEAL, 10 * UNIT));
        assert_eq!(unseen_scaled(out.clone(), 100), out);
        assert_eq!(unseen_scaled(out.clone(), 50), half);
        assert_eq!(unseen_scaled(out, 0), exact);
    }

    /// #761 (review of #778): rows that scale to zero are dropped, not kept —
    /// the model rejects a zero-unit supply row (`Model::valid`), and the kept
    /// rows stopped the town replay of Ranger 425904011 with "invalid
    /// capability facts" on its first record.
    #[test]
    fn the_unseen_percent_drops_rows_that_scale_to_zero() {
        assert_eq!(unseen_scaled(vec![(HEAL, UNIT), (LIGHT, 2 * UNIT)], 0), Vec::new());
        assert_eq!(unseen_scaled(vec![(HEAL, 3 * UNIT)], 50), vec![(HEAL, 3 * UNIT / 2)]);
        assert_eq!(unseen_scaled(vec![(PHASE, UNIT)], 0), vec![(PHASE, UNIT)], "Phase Door is not scaled");
    }

    /// #761: the first `town_phase_reserve` Phase Doors are a requirement on
    /// top of the Phase Door curve: each worth the same up to the reserve,
    /// nothing more past it; off (weight 0) it adds nothing.
    #[test]
    fn the_phase_reserve_is_a_requirement_on_top_of_the_curve() {
        let w = 120 * UNIT;
        let mut m = Model { available: Vec::new(), packing: None, curves: (0..COUNT).map(|i| [i as i64, 0, UNIT, 0, 0]).collect(), supplies: Vec::new() };
        m.curves[PHASE] = [PHASE as i64, 180 * UNIT, 3600, 0, 0];
        let curve_only = m.gain(&[(PHASE, UNIT)]);
        assert_eq!(m.gain(&[(PHASE, UNIT), (PHASE_RESERVE, UNIT)]), curve_only, "reserve off: nothing added");
        m.curves[PHASE_RESERVE] = [PHASE_RESERVE as i64, w * 2, -2 * UNIT, 0, 0];
        assert_eq!(m.gain(&[(PHASE, UNIT), (PHASE_RESERVE, UNIT)]), curve_only + w, "a reserved scroll adds its share");
        assert_eq!(m.gain(&[(PHASE, 2 * UNIT), (PHASE_RESERVE, 2 * UNIT)]) - m.gain(&[(PHASE, 2 * UNIT)]), 2 * w);
        assert_eq!(m.gain(&[(PHASE_RESERVE, 3 * UNIT)]), 2 * w, "a third adds nothing to the reserve");
    }

    /// #987: the curves of seed 681096527's plan record at game turn 541
    /// (Elf Ranger, 14 HP, 109 gold in the Alchemist, 4b2c2fcf at the shipped
    /// settings). Each reserved Phase Door (180,000 on the reserve, 150 percent
    /// of the 120,000 escape weight) outbids the first Cure Light Wounds
    /// (70,588 on the healing curve and 100,000 on the healing reserve), the
    /// sixth scroll as well as the first. With the first-cure row the first
    /// cure outbids every reserved scroll; the second cure does not.
    /// Review of #1112, F1: the restoring-mushroom reserve is one copy on a row
    /// of its own: the first Vigor is worth the weight, the second nothing, a
    /// permanent stat potion keeps its whole value beside carried Vigor, and the
    /// Home counts one the same way.
    #[test]
    fn a_restoring_mushroom_is_a_reserve_of_one_and_not_a_permanent_gain() {
        let weight = 20 * UNIT;
        let mut m = Model { available: Vec::new(), packing: None, curves: (0..COUNT).map(|i| [i as i64, 0, UNIT, 0, 0]).collect(),
            supplies: vec![[PACK, 0, RESTORE_STAT_RESERVE as i64, UNIT], [HOME, 0, RESTORE_STAT_RESERVE as i64, UNIT],
                [PACK, 1, STATS as i64, UNIT]] };
        m.curves[RESTORE_STAT_RESERVE] = [RESTORE_STAT_RESERVE as i64, weight, -UNIT, 0, 0];
        m.curves[STATS] = [STATS as i64, 100 * UNIT, -UNIT, 0, 0];
        let vigor = |place, qty| KitItem { place, slot: 0, qty, ..item(place, 0, qty) };
        assert_eq!(m.gain(&[(RESTORE_STAT_RESERVE, UNIT)]), weight, "the first copy");
        m.curves[RESTORE_STAT_RESERVE][3] = UNIT;
        assert_eq!(m.gain(&[(RESTORE_STAT_RESERVE, UNIT)]), 0, "the second copy is worth nothing");
        assert_eq!(m.keep(&vigor(Place::Pack, 1)), weight, "carried, it is kept");
        // A Potion of Strength below 18/100 keeps its whole value beside it.
        assert_eq!(m.gain(&[(STATS, UNIT)]), 100 * UNIT);
        m.curves[RESTORE_STAT_RESERVE][3] = 5 * UNIT;
        assert_eq!(m.gain(&[(STATS, UNIT)]), 100 * UNIT, "five carried Vigor do not touch the stat row");
        // The Home counts the same one copy.
        m.curves[RESTORE_STAT_RESERVE][3] = 0;
        assert_eq!(m.reserve(&vigor(Place::Home, 1), 1, UNIT), weight);
        m.curves[RESTORE_STAT_RESERVE][4] = UNIT;
        assert_eq!(m.reserve(&vigor(Place::Home, 1), 1, UNIT), 0);
    }

    #[test]
    fn the_first_cure_comes_before_the_phase_door_reserve() {
        let mut m = Model { available: Vec::new(), packing: None, curves: (0..COUNT).map(|i| [i as i64, 0, UNIT, 0, 0]).collect(), supplies: Vec::new() };
        m.curves[HEAL] = [HEAL as i64, 240_000, 33_600, 0, 0];
        m.curves[HEAL_RESERVE] = [HEAL_RESERVE as i64, 200_000, -28_000, 0, 0];
        m.curves[PHASE] = [PHASE as i64, 180_000, 3_600, 0, 0];
        m.curves[PHASE_RESERVE] = [PHASE_RESERVE as i64, 1_800_000, -10 * UNIT, 0, 0];
        let clw = |n: i64| vec![(HEAL, 14_000 * n), (HEAL_RESERVE, 14_000 * n), (FIRST_CURE, n * UNIT)];
        let phase = |n: i64| vec![(PHASE, n * UNIT), (PHASE_RESERVE, n * UNIT)];
        let first_clw = m.gain(&clw(1));
        assert_eq!(first_clw, 70_588 + 100_000);
        let sixth_phase = m.gain(&phase(6)) - m.gain(&phase(5));
        assert!(sixth_phase > first_clw, "today: the sixth Phase Door ({sixth_phase}) outbids the first cure ({first_clw})");
        assert!(m.gain(&phase(1)) > first_clw);
        // town_first_cure = 1 at 200 percent of the escape weight.
        m.curves[FIRST_CURE] = [FIRST_CURE as i64, 240_000, -UNIT, 0, 0];
        let first_clw = m.gain(&clw(1));
        assert_eq!(first_clw, 70_588 + 100_000 + 240_000);
        assert!(first_clw > m.gain(&phase(1)), "the first cure outbids the first reserved Phase Door");
        let second_clw = m.gain(&clw(2)) - first_clw;
        assert!(second_clw < sixth_phase, "the second cure ({second_clw}) still waits for the reserve");
        // town_first_cure = 2: each of the first two copies adds 240,000 on the
        // row, a third nothing.
        m.curves[FIRST_CURE] = [FIRST_CURE as i64, 480_000, -2 * UNIT, 0, 0];
        let row = |m: &Model, n: i64| m.gain(&[(FIRST_CURE, n * UNIT)]);
        assert_eq!(row(&m, 1), 240_000);
        assert_eq!(row(&m, 2) - row(&m, 1), 240_000);
        assert_eq!(row(&m, 3), row(&m, 2), "a third cure adds nothing on the row");
    }

    /// #859 (owner: "make it be 110 by default, so that they buy a few"):
    /// the scale stretches the Recall curve; 100 is the curve before it.
    #[test]
    fn the_recall_curve_values_every_scroll_less_than_the_last() {
        let (trip, walk) = (500 * UNIT, 80 * UNIT);
        assert_eq!(recall_curve(trip, walk, 1, 0), ((trip, -UNIT), None), "0: the #557 requirement");
        assert_eq!(recall_curve(trip, walk, 0, 0), ((walk, UNIT), None), "0: the walk curve");
        let mut m = Model { available: Vec::new(), packing: None, curves: (0..COUNT).map(|i| [i as i64, 0, UNIT, 0, 0]).collect(), supplies: Vec::new() };
        let scrolls = |m: &Model, n: i64| m.gain(&[(RECALL, n * UNIT), (RECALL_RESERVE, n * UNIT)]);
        for scale in [100, 110, 200] {
            let ((w, d), reserve) = recall_curve(trip, walk, 1, scale);
            m.curves[RECALL] = [RECALL as i64, w, d, 0, 0];
            let (rw, rd) = reserve.unwrap();
            m.curves[RECALL_RESERVE] = [RECALL_RESERVE as i64, rw, rd, 0, 0];
            let gains: Vec<i64> = (1..=5).map(|n| scrolls(&m, n) - scrolls(&m, n - 1)).collect();
            assert!(gains[0] > trip, "{scale}: the first carries the reserve and the curve: {gains:?}");
            assert!(gains.windows(2).all(|g| g[1] < g[0] && g[1] > 0), "{scale}: each less, never nothing: {gains:?}");
        }
        let ((w110, _), _) = recall_curve(trip, walk, 1, 110);
        let ((w200, _), _) = recall_curve(trip, walk, 1, 200);
        assert!(w200 > w110, "a higher scale values the spares more");
        let (_, reserve) = recall_curve(trip, walk, 0, 110);
        assert_eq!(reserve, Some((0, UNIT)), "no reserve: an empty row");
    }

    /// #863 (owner: "better 4 cure poison, 4 detect invisible and 3 remove
    /// curse in the pack and 20 light wounds than 40 light wound potions"):
    /// with 20 Cure Light Wounds carried, the first copies of each remedy are
    /// worth more than the 21st Cure Light Wounds; past a couple they are
    /// worth nothing.
    #[test]
    fn the_first_remedies_are_worth_more_than_the_21st_cure_light_wounds() {
        // The numbers `observe` makes at CL5, DL3, 100 HP: exposure 780, the
        // trip weight 50 x 1000, healing at the shipped 125 percent scale,
        // and a Cure Light Wounds worth 6.06 HP of speed-weighted units.
        let exposure = 780;
        let trip = 50 * exposure.max(UNIT);
        let mut m = Model { available: Vec::new(), packing: None, curves: (0..COUNT).map(|i| [i as i64, 0, UNIT, 0, 0]).collect(), supplies: Vec::new() };
        let heal = 100 * exposure * 125 / 100;
        m.curves[HEAL] = [HEAL as i64, heal, heal, 20 * 6060, 0];
        let clw = 6060;
        let twenty_first = m.gain(&[(HEAL, clw)]);
        assert!(twenty_first > 0, "a copy is worth something: {twenty_first}");
        let (w, d) = prepared_row(trip, 8, 2);
        for (_, row) in PREPARED { m.curves[row] = [row as i64, w, d, 0, 0]; }
        for (cap, row) in PREPARED {
            let gains: Vec<i64> = (1..=4).map(|n| m.gain(&[(row, n * UNIT)]) - m.gain(&[(row, (n - 1) * UNIT)])).collect();
            assert!(gains[0] > 2 * twenty_first && gains[1] > 2 * twenty_first, "capability {cap}: the target copies {gains:?} beat the 21st CLW {twenty_first}");
            assert_eq!(gains[0], gains[1], "capability {cap}: each target copy is worth the same");
            assert_eq!(gains[2..], [0, 0], "capability {cap}: nothing past the target");
        }
        assert_eq!(prepared_row(trip, 0, 2).0, 0, "0 percent: no weight");
        assert_eq!(prepared_row(trip, 8, 0), (scale_percent(trip, 8), -UNIT), "at least one copy");
        assert_eq!(prepared_row(trip, 8, 4), (4 * scale_percent(trip, 8), -4 * UNIT), "the same value a copy, whatever the target");
    }

    fn staple_model() -> Model {
        let mut m = Model { available: Vec::new(), packing: None, curves: (0..COUNT).map(|i| [i as i64, 0, UNIT, 0, 0]).collect(), supplies: Vec::new() };
        m.curves[HEAL] = [HEAL as i64, 97_500, 97_500, 0, 0];
        m.curves[PHASE] = [PHASE as i64, 180 * UNIT, 3600, 0, 0];
        m.curves[THROWN_OIL] = [THROWN_OIL as i64, 40 * UNIT, 10 * UNIT, 0, 0];
        m.curves[FOOD] = [FOOD as i64, 100_000, 150 * UNIT, 0, 0];
        m.curves[LIGHT] = [LIGHT as i64, 100_000, 40_000 * UNIT, 0, 0];
        m
    }

    /// #863 (owner: "make staple objects start losing value"; "it must be a
    /// decaying curve"): the free copies of each staple are valued as before,
    /// the next keeps the decay percent of the marginal value, the one after
    /// that of that, and so on: never nothing, each less than the one before.
    /// An unset row (a positive demand) is the plain curve.
    #[test]
    fn staples_decay_after_their_free_copies() {
        let (clw, csw, ccw) = (6060, 12_000, 18_000);
        let staples = [(PHASE, STAPLE_PHASE, UNIT, 6), (THROWN_OIL, STAPLE_OIL, UNIT, 6),
            (FOOD, STAPLE_FOOD, 30 * UNIT, 4), (LIGHT, STAPLE_LIGHT, 5000 * UNIT, 4)];
        let mut m = staple_model();
        let marginal = |m: &Model, cap: usize, unit: i64, n: i64| m.gain(&[(cap, n * unit)]) - m.gain(&[(cap, (n - 1) * unit)]);
        for (cap, row, unit, free) in staples {
            let plain: Vec<i64> = (1..=14).map(|n| marginal(&m, cap, unit, n)).collect();
            m.curves[row] = [row as i64, knee_row(80, unit), -free * unit, 0, 0];
            let kneed: Vec<i64> = (1..=14).map(|n| marginal(&m, cap, unit, n)).collect();
            let free = free as usize;
            assert_eq!(&kneed[..free], &plain[..free], "capability {cap}: the free copies are as before");
            assert!((kneed[free] as f64 - plain[free] as f64 * 0.8).abs() <= plain[free] as f64 * 0.05 + 2.0,
                "capability {cap}: the first copy past them keeps 80 percent: {} vs {}", kneed[free], plain[free]);
            for n in free..14 {
                assert!(kneed[n] > 0, "capability {cap}: copy {} is still worth something", n + 1);
                assert!(kneed[n] < plain[n], "capability {cap}: copy {} is worth less than plain", n + 1);
                if n > free { assert!(kneed[n] < kneed[n - 1], "capability {cap}: each less than the one before: {kneed:?}"); }
            }
            m.curves[row] = [row as i64, 0, UNIT, 0, 0];
        }
        assert_eq!(decayed(5_000, 10_000, 1000, 80), 5_000, "under the knee");
        assert_eq!(decayed(11_000, 10_000, 1000, 80), 10_800);
        assert_eq!(decayed(12_000, 10_000, 1000, 80), 11_440);
        assert_eq!(decayed(12_500, 10_000, 1000, 100), 12_500, "100 percent: no decay");
        // Each healing potion has its own knee on the shared curve.
        let mut m = staple_model();
        let kinds = [(STAPLE_CLW, clw, 6), (STAPLE_CSW, csw, 4), (STAPLE_CCW, ccw, 2)];
        let one = |m: &Model, row: usize, heal: i64, carried: i64| {
            let mut m = m.clone();
            m.curves[HEAL][3] = carried * heal;
            m.curves[row][3] = carried * UNIT;
            m.gain(&[(HEAL, heal), (row, UNIT)])
        };
        let plain: Vec<i64> = kinds.iter().map(|&(_, heal, _)| m.gain(&[(HEAL, heal)])).collect();
        for &(row, heal, free) in &kinds { m.curves[row] = [row as i64, knee_row(80, heal), -free * UNIT, 0, 0]; }
        for (&(row, heal, free), plain) in kinds.iter().zip(&plain) {
            assert_eq!(one(&m, row, heal, 0), *plain, "the first potion is as before");
            let mut last_free = staple_model(); last_free.curves[HEAL][3] = (free - 1) * heal;
            assert_eq!(one(&m, row, heal, free - 1), last_free.gain(&[(HEAL, heal)]), "the last free potion is as before");
            let next = one(&m, row, heal, free);
            let mut p = staple_model(); p.curves[HEAL][3] = free * heal;
            let plain_next = p.gain(&[(HEAL, heal)]);
            assert!(next > 0 && (next as f64) < plain_next as f64 * 0.9, "kind {row}: the copy past the knee is worth less: {next} vs {plain_next}");
        }
        // Copies carried count: 20 carried Cure Light Wounds, the 21st is worth
        // a tenth of its plain value, and the 3rd Remove Curse is worth more.
        let plain_21st = { let mut p = staple_model(); p.curves[HEAL][3] = 20 * clw; p.gain(&[(HEAL, clw)]) };
        let twenty_first = one(&m, STAPLE_CLW, clw, 20);
        assert!(twenty_first * 10 < plain_21st * 2, "the 21st: {twenty_first} vs {plain_21st}");
        let (w, d) = prepared_row(50 * 1000, 8, 2);
        m.curves[PREP_CURSE] = [PREP_CURSE as i64, w, d, 0, 0];
        let second_remove_curse = m.gain(&[(PREP_CURSE, 2 * UNIT)]) - m.gain(&[(PREP_CURSE, UNIT)]);
        assert!(second_remove_curse > twenty_first, "the 2nd Remove Curse {second_remove_curse} beats the 21st Cure Light Wounds {twenty_first}");
        // The owner's pack: 20 Cure Light Wounds, 4 Detect Invisible, 2 Remove Curse.
        let (w, d) = prepared_row(50 * 1000, 8, 4);
        m.curves[PREP_INVISIBLE] = [PREP_INVISIBLE as i64, w, d, 0, 0];
        let fourth_detect = m.gain(&[(PREP_INVISIBLE, 4 * UNIT)]) - m.gain(&[(PREP_INVISIBLE, 3 * UNIT)]);
        assert!(fourth_detect > twenty_first, "the 4th Detect Invisible {fourth_detect} beats the 21st Cure Light Wounds {twenty_first}");
        assert_eq!(m.gain(&[(PREP_INVISIBLE, 5 * UNIT)]) - m.gain(&[(PREP_INVISIBLE, 4 * UNIT)]), 0, "the 5th is worth nothing");
    }

    /// #1134 (owner: "make the town planner start buying CCW and cure poison in
    /// the same way that they buy detect invisible"): a prepared row prices a
    /// copy, not a gold piece. At the shared percent the first Neutralize
    /// Poison (75 gold) is worth less per gold than the first Detect Invisible
    /// (15 gold); at five times the percent the same; the CCW row (200 gold)
    /// needs fourteen times (200/15 = 13.3). Past its copies a row is worth nothing.
    #[test]
    fn a_remedy_of_its_own_percent_buys_dear_cures_with_spare_gold() {
        let mut m = Model { available: Vec::new(), packing: None, curves: (0..COUNT).map(|i| [i as i64, 0, UNIT, 0, 0]).collect(), supplies: Vec::new() };
        let first = |m: &mut Model, row: usize, percent: i32, copies: i32| {
            let (w, d) = prepared_row(50 * 1000, percent, copies);
            m.curves[row] = [row as i64, w, d, 0, 0];
            m.gain(&[(row, UNIT)])
        };
        let detect = first(&mut m, PREP_INVISIBLE, 8, 4);
        let shared = first(&mut m, PREP_POISON, 8, 3);
        assert!(shared * 15 < detect * 75, "shared percent: Neutralize Poison {shared}/75 below Detect Invisible {detect}/15");
        let own = first(&mut m, PREP_POISON, 40, 3);
        assert!(own * 15 >= detect * 75, "five times: Neutralize Poison {own}/75 at least Detect Invisible {detect}/15");
        let ccw = first(&mut m, PREP_CCW, 8 * 14, 2);
        assert!(ccw * 15 >= detect * 200, "fourteen times: CCW {ccw}/200 at least Detect Invisible {detect}/15");
        assert_eq!(m.gain(&[(PREP_CCW, 3 * UNIT)]) - m.gain(&[(PREP_CCW, 2 * UNIT)]), 0, "the 3rd CCW past 2 copies is worth nothing");
        assert_eq!(PREP_CCW, DEV_CONTROL + 1);
        assert_eq!(PREP_NEUTRALIZE, PREP_CCW + 1);
        assert_eq!(RESTORE_STAT_RESERVE, PREP_NEUTRALIZE + 1);
        assert_eq!(NAMES[PREP_CCW], "prepared: Cure Critical Wounds");
        assert_eq!(NAMES[PREP_NEUTRALIZE], "prepared: Neutralize Poison");
        let neutralize = first(&mut m, PREP_NEUTRALIZE, 40, 2);
        assert!(neutralize * 15 >= detect * 75, "its own row at five times: Neutralize Poison {neutralize}/75 at least Detect Invisible {detect}/15");
        assert_eq!(m.gain(&[(PREP_NEUTRALIZE, 3 * UNIT)]) - m.gain(&[(PREP_NEUTRALIZE, 2 * UNIT)]), 0, "the 3rd past 2 copies is worth nothing");
    }

    /// Owner, 2026-11-29: Cure Critical Wounds "works as Word of Recall": past
    /// the row's copies each potion is worth less than the last and never
    /// nothing, and 0 is the ceiling #1134 left.
    #[test]
    fn the_ccw_tail_values_every_copy_less_than_the_last() {
        let (w, target) = (112 * UNIT, 2 * UNIT);
        assert_eq!(prepared_tail(w, target, 3 * UNIT, 0), 0, "0: the ceiling");
        assert_eq!(prepared_tail(w, target, 2 * UNIT, 50), 0, "nothing at the requirement itself");
        let tail = |copies: i64, percent: i32| prepared_tail(w, target, (2 + copies) * UNIT, percent);
        let gains: Vec<i64> = (1..=4).map(|n| tail(n, 50) - tail(n - 1, 50)).collect();
        assert!(gains[0] > 0 && gains.windows(2).all(|g| g[1] < g[0] && g[1] > 0), "each less, never nothing: {gains:?}");
        assert!(gains[0] < w / 2 / 2, "a copy past the requirement is worth less than one inside it: {gains:?}");
        assert!(tail(1, 100) > tail(1, 50), "a larger percent values the tail more");
        assert!(tail(4, 50) < scale_percent(w, 50), "the tail saturates below its percent of the row");
        let mut m = Model { available: Vec::new(), packing: None, curves: (0..COUNT).map(|i| [i as i64, 0, UNIT, 0, 0]).collect(), supplies: Vec::new() };
        let (rw, rd) = prepared_row(50 * UNIT, 112, 2);
        m.curves[PREP_CCW] = [PREP_CCW as i64, rw, rd, 0, 0];
        assert_eq!(m.gain(&[(PREP_CCW, 3 * UNIT)]) - m.gain(&[(PREP_CCW, 2 * UNIT)]), 0, "the shipped-off tail leaves the ceiling as #1134 had it");
    }

    /// Owner, 2026-11-29: "we need to have curves for all of these": every
    /// prepared row takes the shared tail percent, Cure Critical Wounds its own
    /// when it has one, and no other row is a prepared row.
    #[test]
    fn every_prepared_row_has_a_tail() {
        for row in [PREP_POISON, PREP_CURSE, PREP_CONFUSION, PREP_FEAR, PREP_NEUTRALIZE] {
            assert_eq!(prepared_tail_percent(row as i64, 50, 25, 0), Some(25), "{}: the shared percent", NAMES[row]);
            assert_eq!(prepared_tail_percent(row as i64, 0, 0, 0), Some(0), "{}: off", NAMES[row]);
        }
        assert_eq!(prepared_tail_percent(PREP_INVISIBLE as i64, 50, 25, 0), Some(0), "#1433: Detect Invisible takes no tail");
        assert_eq!(prepared_tail_percent(PREP_INVISIBLE as i64, 50, 25, 25), Some(25), "a plan before #1433: the shared one");
        assert_eq!(prepared_tail_percent(PREP_CCW as i64, 50, 25, 0), Some(50), "Cure Critical Wounds: its resolved percent");
        assert_eq!(prepared_tail_percent(PREP_CCW as i64, 0, 25, 0), Some(0), "none while its gate holds");
        for row in [RECALL, RECALL_RESERVE, PHASE_RESERVE, FIRST_CURE, DEV_ATTACK, RESTORE_STAT_RESERVE] {
            assert_eq!(prepared_tail_percent(row as i64, 50, 25, 25), None, "{} is not a prepared row", NAMES[row]);
        }
    }

    /// Review of #1478, P2: the early Cure Critical Wounds target (from DL5) is not
    /// a mandatory carry floor. Three carried, a floor of three: all three stay
    /// as before; with the early target only the copies the row protected before
    /// (none, or its prepared copies) stay, the rest take the normal comparison.
    #[test]
    fn the_early_ccw_target_is_not_a_hard_floor() {
        let mut m = model();
        m.supplies.push([PACK, 0, PREP_CCW as i64, UNIT]);
        m.curves[PREP_CCW] = [PREP_CCW as i64, 168 * UNIT, -3 * UNIT, 3 * UNIT, 0];
        let stack = item(Place::Pack, 0, 3);
        assert_eq!(m.reserve_keep(&stack), 3, "no early target: the row is a floor, as before");
        m.curves[TAIL_POLICY] = [TAIL_POLICY as i64, 0, UNIT, 0, 0];
        assert_eq!(m.reserve_keep(&stack), 3, "a policy row without an early target: still a floor");
        m.curves[TAIL_POLICY][2] = UNIT + 1;
        assert_eq!(m.reserve_keep(&stack), 0, "early, none protected: all three can go");
        m.curves[TAIL_POLICY][2] = UNIT + 1 + 2;
        assert_eq!(m.reserve_keep(&stack), 2, "early, its two prepared copies protected");
        assert!(m.keep(&stack) > 0, "the copies still carry their value, so the comparison keeps them");
    }

    /// Review of #1478, P2: the hard target counts across the pack. Three
    /// carried in stacks of two and one (different inscriptions), an early target
    /// of three and two copies hard: the two together protect two, not three.
    #[test]
    fn the_hard_ccw_target_counts_across_stacks() {
        let mut m = model();
        m.supplies.push([PACK, 0, PREP_CCW as i64, UNIT]);
        m.supplies.push([PACK, 1, PREP_CCW as i64, UNIT]);
        m.curves[PREP_CCW] = [PREP_CCW as i64, 168 * UNIT, -3 * UNIT, 3 * UNIT, 0];
        m.curves[TAIL_POLICY] = [TAIL_POLICY as i64, 0, UNIT + 1 + 2, 0, 0];
        let (two, one) = (item(Place::Pack, 0, 2), item(Place::Pack, 1, 1));
        assert_eq!((m.reserve_keep(&two), m.reserve_keep(&one)), (1, 0), "two copies hard in all, not three");
        m.curves[TAIL_POLICY][2] = UNIT;
        assert_eq!((m.reserve_keep(&two), m.reserve_keep(&one)), (2, 1), "no early target: all three, as before");
    }

    /// Review of #1474, P2: the Cure Critical Wounds tail waits for the Recall
    /// gate. With the departure floor funding the row's first three copies, the
    /// fourth adds nothing while the gate holds and something once it clears.
    #[test]
    fn the_ccw_tail_waits_for_the_recall_gate() {
        assert_eq!(ccw_tail_percent(false, 50, 25), 0, "the gate holds: none");
        assert_eq!(ccw_tail_percent(false, 0, 25), 0, "the gate holds: not even the shared one");
        assert_eq!(ccw_tail_percent(true, 50, 25), 50, "paid: its own");
        assert_eq!(ccw_tail_percent(true, 0, 25), 25, "paid, no own percent: the shared one");
        let mut m = Model { available: Vec::new(), packing: None, curves: (0..COUNT).map(|i| [i as i64, 0, UNIT, 0, 0]).collect(), supplies: Vec::new() };
        let (w, d) = prepared_row(50 * UNIT, 112, 3);
        m.curves[PREP_CCW] = [PREP_CCW as i64, w, d, 0, 0];
        let fourth = |m: &Model| m.gain(&[(PREP_CCW, 4 * UNIT)]) - m.gain(&[(PREP_CCW, 3 * UNIT)]);
        let third = m.gain(&[(PREP_CCW, 3 * UNIT)]) - m.gain(&[(PREP_CCW, 2 * UNIT)]);
        for gate_holds in [true, false] {
            m.curves[TAIL_POLICY] = [TAIL_POLICY as i64, i64::from(ccw_tail_percent(!gate_holds, 50, 25)), UNIT, 25, 25];
            if gate_holds { assert_eq!(fourth(&m), 0, "the fourth potion adds nothing before the gate clears"); }
            else { assert!(fourth(&m) > 0 && fourth(&m) < third, "after: something, less than the third: {} {third}", fourth(&m)); }
        }
        assert!(third > 0, "the floor's first three copies are funded either way");
    }

    /// #1504 (owner, 2026-11-29: "increase the value of multi cure devices"): a
    /// ware's bonus is one unit for each affliction it answers after the first,
    /// at most four, and a ware that answers one affliction gets none.
    #[test]
    fn a_multi_cure_ware_is_counted_by_the_afflictions_past_the_first() {
        let sup = |caps: &[usize]| -> Vec<(usize, i64)> { caps.iter().map(|&c| (c, UNIT)).collect() };
        assert_eq!(multicure_extra(&sup(&[])), 0, "nothing");
        assert_eq!(multicure_extra(&sup(&[POISON, PREP_POISON])), 0, "one affliction and its prepared row");
        assert_eq!(multicure_extra(&sup(&[POISON, CONFUSION])), 1);
        assert_eq!(multicure_extra(&sup(&[POISON, CONFUSION, BLIND, CUT, STUN, PREP_POISON, PREP_CONFUSION])), 4, "a Staff of Curing");
        assert_eq!(multicure_extra(&sup(&[POISON, CONFUSION, BLIND, CUT, STUN, FEAR])), 4, "at most the target");
        assert_eq!(multicure_extra(&[(POISON, 0), (CONFUSION, UNIT)]), 0, "a zero supply is not an answer");
        assert_eq!(multicure_extra(&sup(&[HEAL, WOUNDS, PHASE])), 0, "healing is not an affliction here");
    }

    /// #1504: the bonus row is a requirement with a ceiling, after the policy row
    /// so a record scored before it keeps every row where it was, and a model
    /// without it (every older record) is still valid.
    #[test]
    fn the_multi_cure_bonus_has_a_ceiling_and_its_own_place() {
        assert_eq!(MULTI_CURE, TAIL_POLICY + 1, "after the policy row");
        assert_eq!(NAMES[TAIL_POLICY], "tail policy");
        assert_eq!(NAMES[MULTI_CURE], "multi-cure bonus");
        let mut m = Model { available: Vec::new(), packing: None, curves: (0..COUNT).map(|i| [i as i64, 0, UNIT, 0, 0]).collect(), supplies: Vec::new() };
        m.curves[MULTI_CURE] = [MULTI_CURE as i64, 400, -MULTICURE_TARGET * UNIT, 0, 0];
        let extras = |m: &Model, n: i64| m.gain(&[(MULTI_CURE, n * UNIT)]);
        assert_eq!((extras(&m, 1), extras(&m, 2), extras(&m, 4)), (100, 200, 400), "each extra affliction the same");
        assert_eq!(extras(&m, 8), 400, "a ceiling: a second device adds nothing past the target");
        m.curves[MULTI_CURE][1] = 0;
        assert_eq!(extras(&m, 4), 0, "weight 0 while the dear rows are not paid");
        assert!(m.valid());
        m.curves.truncate(TAIL_POLICY + 1);
        assert!(m.valid(), "an older record has no bonus row");
        assert_eq!(m.tails(), [0; 4]);
    }

    /// #1503, owner: the curves stop. Gold left unspent is worth nothing, and the
    /// curve alone still values a copy past any count a little (that is what let a
    /// rich Borg stock up); the cap offers no more.
    #[test]
    fn the_phase_door_curve_never_ends_so_the_cap_does() {
        let mut m = Model { available: Vec::new(), packing: None, curves: (0..COUNT).map(|i| [i as i64, 0, UNIT, 0, 0]).collect(), supplies: Vec::new() };
        m.curves[PHASE] = [PHASE as i64, 187_500 * UNIT, UNIT, 0, 0];
        m.curves[STAPLE_PHASE] = [STAPLE_PHASE as i64, knee_row(80, UNIT), -6 * UNIT, 0, 0];
        let marginal = |m: &Model, n: i64| m.value(PHASE, &m.curves[PHASE], (n + 1) * UNIT) - m.value(PHASE, &m.curves[PHASE], n * UNIT);
        assert!(marginal(&m, 25) > 0, "the 26th Phase Door is still worth something, so a rich Borg buys it");
        assert!(marginal(&m, 25) * 100 < marginal(&m, 6), "though under a hundredth of the 7th");
    }

    /// #1503, owner: what a Borg has to spend raises the copies it wants, not
    /// linearly: nothing up to the threshold, half the extra copies at twice it,
    /// nine tenths at four times, never more than the copies.
    #[test]
    fn wealth_raises_the_copies_wanted_gently_and_saturates() {
        assert_eq!(wealth_copies(100_000, 0, 4), 0, "off without a threshold");
        assert_eq!(wealth_copies(100_000, 3000, 0), 0, "off without copies");
        assert_eq!(wealth_copies(3000, 3000, 4), 0, "nothing at the threshold");
        assert_eq!(wealth_copies(2000, 3000, 4), 0, "nor below it");
        assert_eq!(wealth_copies(3600, 3000, 4), 0, "a little past it, still none");
        assert_eq!(wealth_copies(6000, 3000, 4), 2, "half at twice the threshold");
        assert_eq!(wealth_copies(15_000, 3000, 4), 4, "all of them well past it");
        assert_eq!(wealth_copies(100_000_000, 3000, 4), 4, "never more");
        let rises: Vec<i32> = [3500, 4500, 5500, 7000, 9000, 15_000].iter().map(|&g| wealth_copies(g, 3000, 8)).collect();
        assert!(rises.windows(2).all(|w| w[0] <= w[1]) && rises[0] == 0 && rises[5] == 8, "monotone: {rises:?}");
    }

    /// #1503, owner: every object rises in value with the purse, each category on its
    /// own ramp, the staples (knee rows) and the policy rows not at all. Affliction
    /// cures, Recall, the teleports, the resists, speed, the stat potions, restore
    /// life levels, enchantment and identification are all in a category.
    #[test]
    fn every_row_weighs_more_with_a_large_purse_by_category_except_knees_and_policies() {
        let mut m = Model { available: Vec::new(), packing: None, curves: (0..COUNT).map(|i| [i as i64, 1000, UNIT, 0, 0]).collect(), supplies: Vec::new() };
        let before = m.curves.clone();
        scale_for_wealth(&mut m, [0; WEALTH_CATEGORIES]);
        assert_eq!(m.curves, before, "0 = off");
        let percents = [10, 20, 30, 40, 50, 60, 70, 80];
        scale_for_wealth(&mut m, percents);
        for id in 0..COUNT {
            let want = match wealth_category(id) { Some(c) => 1000 + 10 * percents[c], None => 1000 };
            assert_eq!(m.curves[id][1], want, "{} ({id})", NAMES[id]);
        }
        for (id, c) in [(HEAL, 0), (PREP_CCW, 0), (EXPERIENCE, 0), (RESTORE_LIFE_RESERVE, 0),
            (POISON, 1), (CONFUSION, 1), (BLIND, 1), (FEAR, 1), (CUT, 1), (STUN, 1), (CURSE, 1), (PREP_CONFUSION, 1), (PREP_FEAR, 1), (PREP_CURSE, 1),
            (PHASE, 2), (RECALL, 2), (TELEPORT, 2), (LEVEL, 2), (FIRE, 3), (RESPOIS, 3), (BUFF, 3), (SPEED, 4), (STATS, 5), (STATS + 4, 5),
            (ENCHANT, 6), (IDENTIFY, 6), (RECHARGE, 6), (GAIN_EXPERIENCE, 6), (RESTORE_STAT_RESERVE, 6), (BOOKS, 6),
            (LIGHT, 7), (FOOD, 7), (ATTACK, 7), (MONSTERS, 7), (INVISIBLE, 7)] {
            assert_eq!(wealth_category(id), Some(c), "{}", NAMES[id]);
        }
        for id in [STAPLE_CLW, STAPLE_CSW, STAPLE_CCW, STAPLE_PHASE, STAPLE_OIL, STAPLE_FOOD, STAPLE_LIGHT, PREP_POISON, PREP_NEUTRALIZE, TAIL_POLICY, MULTI_CURE, WEALTH_POLICY] {
            assert_eq!(wealth_category(id), None, "{} is not scaled", NAMES[id]);
        }
        m.curves[PHASE][1] = 0;
        scale_for_wealth(&mut m, percents);
        assert_eq!(m.curves[PHASE][1], 0, "a row with no weight stays without");
    }

    /// #1503 (owner: the curve is more important than the threshold): the steepness
    /// sets only how sharply the ramp turns: always nothing at `from`, half at twice
    /// `from`, rising with the purse, never past the maximum.
    #[test]
    fn the_ramp_steepness_changes_the_turn_not_the_half_point() {
        for k in 1..=4 {
            assert_eq!(wealth_ramp_k(3000, 3000, 100, k), 0, "k {k}: nothing at the threshold");
            assert_eq!(wealth_ramp_k(6000, 3000, 100, k), 50, "k {k}: half at twice the threshold");
            let r: Vec<i64> = [3500, 4500, 6000, 9000, 15_000, 60_000].iter().map(|&g| wealth_ramp_k(g, 3000, 100, k)).collect();
            assert!(r.windows(2).all(|w| w[0] <= w[1]) && r[5] <= 100, "k {k}: monotone and bounded: {r:?}");
        }
        let early = |k| wealth_ramp_k(4500, 3000, 100, k);
        assert!(early(1) > early(2) && early(2) > early(3) && early(3) >= early(4), "a steeper k starts later");
        let late = |k| wealth_ramp_k(12_000, 3000, 100, k);
        assert!(late(1) < late(2) && late(2) < late(3) && late(3) < late(4), "and saturates sooner");
        assert_eq!(wealth_ramp_k(6000, 3000, 100, 9), wealth_ramp_k(6000, 3000, 100, 4), "k is clamped to 1..=4");
    }

    /// Review of f5969fed, P2: the ramp is bounded at the top of the accepted range.
    /// A 1 gold threshold, a purse of 200,000,001 and the steepest power overflowed
    /// the intermediate product; every power now saturates at the maximum.
    #[test]
    fn the_ramp_does_not_overflow_at_the_edge_of_the_accepted_range() {
        for k in 1..=4 {
            for (gold, from) in [(200_000_001, 1), (i64::MAX, 1), (10_000_000, 1), (200_000_001, 1000), (i64::MAX, 3)] {
                let r = wealth_ramp_k(gold, from, 10_000, k);
                assert!((9990..=10_000).contains(&r), "k {k}, purse {gold}, threshold {from}: {r}");
            }
        }
        assert_eq!(wealth_ramp_k(2, 1, 100, 4), 50, "and the half point is exact at twice the threshold");
    }

    /// #1503: the gear weight's rise travels in the model's own row, after the
    /// multi-cure row; an older model has none and gets 0.
    #[test]
    fn the_gear_percent_travels_in_the_model() {
        assert_eq!(WEALTH_POLICY, MULTI_CURE + 1);
        assert_eq!(NAMES[WEALTH_POLICY], "wealth policy");
        let mut m = Model { available: Vec::new(), packing: None, curves: (0..TAIL_POLICY + 1).map(|i| [i as i64, 0, UNIT, 0, 0]).collect(), supplies: Vec::new() };
        assert_eq!(m.gear_percent(), 0, "an older record has no row");
        set_row(&mut m, [WEALTH_POLICY as i64, wealth_ramp(10_000, 5000, 100), UNIT, 0, 0]);
        assert_eq!(m.gear_percent(), 50, "half the percent at twice the threshold");
        assert!(m.valid() && m.curves.len() == WEALTH_POLICY + 1 && m.curves[MULTI_CURE][1] == 0, "the rows before it are defaults");
    }

    const T_CCW: i32 = 30;
    const T_CSW: i32 = 20;
    const T_CLW: i32 = 10;
    const T_NEUT: i32 = 40;
    const T_KINDS: TierKinds = TierKinds { ccw: T_CCW, csw: T_CSW, clw: T_CLW, neutralize: T_NEUT };

    fn tier_potion(shop: u8, sval: i32, price: i32, qty: i32) -> crate::borg_town_stock::Candidate {
        crate::borg_town_stock::Candidate { shop, slot: sval as u8, kind: sval as u32, tval: TV_POTION as u8, sval: sval as u8,
            price, qty, weight: 4, slots_cost: 1, stack_count: 0, class: 1 }
    }

    fn tier_facts(left: i64, target: i32) -> TierFacts {
        TierFacts { left, market: left, weight: 10_000, slots: 5, lesser: Vec::new(), home_moves: 5, target,
            carried_ccw: 0, carried_csw: 0 }
    }

    fn tier(wares: Vec<crate::borg_town_stock::Candidate>, f: TierFacts) -> CureTier {
        cure_tier_of(&Stock { candidates: wares, ..Stock::default() }, &f, 2000, 1000, T_KINDS)
    }

    fn stack(slot: u8, sval: i32, weight: i64) -> LesserStack { LesserStack { slot, sval, weight } }

    /// #1574 (owner: "over 2k, you just buy CCW. Once you are over 1k, no CLW, when you
    /// can buy CSW"): the tiers read the gold left; with the reserve covered and room
    /// to spare, the lesser kinds are not bought and nothing carried goes.
    #[test]
    fn the_cure_tiers_follow_the_gold_left() {
        let both = || vec![tier_potion(5, T_CSW, 80, 5), tier_potion(5, T_CCW, 230, 5)];
        assert_eq!(tier(both(), tier_facts(999, 2)), CureTier::default(), "below both thresholds");
        let carrying = TierFacts { lesser: vec![stack(0, T_CLW, 20)], ..tier_facts(1000, 2) };
        let over_1k = tier(both(), carrying.clone());
        assert_eq!((over_1k.capped, over_1k.allow, over_1k.discard), (vec![T_CLW], vec![], vec![]), "over 1k: no CLW, room to spare");
        let over_2k = tier(both(), TierFacts { left: 2000, ..carrying });
        assert_eq!((over_2k.capped, over_2k.discard), (vec![T_CSW, T_CLW, T_NEUT], vec![]), "over 2k: CCW only");
        let off = cure_tier_of(&Stock { candidates: both(), ..Stock::default() }, &tier_facts(100_000, 2), 0, 0, T_KINDS);
        assert_eq!(off, CureTier::default(), "0 = off");
    }

    /// Owner, 2026-11-30 ("only if there are spare slots, otherwise discard"); review of
    /// 48e12f72 (P2, 1): with no room for the replacement, the fewest stacks go, the
    /// least worth first, and only their weight is counted.
    #[test]
    fn only_the_stacks_the_replacement_needs_go() {
        let ccw = || vec![tier_potion(5, T_CCW, 230, 5)];
        let short = TierFacts { slots: 0, lesser: vec![stack(4, T_CLW, 4), stack(2, T_NEUT, 8), stack(1, T_CSW, 40)], ..tier_facts(3000, 2) };
        assert_eq!(tier(ccw(), short.clone()).discard, vec![4], "one slot: the CLW stack");
        let behind = TierFacts { slots: -1, ..short.clone() };
        assert_eq!(tier(ccw(), behind).discard, vec![4, 2], "two slots: CLW, then Neutralize Poison");
        // Two CCW weigh 8, 6 more than is left: the CLW stack frees only 4, the
        // Neutralize Poison alone 8 (review of 24a9dbdc, P2, 1: any subset, not a prefix).
        let heavy = TierFacts { weight: 2, ..short.clone() };
        assert_eq!(tier(ccw(), heavy).discard, vec![2], "one stack that frees enough, not two");
        let heavier = TierFacts { weight: -10, ..short.clone() };
        assert_eq!(tier(ccw(), heavier).discard, vec![1], "one heavy CSW stack before two lighter ones");
        let light = TierFacts { weight: -3, lesser: vec![stack(4, T_CLW, 4), stack(2, T_NEUT, 8), stack(1, T_CSW, 5)], ..short.clone() };
        assert_eq!(tier(ccw(), light).discard, vec![4, 2], "no single stack frees enough: the least worth pair");
        let hopeless = TierFacts { weight: -100, ..short.clone() };
        let t = tier(ccw(), hopeless);
        assert!(t.discard.is_empty() && t.capped == vec![T_CSW, T_CLW], "no fit: nothing goes, the fallback stays");
        // Review of badd525b (P3): no cutoff; a heavy stack past the 16th is found.
        let mut many: Vec<LesserStack> = (0..20).map(|i| stack(i, T_CLW, 1)).collect();
        many.push(stack(30, T_CSW, 50));
        let crowded = TierFacts { weight: -20, lesser: many, ..short.clone() };
        assert_eq!(tier(ccw(), crowded).discard, vec![30], "the one heavy stack at the end");
        let clw_tier = TierFacts { left: 1500, slots: 0, lesser: vec![stack(2, T_CSW, 4), stack(4, T_CLW, 4)], ..tier_facts(0, 2) };
        assert_eq!(tier(ccw(), clw_tier).discard, vec![4], "over 1k only CLW may go");
    }

    /// Reviews of df3b50ff (P2, 1) and 48e12f72 (P2, 3): not covered, the lesser kinds
    /// keep the copies of the plan that fills the most: two CSW in the one slot a CCW
    /// would take.
    #[test]
    fn the_fallback_fills_the_reserve_in_the_room_left() {
        let wares = vec![tier_potion(5, T_CCW, 230, 1), tier_potion(5, T_CSW, 80, 1), tier_potion(5, T_CLW, 20, 9)];
        let one_ccw = tier(wares, tier_facts(3000, 3));
        assert_eq!(one_ccw.capped, vec![T_CSW, T_CLW]);
        assert_eq!(one_ccw.allow, vec![(1, 1), (2, 1)], "the only CSW, and one CLW for the last copy");
        assert!(one_ccw.discard.is_empty(), "no replacement covers the reserve");
        let one_slot = TierFacts { slots: 1, ..tier_facts(3000, 2) };
        let t = tier(vec![tier_potion(5, T_CCW, 230, 1), tier_potion(5, T_CSW, 80, 5)], one_slot);
        assert_eq!(t.allow, vec![(1, 2)], "two CSW fill the reserve in one slot");
        assert!(t.capped.contains(&T_CCW), "and no CCW takes that slot first (review of 24a9dbdc, P2, 3)");
        let home_ccw = TierFacts { slots: 1, ..tier_facts(3000, 2) };
        let t = tier(vec![tier_potion(7, T_CCW, 0, 1), tier_potion(5, T_CSW, 80, 5)], home_ccw);
        let mut stock = Stock { candidates: vec![tier_potion(7, T_CCW, 0, 1), tier_potion(5, T_CSW, 80, 5)], ..Stock::default() };
        tier_stock(&mut stock, &t, &[]);
        assert_eq!(stock.candidates.iter().map(|c| c.qty).collect::<Vec<_>>(), vec![0, 2], "the Home CCW is not withdrawn");
        // Review of badd525b (P2): over 1k, a CLW-only plan blocks the Home CSW too.
        let wares = vec![tier_potion(7, T_CSW, 0, 1), tier_potion(5, T_CLW, 20, 2)];
        let t = tier(wares.clone(), TierFacts { left: 1500, slots: 1, ..tier_facts(0, 2) });
        let mut stock = Stock { candidates: wares, ..Stock::default() };
        tier_stock(&mut stock, &t, &[]);
        assert_eq!(stock.candidates.iter().map(|c| c.qty).collect::<Vec<_>>(), vec![0, 2], "two CLW, the CSW skipped");
        assert!(t.capped.contains(&T_CSW) && t.capped.contains(&T_CCW));
        let roomy = tier(vec![tier_potion(5, T_CCW, 230, 1), tier_potion(5, T_CSW, 80, 5)], tier_facts(3000, 2));
        assert!(!roomy.capped.contains(&T_CCW) && roomy.allow == vec![(1, 1)], "with room, CCW first and one CSW");
        let sold_out = tier(vec![tier_potion(5, T_CCW, 230, 0), tier_potion(5, T_CSW, 80, 5)], tier_facts(3000, 2));
        assert_eq!(sold_out.allow, vec![(1, 2)], "no CCW: two CSW");
    }

    /// Review of 30a5f200 (P2, 1): the allowance goes to the offers the count found
    /// acquirable, not to the first in stock order: a Black Market CSW past its budget
    /// gets none, the Home's free copy keeps it.
    #[test]
    fn the_allowance_goes_to_the_acquirable_offer() {
        let wares = vec![tier_potion(6, T_CSW, 900, 3), tier_potion(7, T_CSW, 0, 1)];
        let t = tier(wares.clone(), TierFacts { market: 500, ..tier_facts(3000, 1) });
        assert_eq!(t.allow, vec![(1, 1)], "the Home's copy");
        let mut stock = Stock { candidates: wares, ..Stock::default() };
        tier_stock(&mut stock, &t, &[]);
        assert_eq!(stock.candidates.iter().map(|c| c.qty).collect::<Vec<_>>(), vec![0, 1]);
    }

    /// Reviews of df3b50ff (P2, 2) and 30a5f200 (P2, 2): only what the visit can
    /// acquire counts: the Black Market's own budget, the weight and the pack slots past
    /// the departure room, and a Home move.
    #[test]
    fn only_an_acquirable_replacement_counts() {
        let market = TierFacts { market: 500, ..tier_facts(5000, 2) };
        assert_eq!(tier(vec![tier_potion(6, T_CCW, 900, 5)], market).capped.len(), 2, "the Black Market budget cannot pay");
        let home = vec![tier_potion(7, T_CCW, 0, 2)];
        assert_eq!(tier(home.clone(), tier_facts(2000, 2)).capped.len(), 3, "the Home's copies, with a move left");
        assert_eq!(tier(home, TierFacts { home_moves: 0, ..tier_facts(2000, 2) }).capped.len(), 2, "no Home move left");
        // Review of 24a9dbdc (P2, 2): each Home stack takes a move.
        let two_stacks = vec![crate::borg_town_stock::Candidate { slot: 1, ..tier_potion(7, T_CCW, 0, 1) },
            crate::borg_town_stock::Candidate { slot: 2, ..tier_potion(7, T_CCW, 0, 1) }];
        assert_eq!(tier(two_stacks.clone(), TierFacts { home_moves: 1, ..tier_facts(2000, 2) }).capped.len(), 2, "one move, one stack");
        assert_eq!(tier(two_stacks, TierFacts { home_moves: 2, ..tier_facts(2000, 2) }).capped.len(), 3, "two moves, both stacks");
        // One free slot and a two-slot departure room: one past it short; one lesser
        // stack going leaves no slot for a new CCW stack, two do.
        let full = TierFacts { slots: -1, lesser: vec![stack(3, T_CLW, 4)], ..tier_facts(5000, 2) };
        assert!(tier(vec![tier_potion(5, T_CCW, 230, 5)], full.clone()).discard.is_empty(), "the new stack still does not fit");
        let two = TierFacts { lesser: vec![stack(3, T_CLW, 4), stack(5, T_CLW, 4)], ..full.clone() };
        assert_eq!(tier(vec![tier_potion(5, T_CCW, 230, 5)], two).discard, vec![3, 5], "two stacks free the slot");
        let stacking = crate::borg_town_stock::Candidate { slots_cost: 0, ..tier_potion(5, T_CCW, 230, 5) };
        assert_eq!(tier(vec![stacking], full).discard, vec![3], "a copy that stacks needs only the room the pack lacks");
    }

    /// #1621 (A4·1): the weight left decides whether a carried lesser stack must go
    /// for the replacement. With no weight left the CLW goes to make room for the CCW;
    /// where the weight does not bind (overloaded shopping, and the carry cost, which
    /// prices the load: `shadow`'s `unlimited_weight`) nothing is sold for it.
    #[test]
    fn the_tier_sells_a_carried_cure_for_weight_only_where_weight_binds() {
        let wares = || vec![tier_potion(5, T_CCW, 230, 5)];
        let held = |weight: i64| TierFacts { weight, lesser: vec![stack(3, T_CLW, 4)], ..tier_facts(5000, 1) };
        assert_eq!(tier(wares(), held(0)).discard, vec![3], "no weight left: the CLW goes for it");
        assert!(tier(wares(), held(i64::MAX)).discard.is_empty(), "no weight limit: nothing goes");
        assert_eq!(tier(wares(), held(i64::MAX)).capped.len(), 3, "and the lesser kinds are still capped");
    }

    /// #1621 (A4·23): two Home stacks of one kind that do not stack (their notes
    /// differ: distinct stack classes) take a pack slot each; stacks of one class
    /// (wares that stack together) take one between them.
    #[test]
    fn differently_marked_home_stacks_take_a_slot_each() {
        use crate::borg_town_stock::Candidate;
        let home = |slot: u8, class: u16| Candidate { shop: 7, slot, class, ..tier_potion(7, T_CCW, 0, 1) };
        let one_free = || TierFacts { slots: 1, lesser: vec![stack(3, T_CLW, 4)], home_moves: 2, ..tier_facts(2000, 2) };
        let marked = tier(vec![home(1, 2), home(2, 3)], one_free());
        assert_eq!(marked.discard, vec![3], "the second stack needs a slot: the CLW stack goes");
        let alike = tier(vec![home(1, 2), home(2, 2)], one_free());
        assert!(alike.discard.is_empty(), "stacks that merge need one slot");
        let mut pools = Pools { gold: 0, market: 0, weight: i64::MAX, slots: 1, home: 2 };
        let stock = Stock { candidates: vec![home(1, 2), home(2, 3)], ..Stock::default() };
        assert_eq!(acquirable(&stock, T_CCW, 2, &mut pools).copies, 1, "one slot, one marked stack");
    }

    /// #1574: the capped kinds keep only their allowance, and an urgent purchase keeps
    /// its copies; other kinds are untouched.
    #[test]
    fn the_tier_caps_the_candidates() {
        let mut stock = Stock { candidates: vec![tier_potion(5, T_CSW, 80, 3), tier_potion(6, T_CSW, 240, 3),
            tier_potion(5, T_CLW, 20, 4), tier_potion(5, T_CCW, 230, 1)], ..Stock::default() };
        let tier = CureTier { capped: vec![T_CSW, T_CLW], allow: vec![(0, 2)], discard: Vec::new() };
        tier_stock(&mut stock, &tier, &[2]);
        let qty: Vec<i32> = stock.candidates.iter().map(|c| c.qty).collect();
        assert_eq!(qty, vec![2, 0, 4, 1], "two CSW at the first shop; the urgent CLW stays; CCW untouched");
    }

    /// #1574 (owner, 2026-11-30: "what is left"): the Phase Door and Recall copies a
    /// reserve still lacks are paid first, at the cheapest shop offering them.
    #[test]
    fn the_staples_still_lacking_come_off_the_gold_left() {
        use crate::borg_town_stock::Candidate;
        let scroll = |shop: u8, price: i32, carried: i32| Candidate { shop, slot: 0, kind: 9, tval: TV_SCROLL as u8, sval: 9,
            price, qty: 10, weight: 5, slots_cost: 0, stack_count: carried, class: 1 };
        let stock = Stock { candidates: vec![scroll(5, 20, 1), scroll(1, 15, 1), scroll(7, 0, 1)], ..Stock::default() };
        assert_eq!(staple_shortfall_cost(&stock, TV_SCROLL, 9, 5), 4 * 15, "four lacking at the cheaper shop, not the Home");
        assert_eq!(staple_shortfall_cost(&stock, TV_SCROLL, 9, 1), 0, "the reserve is carried");
        assert_eq!(staple_shortfall_cost(&stock, TV_SCROLL, 8, 5), 0, "nobody sells it");
    }

    /// #1511 (review of 2ebe873d, P1): the cap is on the candidates, so the live
    /// solver and a replay of the record (which reads the model's `available` column
    /// back) are given the same stock. At the limit nothing more is offered from
    /// any shop, two shops share the room, and the Home's copies are untouched.
    #[test]
    fn the_cap_is_on_the_candidates_so_live_and_replay_see_the_same_stock() {
        use crate::borg_town_stock::Candidate;
        let ware = |shop: u8, slot: u8, qty: i32, stack: i32| Candidate { shop, slot, kind: 1, tval: 7, sval: 3, price: 15, qty,
            weight: 5, slots_cost: 0, stack_count: stack, class: 1 };
        let cap = |c: &Candidate| (c.sval == 3).then_some(15);
        // 15 carried: the solver is offered none from a single shop.
        let mut live = vec![ware(5, 0, 40, 15)];
        cap_candidates(&mut live, cap);
        assert_eq!(live[0].qty, 0, "at the limit nothing is offered");
        // The replay reads `available` back over the recorded shop stock: the same.
        let replayed: Vec<i32> = available_rows(&live).iter().map(|r| r[2] as i32).collect();
        assert_eq!(replayed, vec![0], "the model's column is the candidates' quantity");
        // 12 carried, two shops: the room (3) is shared, not offered twice.
        let mut two = vec![ware(5, 0, 40, 12), ware(6, 1, 40, 12)];
        cap_candidates(&mut two, cap);
        assert_eq!((two[0].qty, two[1].qty), (3, 0), "the first shop takes the room");
        // The Home's copies are the Borg's own; another kind has no cap.
        let mut mixed = vec![ware(7, 0, 9, 0), Candidate { sval: 4, ..ware(5, 2, 9, 0) }];
        cap_candidates(&mut mixed, cap);
        assert_eq!((mixed[0].qty, mixed[1].qty), (9, 9));
        // Idempotent: capped candidates give the same model as a second pass.
        let again = { let mut c = live.clone(); cap_candidates(&mut c, cap); c };
        assert_eq!(available_rows(&again), available_rows(&live));
    }

    /// #1511 (review of 2ebe873d, P2): what the purse adds to a buying target is not a
    /// carry floor. Four remedies against a base of two and two extra: only
    /// the base is kept when the pack needs room; the old model kept all four.
    #[test]
    fn the_purse_extras_are_not_a_retention_floor() {
        let mut m = Model { available: Vec::new(), packing: None, curves: (0..COUNT).map(|i| [i as i64, 0, UNIT, 0, 0]).collect(), supplies: Vec::new() };
        m.curves[PREP_CONFUSION] = [PREP_CONFUSION as i64, 400, -4 * UNIT, 4 * UNIT, 0];
        m.supplies.push([PACK, 0, PREP_CONFUSION as i64, UNIT]);
        let stack = item(Place::Pack, 0, 4);
        assert_eq!(m.reserve_keep(&stack), 4, "no policy row: the whole target is the floor, as before");
        set_row(&mut m, [WEALTH_POLICY as i64, 0, UNIT, 0, 2 * UNIT]);
        assert_eq!(m.hard_target(PREP_CONFUSION), 2 * UNIT, "the base is the floor");
        assert_eq!(m.reserve_keep(&stack), 2, "the two extras can go");
        assert_eq!(m.curves[PREP_CONFUSION][2], -4 * UNIT, "the buying target is untouched");
        m.curves[PHASE_RESERVE] = [PHASE_RESERVE as i64, 100, -6 * UNIT, 0, 0];
        assert_eq!(m.hard_target(PHASE_RESERVE), 6 * UNIT, "a default policy demand adds no extra");
        set_row(&mut m, [WEALTH_POLICY as i64, 0, UNIT + 3 * UNIT, 0, 0]);
        assert_eq!(m.hard_target(PHASE_RESERVE), 3 * UNIT, "the escape extras are taken off the Phase Door floor");
    }

    /// #1504 (review of 0498d529, P2): the bonus also waits for the staples and the
    /// Cure Critical Wounds target, not only the Recall gate; a row that is off is
    /// covered.
    #[test]
    fn the_multi_cure_bonus_waits_for_the_cure_critical_wounds_target() {
        let mut m = Model { available: Vec::new(), packing: None, curves: (0..COUNT).map(|i| [i as i64, 0, UNIT, 0, 0]).collect(), supplies: Vec::new() };
        assert!(ccw_covered(&m), "the row is off: nothing to wait for");
        m.curves[PREP_CCW] = [PREP_CCW as i64, 100, -2 * UNIT, UNIT, 0];
        assert!(!ccw_covered(&m), "one of two carried");
        m.curves[PREP_CCW][3] = 2 * UNIT;
        assert!(ccw_covered(&m), "the target is carried");
        // The purse's extras do not raise it: the base target is what must be carried.
        m.curves[PREP_CCW] = [PREP_CCW as i64, 100, -4 * UNIT, 2 * UNIT, 0];
        set_row(&mut m, [WEALTH_POLICY as i64, 0, UNIT, 2 * UNIT, 0]);
        assert!(ccw_covered(&m), "two carried of a base of two and two extras");
        // Gated, the bonus is worth nothing and a device not yet owned earns none;
        // an owned one keeps its value (the carried column).
        assert_eq!(multicure_row(100, false, 0), (0, -MULTICURE_TARGET * UNIT));
        assert_eq!(multicure_row(100, false, 4 * UNIT), (400, -4 * UNIT));
    }

    /// #1504 (review of 510b124c, P2): the gate reads the base Cure Critical Wounds
    /// target, in the order the model is built: a rich Borg carrying the two base
    /// potions of a row the purse raised to six is covered, one carrying one is not.
    #[test]
    fn the_multi_cure_gate_ignores_the_purse_extras_in_the_built_model() {
        for (carried, want_weight) in [(2, 400), (1, 0)] {
            let mut m = Model { available: Vec::new(), packing: None, curves: (0..COUNT).map(|i| [i as i64, 0, UNIT, 0, 0]).collect(), supplies: Vec::new() };
            m.curves[PREP_CCW] = [PREP_CCW as i64, 600, -6 * UNIT, carried * UNIT, 0];
            m.curves[PHASE][3] = UNIT; // the Phase Door part of the gate (#1550): met
            finish_policy_rows(&mut m, 0, [0, 4 * UNIT, 0], Some((100, true)));
            assert_eq!(m.hard_target(PREP_CCW), 2 * UNIT, "the policy row is written before the gate reads it");
            assert_eq!(m.curves[MULTI_CURE][1], want_weight, "{carried} Cure Critical Wounds carried of a base of two");
        }
        // The staples or the Recall gate uncovered: no bonus, whatever is carried.
        let mut m = Model { available: Vec::new(), packing: None, curves: (0..COUNT).map(|i| [i as i64, 0, UNIT, 0, 0]).collect(), supplies: Vec::new() };
        finish_policy_rows(&mut m, 0, [0, 0, 0], Some((100, false)));
        assert_eq!(m.curves[MULTI_CURE][1], 0);
    }

    /// #1504 (review of 0498d529, P2): a Rod of Curing at the Home covers the combined
    /// target, so a carried Staff of Curing gets no hard carry floor from the bonus
    /// row, while the only copy does.
    #[test]
    fn a_stored_device_leaves_a_carried_one_without_a_bonus_floor() {
        let mut m = Model { available: Vec::new(), packing: None, curves: (0..COUNT).map(|i| [i as i64, 0, UNIT, 0, 0]).collect(), supplies: Vec::new() };
        m.curves[MULTI_CURE] = [MULTI_CURE as i64, 400, -4 * UNIT, 4 * UNIT, 4 * UNIT];
        m.supplies.push([PACK, 0, MULTI_CURE as i64, 4 * UNIT]);
        let carried = item(Place::Pack, 0, 1);
        assert_eq!(m.reserve_keep(&carried), 0, "the Home's rod covers the target");
        m.curves[MULTI_CURE][4] = 0;
        assert_eq!(m.reserve_keep(&carried), 1, "the only device is kept");
    }

    /// #1504 (reviews of 2ebe873d and f5969fed, P2): a curing device at the Home covers
    /// the bonus, so a duplicate earns nothing, below the Recall gate and above it;
    /// the pack and the Home stay separate columns, so fetching it from the Home is
    /// neither a bonus nor a loss, and applying the transfer does not count it twice.
    #[test]
    fn a_stored_device_covers_the_multi_cure_bonus_and_a_transfer_is_neutral() {
        for dear in [false, true] {
            let mut m = Model { available: Vec::new(), packing: None, curves: (0..COUNT).map(|i| [i as i64, 0, UNIT, 0, 0]).collect(), supplies: Vec::new() };
            // One Staff of Curing (four extras) at the Home, none carried.
            m.curves[MULTI_CURE] = [MULTI_CURE as i64, 0, UNIT, 0, 4 * UNIT];
            let (w, d) = multicure_row(100, dear, m.curves[MULTI_CURE][3] + m.curves[MULTI_CURE][4]);
            m.curves[MULTI_CURE][1] = w;
            m.curves[MULTI_CURE][2] = d;
            assert_eq!(m.gain(&[(MULTI_CURE, 4 * UNIT)]), 0, "dear {dear}: a second staff bought earns nothing");
            assert_eq!(m.curves[MULTI_CURE][3], 0, "the pack column is not touched");
            m.supplies.push([HOME, 0, MULTI_CURE as i64, 4 * UNIT]);
            let stored = item(Place::Home, 0, 1);
            assert_eq!(m.take(&stored), 0, "dear {dear}: fetching it earns no bonus");
            assert_eq!(m.reserve(&stored, -1, UNIT), 0, "and costs none");
            m.change(&stored, 1);
            m.change_home(&stored, -1);
            assert_eq!((m.curves[MULTI_CURE][3], m.curves[MULTI_CURE][4]), (4 * UNIT, 0), "separate columns");
            assert_eq!(m.gain(&[(MULTI_CURE, 4 * UNIT)]), 0, "dear {dear}: still covered once, not twice");
        }
    }

    /// #1550: a regular purchase and a Home-bound one score the multi-cure row on the
    /// same pack-plus-Home baseline, below the Recall gate and above it. A carried Staff
    /// of Curing covers a Rod of Curing on both paths, and moving the staff to the Home
    /// leaves both scores where they were; with no staff the rod earns the full bonus
    /// on both paths once the gate is paid.
    #[test]
    fn a_carried_staff_covers_the_multi_cure_bonus_for_regular_and_home_offers() {
        let (shop, slot, unit) = (5u8, 0u8, 100);
        let scored = |dear: bool, pack: i64, home: i64| {
            let mut m = Model { available: Vec::new(), packing: None, curves: (0..COUNT).map(|i| [i as i64, 0, UNIT, 0, 0]).collect(), supplies: Vec::new() };
            let (w, d) = multicure_row(unit, dear, pack + home);
            m.curves[MULTI_CURE] = [MULTI_CURE as i64, w, d, pack, home];
            m.supplies.push([i64::from(shop), i64::from(slot), MULTI_CURE as i64, MULTICURE_TARGET * UNIT]);
            (m.ware(shop, slot, 1), m.home_offer(shop, slot))
        };
        let staff = MULTICURE_TARGET * UNIT;
        for dear in [false, true] {
            assert_eq!(scored(dear, staff, 0), (0, 0), "dear {dear}: the staff in the pack covers both offers");
            assert_eq!(scored(dear, 0, staff), (0, 0), "dear {dear}: moved to the Home, still covered on both");
        }
        assert_eq!(scored(true, 0, 0), (400, 400), "no staff, gate paid: the full bonus on both paths");
        assert_eq!(scored(false, 0, 0), (0, 0), "no staff, gate not paid: nothing on either path");
        // Half a staff's coverage carried leaves the same remainder on both paths,
        // wherever that half is.
        let half = 2 * UNIT;
        assert_eq!(scored(true, half, 0), (200, 200));
        assert_eq!(scored(true, 0, half), (200, 200));
    }

    /// #1550: the multi-cure gate reads the base Phase Door reserve, not the target the
    /// purse raised. With the other checks met and a reserve of three raised to six by
    /// the purse's extra copies, three carried scrolls unlock the bonus and two do not.
    #[test]
    fn the_multi_cure_gate_reads_the_base_phase_door_reserve() {
        for (carried, want_weight) in [(6, 400), (3, 400), (2, 0)] {
            let mut m = Model { available: Vec::new(), packing: None, curves: (0..COUNT).map(|i| [i as i64, 0, UNIT, 0, 0]).collect(), supplies: Vec::new() };
            m.curves[PHASE_RESERVE] = [PHASE_RESERVE as i64, 600, -6 * UNIT, 0, 0];
            m.curves[PHASE][3] = carried * UNIT;
            finish_policy_rows(&mut m, 0, [3 * UNIT, 0, 0], Some((100, true)));
            assert_eq!(m.hard_target(PHASE_RESERVE), 3 * UNIT, "the base reserve");
            assert_eq!(m.curves[MULTI_CURE][1], want_weight, "{carried} Phase Door carried of a base of three");
        }
        // A reserve that is off still asks for one scroll, as the staples check does.
        for (carried, want_weight) in [(1, 400), (0, 0)] {
            let mut m = Model { available: Vec::new(), packing: None, curves: (0..COUNT).map(|i| [i as i64, 0, UNIT, 0, 0]).collect(), supplies: Vec::new() };
            m.curves[PHASE][3] = carried * UNIT;
            finish_policy_rows(&mut m, 0, [0, 0, 0], Some((100, true)));
            assert_eq!(m.curves[MULTI_CURE][1], want_weight, "reserve off, {carried} carried");
        }
    }

    /// #1503: the cap offers a shop's stock only up to it, never cuts a reserve,
    /// and 0 is off.
    #[test]
    fn the_cap_offers_no_more_than_its_room_and_never_cuts_a_reserve() {
        assert_eq!(cap_with_floor(0, 6), None, "off");
        assert_eq!(cap_with_floor(15, 3), Some(15));
        assert_eq!(cap_with_floor(2, 3), Some(3), "a reserve of 3 is never cut by a cap of 2");
        assert_eq!(room_under_cap(None, 99, 40), 40, "no cap: the stock");
        assert_eq!(room_under_cap(Some(15), 0, 40), 15, "a rich Borg with an empty pack is offered 15");
        assert_eq!(room_under_cap(Some(15), 12, 40), 3);
        assert_eq!(room_under_cap(Some(15), 15, 40), 0, "at the cap nothing more");
        assert_eq!(room_under_cap(Some(15), 20, 40), 0, "past it (found in the dungeon): nothing");
        assert_eq!(room_under_cap(Some(15), 0, 4), 4, "the shop's own stock still limits");
    }

    /// #1504: what is carried keeps its bonus below the Recall gate, so a purchase
    /// that spends the purse under it is not sold or dropped; a further device adds
    /// nothing there; above the gate the row wants all four extras.
    #[test]
    fn a_carried_multi_cure_ware_keeps_its_bonus_below_the_gate() {
        let unit = 100;
        assert_eq!(multicure_row(unit, false, 0), (0, -MULTICURE_TARGET * UNIT), "nothing carried, gate not paid: worth nothing");
        assert_eq!(multicure_row(unit, true, 0), (400, -4 * UNIT), "gate paid: four extras");
        assert_eq!(multicure_row(unit, false, 4 * UNIT), (400, -4 * UNIT), "a Rod of Curing carried: kept at full value");
        assert_eq!(multicure_row(unit, false, 9 * UNIT), (400, -4 * UNIT), "never past the target");
        let (w, d) = multicure_row(unit, false, 2 * UNIT);
        let mut m = Model { available: Vec::new(), packing: None, curves: (0..COUNT).map(|i| [i as i64, 0, UNIT, 0, 0]).collect(), supplies: Vec::new() };
        m.curves[MULTI_CURE] = [MULTI_CURE as i64, w, d, 2 * UNIT, 0];
        assert_eq!(m.gain(&[(MULTI_CURE, -2 * UNIT)]), -200, "what is carried is worth its value");
        assert_eq!(m.gain(&[(MULTI_CURE, 2 * UNIT)]), 0, "a second ware adds nothing below the gate");
        let stack = item(Place::Pack, 0, 1);
        m.supplies.push([PACK, 0, MULTI_CURE as i64, 2 * UNIT]);
        assert_eq!(m.reserve_keep(&stack), 1, "and the disposals keep it");
    }

    /// #1504: `set_row` pads a short model and overwrites the default row of a
    /// longer one, so the Cure Serious Wounds reserve and the policy row land at
    /// their own index whether or not the bonus row made the model longer.
    #[test]
    fn a_row_lands_at_its_own_index_in_a_short_or_a_long_model() {
        for len in [CSW_RESERVE - 3, CSW_RESERVE, MULTI_CURE + 1] {
            let mut m = Model { available: Vec::new(), packing: None, curves: (0..len).map(|i| [i as i64, 0, UNIT, 0, 0]).collect(), supplies: Vec::new() };
            set_row(&mut m, [CSW_RESERVE as i64, 5, -2 * UNIT, 7, 0]);
            assert_eq!(m.curves[CSW_RESERVE], [CSW_RESERVE as i64, 5, -2 * UNIT, 7, 0], "length {len}");
            assert!(m.curves.iter().enumerate().all(|(i, r)| r[0] == i as i64), "length {len}: every row at its index");
            assert_eq!(m.curves.len(), len.max(CSW_RESERVE + 1));
        }
    }

    /// Marginal value of each Neutralize Poison, as a percent of the trip weight
    /// (trip weight 10_000 here), for the shared poison row (`shared` copies at 8
    /// percent) and its own row (`own` copies at 40, only once the Recall gate is
    /// paid), both with the shared tail of 25 percent.
    fn neutralize_marginals(shared: i32, own: i32, gate_paid: bool) -> Vec<f64> {
        let mut m = Model { available: Vec::new(), packing: None, curves: (0..COUNT).map(|i| [i as i64, 0, UNIT, 0, 0]).collect(), supplies: Vec::new() };
        let (w, d) = prepared_row(10_000, 8, shared);
        m.curves[PREP_POISON] = [PREP_POISON as i64, w, d, 0, 0];
        let (w, d) = if gate_paid { prepared_row(10_000, 40, own) } else { (0, UNIT) };
        m.curves[PREP_NEUTRALIZE] = [PREP_NEUTRALIZE as i64, w, d, 0, 0];
        m.curves[TAIL_POLICY] = [TAIL_POLICY as i64, 0, UNIT + INVISIBLE_UNTAILED, 25, 25];
        let n = |k: i64| m.gain(&[(PREP_POISON, k * UNIT), (PREP_NEUTRALIZE, k * UNIT)]);
        (1..=5).map(|k| (n(k) - n(k - 1)) as f64 / 100.0).collect()
    }

    /// #1503, review: the two rows overlap, so the old 3 + 2 did not pay for five
    /// potions: the first two earned 48 percent of the trip weight each, the third
    /// about 14.7, the fourth 4.8 and the fifth 2.9 (gate paid, nothing else
    /// carried). The shipped 2 + 1 pays 48, then about 11, then about 4.
    /// Before the Recall gate opens the own row is worth nothing and the shared row
    /// alone pays, so the first cure is still bought there.
    #[test]
    fn the_poison_rows_overlap_and_the_first_cure_is_kept_before_the_gate() {
        let close = |got: &[f64], want: &[f64]| got.iter().zip(want).all(|(g, w)| (g - w).abs() < 0.1);
        let old = neutralize_marginals(3, 2, true);
        assert!(close(&old[..5], &[48.0, 48.0, 14.7, 4.8, 2.9]), "the old rows: {old:?}");
        let new = neutralize_marginals(2, 1, true);
        assert!(new[0] > 47.9 && new[1] < 0.3 * new[0] && new[2] < new[1] && new[4] > 0.0, "the shipped rows: {new:?}");
        let before = neutralize_marginals(2, 1, false);
        assert!(before[0] >= 8.0 && before[1] > 0.0 && before[2] < before[1], "no gate: the shared row alone: {before:?}");
    }

    /// #1504, review: the bonus counts the afflictions a ware answers by their
    /// capabilities, not by the prepared rows (only poison and confusion have
    /// one): a Rod of Curing's effects (object.txt: cure blindness, cuts, poison,
    /// stun and confusion) are five, four after the first, though just two of
    /// them are on a prepared row.
    #[test]
    fn a_rod_of_curing_answers_five_afflictions_though_two_have_a_prepared_row() {
        let cure = |t: u32| (EF_CURE as u16, t as i32, 5);
        let effects = [cure(TMD_BLIND), cure(TMD_CUT), cure(TMD_POISONED), cure(TMD_STUN), cure(TMD_CONFUSED)];
        let mut out = effect_supply_for_consumer(&effects, 100, 30, false);
        for (cap, row) in PREPARED { if out.iter().any(|&(id, _)| id == cap) { out.push((row, UNIT)); } }
        let caps: Vec<usize> = AFFLICTIONS.iter().copied().filter(|c| out.iter().any(|&(id, _)| id == *c)).collect();
        assert_eq!(caps, vec![POISON, CONFUSION, BLIND, CUT, STUN]);
        assert_eq!(out.iter().filter(|&&(id, _)| PREPARED.iter().any(|&(_, row)| row == id)).count(), 2, "two prepared rows");
        assert_eq!(multicure_extra(&out), 4);
    }

    /// #1503 (owner, 2026-11-29: "too many poison potions now ... buy a little
    /// less once it is covered"): at the shipped rows (shared poison 2 copies at
    /// 8 percent, Neutralize Poison 1 copy at 40, shared tail 25) a Neutralize
    /// Poison is one copy on each row, the first is kept, and the second is worth
    /// well under half the first, but never nothing.
    #[test]
    fn a_second_neutralize_poison_is_worth_less_than_half_the_first() {
        let mut m = Model { available: Vec::new(), packing: None, curves: (0..COUNT).map(|i| [i as i64, 0, UNIT, 0, 0]).collect(), supplies: Vec::new() };
        let (w, d) = prepared_row(50 * 1000, 8, 2);
        m.curves[PREP_POISON] = [PREP_POISON as i64, w, d, 0, 0];
        let (w, d) = prepared_row(50 * 1000, 40, 1);
        m.curves[PREP_NEUTRALIZE] = [PREP_NEUTRALIZE as i64, w, d, 0, 0];
        m.curves[TAIL_POLICY] = [TAIL_POLICY as i64, 0, UNIT + INVISIBLE_UNTAILED, 25, 25];
        let n = |k: i64| m.gain(&[(PREP_POISON, k * UNIT), (PREP_NEUTRALIZE, k * UNIT)]);
        let (first, second, third) = (n(1) - n(0), n(2) - n(1), n(3) - n(2));
        assert!(first > 0, "the first copy is kept");
        assert!(second > 0 && second * 2 < first, "the second {second} is worth under half the first {first}");
        assert!(third > 0 && third < second, "the third {third} less than the second {second}, never nothing");
    }

    /// Review of #1474, P1: the tail percents are part of the model's data, so a
    /// replay scores a plan as the live planner did: with no policy row (an
    /// older record) a spare spell book is worth nothing; with the row, it is.
    #[test]
    fn the_tail_policy_is_in_the_model_not_the_process() {
        let mut m = Model { available: Vec::new(), packing: None, curves: (0..COUNT).map(|i| [i as i64, 0, UNIT, 0, 0]).collect(), supplies: Vec::new() };
        m.curves[BOOKS] = [BOOKS as i64, 100 * UNIT, -UNIT, 0, 0];
        let spare = |m: &Model| m.gain(&[(BOOKS, 2 * UNIT)]) - m.gain(&[(BOOKS, UNIT)]);
        assert_eq!(m.tails(), [0; 4]);
        assert_eq!(spare(&m), 0, "no policy: the requirement alone");
        m.curves[TAIL_POLICY] = [TAIL_POLICY as i64, 50, UNIT, 25, 25];
        assert_eq!(m.tails(), [50, 25, 25, 25]);
        assert!(spare(&m) > 0, "the policy row values the spare");
        m.curves.truncate(TAIL_POLICY);
        assert_eq!(m.tails(), [0; 4], "an older record has no policy row");
        assert_eq!(spare(&m), 0);
    }

    /// Review of #1485, P2: Detect Invisible takes no tail in a plan scored after
    /// #1433, but a plan recorded before took the shared one on it, and a replay
    /// scores that plan as then: the row's `INVISIBLE_UNTAILED` is what tells
    /// them apart, in the record and not in the process.
    #[test]
    fn an_older_plan_keeps_its_detect_invisible_tail() {
        let mut m = Model { available: Vec::new(), packing: None, curves: (0..COUNT).map(|i| [i as i64, 0, UNIT, 0, 0]).collect(), supplies: Vec::new() };
        m.curves[PREP_INVISIBLE] = [PREP_INVISIBLE as i64, 100 * UNIT, -4 * UNIT, 0, 0];
        let fifth = |m: &Model| m.gain(&[(PREP_INVISIBLE, 5 * UNIT)]) - m.gain(&[(PREP_INVISIBLE, 4 * UNIT)]);
        m.curves[TAIL_POLICY] = [TAIL_POLICY as i64, 50, UNIT, 25, 25];
        assert!(fifth(&m) > 0, "recorded before #1433: the fifth scroll is worth something, as then");
        m.curves[TAIL_POLICY][2] += INVISIBLE_UNTAILED;
        assert_eq!(fifth(&m), 0, "scored after #1433: nothing past the minimum");
        assert_eq!(m.tails(), [50, 25, 25, 0]);
        assert_eq!(m.ccw_hard_cap(), None, "the flag is not an early Cure Critical Wounds target");
        m.curves[TAIL_POLICY][2] = UNIT + 1 + 2 + INVISIBLE_UNTAILED;
        assert_eq!(m.ccw_hard_cap(), Some(2), "and does not hide one");
    }

    /// Owner, 2026-11-29: "and for these no minimum": the device charges, the
    /// first healing potions, the restore-stat potion and the single needs take
    /// their own tail; the prepared rows, Recall and the reserves with a curve
    /// on top do not, and the neighbours of a range are outside it.
    #[test]
    fn the_single_needs_and_devices_have_a_tail() {
        for row in [DEV_ATTACK, DEV_ESCAPE, DEV_DETECT, DEV_CONTROL, FIRST_CURE, RESTORE_STAT_RESERVE, IDENTIFY,
            GAIN_EXPERIENCE, CURSE, RECHARGE, STATS, STATS + 4, BOOKS, BOOKS + 8] {
            assert!(requirement_tail_row(row as i64), "{} has a tail", NAMES[row]);
        }
        for row in [PREP_CCW, PREP_INVISIBLE, RECALL, RECALL_RESERVE, PHASE_RESERVE, HEAL_RESERVE, STATS + 5, BOOKS + 9, STATS - 1, BOOKS - 1] {
            assert!(!requirement_tail_row(row as i64), "{} has none", NAMES[row]);
        }
        assert!(!requirement_tail_row(-1));
    }

    /// #1438: the Cure Critical Wounds the DL10 gate wants are a requirement of
    /// the row, not a luxury: the third copy is worth something at a floor of 3
    /// and nothing at 2 copies; the floor ends with the level limit, and below DL10.
    #[test]
    fn the_ccw_row_covers_the_departure_gate() {
        assert!(ccw_row_on(true, 2, 0), "as #1134 left it");
        assert!(ccw_row_on(true, 0, 1), "the gate floor needs the row without copies of its own");
        assert!(!ccw_row_on(true, 0, 0));
        assert!(!ccw_row_on(false, 2, 1), "no prepared rows, no variety");
        assert_eq!(ccw_floor(true, 10, 10, 29, 30, 3), 3);
        assert_eq!(ccw_floor(true, 9, 10, 29, 30, 3), 0, "above the band");
        assert_eq!(ccw_floor(true, 12, 10, 30, 30, 3), 0, "the gate stops at CL30");
        assert_eq!(ccw_floor(false, 12, 10, 20, 30, 3), 0, "switched off");
        // #1433: the floor starts at DL5, the gate stays at DL10 and CL30.
        assert_eq!(ccw_floor(true, 5, 5, 20, 30, 3), 3, "bought from DL5");
        assert_eq!(ccw_floor(true, 4, 5, 20, 30, 3), 0, "not before");
        assert_eq!(ccw_floor(true, 7, 5, 30, 30, 3), 0, "still stops at CL30");
        let gain = |copies: i32, held: i64| {
            let mut m = Model { available: Vec::new(), packing: None, curves: (0..COUNT).map(|i| [i as i64, 0, UNIT, 0, 0]).collect(), supplies: Vec::new() };
            let (w, d) = prepared_row(50 * 1000, 8 * 14, copies);
            m.curves[PREP_CCW] = [PREP_CCW as i64, w, d, 0, 0];
            m.gain(&[(PREP_CCW, (held + 1) * UNIT)]) - m.gain(&[(PREP_CCW, held * UNIT)])
        };
        assert_eq!(gain(2, 2), 0, "without the floor a third copy is worth nothing");
        assert!(gain(2.max(3), 2) > 0, "with the floor of 3 it is bought");
        assert_eq!(gain(2.max(3), 3), 0, "and a fourth is not");
    }

    /// #1137 (owner: "when he is rich enough to get a WoR he starts buying
    /// antipoison and CCW"): the dear rows wait for Recall's purse floor and
    /// the Recall reserve in the pack; off, they always count.
    #[test]
    fn the_dear_rows_wait_for_recall() {
        assert!(dear_rows_paid(false, 0, 200, 0, 2), "no gate: always");
        assert!(!dear_rows_paid(true, 10_000, 200, 1, 2), "rich, but a reserve scroll is missing: Recall first");
        assert!(!dear_rows_paid(true, 199, 200, 2, 2), "the reserve carried, but below Recall's purse floor");
        assert!(dear_rows_paid(true, 200, 200, 2, 2), "the reserve carried and the purse at the floor");
        assert!(!dear_rows_paid(true, 500, 200, 0, 0), "no reserve set: still one scroll first");
        assert!(dear_rows_paid(true, 500, 200, 1, 0));
    }

    /// #863 (review F2): a healing row's knee counts potions and prices them in
    /// the HEAL units one potion adds: 40 Cure Light Wounds with 7 free are worth
    /// about 11 potions; and `value`, which reads only `STAPLES` rows, never
    /// touches a healing row.
    #[test]
    fn a_healing_knee_counts_potions() {
        let clw = 6060;
        let mut m = staple_model();
        m.curves[STAPLE_CLW] = [STAPLE_CLW as i64, knee_row(80, clw), -7 * UNIT, 40 * UNIT, 0];
        let lost = m.heal_loss(None);
        let effective = (40 * clw - lost) as f64 / clw as f64;
        assert!((effective - 11.0).abs() < 0.2, "40 potions are worth about 11, not {effective}");
        m.curves[STAPLE_CLW][3] = 7 * UNIT;
        assert_eq!(m.heal_loss(None), 0, "the free copies lose nothing");
        let plain = coverage(&m.curves[HEAL], 40 * clw);
        assert_eq!(m.value(HEAL, &m.curves[HEAL], 40 * clw), plain, "`value` leaves the healing curve to `gain`");
    }

    /// #895 (review of #898, F2 and F6): a Staff of Detect Invisible feeds the
    /// prepared Detect Invisible row and no device row; a Wand of Light's damage
    /// is light only and does not fill the attack row, where a Wand of Magic
    /// Missile's does.
    #[test]
    fn device_rows_do_not_double_count_or_count_light() {
        use crate::headers::list_effects_h::{EF_BOLT_OR_BEAM, EF_LINE};
        use crate::headers::list_projections_h::PROJ_LIGHT_WEAK;
        assert!(DEVICE_ROWS.iter().all(|&(cap, _)| cap != INVISIBLE), "invisible detection is the prepared row's");
        assert!(DEVICE_ROWS.iter().any(|&(cap, row)| cap == MONSTERS && row == DEV_DETECT));
        let light = [(EF_LINE as u16, PROJ_LIGHT_WEAK as i32, 27)];
        let missile = [(EF_BOLT_OR_BEAM as u16, 0, 18)]; // subtype 0 is PROJ_ARROW, native damage 0..=24
        assert!(!device_attack(&light, 100, 1000, false), "a Wand of Light is not an attack device");
        assert!(device_attack(&missile, 100, 1000, false), "a Wand of Magic Missile is");
        assert!(device_attack(&[light[0], missile[0]], 100, 1000, false), "one real attack effect is enough");
    }

    /// #895 (owner: "we are going to need space for other devices"): a learned,
    /// charged device is worth keeping on its situation's row (each charge an Nth
    /// of the target, nothing past it), where on the shared ATTACK curve, saturated
    /// by arrows and oil, it is worth next to nothing; an empty one has no charges
    /// and no value; the Staff of Teleportation is gated by the gold floor unless
    /// one is carried.
    #[test]
    fn a_charged_device_is_kept_as_variety() {
        let trip = 50 * 1000;
        let (weight, demand) = device_row(trip, 24, 10);
        assert_eq!((weight, demand), (12_000, -10 * UNIT), "the target together is the percent of the trip weight");
        let mut m = staple_model();
        // ATTACK saturated by 100 shots and flasks already carried.
        m.curves[ATTACK] = [ATTACK as i64, 100 * UNIT, 100 * UNIT, 500 * UNIT, 0];
        m.supplies = vec![[PACK, 0, ATTACK as i64, 10 * UNIT], [PACK, 0, DEV_ATTACK as i64, 10 * UNIT]];
        let wand = item(Place::Pack, 0, 1);
        let plain = m.keep(&wand);
        m.curves[DEV_ATTACK] = [DEV_ATTACK as i64, weight, demand, 10 * UNIT, 0];
        let kept = m.keep(&wand);
        assert!(kept >= weight, "the wand's ten charges are worth the target: {kept} against {plain} on the shared curve");
        assert!(kept > 5 * plain.max(1), "far more than on the saturated curve");
        // Nothing past the target: an eleventh charge adds nothing.
        assert_eq!(m.gain(&[(DEV_ATTACK, UNIT)]), 0);
        // Each charge up to it is worth the same.
        m.curves[DEV_ATTACK][3] = 0;
        assert_eq!(m.gain(&[(DEV_ATTACK, UNIT)]), weight / 10);
        assert_eq!(m.gain(&[(DEV_ATTACK, 4 * UNIT)]), 4 * (weight / 10));
        // An empty device supplies no row at all (units > 0 only).
        assert_eq!(m.gain(&[]), 0);
        // The Staff of Teleportation: gated below the floor unless carried.
        assert!(escape_gated(3000, 2999, 0));
        assert!(!escape_gated(3000, 3000, 0), "at the floor");
        assert!(!escape_gated(3000, 100, 5 * UNIT), "one carried is never sold for a small purse");
        assert!(!escape_gated(0, 0, 0), "no floor");
        // Gated, a staff on offer supplies neither the device row nor the shared escape curve (F10),
        // and keeps what else it supplies.
        let staff = vec![(TELEPORT, 5 * UNIT), (DEV_ESCAPE, 5 * UNIT), (RECHARGE_TARGET, UNIT)];
        assert_eq!(without_escape(staff), vec![(RECHARGE_TARGET, UNIT)]);
    }

    /// #1556 (re-review of 6870cb44, P2): a rod stack is ready by the inventory
    /// analysis' charge (`pval`, 1 while one rod of the stack is ready), whatever
    /// its aggregate timeout; a staff by its charges; a consumable always acts.
    #[test]
    fn readiness_follows_the_runtime_signals() {
        let mut st = BorgState::default();
        st.core.cfg = crate::borg_init::BORG_SETTINGS.iter().map(|s| s.default_value).collect();
        st.borg.trait_ = vec![0; BI_MAX as usize];
        st.borg.trait_[BI_DEV as usize] = 60;
        let rod = borg_item { tval: TV_ROD as u8, sval: 99, iqty: 2, pval: 1, timeout: 40, level: 10, ..crate::borg_item::blank_item() };
        assert_eq!(action_code(&st, &rod), ROD_READY, "one of two rods ready");
        assert_eq!(action_code(&st, &borg_item { pval: 0, ..rod }), IDLE, "all charging");
        let staff = borg_item { tval: TV_STAFF as u8, pval: 3, ..rod };
        assert_eq!(action_code(&st, &staff), ACTS_NOW);
        assert_eq!(action_code(&st, &borg_item { pval: 0, ..staff }), IDLE, "empty");
        assert_eq!(action_code(&st, &borg_item { level: 120, ..staff }), IDLE, "too hard to use");
        assert_eq!(action_code(&st, &borg_item { tval: TV_POTION as u8, pval: 0, ..rod }), ACTS_NOW);
    }

    /// #863 (review F1): every capability id has a mask bit of its own, ids
    /// past 63 included, except the Recall reserve (63), which shares the packing
    /// room's bit as it did in #864.
    #[test]
    fn every_capability_has_its_own_mask_bit() {
        let supplies = (0..COUNT).map(|i| [5, i as i64, i as i64, UNIT]).collect();
        let m = Model { available: Vec::new(), packing: None, curves: (0..COUNT).map(|i| [i as i64, 0, UNIT, 0, 0]).collect(), supplies };
        let masks: Vec<u128> = (0..COUNT).map(|i| m.mask(5, i as u8)).collect();
        for (i, &mask) in masks.iter().enumerate() {
            // #1556: the gate row groups nothing (it is no value to the solver).
            // #1688: nor the device stack marker (no supply of its own).
            let want = if gate_row(i) || i == ACTION || i == OFFER || i == DEVICE_STACK { 0 } else { 1u128 << i };
            assert_eq!(mask, want, "capability {i}");
        }
        assert!(masks.iter().enumerate().all(|(i, a)| masks.iter().skip(i + 1).all(|b| a & b == 0)), "no two capabilities share a bit");
        assert!(m.valid());
    }

    fn two_remedy_groups(a: (usize, usize), b: (usize, usize)) -> usize {
        use crate::borg_town_stock::Candidate;
        use crate::borg_town_solve::{Choice, Group, GroupKey, Limits};
        let cs: Vec<_> = (0..2).map(|i| Candidate { shop: 0, slot: i, kind: u32::from(i) + 1, tval: 0, sval: 0,
            price: 15, qty: 1, weight: 0, slots_cost: 1, stack_count: 0, class: u16::from(i) }).collect();
        let mut m = model();
        for row in [PREP_FEAR, PREP_POISON, POISON, FEAR] { m.curves[row] = [row as i64, 8000, -2 * UNIT, 0, 0]; }
        m.supplies = vec![[0, 0, a.0 as i64, UNIT], [0, 0, a.1 as i64, UNIT], [0, 1, b.0 as i64, UNIT], [0, 1, b.1 as i64, UNIT]];
        let choice = |i: usize| Choice { picks: vec![(i, 1)], cost: 15, value: m.ware(0, i as u8, 1), slots: 1, weight: 0 };
        let groups = vec![Group { key: GroupKey::Class(0), options: vec![Choice::default(), choice(0)] },
            Group { key: GroupKey::Class(1), options: vec![Choice::default(), choice(1)] }];
        let limits = Limits { gold: 100, pack_slots: 5, weight: 100 };
        let input = crate::borg_town_record::StepInput { carry: None, departure: false, shop_overloaded: false, storing: None, revision: 9, capability: Some(&m), utility: true, black_market_reserve: 0,
            black_market_percentage: -1, candidates: cs.clone(), facts: &[], tryon: &[], limits, urgent: vec![],
            params: [0; crate::borg_town_record::PARAMS], traits: &[], power: 0, carried: &[], cure_spell: false, reads_now: false, kit: &[], home_slots: 10 };
        shared_groups(groups, &input, &cs, &m, &limits, (0, 100, 0)).len()
    }

    /// #863 (review F1): a fear remedy and a poison remedy are different
    /// needs: their groups stay two, so the solver chooses for each; two wares
    /// of the same remedy still share one group (the shortage is the same).
    #[test]
    fn different_remedies_are_different_groups() {
        assert_eq!(two_remedy_groups((FEAR, PREP_FEAR), (POISON, PREP_POISON)), 2, "a fear and a poison remedy stay apart");
        assert_eq!(two_remedy_groups((PREP_FEAR, PREP_FEAR), (PREP_POISON, PREP_POISON)), 2, "so do their prepared rows");
        assert_eq!(two_remedy_groups((FEAR, PREP_FEAR), (FEAR, PREP_FEAR)), 1, "two fear remedies share a group");
    }

    /// #859: the room the Recall reserve still needs: the copies short,
    /// the lightest offered copy's weight, and a slot when none is carried.
    #[test]
    fn the_recall_room_counts_the_copies_short_of_the_reserve() {
        let mut m = Model { available: Vec::new(), packing: None, curves: (0..COUNT).map(|i| [i as i64, 0, UNIT, 0, 0]).collect(), supplies: vec![[5, 3, RECALL as i64, UNIT]] };
        let scroll = crate::borg_town_stock::Candidate { shop: 5, slot: 3, kind: 1, tval: 0, sval: 0, price: 125,
            qty: 4, weight: 5, slots_cost: 1, stack_count: 0, class: 0 };
        let other = crate::borg_town_stock::Candidate { slot: 4, weight: 1, ..scroll };
        let offers = [scroll, other];
        assert_eq!(recall_room(&m, 1, &offers), (5, 1), "one scroll and its slot");
        assert_eq!(recall_room(&m, 0, &offers), (0, 0), "no reserve");
        m.curves[RECALL][3] = UNIT;
        assert_eq!(recall_room(&m, 1, &offers), (0, 0), "carried");
        assert_eq!(recall_room(&m, 2, &offers), (5, 0), "one more joins the carried stack");
        assert_eq!(recall_room(&m, 2, &[other]), (0, 0), "none on offer");
    }

    #[test]
    fn the_ranged_reserve_counts_both_supplies_and_caps_the_first_purchase() {
        let mut model = Model {
            available: Vec::new(), packing: None,
            curves: (0..COUNT).map(|i| [i as i64, 0, UNIT, 0, 0]).collect(),
            supplies: vec![[0, 0, RANGED_RESERVE as i64, UNIT], [1, 0, RANGED_RESERVE as i64, UNIT]],
        };
        model.curves[RANGED_RESERVE] = [RANGED_RESERVE as i64, 300, -3 * UNIT, UNIT, 0];
        assert_eq!(model.ware(0, 0, 1), 100);
        assert_eq!(model.ware(1, 0, 3), 200);
        assert_eq!(model.ranged_reserve_copies(1, 0, 8), Some(2));
        assert_eq!(model.ranged_reserve_copies(1, 0, 1), Some(1));
        assert_eq!(model.ranged_reserve_copies(1, 1, 8), None);
        model.curves[RANGED_RESERVE][3] = 3 * UNIT;
        assert_eq!(model.ranged_reserve_copies(0, 0, 5), None);
        model.curves.pop();
        assert_eq!(model.ranged_reserve_copies(0, 0, 5), None);
    }

    #[test]
    fn the_fear_cure_cap_values_potions_linearly_up_to_the_cap() {
        let w = 50_000;
        let capped = [FEAR as i64, w, -2 * UNIT, 0, 0];
        assert_eq!(coverage(&capped, UNIT), w / 2, "one potion");
        assert_eq!(coverage(&capped, 2 * UNIT), w, "two");
        assert_eq!(coverage(&capped, 3 * UNIT), w, "a third is worth nothing");
        assert_eq!(coverage(&capped, 5 * UNIT), w);
        let curve = [FEAR as i64, w, 100 * UNIT, 0, 0];
        let (one, three) = (coverage(&curve, UNIT), coverage(&curve, 3 * UNIT));
        assert!(one < w / 2 && three > coverage(&curve, 2 * UNIT), "the curve: small, still rising");
    }

    #[test]
    fn ranger_empty_quiver_remains_valuable_when_devices_cover_damage() {
        let mut m = model();
        m.curves[ATTACK] = [ATTACK as i64, 100 * UNIT, 60 * UNIT, 100000 * UNIT, 0];
        m.curves[RANGER_MISSILES] = [RANGER_MISSILES as i64, 250 * UNIT, 22 * UNIT, 0, 0];
        let arrow = missile_supply(CLASS_RANGER, 6 * UNIT);
        let empty = m.gain(&arrow);
        // A 1-gold arrow beats a 15-gold first-copy learning bonus of 25.
        assert!(empty * 15 > 25 * UNIT);
        assert!(empty > 100 * m.gain(&[(ATTACK, 6 * UNIT)]), "devices cannot close the shot reserve");
        m.curves[RANGER_MISSILES][3] = 40 * UNIT;
        assert!(m.gain(&arrow) < empty / 5, "already carried arrows reduce marginal buying priority");
        m.curves[RANGER_MISSILES][2] *= 2;
        assert!(m.gain(&arrow) > 0, "longer trips retain missile value");
        m.curves[RANGER_MISSILES][1] = 0;
        assert_eq!(m.gain(&arrow), m.gain(&[(ATTACK, 6 * UNIT)]), "zero weight restores generic attack valuation");
        assert_eq!(missile_supply(0, 6 * UNIT), [(ATTACK, 6 * UNIT)], "other classes keep their existing supply");
    }

    #[test]
    fn wand_teleport_other_and_stone_to_mud_are_services_not_damage() {
        use crate::headers::list_projections_h::*;
        assert_eq!(effect_supply(&[(EF_BOLT as u16, PROJ_AWAY_ALL as i32, 100)], 20, 1000), [(OTHER, UNIT)]);
        assert_eq!(effect_supply(&[(EF_BOLT as u16, PROJ_KILL_WALL as i32, 30)], 20, 1000), [(DIG, UNIT)]);
        let light = effect_supply(&[(EF_LINE as u16, PROJ_LIGHT_WEAK as i32, 6)], 20, 1000);
        assert_eq!(light, [(ATTACK, 6 * UNIT)], "the shop's Wand of Light has a LINE effect");
        for projection in [PROJ_MON_HEAL, PROJ_MON_SPEED, PROJ_MON_CLONE, PROJ_MON_POLY] {
            for effect in [EF_BOLT, EF_BOLT_STATUS, EF_BOLT_AWARE, EF_PROJECT_LOS] {
                assert!(effect_supply(&[(effect as u16, projection as i32, 100)], 20, 1000).is_empty());
            }
        }
        assert_eq!(effect_supply(&[(EF_BOLT_STATUS_DAM as u16, PROJ_MON_DRAIN as i32, 150)], 20, 1000), [(ATTACK, 150 * UNIT)]);
    }
    #[test]
    fn secondary_cures_and_buffs_are_not_discarded_by_a_primary_healing_role() {
        let units = effect_supply(&[(EF_HEAL_HP as u16, 0, 60), (EF_CURE as u16, TMD_CONFUSED as i32, 0),
            (EF_CURE as u16, TMD_POISONED as i32, 0), (EF_CURE as u16, TMD_BLIND as i32, 0)], 25, 1000);
        assert!(units.contains(&(HEAL, 25 * UNIT)));
        for cap in [CONFUSION, POISON, BLIND] { assert!(units.contains(&(cap, UNIT))); }
        let units = effect_supply(&[(EF_TIMED_INC as u16, TMD_FAST as i32, 30),
            (EF_TIMED_INC as u16, TMD_OPP_FIRE as i32, 20)], 25, 1000);
        // borg-reborn-rs (#452): speed is one use per effect, not its turns.
        assert!(units.contains(&(SPEED, UNIT)) && units.contains(&(FIRE, 20 * UNIT)));
    }
    #[test]
    fn breadth_first_food_scales_the_trip_and_the_floor() {
        // #1110: at 100 the curve is today's; at 150 a short trip's floor is
        // 7.5 rations instead of 5, and a long trip's rations grow alike.
        assert_eq!(food_curve(3, 2 * UNIT, 100), (3 * READY_FOOD * UNIT, -(RATION_NUTRITION * READY_FOOD * UNIT)));
        assert_eq!(food_curve(3, 8 * UNIT, 100), (3 * 8 * UNIT, RATION_NUTRITION * 8 * UNIT));
        let ready = READY_FOOD * UNIT * 3 / 2;
        assert_eq!(food_curve(3, 2 * UNIT, 150), (3 * ready, -(RATION_NUTRITION * ready)));
        assert_eq!(food_curve(3, 8 * UNIT, 150), (3 * 12 * UNIT, RATION_NUTRITION * 12 * UNIT));
        assert_eq!(scale_percent(20_000, 150), 30_000, "the light goal: 20,000 reserve turns become 30,000");
        // #1564 (re-review of 8843324a, P2): a trip of exactly five rations
        // (borg_town_trip_turns 15000 at 3000 a ration) is the floor, as one
        // turn shorter is; a sixth ration's worth is a curve.
        assert_eq!(food_curve(3, 5 * UNIT, 100), food_curve(3, 5 * UNIT - 1, 100));
        assert_eq!(food_curve(3, 5 * UNIT, 100), (3 * READY_FOOD * UNIT, -(RATION_NUTRITION * READY_FOOD * UNIT)));
        assert!(food_curve(3, 5 * UNIT + 1, 100).1 > 0);
    }
    #[test]
    fn food_uses_actual_nutrition_and_crunch_is_only_a_message() {
        let biscuit = effect_supply(&[(EF_NOURISH as u16, 0, 10), (EF_CRUNCH as u16, 0, 0)], 20, 1000);
        assert_eq!(biscuit, [(FOOD, 10 * UNIT)]);
        assert_eq!(effect_supply(&[(EF_NOURISH as u16, 0, 40)], 20, 1000), [(FOOD, 40 * UNIT)]);
        assert!(effect_supply(&[(EF_NOURISH as u16, 1, 40)], 20, 1000).is_empty());
        assert!(effect_supply(&[(EF_NOURISH as u16, 2, 0)], 20, 1000).is_empty());
    }
    /// borg-reborn-rs (#451): NOURISH:INC_TO fills to a percentage of a full
    /// stomach (effect_handler_NOURISH, subtype 3). Read hungry (15 percent,
    /// player_timed.txt) the Remove Hunger scroll (50) adds 35, more than a
    /// ration's INC_BY 30, and worth neither nothing nor a flat ration.
    #[test]
    fn remove_hunger_is_worth_what_it_adds_to_a_hungry_stomach() {
        let scroll = effect_supply(&[(EF_NOURISH as u16, 3, 50)], 20, 1000);
        assert_eq!(scroll, [(FOOD, 35 * UNIT)]);
        let ration = effect_supply(&[(EF_NOURISH as u16, 0, 30)], 20, 1000);
        assert_eq!(ration, [(FOOD, 30 * UNIT)]);
        assert!(scroll[0].1 > ration[0].1 && scroll[0].1 < 50 * UNIT);
        // a fill-to level at or under the hungry grade adds nothing
        assert!(effect_supply(&[(EF_NOURISH as u16, 3, 15)], 20, 1000).is_empty());
        assert!(effect_supply(&[(EF_NOURISH as u16, 3, 10)], 20, 1000).is_empty());
    }
    /// #1564: the food floor counts Remove Hunger scrolls and food together.
    /// Five scrolls (35 nutrition each when read Hungry) cover the five-ration
    /// floor, so a ration on offer adds nothing; four leave a gap that one ration
    /// closes, and a second adds nothing. With no food at all, a ration is worth
    /// its share of the floor.
    #[test]
    fn remove_hunger_scrolls_cover_the_food_floor_before_rations_are_bought() {
        let scroll = effect_supply(&[(EF_NOURISH as u16, 3, 50)], 20, 1000)[0].1;
        let ration = effect_supply(&[(EF_NOURISH as u16, 0, 30)], 20, 1000)[0].1;
        let mut m = staple_model();
        let (w_food, demand) = food_curve(3, 2 * UNIT, 100);
        m.curves[FOOD] = [FOOD as i64, w_food, demand, 0, 0];
        let buy = |m: &Model| m.gain(&[(FOOD, ration)]);
        assert!(buy(&m) > 0, "no food and no scrolls: a ration is needed");
        m.curves[FOOD][3] = 5 * scroll;
        assert_eq!(buy(&m), 0, "five scrolls cover the floor: no ration");
        m.curves[FOOD][3] = 4 * scroll;
        assert!(buy(&m) > 0, "four scrolls leave a gap");
        m.curves[FOOD][3] += ration;
        assert_eq!(buy(&m), 0, "one ration closes it");
        // Review of 08f40938, P2: with the shipped knee (town_staple_food 4,
        // town_staple_decay_percent 80) the floor is still physical: four
        // scrolls and a Hard Biscuit (10) are 150, so a biscuit or a ration on
        // offer adds nothing; three scrolls and a biscuit (115) still buy.
        let biscuit = effect_supply(&[(EF_NOURISH as u16, 0, 10), (EF_CRUNCH as u16, 0, 0)], 20, 1000)[0].1;
        // A record scored before (the knee at four copies) replays as scored: 144,
        // so a biscuit was worth buying then.
        m.curves[STAPLE_FOOD] = [STAPLE_FOOD as i64, knee_row(80, ration), -4 * ration, 0, 0];
        m.curves[FOOD][3] = 4 * scroll + biscuit;
        assert_eq!(decayed(150 * UNIT, 4 * ration, ration, 80), 144 * UNIT, "the knee alone credits 144");
        assert!(m.gain(&[(FOOD, biscuit)]) > 0, "an older record keeps its knee");
        // The live model starts the knee at the floor.
        assert_eq!(food_knee_demand(-4 * ration, demand), demand);
        assert_eq!(food_knee_demand(-6 * ration, demand), -6 * ration, "more free copies than the floor stay");
        assert_eq!(food_knee_demand(-4 * ration, 10 * ration), -4 * ration, "past the floor: the knee as set");
        assert_eq!(food_knee_demand(UNIT, demand), UNIT, "no knee stays off");
        m.curves[STAPLE_FOOD][2] = food_knee_demand(-4 * ration, demand);
        assert_eq!(m.gain(&[(FOOD, biscuit)]), 0, "the floor is met: no biscuit");
        assert_eq!(buy(&m), 0, "the floor is met: no ration");
        m.curves[FOOD][3] = 3 * scroll + biscuit;
        assert!(buy(&m) > 0, "115 of 150: a ration");
        // Past the floor (a long trip's positive demand) the knee decays as before.
        m.curves[FOOD] = [FOOD as i64, w_food, 10 * ration, 6 * ration, 0];
        assert!(m.value(FOOD, &m.curves[FOOD].clone(), 6 * ration) < coverage(&m.curves[FOOD], 6 * ration));
    }
    #[test]
    fn replenishment_competes_with_existing_and_substitute_stock() {
        let mut m = model();
        m.supplies = vec![[0, 0, ATTACK as i64, UNIT], [1, 0, ATTACK as i64, UNIT]];
        let first = m.ware(0, 0, 1);
        let two_kinds = m.gain(&[(ATTACK, UNIT), (ATTACK, UNIT)]);
        assert!(two_kinds < first * 2, "two kinds do not each claim the full shortage");
        m.curves[ATTACK][3] = 10 * UNIT;
        assert!(m.ware(0, 0, 1) < first);
        m.curves[ATTACK][2] = -UNIT; // one-time access/repair, such as a class book
        assert_eq!(m.ware(0, 0, 1), 0);
    }
    #[test]
    fn light_after_the_reserve_has_positive_diminishing_purchase_value() {
        let mut m = model();
        let torch = 5000 * UNIT;
        let target = 4 * torch;
        m.supplies.push([0, 0, LIGHT as i64, torch]);
        m.curves[LIGHT] = [LIGHT as i64, 100 * UNIT, -target, target - torch, 0];
        let to_reserve = m.ware(0, 0, 1);
        m.curves[LIGHT][3] = target;
        let extra = m.ware(0, 0, 1);
        m.curves[LIGHT][3] += torch;
        let another = m.ware(0, 0, 1);
        assert!(to_reserve > extra && extra > another && another > 0);
    }

    #[test]
    fn fuel_reserve_protects_carried_light_even_when_home_has_enough() {
        let mut m = model();
        let spare = item(Place::Pack, 0, 1);
        let torch_turns = 5000 * UNIT;
        m.supplies.push([PACK, 0, LIGHT as i64, torch_turns]);
        m.curves[LIGHT] = [LIGHT as i64, 100 * UNIT, -2 * torch_turns, 2 * torch_turns, 4 * torch_turns];
        assert!(m.protects_fuel(&spare));
        m.curves[LIGHT][3] += torch_turns;
        assert!(!m.protects_fuel(&spare));
        m.curves[LIGHT][2] = torch_turns;
        m.curves[LIGHT][3] = 2 * torch_turns;
        assert!(!m.protects_fuel(&spare));
    }

    #[test]
    fn exploration_resupply_and_disposal_read_the_same_reserve() {
        let mut m = model();
        m.supplies = vec![[PACK, 1, PHASE_RESERVE as i64, UNIT], [4, 0, PHASE_RESERVE as i64, UNIT]];
        m.curves[PHASE_RESERVE] = [PHASE_RESERVE as i64, UNIT, -2 * UNIT, UNIT, 0];
        assert!(m.keeps_exploration_supply(1, 1));
        assert!(m.supplies_shortfall(4, 0));
        m.curves[PHASE_RESERVE][3] = 3 * UNIT;
        assert!(!m.keeps_exploration_supply(1, 1));
        assert!(m.keeps_exploration_supply(1, 2));
        assert!(!m.supplies_shortfall(4, 0));
    }

    /// #1151: the copies of a fuel stack the light reserve still needs. 34
    /// torches of 5,000 turns against 20,000: four, the rest can go. Other
    /// carried fuel lowers it; a reserve met elsewhere needs none; the whole
    /// stack short of the reserve keeps all of it (what `protects_fuel` says).
    #[test]
    fn the_fuel_reserve_keeps_only_the_copies_it_needs() {
        let mut m = model();
        let torch_turns = 5000 * UNIT;
        m.supplies.push([PACK, 0, LIGHT as i64, torch_turns]);
        let stack = item(Place::Pack, 0, 34);
        m.curves[LIGHT] = [LIGHT as i64, 100 * UNIT, -4 * torch_turns, 34 * torch_turns, 0];
        assert_eq!(m.fuel_keep(&stack), 4);
        assert!(m.protects_fuel(&stack), "the whole stack would undercut the reserve");
        m.curves[LIGHT][3] = 34 * torch_turns + 3 * torch_turns / 2; // a flask's worth carried elsewhere
        assert_eq!(m.fuel_keep(&stack), 3);
        m.curves[LIGHT][3] = 38 * torch_turns;
        assert_eq!(m.fuel_keep(&stack), 0);
        assert!(!m.protects_fuel(&stack));
        let few = item(Place::Pack, 0, 3);
        m.curves[LIGHT][3] = 3 * torch_turns;
        assert_eq!(m.fuel_keep(&few), 3, "short of the reserve: all of it stays");
        m.curves[LIGHT][2] = torch_turns; // no reserve row
        assert_eq!(m.fuel_keep(&stack), 0);
    }

    /// #1151: the copies of a Remove Curse ware read now: what the CURSE row
    /// lacks while it has weight (`BI_FIRST_CURSED`); none without a curse,
    /// none once a carried scroll covers it.
    #[test]
    fn a_remove_curse_ware_is_read_now_only_for_a_curse() {
        let mut m = model();
        m.supplies.push([5, 2, CURSE as i64, UNIT]);
        m.curves[CURSE] = [CURSE as i64, 100 * UNIT, -UNIT, 0, 0];
        assert_eq!(m.decurse_copies(5, 2), 1);
        assert_eq!(m.decurse_copies(5, 3), 0, "another ware");
        m.curves[CURSE][3] = UNIT;
        assert_eq!(m.decurse_copies(5, 2), 0, "a carried scroll covers it");
        m.curves[CURSE] = [CURSE as i64, 0, -UNIT, 0, 0];
        assert_eq!(m.decurse_copies(5, 2), 0, "no curse to remove");
    }

    /// #1151 (review of #1155): a lantern at 5,000 turns and six 7,500-turn
    /// flasks against a 20,000-turn reserve. The model gives two bottles to
    /// refuelling and spreads their fuel over the six (2,500 a copy); the
    /// floor counts the physical fuel, so two flasks stay, not six.
    #[test]
    fn the_light_floor_counts_physical_flasks() {
        let mut m = model();
        let flask = 7500 * UNIT;
        m.supplies.push([PACK, 0, LIGHT as i64, 2 * flask / 6]);
        m.curves[LIGHT] = [LIGHT as i64, 100 * UNIT, -20_000 * UNIT, 5000 * UNIT + 2 * flask, 0];
        let stack = KitItem { fuel: flask, ..item(Place::Pack, 0, 6) };
        assert_eq!(m.fuel_keep(&stack), 2);
        assert_eq!(m.fuel_keep(&KitItem { fuel: 0, ..stack }), 6, "the modeled units alone");
    }

    /// #1151 (review of #1155): every weighted reserve row counts. Six Phase
    /// Door against a reserve of six keep all six; a seventh carried
    /// elsewhere frees one.
    #[test]
    fn the_reserve_floor_keeps_the_phase_door_reserve() {
        let mut m = model();
        m.supplies.push([PACK, 0, PHASE as i64, UNIT]);
        m.supplies.push([PACK, 0, PHASE_RESERVE as i64, UNIT]);
        m.curves[PHASE_RESERVE] = [PHASE_RESERVE as i64, 100 * UNIT, -6 * UNIT, 6 * UNIT, 0];
        let stack = item(Place::Pack, 0, 6);
        assert_eq!(m.reserve_keep(&stack), 6);
        assert_eq!(m.fuel_keep(&stack), 0, "no light row");
        m.curves[PHASE_RESERVE][3] = 7 * UNIT;
        assert_eq!(m.reserve_keep(&stack), 5);
        m.curves[PHASE_RESERVE][1] = 0;
        assert_eq!(m.reserve_keep(&stack), 0, "an unweighted row reserves nothing");
    }

    /// #1151: an overweight Borg with a curse to remove still buys a Remove
    /// Curse scroll (schema 20): it is read in town, so the weight repair
    /// does not take it away. Schema 19 left without it.
    #[test]
    fn an_overweight_borg_still_buys_the_remove_curse_it_reads_in_town() {
        use crate::borg_town_record::{action, first_action, step, StepInput, PARAMS};
        use crate::borg_town_solve::Limits;
        use crate::borg_town_stock::Candidate;
        let scroll = Candidate { shop: 4, slot: 0, kind: 1, tval: crate::headers::list_tvals_h::TV_SCROLL as u8, sval: 1,
            price: 100, qty: 5, weight: 5, slots_cost: 1, stack_count: 0, class: 1 };
        let decide_with = |revision: i64, weight: i64, curse: bool, unreadable: bool| {
            let mut m = Model { available: vec![[4, 0, 5]], packing: None,
                curves: (0..COUNT).map(|i| [i as i64, 0, UNIT, 0, 0]).collect(), supplies: vec![[4, 0, CURSE as i64, UNIT]] };
            m.curves[CURSE] = [CURSE as i64, if curse { 100 * UNIT } else { 0 }, -UNIT, 0, 0];
            let mut traits = [0; BI_MAX as usize];
            traits[BI_CARRY as usize] = 100;
            let input = StepInput { carry: None, departure: false, shop_overloaded: false, storing: None, revision, capability: Some(&m), utility: true,
                black_market_reserve: 0, black_market_percentage: -1, candidates: vec![scroll.clone()],
                facts: &[], tryon: &[], limits: Limits { gold: 89_159, pack_slots: 4, weight },
                urgent: vec![], params: [0; PARAMS], traits: &traits, power: 0, carried: &[],
                cure_spell: false, reads_now: !unreadable, kit: &[], home_slots: 0 };
            let output = step(&input);
            let (code, at, _, _) = first_action(&input.candidates, &input.urgent, &output, input.facts, input.kit);
            (code, at[2])
        };
        let decide = |revision: i64, weight: i64, curse: bool| decide_with(revision, weight, curse, false).0;
        assert_eq!(decide_with(20, -993, true, false), (action::BUY, 1), "overweight, read in town: the copy read now");
        assert_eq!(decide(20, -993, true), action::BUY);
        assert_eq!(decide_with(20, -993, true, true).0, action::LEAVE,
            "town enchanting would not read it (blind, confused, amnesiac, dark, or its town timer run out): weighed");
        assert_eq!(decide(19, -993, true), action::LEAVE, "the recorded visit's weight repair");
        assert_eq!(decide(20, 100, true), action::BUY);
        assert_eq!(decide(20, -993, false), action::LEAVE, "no curse to remove");
    }

    #[test]
    fn keeping_and_buying_use_identical_units_and_home_withdrawals_reprice() {
        let mut m = model();
        m.supplies = vec![[PACK, 0, ATTACK as i64, UNIT], [HOME, 0, ATTACK as i64, UNIT]];
        let pack = item(Place::Pack, 0, 1);
        let home = item(Place::Home, 0, 1);
        m.curves[ATTACK][3] = UNIT;
        let loss = m.keep(&pack);
        m.change(&pack, -1);
        assert_eq!(loss, m.take(&home));
        let first = m.take(&home);
        m.change(&home, 1);
        assert!(m.take(&home) < first);
        m.curves[ATTACK][4] = UNIT;
        assert!(m.reserve(&home, -1, 500) < 0);
    }
    #[test]
    fn selling_or_storing_the_recharge_target_removes_the_purchase_demand() {
        let mut m = model();
        m.curves[RECHARGE_TARGET][1] = 0;
        m.curves[RECHARGE_TARGET][3] = UNIT;
        m.supplies.push([PACK, 0, RECHARGE_TARGET as i64, UNIT]);
        assert!(m.gain(&[(RECHARGE, UNIT)]) > 0);
        m.change(&item(Place::Pack, 0, 1), -1);
        assert_eq!(m.gain(&[(RECHARGE, UNIT)]), 0);
    }
    /// #1004: the look-ahead keeps a first book whose spell comes in a few
    /// levels; 0 is today's test (castable now).
    #[test]
    fn book_look_ahead_counts_spells_a_few_levels_away() {
        let spec = crate::params::SPECS.iter().find(|s| s.name == "town_book_lookahead_levels").unwrap();
        assert_eq!((spec.default, spec.min, spec.max), (1, 0, 50));
        // today's test: castable now only
        assert!(book_spell_counts(1, 1, 1, 1, 0));
        assert!(!book_spell_counts(1, 2, 1, 1, 0), "mana above the max SP");
        // Ranger, Remove Hunger L3, at CL1 with 0 SP
        assert!(!book_spell_counts(3, 1, 1, 0, 0));
        assert!(book_spell_counts(3, 1, 1, 0, 2));
        assert!(!book_spell_counts(3, 1, 1, 0, 1));
        // Rogue, Detect Monsters L5, at CL1
        assert!(book_spell_counts(5, 1, 1, 0, 4));
        assert!(!book_spell_counts(5, 1, 1, 0, 3));
        // Paladin, Bless L1 2 SP, at CL1 with 1 SP (Half-Elf, Elf, Half-Troll)
        assert!(!book_spell_counts(1, 2, 1, 1, 0));
        assert!(book_spell_counts(1, 2, 1, 1, 4));
    }

    /// #1004: the look-ahead applies to owned books only, never to a shop's,
    /// so purchases are unchanged (review of #1019, finding 3).
    #[test]
    fn book_look_ahead_is_for_owned_books_only() {
        assert_eq!(book_lookahead(PACK, 4), 4);
        assert_eq!(book_lookahead(HOME, 4), 4);
        for shop in 0..=7 {
            assert_eq!(book_lookahead(shop, 4), 0, "shop scope {shop}");
        }
        assert_eq!(book_lookahead(PACK, 0), 0);
    }

    #[test]
    fn owning_a_usable_class_book_closes_access_without_a_duplicate_stock_target() {
        let mut m = model();
        m.curves[BOOKS][2] = -UNIT;
        m.supplies.push([4, 0, BOOKS as i64, UNIT]);
        assert!(m.ware(4, 0, 1) > 0);
        assert_eq!(m.ware(4, 0, 2), m.ware(4, 0, 1));
        m.curves[BOOKS][3] = UNIT;
        assert_eq!(m.ware(4, 0, 1), 0);
    }
    #[test]
    fn temporary_sight_and_snapshot_detection_share_time_units() {
        assert_eq!(effect_supply(&[(EF_DETECT_INVISIBLE_MONSTERS as u16, 0, 0)], 20, 1000), [(INVISIBLE, 1000 * UNIT)]);
        assert_eq!(effect_supply(&[(EF_TIMED_INC as u16, TMD_SINVIS as i32, 30)], 20, 1000), [(INVISIBLE, 30 * UNIT)]);
    }
    #[test]
    fn schema_seven_accepts_its_earlier_append_only_table() {
        let mut m = model();
        m.curves.truncate(53);
        assert!(m.valid());
        assert!(m.gain(&[(ATTACK, UNIT)]) > 0);
    }
    #[test]
    fn oil_is_allocated_to_fuel_or_ammunition_without_counting_a_bottle_twice() {
        assert_eq!(oil_supply(1, 1, 2500, 7500), [(LIGHT, 7500 * UNIT)]);
        // #649: a flask of oil (1d4, weight 20, exploding) does 22.5, as the engine.
        assert_eq!(thrown_damage(1, 4, 20, true), 22_500);
        assert_eq!(thrown_damage(1, 4, 5, false), 5_000, "an Iron Shot thrown by hand");
        assert_eq!(thrown_damage(1, 2, 4, false), 3_000, "a Rounded Pebble thrown by hand");
        assert_eq!(oil_supply(1, 0, 2500, 7500), [(ATTACK, 2500)]);
        let held = oil_supply(5, 2, 2500, 7500);
        assert_eq!(held, [(LIGHT, 3000 * UNIT), (ATTACK, 1500)]);
        assert_eq!(held[0].1 * 5 / (7500 * UNIT) + held[1].1 * 5 / 2500, 5);
    }
    #[test]
    fn malformed_replay_facts_cannot_index_outside_the_capability_table() {
        let mut m = model();
        assert!(m.valid());
        m.supplies.push([0, 0, COUNT as i64, UNIT]);
        assert!(!m.valid());
        m.supplies[0][2] = 0;
        m.supplies[0][3] = -UNIT;
        assert!(!m.valid());
    }
    #[test]
    fn unsupported_preparation_and_harmful_projections_have_no_combat_value() {
        use crate::headers::list_projections_h::*;
        assert!(effect_supply(&[(EF_TIMED_INC as u16,TMD_ATT_CONF as i32,10000)],20,1000).is_empty());
        for (e,sub) in [(EF_SPHERE,PROJ_DARK_WEAK),(EF_TOUCH,PROJ_MAKE_TRAP)] {
            assert!(effect_supply(&[(e as u16,sub as i32,20)],20,1000).is_empty());
        }
        assert_eq!(effect_supply(&[(EF_BOLT_STATUS as u16,PROJ_AWAY_ALL as i32,100)],20,1000),[(OTHER,UNIT)]);
    }
    #[test]
    fn m13_confusion_wand_has_a_consumer_but_the_staff_does_not() {
        use crate::headers::list_projections_h::PROJ_MON_CONF;
        let effect=[(EF_BOLT_AWARE as u16,PROJ_MON_CONF as i32,20)];
        assert_eq!(effect_supply_for_consumer(&effect,20,1000,true),[(CONTROL,UNIT)]);
        assert!(effect_supply_for_consumer(&effect,20,1000,false).is_empty());
        let alternative=[(EF_RANDOM as u16,0,2),effect[0],(EF_BOLT_AWARE as u16,crate::headers::list_projections_h::PROJ_MON_STUN as i32,20)];
        assert!(effect_supply_for_consumer(&alternative,20,1000,true).is_empty(),"unsupported random alternatives do not acquire guaranteed control");
    }

    #[test]
    fn shop_control_requires_a_working_consumer() {
        use crate::headers::list_projections_h::*;
        for effect in [EF_BOLT_AWARE, EF_PROJECT_LOS_AWARE] {
            for projection in [PROJ_MON_CONF, PROJ_MON_STUN, PROJ_SLEEP_UNDEAD,
                PROJ_TURN_EVIL, PROJ_TURN_LIVING, PROJ_TURN_UNDEAD] {
                assert!(effect_supply(&[(effect as u16,projection as i32,20)],20,1000).is_empty());
            }
            for projection in [PROJ_MON_SLOW, PROJ_MON_HOLD, PROJ_SLEEP_ALL, PROJ_SLEEP_EVIL, PROJ_TURN_ALL] {
                assert_eq!(effect_supply(&[(effect as u16,projection as i32,20)],20,1000),[(CONTROL,UNIT)]);
            }
        }
    }

    #[test]
    fn mutually_exclusive_damage_branches_are_not_added() {
        use crate::headers::list_elements_h::{PROJ_FIRE,PROJ_COLD};
        for e in [EF_RANDOM,EF_SELECT] {
            assert_eq!(effect_supply(&[(e as u16,0,2),(EF_BALL as u16,PROJ_FIRE as i32,80),
                (EF_BALL as u16,PROJ_COLD as i32,80)],20,1000),[(ATTACK,80*UNIT)]);
            assert!(effect_supply(&[(e as u16,0,2),(EF_HEAL_HP as u16,0,20),
                (EF_BALL as u16,PROJ_FIRE as i32,80)],20,1000).is_empty(),"no guaranteed shared service");
        }
    }
    #[test]
    fn partial_timed_reductions_leave_value_for_another_dose() {
        let mut m=model();m.curves[CONFUSION]=[CONFUSION as i64,100*UNIT,-60*UNIT,0,0];
        let partial=effect_supply(&[(EF_TIMED_DEC as u16,TMD_CONFUSED as i32,20)],20,1000);
        assert_eq!(partial,[(CONFUSION,20*UNIT)]);
        let first=m.gain(&partial);m.curves[CONFUSION][3]+=20*UNIT;
        assert!(first>0 && m.gain(&partial)>0);
        m.curves[CONFUSION][3]=60*UNIT;assert_eq!(m.gain(&partial),0);
    }
    #[test]
    fn stacked_rods_keep_the_ready_rod_and_respect_charging_count() {
        assert_eq!(rod_uses(2,40,40,10),1);
        assert_eq!(rod_uses(2,40,40,20),1);
        assert_eq!(rod_uses(2,80,40,10),0);
        assert_eq!(rod_uses(2,0,40,2),2);
        assert_eq!(rod_uses(1,0,40,41),2);
    }
    #[test]
    fn wearable_and_fuel_share_one_curve_and_keep_slot_exclusivity() {
        use crate::borg_town_stock::Candidate;
        use crate::borg_town_solve::{Choice,Group,GroupKey,Limits};
        let cs:Vec<_>=(0..3).map(|i|Candidate {shop:0,slot:i,kind:u32::from(i)+1,tval:0,sval:0,
            price:1,qty:1,weight:0,slots_cost:1,stack_count:0,class:u16::from(i)}).collect();
        let mut m=model();m.supplies=(0..3).map(|i|[0,i,LIGHT as i64,UNIT]).collect();
        let choice=|i|Choice {picks:vec![(i,1)],cost:1,value:m.ware(0,i as u8,1),slots:1,weight:0};
        let groups=vec![Group {key:GroupKey::Slot(5),options:vec![Choice::default(),choice(0),choice(1)]},
            Group {key:GroupKey::Class(2),options:vec![Choice::default(),choice(2)]}];
        let limits=Limits {gold:100,pack_slots:5,weight:100};
        let input=crate::borg_town_record::StepInput { carry: None, departure: false, shop_overloaded: false,storing:None,revision:9,capability:Some(&m),utility:true,black_market_reserve:0,black_market_percentage:-1,candidates:cs.clone(),facts:&[],tryon:&[],limits,
            urgent:vec![],params:[0;crate::borg_town_record::PARAMS],traits:&[],power:0,carried:&[],cure_spell:false,reads_now:false,kit:&[],home_slots:10};
        let merged=shared_groups(groups,&input,&cs,&m,&limits,(0,100,0));assert_eq!(merged.len(),1);
        for option in &merged[0].options {
            assert!(option.picks.iter().filter(|&&(i,_)|i<2).count()<=1);
            assert_eq!(option.value,m.gain(&[(LIGHT,option.picks.len() as i64*UNIT)]));
        }
        assert!(merged[0].options.iter().any(|o|o.picks.len()==2));
    }
    #[test]
    fn home_sale_changes_the_next_reserve_marginal() {
        let mut m=model();let home=item(Place::Home,0,1);m.supplies=vec![[HOME,0,ATTACK as i64,UNIT]];
        m.curves[ATTACK][4]=2*UNIT;let first=m.reserve(&home,-1,500);
        m.change_home(&home,-1);let second=m.reserve(&home,-1,500);
        assert!(second<first,"the final remaining reserve is more valuable");
    }

    /// #491: a healing supply fills the reserve too; below the reserve each
    /// potion adds the same value on top of the diminishing curve, past it
    /// only the curve's.
    #[test]
    fn healing_reserve_is_linear_up_to_its_size_then_the_curve() {
        let hp = 40;
        let units = effect_supply_linear(&[(EF_HEAL_HP as u16, 0, 20)], hp, 1, false);
        assert!(units.contains(&(HEAL, 20 * UNIT)) && units.contains(&(HEAL_RESERVE, 20 * UNIT)));
        let mut m = model();
        // Healing curve: weight 100 per HP of demand 1000 HP; reserve of 3
        // potions (60 HP) at the curve's first-HP slope (weight / demand).
        m.curves[HEAL] = [HEAL as i64, 100 * UNIT, 1000 * UNIT, 0, 0];
        let reserve = 3 * 20 * UNIT;
        m.curves[HEAL_RESERVE] = [HEAL_RESERVE as i64, 100 * UNIT * reserve / (1000 * UNIT), -reserve, 0, 0];
        m.supplies.push([0, 0, HEAL as i64, 20 * UNIT]);
        m.supplies.push([0, 0, HEAL_RESERVE as i64, 20 * UNIT]);
        let curve_only = |m: &Model| coverage(&m.curves[HEAL], m.curves[HEAL][3] + 20 * UNIT) - coverage(&m.curves[HEAL], m.curves[HEAL][3]);
        let mut extra = Vec::new();
        for _ in 0..4 {
            extra.push(m.ware(0, 0, 1) - curve_only(&m));
            m.curves[HEAL][3] += 20 * UNIT;
            m.curves[HEAL_RESERVE][3] += 20 * UNIT;
        }
        assert!(extra[0] > 0 && extra[0] == extra[1] && extra[1] == extra[2], "{extra:?}");
        assert_eq!(extra[3], 0, "nothing past the reserve");
        // Off: zero weight adds nothing.
        m.curves[HEAL_RESERVE][1] = 0;
        assert_eq!(m.ware(0, 0, 1), curve_only(&m));
    }

    /// #491: healing speed. At 66%, Cure Light Wounds (20 HP) counts in full
    /// up to 30 max HP and less above; one that heals the whole of max HP
    /// always counts in full; 0 is HP alone.
    #[test]
    fn healing_units_weigh_the_share_of_max_hp_one_swallow_heals() {
        assert_eq!(heal_units(20, 30, 66), 20 * UNIT);
        assert!(heal_units(20, 31, 66) < 20 * UNIT);
        assert_eq!(heal_units(20, 300, 66), 20 * 20 * UNIT * 100 / (300 * 66));
        assert_eq!(heal_units(60, 300, 66), 60 * 60 * UNIT * 100 / (300 * 66));
        assert_eq!(heal_units(300, 300, 66), 300 * UNIT);
        assert_eq!(heal_units(1200, 300, 66), 300 * UNIT);
        assert_eq!(heal_units(20, 300, 0), 20 * UNIT);
        assert_eq!(heal_units(20, 10, 66), 10 * UNIT);
        // #487: at 108 max HP a Cure Light Wounds is ~5.6 HP on the curve,
        // but fills the reserve with its 20 real HP.
        let cure_light = heal_units(20, 108, 66);
        assert!(cure_light < 6 * UNIT);
        assert_eq!(reserve_heal(cure_light, heal_units(20, 108, 0), true), 20 * UNIT);
        assert_eq!(reserve_heal(cure_light, heal_units(20, 108, 0), false), cure_light);
    }
}

#[cfg(test)]
mod bold_is_not_a_buff_tests {
    use super::*;

    /// #486: a Bold timed effect (wine's) supplies nothing, while a fear
    /// cure (a Potion of Boldness, CURE:AFRAID) still supplies FEAR.
    #[test]
    fn a_bold_effect_supplies_nothing_and_a_fear_cure_still_supplies_fear() {
        let wine = effect_supply(&[(EF_TIMED_INC as u16, TMD_BOLD as i32, 99)], 20, 1000);
        assert!(wine.iter().all(|&(cap, _)| cap != BUFF), "{wine:?}");
        let boldness = effect_supply(&[(EF_CURE as u16, TMD_AFRAID as i32, 0)], 20, 1000);
        assert!(boldness.iter().any(|&(cap, units)| cap == FEAR && units > 0), "{boldness:?}");
    }

    /// #486: Boldness is no buff to the mapping; the buffs the core does
    /// take stay.
    #[test]
    fn bold_is_not_a_buff() {
        assert_eq!(timed_cap(TMD_BOLD), None);
        assert_eq!(timed_cap(TMD_HERO), Some(BUFF));
        assert_eq!(timed_cap(TMD_SHERO), Some(BUFF));
        assert_eq!(timed_cap(TMD_BLESSED), Some(BUFF));
    }
}

#[cfg(test)]
mod class_heal_tests {
    use super::*;

    /// #487: with no class override (the compiled defaults) every class
    /// reads the general scale and reserve.
    #[test]
    fn class_overrides_fall_back_to_the_general_values() {
        for class in 0..9 {
            assert_eq!(heal_curve_scale_percent(class), param(Param::town_heal_curve_scale_percent));
            assert_eq!(heal_reserve_hp_percent(class), param(Param::town_heal_reserve_hp_percent));
        }
        assert_eq!(heal_curve_scale_percent(99), param(Param::town_heal_curve_scale_percent));
        assert_eq!(heal_reserve_hp_percent(99), param(Param::town_heal_reserve_hp_percent));
    }

    #[test]
    fn shots_for_every_class_by_its_percent() {
        // #666: -1 keeps C (the Ranger only); a percent applies to any class.
        assert_eq!(missiles_percent(CLASS_RANGER, -1), 100);
        assert_eq!(missiles_percent(0, -1), 0);
        assert_eq!(missiles_percent(0, 75), 75);
        assert_eq!(missiles_percent(CLASS_RANGER, 100), 100);
        // Fewer shots wanted with flasks or attack-wand charges in the pack.
        assert_eq!(missiles_other_ranged(1000, 4, 50), 1000);
        assert_eq!(missiles_other_ranged(1000, 5, 50), 500);
        assert_eq!(missiles_other_ranged(1000, 20, 100), 1000);
    }

    #[test]
    fn detect_invisible_is_a_diminishing_curve_not_a_reserve() {
        // #831: off, #663's low value stands; on, the first read is worth
        // `first` * half / (half + 1), each next one less, none a requirement.
        assert_eq!(invisible_curve(0, 500, 1000), None);
        let (weight, demand) = invisible_curve(2, 500, 1000).unwrap();
        assert_eq!((weight, demand), (1000, 2000));
        let row = [INVISIBLE as i64, weight, demand, 0, 0];
        let (one, two, three) = (coverage(&row, 1000), coverage(&row, 2000), coverage(&row, 3000));
        assert_eq!(two, 500, "half of the most it pays, at `half` reads");
        assert!(one > two - one && two - one > three - two, "diminishing: {one} {two} {three}");
        assert!(coverage(&row, 9000) < weight, "never the whole: it is no requirement");
    }

    #[test]
    fn what_the_borg_never_buys_keeps_a_small_value() {
        // #663: one percent, above zero so a carried copy is kept.
        assert_eq!(low_value(55_000), 550);
        assert!(low_value(55_000) > 0);
        let scroll = coverage(&[MAP as i64, low_value(55_000), 1_100_000, 0, 0], 1_000_000);
        let phase = coverage(&[PHASE as i64, 55_000, 1_100, 0, 0], 1_000);
        assert!(scroll * 50 < phase, "{scroll} against a Phase Door's {phase}");
    }
}

/// borg-reborn-rs (#831): the curve's first value per read, in percent of the
/// trip's escape weight, by what the Borg can already do about an invisible
/// monster: nothing (Warriors, Blackguards, and others until they learn a
/// spell), cast Detect Evil (reveals the evil ones, ghosts and poltergeists,
/// not a clear icky thing), or cast a spell that reveals invisible monsters.
fn invisible_percent(st: &BorgState) -> i32 {
    // borg-reborn-rs (#1763, owner: the purchases should fall "when we have
    // ... see invisible"): with `town_invisible_see_as_spell`, a Borg that sees
    // invisible (BI_SINV: race, gear, a form) values the reads as a class whose
    // spell reveals invisible monsters does. A scroll still detects beyond
    // sight, so it keeps that small value.
    let sees = param(Param::town_invisible_see_as_spell) > 0
        && st.borg.tr(crate::borg_headers::borg_trait_h::BI_SINV) > 0;
    param(if sees || crate::borg_magic::detects_invisible(st) { Param::town_invisible_spell_percent }
        else if crate::borg_magic::detects_evil(st) { Param::town_invisible_evil_percent }
        else { Param::town_invisible_percent })
}

/// borg-reborn-rs (#831): the Detect Invisible curve: `first` is the value of
/// the first read, `half` reads (each `service` units of INVISIBLE supply)
/// give half of the most the curve can pay (`first * half`): the diminishing
/// shape of Phase Door and the flasks, so a second and a third read are worth
/// less than the first and no number of them is a requirement. `None` with
/// no `half`: the curve stays #663's low value.
fn invisible_curve(half: i64, first: i64, service: i64) -> Option<(i64, i64)> {
    (half > 0).then(|| (first * half, half * service))
}

/// borg-reborn-rs (#663, owner): the weight of what the Borg never buys
/// (Magic Mapping, Detect Invisible, Light, a fear cure while not afraid): one
/// percent of the ordinary weight, so a copy it carries still counts.
fn low_value(ordinary: i64) -> i64 {
    ordinary / 100
}

/// borg-reborn-rs (#557, owner): a Word of Recall's value (the walk it
/// saves) times `town_recall_value_percent` / 100.
pub(crate) fn recall_value_scaled(value: i64) -> i64 {
    scale_percent(value, param(Param::town_recall_value_percent))
}

/// borg-reborn-rs (#557, #859): the RECALL curve's weight and demand, and the
/// RECALL_RESERVE row. `scale` 0 is #557: with a reserve, a requirement
/// (negative demand) worth the full trip weight a scroll and nothing past
/// it; without, the walk a scroll saves on a one-scroll diminishing curve.
/// `scale` > 0 (#859, owner: "use the trip weight"): every scroll on a
/// diminishing curve on the trip weight, weight and demand scaled together
/// as the healing and Phase Door curves are (each scroll worth less than the
/// last, never nothing), and the reserve a requirement on top of it.
fn recall_curve(trip_weight: i64, walk_value: i64, reserve: i64, scale: i32) -> ((i64, i64), Option<(i64, i64)>) {
    if scale > 0 {
        let reserve_row = (reserve > 0).then(|| (trip_weight * reserve, -(reserve * UNIT)));
        return ((scale_percent(trip_weight, scale), scale_percent(UNIT, scale)), reserve_row.or(Some((0, UNIT))));
    }
    if reserve > 0 { ((trip_weight * reserve, -(reserve * UNIT)), None) } else { ((walk_value, UNIT), None) }
}

/// borg-reborn-rs (#859): the room the Word of Recall reserve still needs in
/// the pack: the copies short of `reserve` (whole scrolls, the carried ones
/// counted on the RECALL curve), times the lightest copy on offer, and a slot
/// when none is carried. Nothing when no offered ware supplies Recall.
pub(crate) fn recall_room(m: &Model, reserve: i64, candidates: &[crate::borg_town_stock::Candidate]) -> (i64, i32) {
    let Some(row) = m.curves.get(RECALL) else { return (0, 0) };
    let short = reserve - row[3] / UNIT;
    if reserve <= 0 || short <= 0 { return (0, 0); }
    let lightest = candidates.iter()
        .filter(|c| c.qty > 0 && m.units(i64::from(c.shop), i64::from(c.slot), 1).iter().any(|&(id, _)| id == RECALL))
        .map(|c| i64::from(c.weight)).min();
    lightest.map_or((0, 0), |w| (short * w, i32::from(row[3] == 0)))
}

/// borg-reborn-rs (#863): whether the prepared rows exist (`town_prepared_percent`
/// above 0); off, the model has the shape it had before.
/// borg-reborn-rs (#863, owner: "it is important that in the first level we
/// have the staples"): the variety logic (the staples' decay and the prepared
/// remedies) starts once the Borg has been `town_variety_min_depth` deep. Before
/// it the first purchases are the staples' alone: healing, escapes, oil, food,
/// light, missiles and Recall, as before #863. Constant within a town visit.
fn variety_started(st: &BorgState) -> bool {
    st.borg.tr(BI_MAXDEPTH) >= param(Param::town_variety_min_depth)
}

/// The restoring-mushroom reserve applies during town planning from its depth
/// threshold, while there is no current stat drain. Out-of-depth stat drains
/// and immediate restoration are handled by the ordinary stat rows.
fn restore_stat_on(st: &BorgState) -> bool {
    variety_started(st) && param(Param::town_restore_stat_percent) > 0
        && st.borg.tr(BI_MAXDEPTH) >= param(Param::town_restore_stat_min_depth)
        && (0..5).all(|stat| st.borg.tr(BI_ISFIXSTR + stat) == 0)
}

/// borg-reborn-rs (#895): device rows apply once variety starts.
fn device_on(st: &BorgState) -> bool { variety_started(st) && param(Param::town_device_percent) > 0 }

/// borg-reborn-rs (#1688, owner: "count devices, not charges"): the detection
/// device row (`DEV_DETECT`) asks for one charged device and each charged copy
/// is one device on it, so a second copy of the kind is a spare; the charges
/// are refilled by recharging or bought (`RECHARGE_TARGET`, the shared curves).
pub(crate) fn detect_devices() -> bool { param(Param::town_device_detect_devices) != 0 }

/// borg-reborn-rs (#1694, owner: the other device rows too): with
/// `town_device_rows_devices` the attack, escape and control device rows
/// (`DEV_ATTACK`, `DEV_ESCAPE`, `DEV_CONTROL`) count one charged device, as the
/// detection row does with `town_device_detect_devices`.
fn rows_devices() -> bool { param(Param::town_device_rows_devices) != 0 }

/// The device `row` asks for one charged device and counts each charged copy as one.
fn counts_devices(row: usize) -> bool { row_counts_devices(row, detect_devices(), rows_devices()) }

/// `counts_devices` with the two switches given: `detect` for the detection
/// row, `others` for the attack, escape and control rows.
fn row_counts_devices(row: usize, detect: bool, others: bool) -> bool {
    match row {
        DEV_DETECT => detect,
        DEV_ATTACK | DEV_ESCAPE | DEV_CONTROL => others,
        _ => false,
    }
}

/// A device's copy past the first of its kind is a spare (`Model::discard_copies`):
/// it feeds at least one device row, and every device row it feeds counts devices.
fn device_spare(supplies: &[(usize, i64)]) -> bool { spare_device(supplies, counts_devices) }

fn spare_device(supplies: &[(usize, i64)], counts: impl Fn(usize) -> bool) -> bool {
    let rows: Vec<usize> = supplies.iter().filter(|&&(cap, n)| n > 0 && (DEV_ATTACK..=DEV_CONTROL).contains(&cap))
        .map(|&(cap, _)| cap).collect();
    !rows.is_empty() && rows.into_iter().all(counts)
}

/// borg-reborn-rs (#1688, review of #1692, P2): the `DEVICE_STACK` marker: the
/// stack's copies (1..=255), its usable charges or ready rods, whether it is a
/// rod, and the device rows that count devices (one bit each from `DEV_ATTACK`).
pub(crate) fn device_stack(copies: i64, usable: i64, rod: bool, rows: &[usize]) -> i64 {
    let mask = rows.iter().filter(|&&row| (DEV_ATTACK..=DEV_CONTROL).contains(&row))
        .fold(0i64, |m, &row| m | 1 << (row - DEV_ATTACK));
    (copies.clamp(1, 255) << 32) | (usable.clamp(0, 1 << 24) << 6) | (mask << 1) | i64::from(rod)
}

/// The rods of a stack of `copies` charging with `timeout` left, as the engine
/// counts them (obj-util.c:number_charging:1020-1039, at `c14fa18b`): one per started
/// `cooldown`, at most the stack.
fn charging_rods(copies: i64, timeout: i64, cooldown: i64) -> i64 {
    if cooldown <= 0 || timeout <= 0 { return 0; }
    ((timeout + cooldown - 1) / cooldown).min(copies)
}

/// The charged devices `count` copies of a `DEVICE_STACK` stack hold as the
/// engine splits it (obj-util.c:distribute_charges:960-1014, at `c14fa18b`): a part of a
/// wand or staff stack takes `charges * count / copies` charges, and a device is
/// charged with one of them; a part of a rod stack takes the charging time first,
/// so its ready rods are those past the stack's charging ones.
fn stack_devices(marker: i64, count: i64) -> i64 {
    let copies = (marker >> 32).max(1);
    let usable = (marker >> 6) & ((1 << 25) - 1);
    let count = count.max(0);
    if marker & 1 != 0 { (count - (copies - usable).max(0)).max(0) }
    else { count.min(usable * count / copies) }
}

/// `count` copies of a source whose per-copy supply is `rows` (one copy's
/// units each, the `DEVICE_STACK` marker among them): `count` times one copy,
/// except on the device rows its marker counts in devices, which take the
/// engine's split (`stack_devices`). The marker itself is not a supply.
fn stack_units(rows: &[(usize, i64)], count: i64) -> Vec<(usize, i64)> {
    let marker = rows.iter().find(|&&(cap, _)| cap == DEVICE_STACK).map(|&(_, m)| m);
    rows.iter().filter(|&&(cap, _)| cap != DEVICE_STACK).filter_map(|&(cap, n)| {
        match marker {
            Some(m) if (DEV_ATTACK..=DEV_CONTROL).contains(&cap) && (m >> 1) & (1 << (cap - DEV_ATTACK)) != 0 => {
                // A negative count is copies leaving (`Model::keep`).
                let devices = stack_devices(m, count.abs()) * count.signum();
                (devices != 0).then_some((cap, devices * UNIT))
            }
            _ => Some((cap, n * count)),
        }
    }).collect()
}

/// borg-reborn-rs (#895): a device row's weight and demand: a requirement of
/// `charges` charges worth `percent` of the trip weight together, each an Nth.
fn device_row(trip_weight: i64, percent: i32, charges: i32) -> (i64, i64) {
    (scale_percent(trip_weight, percent), -i64::from(charges.max(1)) * UNIT)
}

/// borg-reborn-rs (#895, review of #898 F6): whether a device does damage
/// beyond light. A Wand of Light's `LINE:LIGHT_WEAK` hurts light-sensitive
/// monsters only, so its charges do not fill the ranged attack row; the shared
/// ATTACK curve still counts them as before.
fn device_attack(effects: &[(u16, i32, i64)], hp: i64, service_turns: i64, confusion: bool) -> bool {
    use crate::headers::list_projections_h::PROJ_LIGHT_WEAK;
    let kept: Vec<(u16, i32, i64)> = effects.iter().filter(|&&(_, subtype, _)| subtype as u32 != PROJ_LIGHT_WEAK).copied().collect();
    effect_supply_for_consumer(&kept, hp, service_turns, confusion).iter().any(|&(id, units)| id == ATTACK && units > 0)
}

/// Damage that can cover general threats, leaving niche light or dispels
/// to the existing attack scorer's monster-specific evaluation.
pub(crate) fn ranged_effect_damage(effects: &[(u16, i32, i64)], hp: i64) -> i64 {
    use crate::headers::list_projections_h::{PROJ_DISP_EVIL, PROJ_DISP_UNDEAD, PROJ_LIGHT_WEAK};
    let general: Vec<_> = effects.iter().copied().filter(|&(_, projection, _)| {
        !matches!(projection as u32, PROJ_LIGHT_WEAK | PROJ_DISP_EVIL | PROJ_DISP_UNDEAD)
    }).collect();
    effect_supply_for_consumer(&general, hp, 1, false).into_iter()
        .find_map(|(id, damage)| (id == ATTACK).then_some(damage / UNIT)).unwrap_or(0)
}

/// borg-reborn-rs (#895): a ware's supplies without what an escape staff gives:
/// the shared TELEPORT capability and the device row.
fn without_escape(supply: Vec<(usize, i64)>) -> Vec<(usize, i64)> {
    supply.into_iter().filter(|&(id, _)| id != TELEPORT && id != DEV_ESCAPE).collect()
}

/// borg-reborn-rs (#895): the charges of Staffs of Teleportation in the pack, in `UNIT`s.
fn carried_escape_charges(st: &BorgState) -> i64 {
    st.items.items.iter()
        .filter(|i| i.iqty > 0 && i.aware && u32::from(i.tval) == TV_STAFF && i32::from(i.sval) == st.item_val.sv_staff_teleportation)
        .map(|i| i64::from(i.pval).max(0) * UNIT).sum()
}

/// borg-reborn-rs (#895): whether a Staff of Teleportation on offer is switched off for a
/// small purse: below the `floor` (on the purse, not the price) and with none carried (`carried` charges).
fn escape_gated(floor: i64, gold: i64, carried: i64) -> bool { floor > 0 && gold < floor && carried == 0 }

/// borg-reborn-rs (#863): the staple rows exist when any staple has a knee.
fn staple_on(st: &BorgState) -> bool {
    variety_started(st) && [Param::town_staple_clw, Param::town_staple_csw, Param::town_staple_ccw, Param::town_staple_phase,
     Param::town_staple_oil, Param::town_staple_food, Param::town_staple_light].into_iter().any(|p| param(p) > 0)
}

/// borg-reborn-rs (#863): whether the prepared rows exist (`town_prepared_percent`
/// above 0, the variety started); off, the model has the shape it had before.
fn prepared_on(st: &BorgState) -> bool { variety_started(st) && param(Param::town_prepared_percent) > 0 }

/// borg-reborn-rs (#1134): whether the Cure Critical Wounds row exists.
fn prepared_ccw_on(st: &BorgState) -> bool {
    // borg-reborn-rs (#1438): the gate floor needs the row too, with or without
    // town_prepared_ccw copies of its own.
    ccw_row_on(prepared_on(st), param(Param::town_prepared_ccw), param(Param::town_ccw_gate_floor))
}

fn ccw_row_on(prepared: bool, copies: i32, floor_flag: i32) -> bool { prepared && (copies > 0 || floor_flag > 0) }

/// borg-reborn-rs (#1438): the Cure Critical Wounds the departure gate wants
/// for this trip (`prepared_dl10_min_cure_critical` from DL10, until
/// `prepared_dl10_cure_critical_until_clevel`), or 0 when
/// `town_ccw_gate_floor` is off, the trip stays above the band, or the
/// character is past that level. Weaker cures never count toward it.
pub(crate) fn ccw_gate_floor(st: &BorgState, journey: &Journey) -> i32 {
    // #1433 (owner, 2026-11-29): buy toward the gate from `town_ccw_gate_floor_from_depth`
    // (DL5), not only once the trip reaches the gate's own depth (0 = that depth).
    ccw_floor(param(Param::town_ccw_gate_floor) != 0, journey.depth, ccw_floor_start(),
        st.borg.tr(BI_MAXCLEVEL), param(Param::prepared_dl10_cure_critical_until_clevel), param(Param::prepared_dl10_min_cure_critical))
}

/// #1433 (review of #1478, P3): the trip depth the Cure Critical Wounds floor
/// starts at: `town_ccw_gate_floor_from_depth`, held to the gate's own depth, or
/// the gate's own depth when it is 0.
pub(crate) fn ccw_floor_start() -> i64 {
    let band = i64::from(param(Param::prepared_dl10_min_depth));
    let from = i64::from(param(Param::town_ccw_gate_floor_from_depth));
    if from > 0 { from.min(band) } else { band }
}

/// #1433 (review of #1478, P2, P3): whether the Cure Critical Wounds floor is
/// the early one: wanted, for a trip above the gate's own depth.
pub(crate) fn ccw_floor_early(st: &BorgState, journey: &Journey) -> bool {
    ccw_gate_floor(st, journey) > 0 && journey.depth < i64::from(param(Param::prepared_dl10_min_depth))
}

fn ccw_floor(on: bool, depth: i64, band_depth: i64, clevel: i32, until_clevel: i32, wanted: i32) -> i32 {
    if on && depth >= band_depth && clevel < until_clevel { wanted } else { 0 }
}

/// borg-reborn-rs (#1763): the Potions of Neutralize Poison the first-neutralize
/// row requires (`town_first_neutralize`, 0 = off: the gated #1137 row).
fn first_neutralize_count() -> i64 { i64::from(param(Param::town_first_neutralize)).max(0) }

/// borg-reborn-rs (#1763, re-review of 58fe5448): a poison cure the Borg can
/// repeat without buying it: a worn item's activation that the poison response
/// uses (`borg_caution`: Cure Body, Cure Critical, the Boots of Dal-i-thalion's
/// fear-and-poison cure, ...), or a Cure Poison or Herbal Curing spell within
/// the poison response's failure limits.
fn repeatable_poison_cure(st: &BorgState) -> bool {
    use crate::borg_headers::borg_magic_h::{CURE_POISON, HERBAL_CURING};
    let a = &st.act;
    [a.cure_body, a.cure_critical, a.cure_temp, a.rem_fear_pois, a.cure_full, a.cure_full2, a.cure_nonorlybig, a.shroom_purging]
        .into_iter().any(|activation| activation > 0 && st.borg.activation[activation as usize] != 0)
        || crate::borg_magic::borg_spell_legal_fail(st, CURE_POISON, param(Param::caution_poison_cure_fail))
        || crate::borg_magic::borg_spell_legal_fail(st, HERBAL_CURING, param(Param::caution_poison_herbal_fail))
}

/// borg-reborn-rs (#1763): the Neutralize Poison curve is on
/// (`town_neutralize_curve_percent` and `town_neutralize_curve_count` above 0).
fn neutralize_curve_on() -> bool {
    param(Param::town_neutralize_curve_percent) > 0 && param(Param::town_neutralize_curve_count) > 0
}

/// borg-reborn-rs (#1763): Neutralize Poison has its row from the first visit,
/// as a curve or a first-copy requirement, in place of the gated #1137 row.
fn neutralize_row_on() -> bool { first_neutralize_count() > 0 || neutralize_curve_on() }

/// borg-reborn-rs (#1763, review of 4388a96e, F1): the potion-before-scroll
/// rule is on (`town_neutralize_before_invisible`), with a Neutralize Poison
/// row from the first visit. The model then holds the appended
/// `NEUTRALIZE_FIRST` row with its mark, the rule's own in the record.
fn neutralize_before_invisible_on() -> bool {
    param(Param::town_neutralize_before_invisible) > 0 && neutralize_row_on()
}

/// borg-reborn-rs (#1763): the Detect Invisible copies the first-invisible row
/// requires (`town_first_invisible`, 0 = off: no row).
fn first_invisible_count() -> i64 { i64::from(param(Param::town_first_invisible)).max(0) }

/// borg-reborn-rs (#1137): whether the Neutralize Poison row exists.
fn prepared_neutralize_on(st: &BorgState) -> bool { prepared_on(st) && param(Param::town_prepared_neutralize) > 0 }

/// borg-reborn-rs (#1137): whether the dear rows count at this decision: no
/// gate, or `gold` (after the urgent needs) at the Recall floor and the
/// Recall reserve (at least one scroll) already `carried`.
fn dear_rows_paid(after_recall: bool, gold: i64, recall_floor: i64, carried: i64, reserve: i64) -> bool {
    !after_recall || (gold >= recall_floor && carried >= reserve.max(1))
}

/// borg-reborn-rs (#863): a prepared row's weight and demand. A requirement
/// (negative demand, as Phase Door's reserve): each of the first `copies`
/// copies is worth `percent` of the trip weight, a copy past them nothing, so
/// a cheap remedy (an 8 gold Potion of Boldness) is bought to its target and
/// no further (the diminishing curve it replaced let it pile up to 8).
/// borg-reborn-rs (review of #1474, P2): the Cure Critical Wounds tail percent a
/// plan is scored with: the row's own percent (0 = the shared one), and none
/// while the Recall gate holds (`dear` false: the departure floor funds the
/// row's first copies, and nothing past them may outbid a missing Recall).
fn ccw_tail_percent(dear: bool, own: i32, shared: i32) -> i32 {
    if !dear { 0 } else if own > 0 { own } else { shared }
}

/// borg-reborn-rs (owner, 2026-11-29): the value of the copies of a prepared row
/// past its `target` (the requirement, in UNITs), given the row's `weight` (the
/// whole requirement's value) and `tail_percent` of it as the most the tail can
/// add. Saturating, as the extra light's: the first copy past the target is worth
/// the most, each next less, and none is ever worth nothing. 0 = no tail, the
/// requirement alone (#1134: "a copy past them nothing").
fn prepared_tail(weight: i64, target: i64, amount: i64, tail_percent: i32) -> i64 {
    if tail_percent <= 0 || target <= 0 || amount <= target { return 0; }
    let extra = amount - target;
    scale_percent(weight, tail_percent).saturating_mul(extra) / (target + extra)
}

/// borg-reborn-rs (owner, 2026-11-29: "we need to have curves for all of these"):
/// the tail percent of a prepared row, or None for a row that is not one. Every
/// prepared remedy (Cure Critical Wounds, Neutralize Poison, the poison, curse,
/// confusion and fear rows) takes the shared percent; Cure Critical Wounds its
/// own, already resolved (`ccw_tail_percent`). The Detect Invisible row takes
/// `invisible`: none since #1433 (owner, 2026-11-29: "too many detect invisible
/// compared to other objects"; its copies are its minimum and nothing past them),
/// the shared percent in a plan recorded before (`Model::tails`).
fn prepared_tail_percent(row: i64, ccw: i32, shared: i32, invisible: i32) -> Option<i32> {
    let is = |r: usize| row == r as i64;
    if is(PREP_CCW) { Some(ccw) }
    else if is(PREP_INVISIBLE) { Some(invisible) }
    else if [PREP_POISON, PREP_CURSE, PREP_CONFUSION, PREP_FEAR, PREP_NEUTRALIZE].into_iter().any(is) { Some(shared) }
    else { None }
}

/// borg-reborn-rs (owner, 2026-11-29: "and for these no minimum"): the rows that
/// were a minimum and nothing past it, other than the prepared remedies': the
/// device charges, the first healing potions, the restore-stat potion, and the
/// single needs (Identify, Gain Experience, curse removal, Recharging, a stat
/// restore, a spell book). They take `town_requirement_tail_percent`.
fn requirement_tail_row(row: i64) -> bool {
    let r = usize::try_from(row).unwrap_or(usize::MAX);
    (DEV_ATTACK..=DEV_CONTROL).contains(&r) || (STATS..STATS + 5).contains(&r) || (BOOKS..BOOKS + 9).contains(&r)
        || [FIRST_CURE, RESTORE_STAT_RESERVE, IDENTIFY, GAIN_EXPERIENCE, CURSE, RECHARGE].contains(&r)
}

fn prepared_row(trip_weight: i64, percent: i32, copies: i32) -> (i64, i64) {
    let copies = i64::from(copies.max(1));
    (scale_percent(trip_weight, percent) * copies, -copies * UNIT)
}

/// borg-reborn-rs (#987): the healing potions the first-cure row reserves
/// (`town_first_cure`, 0 = off).
fn first_cure_count() -> i64 { i64::from(param(Param::town_first_cure)).max(0) }

/// The food row's (weight, demand): the trip's rations (in UNITs), never
/// below the five-ration floor, both scaled by `percent` (#1110: more while
/// breadth-first exploration applies; 100 = today). Below the floor, food is
/// a requirement (negative demand).
fn food_curve(w_food: i64, rations: i64, percent: i32) -> (i64, i64) {
    let rations = scale_percent(rations, percent);
    let ready = scale_percent(READY_FOOD * UNIT, percent);
    // #1564 (re-review of 8843324a, P2): five rations exactly is still the floor.
    if rations <= ready {
        (w_food * ready, -(RATION_NUTRITION * ready))
    } else {
        (w_food * rations, RATION_NUTRITION * rations)
    }
}

/// borg-reborn-rs (#1564, review of 08f40938, P2; re-review of 8843324a, P1): the
/// food knee's demand (its free copies, negative) starts no lower than the food
/// floor while the floor is a requirement, so the floor is met in physical
/// nutrition: four Remove Hunger scrolls and a Hard Biscuit (150) meet the
/// five-ration floor, not 144 of it. Set in the live model, so a recorded model
/// replays with the knee it was scored with.
fn food_knee_demand(knee: i64, food_demand: i64) -> i64 {
    if knee < 0 && food_demand < 0 { knee.min(food_demand) } else { knee }
}

fn scale_percent(value: i64, percent: i32) -> i64 {
    value.saturating_mul(i64::from(percent.max(0))) / 100
}

/// Only value the reserve when the purse after urgent purchases reaches the
/// floor. A small purse still gets the ordinary Recall curve.
pub(crate) fn recall_reserve_for_budget(gold: i64) -> i64 {
    eligible_recall_reserve(gold, crate::borg_store_buy::recall_purchase_floor(), param(Param::town_recall_reserve))
}

pub(crate) fn eligible_recall_reserve(gold: i64, minimum: i32, reserve: i32) -> i64 {
    if gold < i64::from(minimum) { 0 } else { i64::from(reserve) }
}

#[cfg(test)]
mod recall_value_tests {
    /// #1103: a Warrior buys Brawn and Toughness for the Borg to drink, not
    /// Intellect or Contemplation; a Mage the reverse (`borg_junk`).
    #[test]
    fn an_undrained_stat_below_the_cap_counts_toward_a_restoring_mushroom_reserve() {
        use super::restore_reserved as r;
        assert!(r(true, 17) && r(true, 117), "below 18/100");
        assert!(!r(true, 118), "at 18/100 nothing is left to restore");
        assert!(!r(false, 10), "a kind the Borg does not eat as a restoration");
    }

    /// #1371: the engine's stat arithmetic (player.c:player_stat_inc and
    /// player_stat_dec) on the table scale.
    #[test]
    fn stat_gain_and_loss_follow_the_engine_in_table_tenths() {
        use super::{stat_gain_tenths as gain, stat_loss_tenths as loss, stat_tenths as t};
        assert_eq!((t(3), t(17), t(18), t(18 + 50), t(18 + 100)), (0, 140, 150, 200, 250));
        assert_eq!(gain(16), (10, 1), "a point below 18 is a table step");
        // 18/50: g = 14, the rolls 1..14 each add r + 7 points.
        assert_eq!(gain(18 + 50), ((1..=14).map(|r| r + 7).sum(), 14));
        assert_eq!(gain(18 + 95), (5, 1), "18/90 and above become 18/100");
        assert_eq!(gain(18 + 100), (0, 1), "nothing past 18/100");
        assert_eq!((loss(18 + 50), loss(18 + 5), loss(15), loss(3)), (10, 5, 10, 0));
    }

    fn kinds() -> crate::borg_item_val::ItemValState {
        let mut iv = crate::borg_item_val::ItemValState::default();
        (iv.sv_potion_inc_str2, iv.sv_potion_inc_int2, iv.sv_potion_inc_wis2, iv.sv_potion_inc_dex2, iv.sv_potion_inc_con2)
            = (40, 41, 42, 43, 44);
        (iv.sv_potion_cure_light, iv.sv_light_torch, iv.sv_scroll_light) = (8, 2, 17);
        iv
    }

    /// #1371 (owner: "a Ranger would choose to drink Nimbleness"): the
    /// Ranger's trade at its own permanent stats, with the shipped neutral
    /// weights.
    #[test]
    fn a_ranger_drinks_nimbleness_only_while_the_dexterity_gain_outweighs_the_loss() {
        use super::{second_stat_kind_of, second_stat_potion_wanted_at as wanted, stat_trade_worth, CLASS_RANGER};
        // Strength 18/40, Intelligence 14, Wisdom 18/20, Dexterity 18/50,
        // Constitution 18/30: 14.5 tenths expected against 10.
        let stats = [18 + 40, 14, 18 + 20, 18 + 50, 18 + 30];
        assert_eq!(second_stat_kind_of(&kinds(), 43), Some(3));
        assert!(wanted(CLASS_RANGER, stats, 3), "worthwhile: Nimbleness");
        assert!(!wanted(CLASS_RANGER, stats, 2), "Contemplation: the class table refuses it");
        assert!(!wanted(CLASS_RANGER, [18 + 40, 14, 18 + 20, 18 + 100, 18 + 30], 3), "Dexterity capped");
        assert!(!wanted(CLASS_RANGER, [18 + 40, 14, 18 + 20, 18 + 95, 18 + 30], 3),
            "5 tenths to 18/100 against a table step lost");
        // The class's own weights: Strength, Wisdom (its casting stat) and
        // Constitution at twice a Dexterity step outweigh the gain at 18/50.
        assert!(stat_trade_worth(stats, 3, [100; 5], 100));
        assert!(!stat_trade_worth(stats, 3, [200, 100, 200, 100, 200], 100));
        assert!(!stat_trade_worth(stats, 3, [100; 5], 150), "a margin asks for more gain");
    }

    /// Review of #1372: the rule reads the permanent stats. Nimbleness
    /// restores Dexterity before `GAIN_STAT` (`RESTORE_STAT`), so a Ranger
    /// whose Dexterity is drained to 18/90 from 18/100 gains nothing, and
    /// `LOSE_RANDOM_STAT` lowers the maximum of another stat, so a stat drained
    /// now still costs its maximum.
    #[test]
    fn the_trade_is_priced_at_the_permanent_stats_not_the_drained_ones() {
        use super::{second_stat_potion_wanted_at as wanted, CLASS_RANGER};
        // Four other stats at 17 (a table step lost each); Dexterity 18/90
        // drained from 18/100.
        let at_cap = [17, 17, 17, 18 + 100, 17];
        let drained = [17, 17, 17, 18 + 90, 17];
        assert!(wanted(CLASS_RANGER, drained, 3), "the drained value alone looks like an even trade");
        assert!(!wanted(CLASS_RANGER, at_cap, 3), "the maximum is capped: no gain");
        // Dexterity 18/70 gains 9 tenths on average. Four other stats at
        // 18/50 lose 10 each; with Strength drained to 3 the current values
        // would lose only 7.5 and accept, but the permanent loss is the
        // maximum's.
        let maxima = [18 + 50, 18 + 50, 18 + 50, 18 + 70, 18 + 50];
        let current = [3, 18 + 50, 18 + 50, 18 + 70, 18 + 50];
        assert!(!wanted(CLASS_RANGER, maxima, 3), "9 gained against 10 lost");
        assert!(wanted(CLASS_RANGER, current, 3), "the drained Strength hides a table step of loss");
    }

    /// #1371: the one rule refuses a gain-one/lose-one potion whatever the
    /// shelf, and nothing else.
    #[test]
    fn a_refused_stat_trade_is_a_potion_the_class_will_not_drink() {
        use super::{stat_trade_refused_at as refused, CLASS_RANGER};
        use crate::headers::list_tvals_h::{TV_POTION, TV_SCROLL};
        let (iv, stats) = (kinds(), [18 + 40, 14, 18 + 20, 18 + 50, 18 + 30]);
        assert!(refused(&iv, CLASS_RANGER, stats, TV_POTION, 42), "Contemplation, by the class table");
        assert!(!refused(&iv, CLASS_RANGER, stats, TV_POTION, 43), "Nimbleness is drunk");
        assert!(!refused(&iv, CLASS_RANGER, stats, TV_POTION, 8), "Cure Light Wounds is not a trade");
        assert!(!refused(&iv, CLASS_RANGER, stats, TV_SCROLL, 42), "a scroll of the same sval is not a potion");
    }

    /// #1375: an Unlight class refuses a Wooden Torch and a Scroll of Light.
    #[test]
    fn an_unlight_class_refuses_the_torch_and_the_light_scroll() {
        use super::unlight_refused as refused;
        use crate::headers::list_tvals_h::{TV_LIGHT, TV_POTION, TV_SCROLL};
        let iv = kinds();
        let (necromancer, mage) = (crate::borg_light::CLASS_NECROMANCER, 1);
        assert!(refused(necromancer, &iv, TV_SCROLL, 17), "Light scroll");
        assert!(refused(necromancer, &iv, TV_LIGHT, 2), "Wooden Torch");
        assert!(!refused(necromancer, &iv, TV_LIGHT, 3), "any other light");
        assert!(!refused(necromancer, &iv, TV_SCROLL, 5), "any other scroll");
        assert!(!refused(necromancer, &iv, TV_POTION, 17), "a potion of the same sval");
        assert!(!refused(mage, &iv, TV_SCROLL, 17) && !refused(mage, &iv, TV_LIGHT, 2), "a class that sees by light");
    }

    /// #1572: a weapon-enchant scroll is refused only while its own kind has
    /// no target; the other kinds and Enchant Armour do not count.
    #[test]
    fn a_weapon_enchant_scroll_is_refused_only_without_a_target_for_its_kind() {
        use super::{weapon_enchant_without_target as refused, WeaponScroll};
        use crate::headers::list_tvals_h::{TV_POTION, TV_SCROLL};
        let mut iv = kinds();
        (iv.sv_scroll_enchant_weapon_to_hit, iv.sv_scroll_enchant_weapon_to_dam) = (20, 21);
        (iv.sv_scroll_star_enchant_weapon, iv.sv_scroll_enchant_armor) = (22, 23);
        let none = |_| false;
        let only = |kind: WeaponScroll| move |k| k == kind;
        assert!(refused(&iv, TV_SCROLL, 20, none) && refused(&iv, TV_SCROLL, 21, none)
            && refused(&iv, TV_SCROLL, 22, none), "no target: all three go");
        assert!(!refused(&iv, TV_SCROLL, 20, only(WeaponScroll::ToHit)) && refused(&iv, TV_SCROLL, 21, only(WeaponScroll::ToHit)),
            "a to-hit target keeps To-Hit only");
        assert!(refused(&iv, TV_SCROLL, 20, only(WeaponScroll::ToDam)) && !refused(&iv, TV_SCROLL, 21, only(WeaponScroll::ToDam)),
            "a to-dam target keeps To-Dam only");
        assert!(!refused(&iv, TV_SCROLL, 22, only(WeaponScroll::Star)) && refused(&iv, TV_SCROLL, 20, only(WeaponScroll::Star)),
            "a target only above the plain-scroll target keeps *Enchant Weapon* alone");
        iv.sv_scroll_star_enchant_armor = 24;
        assert!(refused(&iv, TV_SCROLL, 23, none) && refused(&iv, TV_SCROLL, 24, none), "#1579: armour scrolls without a target go");
        let weapons = |k: WeaponScroll| matches!(k, WeaponScroll::ToHit | WeaponScroll::ToDam | WeaponScroll::Star);
        assert!(refused(&iv, TV_SCROLL, 23, weapons) && !refused(&iv, TV_SCROLL, 20, weapons),
            "#1579: a weapon-only kit keeps no Enchant Armour");
        assert!(!refused(&iv, TV_SCROLL, 23, only(WeaponScroll::Armour)) && refused(&iv, TV_SCROLL, 24, only(WeaponScroll::Armour)),
            "an armour target at the plain target keeps Enchant Armour");
        assert!(!refused(&iv, TV_POTION, 20, none), "a potion of the same sval");
        let unknown = crate::borg_item_val::ItemValState { sv_scroll_enchant_weapon_to_hit: -1, ..kinds() };
        assert!(!refused(&unknown, TV_SCROLL, -1, none), "an unresolved kind is never matched");
    }

    /// #1572 (review of #1575): under the switch the enchantment row follows
    /// the enchanter's weapon targets, not the weapon need traits; the armour
    /// need still turns it on.
    #[test]
    fn the_enchantment_row_follows_the_weapon_targets_under_the_switch() {
        use super::enchant_row_wanted as wanted;
        assert!(!wanted([0, 0, 0], false, || true) && wanted([0, 3, 0], false, || false), "off: C's need traits");
        assert!(wanted([0, 0, 0], true, || true), "a swap weapon is the only target: the row is on");
        assert!(!wanted([0, 3, 5], true, || false), "a weapon need with no target: off");
        assert!(!wanted([4, 0, 0], true, || false), "#1579: an armour need with no target: off");
        assert!(wanted([4, 0, 0], false, || false), "off: the armour need still counts");
    }

    /// #1374 (review): *Enlightenment* is worth a drink in town only while
    /// Intelligence or Wisdom can change for good.
    #[test]
    fn star_enlightenment_is_for_town_only_while_a_stat_can_gain_or_is_drained() {
        use super::star_enlightenment_gains_at as gains;
        let capped = [10, 18 + 100, 18 + 100, 10, 10];
        assert!(!gains(capped, capped), "both capped and undrained: only the mapping is left");
        assert!(gains([10, 17, 18 + 100, 10, 10], [10, 17, 18 + 100, 10, 10]), "Intelligence below 18/100");
        assert!(gains(capped, [10, 18 + 100, 18 + 90, 10, 10]), "Wisdom drained below a capped maximum");
        assert!(!gains([10, 18 + 100, 18 + 100, 3, 3], [3, 18 + 100, 18 + 100, 3, 3]),
            "other stats do not matter");
    }

    #[test]
    fn a_class_buys_only_the_second_stat_potions_it_drinks() {
        use super::drinks_second_stat_potion as d;
        let (warrior, mage, druid, priest, necromancer, rogue) = (0, 1, 2, 3, 4, 6);
        assert!(d(warrior, 0) && !d(warrior, 1) && !d(warrior, 2) && d(warrior, 3) && d(warrior, 4));
        assert!(!d(mage, 0) && d(mage, 1) && !d(mage, 2) && !d(mage, 3) && d(mage, 4));
        assert!(!d(druid, 0) && !d(druid, 1) && d(druid, 2) && !d(druid, 3));
        assert!(d(priest, 0) && !d(priest, 1) && d(priest, 2) && !d(priest, 3));
        assert!(!d(necromancer, 0) && d(necromancer, 1) && !d(necromancer, 2) && !d(necromancer, 3));
        assert!(d(rogue, 0) && d(rogue, 3), "the other classes drink strength and dexterity");
    }

    #[test]
    fn recall_reserve_and_purchase_respect_the_gold_floor() {
        use super::eligible_recall_reserve;
        assert_eq!(eligible_recall_reserve(399, 400, 1), 0);
        assert_eq!(eligible_recall_reserve(400, 400, 1), 1);
        assert_eq!(eligible_recall_reserve(800, 400, 0), 0);
        assert_eq!(eligible_recall_reserve(0, 0, 1), 1);
        use crate::borg_store_buy::recall_purchase_budget;
        assert_eq!(recall_purchase_budget(524, 400) / 125, 0);
        assert_eq!(recall_purchase_budget(525, 400) / 125, 1);
        assert_eq!(recall_purchase_budget(649, 400) / 125, 1);
        assert_eq!(recall_purchase_budget(650, 400) / 125, 2);
    }

    use super::scale_percent;

    #[test]
    fn the_recall_value_scales_by_its_percent() {
        assert_eq!(scale_percent(1000, 100), 1000, "100 = as computed");
        assert_eq!(scale_percent(1000, 500), 5000, "five times");
        assert_eq!(scale_percent(1000, 0), 0);
        assert_eq!(scale_percent(1000, -5), 0, "never negative");
    }
}

/// #978: the opt-in reserve starts when experience-draining monsters enter
/// the normal depth range (grape jelly, monster.txt:3306-3319). A repeatable
/// equipped activation or a learned low-failure restoration spell replaces it.
pub(crate) fn restore_life_reserve(st: &BorgState) -> i32 {
    use crate::borg_headers::borg_magic_h::{REMEMBRANCE, REVITALIZE};

    let copies = param(Param::town_restore_life_reserve);
    if copies == 0 || st.borg.tr(BI_MAXDEPTH) < param(Param::town_restore_life_min_depth) {
        return 0;
    }
    let repeatable = [st.act.cure_nonorlybig, st.act.restore_exp, st.act.restore_st_lev, st.act.restore_life]
        .into_iter().any(|activation| activation > 0 && st.borg.activation[activation as usize] != 0)
        || [REVITALIZE, REMEMBRANCE].into_iter()
            .any(|spell| crate::borg_magic::borg_spell_legal_fail(st, spell, param(Param::town_restore_life_spell_fail)));
    if repeatable { 0 } else { copies }
}

impl Model {
    /// borg-reborn-rs (#1241): marginal future use of a shop copy against Home stock.
    /// borg-reborn-rs (#1550): the multi-cure row against the pack plus the Home, as
    /// a regular purchase (`gain`): the bonus is earned once, wherever the device is,
    /// so a Rod of Curing bound for the Home earns nothing while a Staff of Curing is
    /// carried. The columns stay separate (`take`, `reserve`).
    pub(crate) fn home_offer(&self, shop: u8, slot: u8) -> i64 {
        self.units(i64::from(shop), i64::from(slot), 1).into_iter()
            .filter(|(id, _)| !HEAL_KINDS.contains(id))
            .map(|(id, n)| {
                let row = &self.curves[id];
                let held = if id == MULTI_CURE { row[3] + row[4] } else { row[4] };
                self.value(id, row, held + n) - self.value(id, row, held)
            }).sum()
    }
}

pub(crate) fn home_consumable_effect(effects: &[(u16, i32, i64)], st: &BorgState) -> bool {
    effect_supply_for_consumer(effects, i64::from(st.borg.tr(BI_MAXHP)), Journey::of(st).turns, false)
        .iter()
        .any(|&(id, _)| id != MANA || st.borg.tr(BI_MAXSP) > 0)
}

/// World ticks before at least one rod is ready. While all rods are cooling,
/// the engine subtracts the full stack size from its aggregate timeout.
pub(crate) fn rod_ready_after(quantity: i64, timeout: i64, cooldown: i64) -> i64 {
    let quantity = quantity.clamp(1, 255);
    let threshold = (quantity - 1).saturating_mul(cooldown.max(1));
    let remaining = timeout.saturating_sub(threshold).max(0) as u64;
    remaining.div_ceil(quantity as u64) as i64
}

#[test]
fn a_fully_cooling_stack_supplies_a_charge_only_after_its_first_ready_tick() {
    assert_eq!(rod_uses(1, 40, 40, 40), 0);
    assert_eq!(rod_uses(1, 40, 40, 41), 1);
    assert_eq!(rod_ready_after(2, 40, 40), 0);
    assert_eq!(rod_ready_after(2, 80, 40), 20);
    assert_eq!(rod_uses(2, 80, 40, 20), 0);
    assert_eq!(rod_uses(2, 80, 40, 21), 1);
}

#[cfg(test)]
mod lifted_kind_tests {
    use super::{LIFTED, WORTHLESS};

    /// #1507-#1510: a kind a switch lifts is one `WORTHLESS` names, once, and
    /// each switch lifts one kind.
    #[test]
    fn every_lifted_kind_is_a_worthless_one() {
        for &(tval, name, _) in LIFTED {
            assert_eq!(WORTHLESS.iter().filter(|&&(t, n)| t == tval && n == name).count(), 1, "{name}");
        }
        let mut switches: Vec<_> = LIFTED.iter().map(|&(_, _, p)| p as usize).collect();
        switches.sort_unstable();
        switches.dedup();
        assert_eq!(switches.len(), LIFTED.len());
    }
}
