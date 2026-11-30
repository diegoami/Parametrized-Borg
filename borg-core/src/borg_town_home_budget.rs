//! borg-reborn-rs (#1435): the Home slot budget.
//!
//! With `town_home_slot_groups` the Home's 24 slots are split into a gear
//! group and a supply group (#1241's single pool and its soft one-third
//! supply goal are the 0 setting). Each group is ranked on its own, so that
//! Home covers as many capabilities and resistances as possible:
//!
//! * **supplies** by `town_home_rank_<capability>` x coverage x fill;
//! * **gear** by a greedy cover of the properties the worn kit and the pieces
//!   already kept do not give, plus a share of the piece's power.
//!
//! The ranking decides which stacks are *inside* the budget. A stack outside
//! it gets [`Role::Overflow`] when the kit is built (`borg_town_shadow::kit_of`):
//! the planner never stores or buys it, and clears it at Home. The loop
//! guards (one decision per visit, a margin for incumbents, a cooldown for
//! evicted kinds, a move budget) live in [`Memory`], which survives the visit.
//!
//! #1444: a stack is valued by what it adds to the Home the group would hold
//! (a supply by its capability's sources, a piece of gear by the properties it
//! adds), never by a frozen score of its own. A replacement compares the Home
//! before and after the move from the same inputs, and the margin applies to
//! that difference.
use crate::borg_headers::borg_item_h::borg_item;
use crate::borg_headers::borg_trait_h::{BI_CLEVEL, BI_MAXDEPTH, BI_MAXSP, BI_RPOIS};
use crate::borg_town_dispose::{KitItem, Place};
use crate::borg_town_home::{is_book, Role};
use crate::headers::list_elements_h::*;
use crate::headers::list_object_flags_h::*;
use crate::headers::list_tvals_h::*;
use crate::params::{value as param, Param};
use crate::state::BorgState;
use crate::{engine, borg_store::BORG_HOME};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Group {
    Gear,
    Supply,
}

/// The group a Home role belongs to; `None` for the stock that has no
/// Home budget (Renewable, Common, Reject, Ordinary: cleared as today).
pub(crate) fn group_of(role: Role) -> Option<Group> {
    match role {
        Role::Gear | Role::LightGear | Role::SpareWeapon | Role::Artifact => Some(Group::Gear),
        Role::LatePotion | Role::Scarce | Role::Device => Some(Group::Supply),
        _ => None,
    }
}

pub(crate) fn enabled() -> bool {
    param(Param::town_home_slot_groups) != 0
}

// --- the budget's numbers ---------------------------------------------------

/// The settings the ranking reads.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Budget {
    pub(crate) gear: usize,
    pub(crate) supply: usize,
    pub(crate) borrow_free: bool,
    pub(crate) margin: i64,
    pub(crate) cooldown_visits: u32,
    pub(crate) max_moves: usize,
}

impl Budget {
    /// The group capacities at a max depth: with version 2's shift the supply
    /// group takes one slot from the gear group per `town_home_shift_depth_step`
    /// levels past `town_home_shift_from_depth`, up to `town_home_supply_slots_max`.
    pub(crate) fn of(max_depth: i32) -> Self {
        let (gear, supply) = (param(Param::town_home_gear_slots).max(0) as usize,
            param(Param::town_home_supply_slots).max(0) as usize);
        let step = param(Param::town_home_shift_depth_step);
        let shift = if step > 0 {
            let past = (max_depth - param(Param::town_home_shift_from_depth)).max(0);
            let cap = (param(Param::town_home_supply_slots_max).max(0) as usize).saturating_sub(supply);
            ((past / step) as usize).min(cap).min(gear)
        } else { 0 };
        Budget {
            gear: gear - shift,
            supply: supply + shift,
            borrow_free: param(Param::town_home_borrow_free) != 0,
            margin: i64::from(param(Param::town_home_replace_margin_percent)),
            cooldown_visits: param(Param::town_home_evict_cooldown_visits).max(0) as u32,
            max_moves: param(Param::town_home_max_moves).max(0) as usize,
        }
    }

    fn capacity(&self, group: Group) -> usize {
        match group { Group::Gear => self.gear, Group::Supply => self.supply }
    }
}

// --- supply capabilities ----------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Capability {
    Teleport,
    Heal,
    Speed,
    BigHeal,
    LevelEscape,
    RestoreLife,
    Mana,
    Book,
    TeleportOther,
    RestoreStats,
    Poison,
    Destruction,
    Banishment,
    Glyph,
}

impl Capability {
    pub(crate) const ALL: [Capability; 14] = [
        Capability::Teleport, Capability::Heal, Capability::Speed, Capability::BigHeal,
        Capability::LevelEscape, Capability::RestoreLife, Capability::Mana, Capability::Book,
        Capability::TeleportOther, Capability::RestoreStats, Capability::Poison,
        Capability::Destruction, Capability::Banishment, Capability::Glyph,
    ];

    /// `town_home_rank_<capability>`.
    pub(crate) fn weight(self) -> i64 {
        i64::from(param(match self {
            Capability::Teleport => Param::town_home_rank_teleport,
            Capability::Heal => Param::town_home_rank_heal,
            Capability::Speed => Param::town_home_rank_speed,
            Capability::BigHeal => Param::town_home_rank_big_heal,
            Capability::LevelEscape => Param::town_home_rank_level_escape,
            Capability::RestoreLife => Param::town_home_rank_restore_life,
            Capability::Mana => Param::town_home_rank_mana,
            Capability::Book => Param::town_home_rank_book,
            Capability::TeleportOther => Param::town_home_rank_teleport_other,
            Capability::RestoreStats => Param::town_home_rank_restore_stats,
            Capability::Poison => Param::town_home_rank_poison,
            Capability::Destruction => Param::town_home_rank_destruction,
            Capability::Banishment => Param::town_home_rank_banishment,
            Capability::Glyph => Param::town_home_rank_glyph,
        }))
    }

    /// The copies that fill a stack: the gate counts (`prepared_*`) where a
    /// gate names the capability, else `town_home_reserve_target`.
    pub(crate) fn target(self) -> i32 {
        let gate = |params: &[Param]| params.iter().map(|&p| param(p)).max().unwrap_or(0);
        let target = match self {
            Capability::Teleport => gate(&[Param::prepared_dl10_min_teleports, Param::prepared_dl26_min_teleports]),
            Capability::Heal => gate(&[Param::prepared_dl46_min_heal, Param::prepared_dl56_min_heal,
                Param::prepared_dl100_min_healing_potions]),
            Capability::Speed => gate(&[Param::prepared_dl100_min_speed_potions]),
            Capability::BigHeal => gate(&[Param::prepared_dl46_min_star_heal, Param::prepared_dl56_min_star_heal,
                Param::prepared_dl100_min_star_heal_or_life]),
            Capability::Mana => gate(&[Param::prepared_dl100_min_restore_mana]),
            _ => 0,
        };
        if target > 0 { target } else { param(Param::town_home_reserve_target).max(1) }
    }
}

/// The capability a kind of stock serves, `None` for stock outside the
/// supply group's list. A stat potion that restores counts as stat
/// restoration, as `borg_town_home::late_potion` classes it.
pub(crate) fn capability_of(st: &BorgState, item: &borg_item) -> Option<Capability> {
    if !item.aware { return None; }
    let v = &st.item_val;
    let sval = i32::from(item.sval);
    let tval = u32::from(item.tval);
    Some(match tval {
        TV_SCROLL if sval == v.sv_scroll_teleport => Capability::Teleport,
        TV_SCROLL if sval == v.sv_scroll_teleport_level => Capability::LevelEscape,
        TV_SCROLL if sval == v.sv_scroll_mass_banishment || sval == v.sv_scroll_banishment => Capability::Banishment,
        TV_SCROLL if sval == v.sv_scroll_rune_of_protection => Capability::Glyph,
        TV_STAFF if sval == v.sv_staff_teleportation => Capability::Teleport,
        TV_STAFF if sval == v.sv_staff_healing => Capability::Heal,
        TV_STAFF if sval == v.sv_staff_speed => Capability::Speed,
        TV_STAFF if sval == v.sv_staff_the_magi => Capability::Mana,
        TV_STAFF if sval == v.sv_staff_destruction => Capability::Destruction,
        TV_POTION if sval == v.sv_potion_healing => Capability::Heal,
        TV_POTION if sval == v.sv_potion_star_healing || sval == v.sv_potion_life => Capability::BigHeal,
        TV_POTION if sval == v.sv_potion_speed => Capability::Speed,
        TV_POTION if sval == v.sv_potion_restore_life => Capability::RestoreLife,
        TV_POTION if sval == v.sv_potion_restore_mana => Capability::Mana,
        TV_POTION if sval == v.sv_potion_resist_pois => Capability::Poison,
        TV_WAND if sval == v.sv_wand_teleport_away => Capability::TeleportOther,
        TV_ROD if sval == v.sv_rod_teleport_other => Capability::TeleportOther,
        TV_MUSHROOM if sval == v.sv_mush_restoring || sval == v.sv_mush_purging => Capability::RestoreStats,
        _ if is_book(tval) => Capability::Book,
        TV_POTION => {
            let effects = engine::kind_effect_values(item.kind as usize, st.borg.tr(BI_CLEVEL));
            if crate::borg_town_home::stat_restoring(&effects) { Capability::RestoreStats } else { return None }
        }
        _ => return None,
    })
}

/// The copies a stack counts for: the charges of a staff or wand, else the
/// stack size.
pub(crate) fn copies_of(item: &borg_item) -> i32 {
    copies_in(item, i32::from(item.iqty))
}

/// PR #1479 review: the copies `qty` objects of `item`'s stack carry: for a
/// staff or wand the charges they take with them (obj-pile.c
/// `object_copy_amt`: `pval * amt / number`), else `qty`.
pub(crate) fn copies_in(item: &borg_item, qty: i32) -> i32 {
    if matches!(u32::from(item.tval), TV_STAFF | TV_WAND) {
        let number = i32::from(item.iqty).max(1);
        (i32::from(item.pval).max(0) * qty.clamp(0, number) / number).max(0)
    } else { qty.max(0) }
}

/// PR #1479 review, and its rereviews: the objects of a carried stack the live
/// planner may put at Home, by the paths that store it:
/// - a purchase for Home waiting to be stored (`stash`): its copies, whatever
///   protects the kind (`borg_town_live`'s stash step);
/// - any other recent purchase is carried, not stored (the planner's
///   `recent_purchase`);
/// - what the #1417 gate reserve keeps stays; of a reserved scarce book one
///   copy goes at a time, of another class book the copy read stays
///   (`borg_town_utility`'s floors);
/// - `protect_disposal` bars a sale or a drop, not a deposit. A gate-reserve
///   kind (`gate_reserve` is set: Speed, Healing, teleports, ...) is banked by
///   the ordinary planner above its gate floor, whatever `protect_disposal` says
///   and whatever the departure-discard rules (`Model::removable_copies`) know of
///   the kind; so it counts by that floor alone. Any other protected stack
///   competes with the copies those rules let go (`removable`, the protected-
///   surplus deposit's own measure). The planner's remaining floors
///   (`reserve_keep`, the Restore Life and capped-kind floors) need the plan's
///   model and are not read here.
/// A stack with none is no candidate for a Home slot.
fn depositable(k: &KitItem, stash: Option<i32>, removable: impl FnOnce() -> i32) -> i32 {
    if let Some(copies) = stash { return copies.clamp(0, k.qty); }
    if k.just_bought { return 0; }
    if k.keep_last_book && k.qty <= 1 { return 0; }
    let gate = k.gate_reserve.map_or(0, |keep| keep.min(k.qty));
    let reserved_book = k.home_role == Role::Scarce && k.keep_last_book;
    let book = if reserved_book { k.qty - 1 } else { i32::from(k.keep_last_book) };
    let by_floors = (k.qty - gate.max(book)).max(0);
    if k.protect_disposal && k.gate_reserve.is_none() && by_floors > 0 { by_floors.min(removable().max(0)) } else { by_floors }
}

/// A capability the character already renews without stock: a spell legal at
/// `town_home_spell_fail` or better, a permanent resistance, a non-caster for
/// the caster-only capabilities.
fn renewable(st: &BorgState, capability: Capability) -> bool {
    use crate::borg_headers::borg_magic_h::*;
    let fail = param(Param::town_home_spell_fail);
    let spell = |spells: &[borg_spells]| spells.iter().any(|&s| crate::borg_magic::borg_spell_legal_fail(st, s, fail));
    let caster = st.borg.tr(BI_MAXSP) > 0;
    match capability {
        Capability::Teleport => spell(&[TELEPORT_SELF, PORTAL, SHADOW_SHIFT, DIMENSION_DOOR]),
        Capability::LevelEscape => spell(&[TELEPORT_LEVEL]),
        Capability::Heal => spell(&[HEALING]),
        Capability::Speed => spell(&[HASTE_SELF]),
        Capability::Glyph => spell(&[GLYPH_OF_WARDING]),
        Capability::Poison => st.borg.tr(BI_RPOIS) > 0,
        Capability::Mana | Capability::Book => !caster,
        _ => false,
    }
}

/// One stack's supply score. `rank` is its position among the stacks of its
/// capability (0 = the largest): the first has full coverage, the second
/// `town_home_repeat_percent`, a third none.
pub(crate) fn supply_score(capability: Capability, renews: bool, rank: usize, copies: i32) -> i64 {
    let coverage = match rank {
        _ if renews => 0,
        0 => 100,
        1 => i64::from(param(Param::town_home_repeat_percent)),
        _ => 0,
    };
    let target = i64::from(capability.target());
    let fill = (i64::from(copies.max(0)).min(target) * 100 / target)
        .max(i64::from(param(Param::town_home_fill_min_percent)));
    capability.weight() * coverage * fill / 100
}

/// #1444: what the stacks of one capability give together, the largest first
/// (`copies` already in that order): each scored at its position.
fn capability_total(capability: Capability, renews: bool, copies: impl IntoIterator<Item = i32>) -> i64 {
    copies.into_iter().enumerate().map(|(rank, c)| supply_score(capability, renews, rank, c)).sum()
}

/// #1444: what a new stack of `copies` adds to a capability whose Home stacks
/// hold `held` copies each: the capability's value after the move less its
/// value before, so a stack that would be the only source scores as the first,
/// and one larger than the current source moves that source to second place.
pub(crate) fn added_value(capability: Capability, renews: bool, held: &[i32], copies: i32) -> i64 {
    let mut before = held.to_vec();
    before.sort_by_key(|&c| std::cmp::Reverse(c));
    let mut after = before.clone();
    let at = after.iter().position(|&c| c < copies).unwrap_or(after.len());
    after.insert(at, copies);
    capability_total(capability, renews, after) - capability_total(capability, renews, before)
}

// --- gear scores --------------------------------------------------------------

fn resists(item: &borg_item, element: u32, level: i16) -> bool {
    item.el_info[element as usize].res_level >= level
}

fn has(item: &borg_item, flag: u32) -> bool {
    engine::flag_has(&item.flags, flag as i32)
}

type Gives = fn(&borg_item) -> bool;

/// The properties of `borg_home_power.rs`, with the weights it already names
/// for a first and a second piece. Light, regeneration, slow digestion and
/// feather fall are there too; they weigh little.
const PROPERTIES: &[(Gives, Param, Param)] = &[
    (|i| resists(i, ELEM_ACID, 1), Param::home_resist_acid_one_weight, Param::home_resist_acid_two_weight),
    (|i| resists(i, ELEM_ELEC, 1), Param::home_resist_elec_one_weight, Param::home_resist_elec_two_weight),
    (|i| resists(i, ELEM_FIRE, 1), Param::home_resist_fire_one_weight, Param::home_resist_fire_two_weight),
    (|i| resists(i, ELEM_COLD, 1), Param::home_resist_cold_one_weight, Param::home_resist_cold_two_weight),
    (|i| resists(i, ELEM_ACID, 3), Param::home_immune_acid_one_weight, Param::home_immune_acid_two_weight),
    (|i| resists(i, ELEM_ELEC, 3), Param::home_immune_elec_one_weight, Param::home_immune_elec_two_weight),
    (|i| resists(i, ELEM_FIRE, 3), Param::home_immune_fire_one_weight, Param::home_immune_fire_two_weight),
    (|i| resists(i, ELEM_COLD, 3), Param::home_immune_cold_one_weight, Param::home_immune_cold_two_weight),
    (|i| resists(i, ELEM_POIS, 1), Param::home_resist_pois_one_weight, Param::home_resist_pois_two_weight),
    (|i| resists(i, ELEM_LIGHT, 1), Param::home_resist_light_one_weight, Param::home_resist_light_two_weight),
    (|i| resists(i, ELEM_DARK, 1), Param::home_resist_dark_one_weight, Param::home_resist_dark_two_weight),
    (|i| resists(i, ELEM_SOUND, 1), Param::home_resist_sound_one_weight, Param::home_resist_sound_two_weight),
    (|i| resists(i, ELEM_SHARD, 1), Param::home_resist_shard_one_weight, Param::home_resist_shard_two_weight),
    (|i| resists(i, ELEM_NEXUS, 1), Param::home_resist_nexus_one_weight, Param::home_resist_nexus_two_weight),
    (|i| resists(i, ELEM_NETHER, 1), Param::home_resist_neth_one_weight, Param::home_resist_neth_two_weight),
    (|i| resists(i, ELEM_CHAOS, 1), Param::home_resist_chaos_one_weight, Param::home_resist_chaos_two_weight),
    (|i| resists(i, ELEM_DISEN, 1), Param::home_resist_disen_one_weight, Param::home_resist_disen_two_weight),
    (|i| has(i, OF_PROT_BLIND), Param::home_resist_blind_one_weight, Param::home_resist_blind_two_weight),
    (|i| has(i, OF_PROT_CONF), Param::home_resist_conf_one_weight, Param::home_resist_conf_two_weight),
    (|i| has(i, OF_FREE_ACT), Param::home_free_act_one_weight, Param::home_free_act_two_weight),
    (|i| has(i, OF_SEE_INVIS), Param::home_see_inv_one_weight, Param::home_see_inv_two_weight),
    (|i| has(i, OF_HOLD_LIFE), Param::home_hold_life_one_weight, Param::home_hold_life_two_weight),
    (|i| has(i, OF_TELEPATHY), Param::home_telepathy_one_weight, Param::home_telepathy_two_weight),
    (|i| has(i, OF_FEATHER), Param::home_ffall_one_weight, Param::home_ffall_two_weight),
    (|i| has(i, OF_REGEN), Param::home_regenerate_one_weight, Param::home_regenerate_two_weight),
    (|i| has(i, OF_SLOW_DIGEST), Param::home_slow_digest_one_weight, Param::home_slow_digest_two_weight),
    (|i| has(i, OF_SUST_STR), Param::home_sustain_str_one_weight, Param::home_sustain_str_two_weight),
    (|i| has(i, OF_SUST_INT), Param::home_sustain_int_one_weight, Param::home_sustain_int_two_weight),
    (|i| has(i, OF_SUST_WIS), Param::home_sustain_wis_one_weight, Param::home_sustain_wis_two_weight),
    (|i| has(i, OF_SUST_DEX), Param::home_sustain_dex_one_weight, Param::home_sustain_dex_two_weight),
    (|i| has(i, OF_SUST_CON), Param::home_sustain_con_one_weight, Param::home_sustain_con_two_weight),
];

/// How many of the pieces kept so far give each property.
#[derive(Clone, Debug)]
pub(crate) struct Cover([u8; PROPERTIES.len()]);

impl Cover {
    pub(crate) fn of<'a>(items: impl IntoIterator<Item = &'a borg_item>) -> Self {
        let mut cover = Cover([0; PROPERTIES.len()]);
        for item in items { cover.add(item); }
        cover
    }

    fn add(&mut self, item: &borg_item) {
        for (count, (gives, _, _)) in self.0.iter_mut().zip(PROPERTIES) {
            if gives(item) { *count = count.saturating_add(1); }
        }
    }

    /// What `item` adds: the first piece with a property its `one` weight,
    /// the second `two` less `one`, times `town_home_gear_cover_percent`.
    fn gain(&self, item: &borg_item) -> i64 {
        let sum: i64 = self.0.iter().zip(PROPERTIES).map(|(&count, (gives, one, two))| {
            if !gives(item) { return 0; }
            match count {
                0 => i64::from(param(*one)),
                1 => i64::from(param(*two)) - i64::from(param(*one)),
                _ => 0,
            }.max(0)
        }).sum();
        sum * i64::from(param(Param::town_home_gear_cover_percent)) / 100
    }
}

// --- the ranking --------------------------------------------------------------

/// What identifies a stack across visits: its kind and variant (for gear the
/// variant, as `borg_town_home::same_variant` compares it).
pub(crate) type Key = [i64; 7];

pub(crate) fn key_of(item: &borg_item) -> Key {
    [i64::from(item.kind), i64::from(item.art_idx), i64::from(item.ego_idx), i64::from(item.to_h),
        i64::from(item.to_d), i64::from(item.to_a), i64::from(item.pval)]
}

/// One stack (or one kind, for carried supplies with no Home stack) the
/// ranking places. `members` are its kit indices.
#[derive(Clone)]
pub(crate) struct Entry {
    pub(crate) members: Vec<usize>,
    pub(crate) group: Group,
    pub(crate) key: Key,
    /// A stack at Home: an incumbent.
    pub(crate) incumbent: bool,
    /// Never evicted: a staged loadout, this visit's purchase, an unknown item.
    pub(crate) pinned: bool,
    pub(crate) weight: i32,
    pub(crate) slot: u8,
    /// A supply's score (final); for gear, its power gain, which the greedy
    /// cover adds to the marginal property score.
    pub(crate) score: i64,
    /// Gear only: what its properties are, for the cover.
    pub(crate) item: Option<borg_item>,
    /// Supplies (#1444): the capability, whether it renews, and the copies, so
    /// that the stack is valued among the sources the Home would hold. `None`
    /// keeps `score` as it is.
    pub(crate) source: Option<Source>,
}

/// A supply stack's part in its capability (#1444).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Source {
    pub(crate) capability: Capability,
    pub(crate) renews: bool,
    pub(crate) copies: i32,
}

/// #1444: the stacks one group would hold, and what one more adds to them.
struct Held<'a> {
    entries: &'a [Entry],
    group: Group,
    start: &'a Cover,
    set: Vec<usize>,
    cover: Cover,
}

impl<'a> Held<'a> {
    fn new(entries: &'a [Entry], group: Group, start: &'a Cover, set: Vec<usize>) -> Self {
        let mut cover = start.clone();
        for &i in &set { if let Some(item) = &entries[i].item { cover.add(item); } }
        Held { entries, group, start, set, cover }
    }

    fn push(&mut self, i: usize) {
        if let Some(item) = &self.entries[i].item { self.cover.add(item); }
        self.set.push(i);
    }

    fn without(&self, v: usize) -> Held<'a> {
        Held::new(self.entries, self.group, self.start, self.set.iter().copied().filter(|&i| i != v).collect())
    }

    fn holds(&self, i: usize) -> bool {
        self.set.contains(&i)
    }

    /// The capability's value over the held stacks, and `extra`.
    fn capability_value(&self, capability: Capability, extra: Option<usize>) -> i64 {
        let mut of: Vec<usize> = self.set.iter().copied().chain(extra)
            .filter(|&i| self.entries[i].source.is_some_and(|s| s.capability == capability)).collect();
        of.sort_by_key(|&i| {
            let e = &self.entries[i];
            (std::cmp::Reverse(e.source.map_or(0, |s| s.copies)), !e.incumbent, e.slot, i)
        });
        let renews = of.first().is_some_and(|&i| self.entries[i].source.is_some_and(|s| s.renews));
        capability_total(capability, renews, of.iter().map(|&i| self.entries[i].source.map_or(0, |s| s.copies)))
    }

    /// What stack `i` adds to the held ones: for gear the properties it adds
    /// and a share of its power, for a supply its capability's value with it
    /// less without it.
    fn gain(&self, i: usize) -> i64 {
        let e = &self.entries[i];
        match (&e.item, self.group, e.source) {
            (Some(item), Group::Gear, _) => self.cover.gain(item)
                + e.score * i64::from(param(Param::town_home_gear_power_percent)) / 100,
            (_, Group::Supply, Some(source)) => self.capability_value(source.capability, Some(i))
                - self.capability_value(source.capability, None),
            _ => e.score,
        }
    }
}

/// The loop guards' memory, across visits (#1435).
#[derive(Clone, Debug, Default)]
pub(crate) struct Memory {
    /// The town visit's number.
    pub(crate) visit: u32,
    /// Evicted kinds: (key, the last visit they stay out, the score they had).
    cooldown: Vec<(Key, u32, i64)>,
    /// The visit's decisions: (key, group, inside the budget).
    decided: Vec<(Key, bool)>,
    /// Evictions this visit.
    evicted: Vec<Key>,
    /// #1444: removals tried this visit, by kind: a refused command is tried
    /// again at most once.
    attempts: Vec<(Key, u8)>,
}

impl Memory {
    /// A new visit: the decisions and the eviction count start again; the
    /// cooldowns stay, counted in visits.
    pub(crate) fn new_visit(mut self) -> Self {
        self.visit += 1;
        self.decided.clear();
        self.evicted.clear();
        self.attempts.clear();
        self.cooldown.retain(|&(_, until, _)| until >= self.visit);
        self
    }

    fn cooling(&self, key: &Key) -> Option<i64> {
        self.cooldown.iter().find(|(k, until, _)| k == key && *until >= self.visit).map(|&(_, _, score)| score)
    }

    fn decision(&self, key: &Key) -> Option<bool> {
        self.decided.iter().find(|(k, _)| k == key).map(|&(_, inside)| inside)
    }

    /// Whether a stack was put outside the budget this visit.
    pub(crate) fn outside(&self, key: &Key) -> bool {
        self.decision(key) == Some(false)
    }

    /// #1444: whether a removal of this stack may be tried: the first two tries
    /// of a visit pass (one retry for a refused command), the rest do not. The
    /// Home ledger records confirmed moves only and the #1395 hold ends with the
    /// game turn, so a refusal needs a guard of its own.
    pub(crate) fn may_try(&mut self, key: &Key) -> bool {
        const TRIES: u8 = 2;
        match self.attempts.iter_mut().find(|(k, _)| k == key) {
            Some((_, n)) if *n >= TRIES => false,
            Some((_, n)) => { *n += 1; true }
            None => { self.attempts.push((*key, 1)); true }
        }
    }

    pub(crate) fn evictions(&self) -> usize {
        self.evicted.len()
    }
}

/// The result of placing every entry.
#[derive(Clone, Debug)]
pub(crate) struct Placement {
    pub(crate) inside: Vec<bool>,
    /// What each entry scored when it was placed (or left out): the value a
    /// cooldown remembers.
    pub(crate) value: Vec<i64>,
}

/// Rank one group and keep the best `capacity`. Pinned entries and the ones
/// the visit already placed inside stay; then (#1444):
///
/// 1. the stacks at Home are kept, the best addition first, while there is room;
/// 2. the free slots take the best additions of the others;
/// 3. a stack replaces a kept one only when the Home after the move is worth
///    more than the Home before it, both valued from the same inputs: what the
///    newcomer adds to the rest must beat what the leaving stack adds to it, by
///    the margin when a stack at Home would leave for one that is not. A
///    newcomer for the only source of a capability is so valued as its first
///    source.
///
/// A supply adds nothing at or past a third source and is not kept; a
/// non-incumbent in its cooldown stays out unless what it adds has risen past
/// the evicted one's value by the margin. Ties go to the lighter stack, then the
/// incumbent, then the earlier slot. With `admit_new` false only the stacks at
/// Home (and pinned ones) are placed.
#[allow(clippy::too_many_arguments)]
fn place_group(entries: &[Entry], group: Group, capacity: usize, margin: i64, memory: &Memory,
    start: &Cover, admit_new: bool, inside: &mut [bool], values: &mut [i64]) {
    let ids: Vec<usize> = (0..entries.len()).filter(|&i| entries[i].group == group).collect();
    // Entries the visit already decided keep their decision, and so do those a
    // first pass placed (the borrowing pass runs over its result).
    for &i in &ids {
        let e = &entries[i];
        if e.pinned || memory.decision(&e.key) == Some(true) { inside[i] = true; }
    }
    let fixed: Vec<usize> = ids.iter().copied().filter(|&i| inside[i]).collect();
    let pool: Vec<usize> = ids.iter().copied()
        .filter(|&i| !inside[i] && memory.decision(&entries[i].key).is_none() && (admit_new || entries[i].incumbent))
        .collect();
    let mut held = Held::new(entries, group, start, fixed.clone());
    let admits = |gain: i64| group == Group::Gear || gain > 0;
    let blocked = |i: usize, gain: i64| {
        let e = &entries[i];
        !e.incumbent && memory.cooling(&e.key).is_some_and(|old| gain * 100 <= old * (100 + margin))
    };
    let rank = |i: usize, gain: i64| {
        let e = &entries[i];
        (gain, std::cmp::Reverse(e.weight), e.incumbent, std::cmp::Reverse(e.slot), std::cmp::Reverse(i))
    };
    // Rounds of: 1 and 2, the incumbents first, then the others, the best
    // addition first; 3, replacements, each the Home after the move against the
    // Home before it; 4 (PR #1479 review), a supply the later stacks pushed to a
    // third source adds nothing and leaves its slot to the next round. Steps 1-3
    // raise the group's value and step 4 removes only stacks worth nothing, so
    // the rounds settle; the bounds are guards.
    for _ in 0..=pool.len() {
        for incumbents in [true, false] {
            while held.set.len() < capacity {
                let best = pool.iter().copied()
                    .filter(|&i| !held.holds(i) && (!incumbents || entries[i].incumbent))
                    .map(|i| (i, held.gain(i)))
                    .filter(|&(i, gain)| admits(gain) && !blocked(i, gain))
                    .max_by_key(|&(i, gain)| rank(i, gain));
                let Some((i, _)) = best else { break; };
                held.push(i);
            }
        }
        for _ in 0..=pool.len() * pool.len() {
            let mut best: Option<(i64, usize, usize)> = None;
            for &v in held.set.iter().filter(|v| !fixed.contains(v)) {
                let rest = held.without(v);
                let before = rest.gain(v);
                for &c in pool.iter().filter(|&&c| !held.holds(c)) {
                    let after = rest.gain(c);
                    if !admits(after) || blocked(c, after) { continue; }
                    let bar = if entries[v].incumbent && !entries[c].incumbent { 100 + margin } else { 100 };
                    let advantage = after.saturating_mul(100).saturating_sub(before.saturating_mul(bar));
                    if advantage > 0 && best.is_none_or(|(a, _, _)| advantage > a) { best = Some((advantage, v, c)); }
                }
            }
            let Some((_, v, c)) = best else { break; };
            held = held.without(v);
            held.push(c);
        }
        let idle = held.set.iter().copied()
            .filter(|&v| !fixed.contains(&v) && group == Group::Supply && !admits(held.without(v).gain(v)))
            .max_by_key(|&v| (!entries[v].incumbent, std::cmp::Reverse(entries[v].slot)));
        let Some(v) = idle else { break; };
        held = held.without(v);
    }
    for &i in &pool {
        values[i] = if held.holds(i) { held.without(i).gain(i) } else { held.gain(i) };
        inside[i] = held.holds(i);
    }
}

/// Place all entries. `occupied` counts, per group, the stacks outside the
/// entries (none now); with `borrow_free` a group may also use the other
/// group's empty slots.
pub(crate) fn place(entries: &[Entry], budget: &Budget, memory: &Memory, worn: &Cover, exhausted: bool) -> Placement {
    let mut inside = vec![false; entries.len()];
    let mut values: Vec<i64> = entries.iter().map(|e| e.score).collect();
    let used = |group: Group, inside: &[bool]| (0..entries.len()).filter(|&i| entries[i].group == group && inside[i]).count();
    for group in [Group::Gear, Group::Supply] {
        // With the move budget spent, only the stacks already at Home stay.
        let start = if group == Group::Gear { worn.clone() } else { Cover::of([]) };
        place_group(entries, group, budget.capacity(group), budget.margin, memory, &start, !exhausted, &mut inside, &mut values);
    }
    if budget.borrow_free {
        // A group may use the other's empty slots; the stacks left out
        // above are placed again in the room the other group leaves.
        for group in [Group::Gear, Group::Supply] {
            let other = if group == Group::Gear { Group::Supply } else { Group::Gear };
            let free = budget.capacity(other).saturating_sub(used(other, &inside));
            if free == 0 || exhausted { continue; }
            let extra = budget.capacity(group) + free;
            let start = if group == Group::Gear { worn.clone() } else { Cover::of([]) };
            place_group(entries, group, extra, budget.margin, memory, &start, true, &mut inside, &mut values);
        }
    }
    Placement { inside, value: values }
}

// --- the adapter: the kit and the state ----------------------------------------

/// PR #1459 review: whether the visit may still start a Home command: the
/// evictions decided and the stores and withdrawals confirmed are within
/// `town_home_max_moves`. Checked where a command is chosen (the gate
/// withdrawal, the stash follow-up, the ranked stash), so none starts after the
/// budget is spent. Off without the slot groups.
pub(crate) fn moves_left(st: &BorgState) -> bool {
    if !enabled() { return true; }
    let budget = Budget::of(st.borg.tr(BI_MAXDEPTH));
    !exhausted(st, &budget, &st.think.town_live.home_budget)
}

/// borg-reborn-rs (#1574, review of 24a9dbdc, P2, 2): the Home moves the visit has
/// left under `town_home_max_moves` (i32::MAX with no limit), so a count can charge one
/// move per Home stack it withdraws.
pub(crate) fn moves_remaining(st: &BorgState) -> i32 {
    if !enabled() { return i32::MAX; }
    let budget = Budget::of(st.borg.tr(BI_MAXDEPTH));
    if budget.max_moves == 0 { return i32::MAX; }
    let used = st.think.town_live.home_budget.evictions() + crate::borg_town_live::home_moves_count(st);
    i32::try_from(budget.max_moves.saturating_sub(used)).unwrap_or(i32::MAX)
}

/// #1443: of the incumbents newly put outside, only `remaining` (the lowest
/// valued first) leave; the others stay inside for the visit.
pub(crate) fn limit_evictions(entries: &[Entry], fresh: &[usize], placed: &mut Placement, remaining: usize) {
    let mut leaving: Vec<usize> = fresh.iter().copied()
        .filter(|&i| entries[i].incumbent && !entries[i].pinned && !placed.inside[i]).collect();
    leaving.sort_by_key(|&i| (placed.value[i], entries[i].slot));
    for &i in leaving.iter().skip(remaining) { placed.inside[i] = true; }
}

/// Whether the visit's move budget is spent: Home stores, withdrawals and
/// evictions so far.
fn exhausted(st: &BorgState, budget: &Budget, memory: &Memory) -> bool {
    budget.max_moves > 0 && memory.evictions() + crate::borg_town_live::home_moves_count(st) >= budget.max_moves
}

/// Put every stack outside the Home budget at [`Role::Overflow`]. Called as
/// the kit is built (`borg_town_shadow::kit_of`), after the roles are set.
/// With `live`, the visit's decisions and evictions are written down; a read
/// only call (a replay's kit) leaves the memory alone.
pub(crate) fn apply(st: &mut BorgState, kit: &mut [KitItem], live: bool) {
    if !enabled() || !crate::borg_town_home::enabled(st) { return; }
    let budget = Budget::of(st.borg.tr(BI_MAXDEPTH));
    let mut memory = std::mem::take(&mut st.think.town_live.home_budget);
    let home: Vec<borg_item> = st.store.shops[BORG_HOME].ware.clone();
    let item_of = |st: &BorgState, k: &KitItem| -> borg_item {
        match k.place { Place::Home => home[usize::from(k.slot)], Place::Pack => st.items.items[usize::from(k.slot)] }
    };
    let mut entries: Vec<Entry> = Vec::new();
    let mut no_capability: Vec<usize> = Vec::new();

    // Supplies: one entry per Home stack, and per kind carried with no Home stack.
    let mut supply: Vec<(usize, Capability)> = Vec::new();
    for (i, k) in kit.iter().enumerate() {
        if group_of(k.home_role) != Some(Group::Supply) || k.unknown_flavour { continue; }
        match capability_of(st, &item_of(st, k)) {
            Some(capability) => supply.push((i, capability)),
            None => no_capability.push(i),
        }
    }
    // One entry per Home stack; a carried stack joins the Home stack it merges into
    // (the engine's rules, `stackable`), else an earlier carried stack it stacks with,
    // else it is an entry of its own and needs a slot (PR #1459 rereview).
    let mut ranked: Vec<(usize, Capability, i32)> = Vec::new();
    for &(i, capability) in &supply {
        let k = &kit[i];
        if k.place != Place::Home { continue; }
        let item = item_of(st, k);
        entries.push(Entry {
            members: vec![i], group: Group::Supply, key: key_of(&item), incumbent: true,
            pinned: k.just_bought || k.keep_last_book || k.unknown
                || crate::borg_town_live::home_moved(st, &item, true),
            weight: k.weight, slot: k.slot, score: 0, item: None, source: None,
        });
        ranked.push((entries.len() - 1, capability, copies_of(&item)));
    }
    let mut protected_model: Option<crate::borg_town_capability::Model> = None;
    for &(i, capability) in &supply {
        let k = &kit[i];
        if k.place != Place::Pack { continue; }
        let pack_item = item_of(st, k);
        // PR #1479 review: a carried stack competes with what it can deposit; one
        // the pack must keep whole (a fully protected gate reserve) wins no slot,
        // so no Home source is evicted for a deposit that never happens. Rereview:
        // the same quantity decides the merge and the score.
        let deposit = depositable(k, crate::borg_town_live::pending_stash(st, pack_item.kind),
            || i32::try_from(protected_model.get_or_insert_with(|| crate::borg_town_capability::carried_supplies(st))
                .removable_copies(st, usize::from(k.slot), i64::from(k.qty))).unwrap_or(0));
        let pack_copies = copies_in(&pack_item, deposit);
        let target = (0..entries.len()).find(|&e| {
            let first = &kit[entries[e].members[0]];
            let held = item_of(st, first);
            if entries[e].incumbent { home_merge(&held, &pack_item, deposit) }
            else { stackable(&held, &pack_item) }
        });
        match target {
            Some(e) => {
                entries[e].members.push(i);
                if !entries[e].incumbent {
                    if let Some(r) = ranked.iter_mut().find(|r| r.0 == e) { r.2 += pack_copies; }
                }
            }
            None if deposit == 0 => {}
            None => {
                entries.push(Entry {
                    members: vec![i], group: Group::Supply, key: key_of(&pack_item), incumbent: false,
                    pinned: k.just_bought || k.keep_last_book || k.unknown,
                    weight: k.weight, slot: k.slot, score: 0, item: None, source: None,
                });
                ranked.push((entries.len() - 1, capability, pack_copies));
            }
        }
    }
    for capability in Capability::ALL {
        let mut of: Vec<usize> = (0..ranked.len()).filter(|&r| ranked[r].1 == capability).collect();
        of.sort_by_key(|&r| (std::cmp::Reverse(ranked[r].2), !entries[ranked[r].0].incumbent, entries[ranked[r].0].slot));
        let renews = renewable(st, capability);
        for (rank, &r) in of.iter().enumerate() {
            let (e, _, copies) = ranked[r];
            entries[e].score = supply_score(capability, renews, rank, copies);
            entries[e].source = Some(Source { capability, renews, copies });
        }
    }

    // Gear: every stack with a gear role.
    let wield = crate::borg_item::inven_wield() as usize;
    let worn = Cover::of(st.items.items[wield..crate::borg_item::quiver_start() as usize].iter()
        .filter(|item| item.iqty > 0 && !item.cursed));
    for (i, k) in kit.iter().enumerate() {
        if group_of(k.home_role) != Some(Group::Gear) { continue; }
        let item = item_of(st, k);
        entries.push(Entry {
            members: vec![i], group: Group::Gear, key: key_of(&item), incumbent: k.place == Place::Home,
            pinned: k.just_bought || k.unknown || k.place == Place::Home
                && (crate::borg_town_live::retained_home_gear(st, usize::from(k.slot))
                    || crate::borg_town_live::home_moved(st, &item, true)),
            weight: k.weight, slot: k.slot, score: k.power.max(0), item: Some(item), source: None,
        });
    }

    // #1435 (review): an unknown wearable at Home counts against the gear
    // group whatever role it has (the owner: no allowance of its own); it is
    // kept to learn its runes, so it is pinned inside.
    for (i, k) in kit.iter().enumerate() {
        if k.place != Place::Home || group_of(k.home_role).is_some() || !k.unknown { continue; }
        let item = item_of(st, k);
        if crate::borg_town_home::gear_slot(&item).is_none() { continue; }
        entries.push(Entry {
            members: vec![i], group: Group::Gear, key: key_of(&item), incumbent: true, pinned: true,
            weight: k.weight, slot: k.slot, score: 0, item: Some(item), source: None,
        });
    }

    let spent = exhausted(st, &budget, &memory);
    let mut placed = place(&entries, &budget, &memory, &worn, spent);
    // #1443: the evictions this visit decides, with the moves made, stay within
    // the budget; the rest keep their slot for the visit.
    let remaining = if budget.max_moves == 0 { usize::MAX } else {
        budget.max_moves.saturating_sub(memory.evictions() + crate::borg_town_live::home_moves_count(st))
    };
    let fresh: Vec<usize> = (0..entries.len()).filter(|&i| memory.decision(&entries[i].key).is_none()).collect();
    limit_evictions(&entries, &fresh, &mut placed, remaining);
    for (e, (&inside, &value)) in entries.iter().zip(placed.inside.iter().zip(&placed.value)) {
        if live && memory.decision(&e.key).is_none() {
            memory.decided.push((e.key, inside));
            if !inside && e.incumbent && !e.pinned {
                memory.evicted.push(e.key);
                if budget.cooldown_visits > 0 {
                    let until = memory.visit + budget.cooldown_visits;
                    memory.cooldown.retain(|(k, _, _)| *k != e.key);
                    memory.cooldown.push((e.key, until, value));
                }
            }
        }
        let outside = !inside && !e.pinned && memory.decision(&e.key) != Some(true);
        if outside {
            for &m in &e.members { kit[m].home_role = Role::Overflow; }
        }
    }
    for i in no_capability { kit[i].home_role = Role::Overflow; }
    st.think.town_live.home_budget = memory;
}

/// #1444: whether a removal the budget decided may be tried now.
pub(crate) fn may_remove(st: &mut BorgState, item: &borg_item) -> bool {
    st.think.town_live.home_budget.may_try(&key_of(item))
}

/// Whether the budget has put this stack outside the Home slots this visit.
pub(crate) fn outside(st: &BorgState, item: &borg_item) -> bool {
    enabled() && st.think.town_live.home_budget.outside(&key_of(item))
}

/// Whether Home has a free slot in the gear group for a purchase.
pub(crate) fn gear_fits(st: &BorgState) -> bool {
    if !enabled() { return true; }
    let budget = Budget::of(st.borg.tr(BI_MAXDEPTH));
    let gear = st.store.shops[BORG_HOME].ware.iter()
        .filter(|w| w.iqty > 0 && crate::borg_town_home::gear_slot(w).is_some()).count();
    gear < budget.gear
}

/// #1573 (review of #1578): whether a gear deposit fits the gear group at
/// Home: it merges into a Home stack (`merges`, the engine's own test,
/// `CarriedObject::merges_into`; third review of #1578), or a slot is free.
pub(crate) fn gear_room_for(st: &BorgState, merges: bool) -> bool {
    !enabled() || merges || gear_fits(st)
}

/// The inscription an object carries: what follows the `{` of its description.
fn inscription(item: &borg_item) -> Vec<u8> {
    let desc: Vec<u8> = item.desc.iter().map(|&c| c as u8).take_while(|&c| c != 0).collect();
    desc.iter().position(|&c| c == b'{').map_or(Vec::new(), |at| desc[at..].to_vec())
}

/// `object_stackable` (obj-pile.c): the same kind and variant, charges not compared
/// for staves and wands (their charges add), and compatible inscriptions: either
/// has none or they are equal.
pub(crate) fn stackable(a: &borg_item, b: &borg_item) -> bool {
    let device = matches!(u32::from(a.tval), TV_STAFF | TV_WAND | TV_ROD);
    let same = if device { a.kind == b.kind } else { crate::borg_town_home::same_variant(a, b) };
    let (x, y) = (inscription(a), inscription(b));
    same && (x.is_empty() || y.is_empty() || x == y)
}

/// PR #1459 review: whether `qty` copies of `item` merge into the Home stack
/// `home` as the engine would: `stackable`, and room under the stack limit for the
/// whole quantity.
pub(crate) fn home_merge(home: &borg_item, item: &borg_item, qty: i32) -> bool {
    merge_within(home, item, qty, engine::kb_info()[usize::from(item.tval)].max_stack)
}

fn merge_within(home: &borg_item, item: &borg_item, qty: i32, limit: i32) -> bool {
    home.iqty > 0 && stackable(home, item) && i32::from(home.iqty) + qty <= limit
}

/// #1442: whether a supply stack can be put at Home without a ninth stack: it
/// merges into a Home stack of its kind that has room (the kind's stack limit,
/// `kb_info[tval].max_stack`; obj-pile.c merges up to it), or the group has a
/// free slot of its own. Counts the stacks of the group at Home.
pub(crate) fn supply_room(st: &BorgState, item: &borg_item, qty: i32) -> bool {
    if !enabled() { return true; }
    let budget = Budget::of(st.borg.tr(BI_MAXDEPTH));
    let home = &st.store.shops[BORG_HOME].ware;
    let merges = home.iter().any(|w| home_merge(w, item, qty));
    let stacks = home.iter().filter(|w| w.iqty > 0 && capability_of(st, w).is_some()).count();
    room_for(merges, stacks, budget.supply)
}

fn room_for(merges: bool, stacks: usize, capacity: usize) -> bool {
    merges || stacks < capacity
}

/// Whether a Home purchase of `item` (`copies` of it) fits the supply budget:
/// there is room for it (`supply_room`), and it either tops up a Home stack the
/// budget keeps (a merge, no new slot) or adds value to its capability as the
/// Home would hold it after the move (#1444: the stacks the budget put outside
/// this visit are leaving and do not count, so a stack replacing the only
/// source is its first source). A full group buys nothing new: no victim is
/// planned for a purchase (#1442).
pub(crate) fn supply_fits(st: &BorgState, item: &borg_item, copies: i32) -> bool {
    if !enabled() { return true; }
    let Some(capability) = capability_of(st, item) else { return false; };
    let memory = &st.think.town_live.home_budget;
    if memory.cooling(&key_of(item)).is_some() || !supply_room(st, item, copies) { return false; }
    let home = &st.store.shops[BORG_HOME].ware;
    let staying = |w: &&borg_item| w.iqty > 0 && !memory.outside(&key_of(w));
    if let Some(w) = home.iter().find(|w| home_merge(w, item, copies)) {
        // It joins that stack: a top-up when the stack stays, none when it leaves.
        return staying(&w);
    }
    let held: Vec<i32> = home.iter().filter(staying)
        .filter(|w| capability_of(st, w) == Some(capability)).map(copies_of).collect();
    // PR #1479 review: `copies` is the objects bought (the merge check above);
    // the score counts what they carry, the charges of a staff or wand.
    added_value(capability, renewable(st, capability), &held, copies_in(item, copies)) > 0
}

/// #1442: whether the purchase follow-up may store a carried stack: a supply
/// with no room in its group stays carried.
pub(crate) fn deposit_fits(st: &BorgState, item: &borg_item, qty: i32) -> bool {
    !enabled() || capability_of(st, item).is_none() || supply_room(st, item, qty)
}

/// Review of #1602 at 33704229 (P2): a stack in the Home simulation, with its
/// native inscription (`quark_str(obj->note)`) kept apart from the 80-byte
/// description, which can cut a long one off.
#[derive(Clone)]
pub(crate) struct Noted {
    pub(crate) item: borg_item,
    pub(crate) note: Vec<u8>,
}

/// `object_stackable` (obj-pile.c:504) on simulated stacks: the same kind and
/// variant (`stackable`'s rule), and inscriptions that are compatible: either
/// has none or they are equal.
fn noted_stackable(a: &Noted, b: &Noted) -> bool {
    let device = matches!(u32::from(a.item.tval), TV_STAFF | TV_WAND | TV_ROD);
    let same = if device { a.item.kind == b.item.kind } else { crate::borg_town_home::same_variant(&a.item, &b.item) };
    same && (a.note.is_empty() || b.note.is_empty() || a.note == b.note)
}

/// Re-review of #1583 at 2a1e3d35 (P2): whether a group's Home deposits fit
/// one after another, each against the Home the earlier ones left: a deposit
/// merges into the room left in a stack or opens a stack, within the native
/// slots (`store_inven_max`) and, for a supply the budget governs, its group's
/// stacks (`supply_room`'s count). Review of #1602 (P2): every stack and
/// deposit carries its native inscription (`Noted`); the caller passes the
/// deposits' own.
pub(crate) fn deposits_fit(st: &BorgState, deposits: &[(Noted, i32)]) -> bool {
    let budget = enabled().then(|| Budget::of(st.borg.tr(BI_MAXDEPTH)).supply);
    let native = engine::store_stock(&st.access, BORG_HOME);
    let home: Vec<Noted> = st.store.shops[BORG_HOME].ware.iter().enumerate().filter(|(_, w)| w.iqty > 0)
        .map(|(i, w)| Noted { item: *w, note: native.get(i).map_or(Vec::new(), |o| o.note().to_vec()) }).collect();
    deposits_fit_in(home, deposits, usize::from(engine::z_info().store_inven_max), budget,
        |w| capability_of(st, w).is_some(),
        |w, it, qty| w.item.iqty > 0 && noted_stackable(w, it)
            && i32::from(w.item.iqty) + qty <= engine::kb_info()[usize::from(it.item.tval)].max_stack)
}

fn deposits_fit_in(mut home: Vec<Noted>, deposits: &[(Noted, i32)], slots: usize, supply: Option<usize>,
    governed: impl Fn(&borg_item) -> bool, merge: impl Fn(&Noted, &Noted, i32) -> bool) -> bool {
    for (deposit, qty) in deposits {
        let qty = *qty;
        if let Some(w) = home.iter_mut().find(|w| merge(w, deposit, qty)) {
            w.item.iqty = w.item.iqty.saturating_add(u8::try_from(qty).unwrap_or(u8::MAX));
            // Re-review of #1583 at 30956b57 (P2): the merged stack takes the
            // deposit's inscription when it has one (obj-pile.c:592,
            // object_absorb_merge), so a later deposit inscribed otherwise
            // needs a stack of its own.
            if !deposit.note.is_empty() { w.note.clone_from(&deposit.note); }
            continue;
        }
        if home.len() >= slots { return false; }
        if let Some(cap) = supply.filter(|_| governed(&deposit.item)) {
            if home.iter().filter(|w| governed(&w.item)).count() >= cap { return false; }
        }
        home.push(Noted { item: borg_item { iqty: u8::try_from(qty).unwrap_or(u8::MAX), ..deposit.item }, note: deposit.note.clone() });
    }
    true
}

/// #1442: whether a gear swap may add a gear stack at Home.
pub(crate) fn gear_room(st: &BorgState) -> bool {
    gear_fits(st)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn supply(key: i64, slot: u8, score: i64, incumbent: bool) -> Entry {
        Entry { members: vec![slot as usize], group: Group::Supply, key: [key, 0, 0, 0, 0, 0, 0], incumbent,
            pinned: false, weight: 1, slot, score, item: None, source: None }
    }

    fn budget(gear: usize, supply: usize) -> Budget {
        Budget { gear, supply, borrow_free: false, margin: 25, cooldown_visits: 3, max_moves: 8 }
    }

    fn noted(kind: u32, n: u8, note: &str) -> Noted {
        Noted { item: borg_item { iqty: n, kind, aware: true, ..crate::borg_item::blank_item() }, note: note.as_bytes().to_vec() }
    }

    fn merge_upto(limit: i32) -> impl Fn(&Noted, &Noted, i32) -> bool {
        move |w: &Noted, it: &Noted, qty: i32| noted_stackable(w, it) && i32::from(w.item.iqty) + qty <= limit
    }

    #[test]
    fn group_deposits_share_the_room_of_a_stack() {
        // Re-review of #1583 at 2a1e3d35 (P2): two deposits that each merge into
        // the same Home stack on their own, when the first fills it and the
        // supply budget has no room for a new stack.
        let all = |_: &borg_item| true;
        let home = vec![noted(1, 30, "")];
        let pair = [(noted(1, 8, ""), 8), (noted(1, 8, ""), 8)];
        assert!(!deposits_fit_in(home.clone(), &pair, 24, Some(1), all, merge_upto(40)), "the second opens a stack the budget refuses");
        assert!(deposits_fit_in(home.clone(), &pair, 24, Some(2), all, merge_upto(40)), "a free supply stack takes it");
        assert!(deposits_fit_in(home.clone(), &pair[..1], 24, Some(1), all, merge_upto(40)), "either alone merges");
        assert!(!deposits_fit_in(home.clone(), &pair, 1, None, all, merge_upto(40)), "the native slots too");
        assert!(deposits_fit_in(home, &[(noted(1, 4, ""), 4), (noted(1, 4, ""), 4)], 24, Some(1), all, merge_upto(40)), "both merge");
    }

    #[test]
    fn a_merged_deposit_carries_its_inscription_to_the_home_stack() {
        // Re-review of #1583 at 30956b57 (P2): an uninscribed Home stack takes
        // the first deposit's {a}, so a second deposit inscribed {b} no longer
        // merges, and the full supply budget refuses its new stack.
        let all = |_: &borg_item| true;
        let home = vec![noted(1, 10, "")];
        let pair = [(noted(1, 2, "a"), 2), (noted(1, 2, "b"), 2)];
        assert!(!deposits_fit_in(home.clone(), &pair, 24, Some(1), all, merge_upto(40)));
        assert!(deposits_fit_in(home.clone(), &pair, 24, Some(2), all, merge_upto(40)), "a free supply stack takes it");
        let same = [(noted(1, 2, "a"), 2), (noted(1, 2, "a"), 2)];
        assert!(deposits_fit_in(home, &same, 24, Some(1), all, merge_upto(40)), "the same inscription merges");
    }

    #[test]
    fn an_inscribed_home_stack_takes_no_deposit_inscribed_otherwise() {
        // Reviews of #1602 at a8e8a52d and 33704229 (P2): the Home stack is
        // already inscribed, its store description shows none, and the native
        // inscription is kept whole, however long (60 bytes here, past what the
        // 80-byte description holds after a long name). A deposit inscribed
        // otherwise opens a stack, refused while the supply budget is full; one
        // inscribed the same, or not at all, merges.
        let all = |_: &borg_item| true;
        let long_a = "a".repeat(60);
        let long_b = "b".repeat(60);
        let home = vec![noted(1, 10, &long_a)];
        assert!(!deposits_fit_in(home.clone(), &[(noted(1, 2, &long_b), 2)], 24, Some(1), all, merge_upto(40)));
        assert!(deposits_fit_in(home.clone(), &[(noted(1, 2, &long_a), 2)], 24, Some(1), all, merge_upto(40)));
        assert!(deposits_fit_in(home, &[(noted(1, 2, ""), 2)], 24, Some(1), all, merge_upto(40)));
        // Without the Home stack's inscription (the old snapshot), it looked like a merge.
        assert!(deposits_fit_in(vec![noted(1, 10, "")], &[(noted(1, 2, &long_b), 2)], 24, Some(1), all, merge_upto(40)));
    }

    #[test]
    fn roles_belong_to_one_group() {
        for role in [Role::Gear, Role::LightGear, Role::SpareWeapon, Role::Artifact] {
            assert_eq!(group_of(role), Some(Group::Gear));
        }
        for role in [Role::LatePotion, Role::Scarce, Role::Device] {
            assert_eq!(group_of(role), Some(Group::Supply));
        }
        for role in [Role::Renewable, Role::Common, Role::Reject, Role::Ordinary, Role::Overflow] {
            assert_eq!(group_of(role), None);
        }
    }

    #[test]
    fn the_shipped_budget_fits_the_home() {
        let b = Budget::of(0);
        assert_eq!((b.gear, b.supply), (16, 8));
        assert!(b.gear + b.supply <= 24);
    }

    /// The group keeps its best stacks; a single copy never beats a full stack.
    #[test]
    fn the_best_stacks_fill_the_group() {
        let entries = [supply(1, 0, 100, false), supply(2, 1, 90, false), supply(3, 2, 10, false)];
        let placed = place(&entries, &budget(16, 2), &Memory::default(), &Cover::of([]), false);
        assert_eq!(placed.inside, [true, true, false]);
        let placed = place(&entries, &budget(16, 8), &Memory::default(), &Cover::of([]), false);
        assert_eq!(placed.inside, [true, true, true]);
    }

    /// Guard 2: a challenger needs a higher score by the margin.
    #[test]
    fn a_near_equal_challenger_does_not_take_the_slot() {
        let incumbent = supply(1, 0, 100, true);
        let challenger = supply(2, 1, 120, false);
        let placed = place(&[incumbent.clone(), challenger], &budget(16, 1), &Memory::default(), &Cover::of([]), false);
        assert_eq!(placed.inside, [true, false], "120 does not beat 100 + 25 percent");
        let challenger = supply(2, 1, 130, false);
        let placed = place(&[incumbent, challenger], &budget(16, 1), &Memory::default(), &Cover::of([]), false);
        assert_eq!(placed.inside, [false, true], "130 does");
    }

    /// Guard 3: an evicted kind stays out for the cooldown unless its score
    /// rises past the margin; the cooldown ends with the visits.
    #[test]
    fn an_evicted_kind_waits_out_its_cooldown() {
        let mut memory = Memory::default();
        memory.cooldown.push(([2, 0, 0, 0, 0, 0, 0], 3, 50));
        let entries = [supply(2, 0, 50, false)];
        assert_eq!(place(&entries, &budget(16, 8), &memory, &Cover::of([]), false).inside, [false], "cooling");
        let rise = [supply(2, 0, 70, false)];
        assert_eq!(place(&rise, &budget(16, 8), &memory, &Cover::of([]), false).inside, [true], "70 beats 50 + 25 percent");
        let mut memory = memory;
        memory.visit = 4;
        assert_eq!(place(&entries, &budget(16, 8), &memory, &Cover::of([]), false).inside, [true], "the cooldown is over");
    }

    /// Guard 1: the visit's decisions stand while the state moves under them.
    #[test]
    fn a_decision_stands_for_the_visit() {
        let mut memory = Memory::default();
        memory.decided.push(([1, 0, 0, 0, 0, 0, 0], true));
        memory.decided.push(([2, 0, 0, 0, 0, 0, 0], false));
        // The stack decided in is kept though a much better one comes in; the
        // one decided out is not placed again.
        let entries = [supply(1, 0, 1, true), supply(2, 1, 100, false), supply(3, 2, 100, false)];
        let placed = place(&entries, &budget(16, 2), &memory, &Cover::of([]), false);
        assert_eq!(placed.inside, [true, false, true]);
    }

    /// Guard 5: with the move budget spent, only the stacks at Home stay.
    #[test]
    fn a_spent_move_budget_admits_nothing_new() {
        let entries = [supply(1, 0, 10, true), supply(2, 1, 100, false)];
        let placed = place(&entries, &budget(16, 8), &Memory::default(), &Cover::of([]), true);
        assert_eq!(placed.inside, [true, false]);
    }

    /// The fixed point: the same state ranks the same way twice, and the
    /// result already placed changes nothing.
    #[test]
    fn the_same_state_places_the_same_way() {
        let entries = [supply(1, 0, 90, true), supply(2, 1, 95, true), supply(3, 2, 80, false), supply(4, 3, 99, false)];
        let first = place(&entries, &budget(16, 2), &Memory::default(), &Cover::of([]), false);
        let again = place(&entries, &budget(16, 2), &Memory::default(), &Cover::of([]), false);
        assert_eq!(first.inside, again.inside);
        // Next visit the incumbents are the ones placed inside.
        let next: Vec<_> = entries.iter().zip(&first.inside).map(|(e, &inside)| Entry { incumbent: inside, ..e.clone() }).collect();
        let settled = place(&next, &budget(16, 2), &Memory::default(), &Cover::of([]), false);
        assert_eq!(settled.inside, first.inside, "the second visit moves nothing");
    }

    /// The incumbent margin settles two near-equal candidates: alternating
    /// the order they arrive in over five visits changes nothing after the first.
    #[test]
    fn two_near_equal_candidates_settle_after_the_first_visit() {
        let mut kept: Option<usize> = None;
        for visit in 0..5 {
            let (a, b) = if visit % 2 == 0 { (100, 104) } else { (104, 100) };
            let mut entries = [supply(1, 0, a, false), supply(2, 1, b, false)];
            if let Some(winner) = kept { entries[winner].incumbent = true; }
            let placed = place(&entries, &budget(16, 1), &Memory::default(), &Cover::of([]), false);
            let winner = placed.inside.iter().position(|&x| x).unwrap();
            if let Some(first) = kept { assert_eq!(winner, first, "visit {visit} swapped"); }
            kept = Some(winner);
        }
    }

    #[test]
    fn coverage_scores_by_position_and_renewal() {
        let teleport = Capability::Teleport;
        let full = supply_score(teleport, false, 0, 100);
        assert_eq!(full, 100 * 100);
        assert_eq!(supply_score(teleport, false, 1, 100), full / 4, "a second stack at town_home_repeat_percent");
        assert_eq!(supply_score(teleport, false, 2, 100), 0, "a third stack");
        assert_eq!(supply_score(teleport, true, 0, 100), 0, "a spell renews it");
        assert_eq!(supply_score(teleport, false, 0, 0), 1000, "the fill floor is 10 percent of a full stack");
        assert!(supply_score(teleport, false, 0, 1) < supply_score(Capability::Glyph, false, 0, 100) * 4,
            "a single copy never beats a full stack of a capability a third of its weight");
    }

    #[test]
    fn a_resistance_outranks_a_plain_piece_at_equal_power() {
        let mut rpois = crate::borg_item::blank_item();
        rpois.el_info[ELEM_POIS as usize].res_level = 1;
        let plain = crate::borg_item::blank_item();
        let gear = |key: i64, item: borg_item, slot: u8| Entry { members: vec![slot as usize], group: Group::Gear,
            key: [key, 0, 0, 0, 0, 0, 0], incumbent: false, pinned: false, weight: 20, slot, score: 0, item: Some(item), source: None };
        let entries = [gear(1, plain, 0), gear(2, rpois, 1)];
        let placed = place(&entries, &budget(1, 8), &Memory::default(), &Cover::of([]), false);
        assert_eq!(placed.inside, [false, true], "rPois first");
        // A second piece with the property still adds (two less one), the third nothing:
        // with rPois on two worn pieces the plain piece, the earlier slot, wins the tie.
        let placed = place(&entries, &budget(1, 8), &Memory::default(), &Cover::of([&rpois]), false);
        assert_eq!(placed.inside, [false, true], "a second source of rPois still adds");
        let placed = place(&entries, &budget(1, 8), &Memory::default(), &Cover::of([&rpois, &rpois]), false);
        assert_eq!(placed.inside, [true, false], "two worn pieces already give rPois");
    }

    /// `town_home_borrow_free`: a group places stacks in the other's empty slots.
    #[test]
    fn a_group_borrows_the_other_groups_empty_slots() {
        let entries = [supply(1, 0, 90, false), supply(2, 1, 80, false), supply(3, 2, 70, false)];
        let strict = budget(16, 2);
        assert_eq!(place(&entries, &strict, &Memory::default(), &Cover::of([]), false).inside, [true, true, false]);
        let borrowing = Budget { borrow_free: true, ..strict };
        let placed = place(&entries, &borrowing, &Memory::default(), &Cover::of([]), false);
        assert_eq!(placed.inside, [true, true, true], "the empty gear slots take the third stack");
        let full: Vec<_> = (0..16).map(|slot| Entry { group: Group::Gear, item: Some(crate::borg_item::blank_item()),
            ..supply(100 + i64::from(slot), slot, 1, true) }).collect();
        let all: Vec<_> = full.iter().cloned().chain(entries.iter().cloned()).collect();
        let placed = place(&all, &borrowing, &Memory::default(), &Cover::of([]), false);
        assert_eq!(placed.inside.iter().filter(|&&x| x).count(), 16 + 2, "no free gear slot to borrow");
    }

    /// Stock over the budget converges: 20 gear pieces at Home with a cap of 16 keep
    /// the best 16 in one decision, and a pinned piece (a staged loadout) is never
    /// the one that goes.
    #[test]
    fn an_over_full_gear_group_converges_to_its_cap() {
        let mut entries: Vec<Entry> = (0..20u8).map(|slot| Entry { group: Group::Gear, item: Some(crate::borg_item::blank_item()),
            incumbent: true, score: i64::from(slot), ..supply(200 + i64::from(slot), slot, 0, true) }).collect();
        entries[0].pinned = true;
        let placed = place(&entries, &budget(16, 8), &Memory::default(), &Cover::of([]), false);
        assert_eq!(placed.inside.iter().filter(|&&x| x).count(), 16);
        assert!(placed.inside[0], "the pinned piece stays whatever it scores");
        assert!(!placed.inside[1] && !placed.inside[2] && !placed.inside[3], "the lowest scores leave");
        // The next pass over the survivors moves nothing.
        let next: Vec<_> = entries.iter().zip(&placed.inside).filter(|(_, &i)| i).map(|(e, _)| e.clone()).collect();
        assert!(place(&next, &budget(16, 8), &Memory::default(), &Cover::of([]), false).inside.iter().all(|&x| x));
    }

    /// #1442: a full supply group takes no new stack; a merge into a stack with room is fine.
    #[test]
    fn a_full_group_takes_only_a_merge() {
        assert!(room_for(false, 7, 8));
        assert!(!room_for(false, 8, 8), "no ninth stack");
        assert!(room_for(true, 8, 8), "a merge uses no slot");
    }

    /// #1443: with a budget of one move and two overflow stacks, only the lowest leaves.
    #[test]
    fn the_move_budget_limits_the_evictions_a_visit_decides() {
        let entries = [supply(1, 0, 10, true), supply(2, 1, 5, true), supply(3, 2, 50, true)];
        let mut placed = place(&entries, &budget(16, 1), &Memory::default(), &Cover::of([]), false);
        assert_eq!(placed.inside, [false, false, true], "two overflow stacks");
        limit_evictions(&entries, &[0, 1, 2], &mut placed, 1);
        assert_eq!(placed.inside, [true, false, true], "only the lowest valued leaves");
        let mut placed = place(&entries, &budget(16, 1), &Memory::default(), &Cover::of([]), false);
        limit_evictions(&entries, &[0, 1, 2], &mut placed, 0);
        assert_eq!(placed.inside, [true, true, true], "a spent budget evicts nothing");
    }

    /// #1444: a refused removal is tried again once in a visit, not every think;
    /// the next visit starts again, and the cooldown (not this guard) keeps the
    /// kind from coming back.
    #[test]
    fn a_refused_removal_is_retried_once_per_visit() {
        let key = [9, 0, 0, 0, 0, 0, 0];
        let mut memory = Memory::default();
        assert!(memory.may_try(&key) && memory.may_try(&key));
        assert!(!memory.may_try(&key), "the third try waits for the next visit");
        assert!(memory.may_try(&[8, 0, 0, 0, 0, 0, 0]), "another stack is its own");
        let mut memory = memory.new_visit();
        assert!(memory.may_try(&key));
    }

    /// #1444: unchanged stock over eight visits, past the three-visit cooldown: an
    /// evicted kind comes back only through a purchase, and a full group buys
    /// nothing, so no evict, buy, evict cycle resumes when the cooldown ends.
    #[test]
    fn an_evicted_kind_does_not_cycle_back_when_its_cooldown_ends() {
        let key = [5, 0, 0, 0, 0, 0, 0];
        let mut memory = Memory::default();
        memory.cooldown.push((key, memory.visit + 3, 40));
        let mut bought = 0;
        for _ in 0..8 {
            let cooling = memory.cooling(&key).is_some();
            // The group is full of stronger stacks: eight stacks, a capacity of eight.
            if !cooling && room_for(false, 8, 8) { bought += 1; }
            memory = memory.new_visit();
        }
        assert_eq!(bought, 0, "the full group never takes it back");
        assert!(memory.cooling(&key).is_none(), "the cooldown did end");
    }

    #[test]
    fn a_merge_needs_the_same_inscription_and_room_for_the_whole_quantity() {
        let mut home = crate::borg_item::blank_item();
        home.tval = TV_SCROLL as u8;
        home.kind = 7;
        home.iqty = 30;
        let mut pack = home;
        pack.iqty = 5;
        assert!(merge_within(&home, &pack, 5, 40));
        assert!(!merge_within(&home, &pack, 11, 40), "more than the stack limit of 40 leaves: a second stack");
        let tag = |item: &mut borg_item, text: &[u8]| for (d, &c) in item.desc.iter_mut().zip(text) { *d = c as core::ffi::c_char; };
        tag(&mut pack, b"a Scroll {@r1}");
        assert!(merge_within(&home, &pack, 5, 40), "a stack with no inscription stacks with an inscribed one");
        tag(&mut home, b"a Scroll {@r2}");
        assert!(!merge_within(&home, &pack, 5, 40), "two different inscriptions do not stack");
        tag(&mut home, b"a Scroll {@r1}");
        assert!(merge_within(&home, &pack, 5, 40));
    }

    /// Staves and wands stack whatever their charges; plain gear compares its variant.
    #[test]
    fn devices_stack_whatever_their_charges() {
        let mut a = crate::borg_item::blank_item();
        a.tval = TV_STAFF as u8;
        a.kind = 12;
        a.iqty = 1;
        a.pval = 3;
        let mut b = a;
        b.pval = 9;
        assert!(stackable(&a, &b));
        b.kind = 13;
        assert!(!stackable(&a, &b));
        let mut scroll = crate::borg_item::blank_item();
        scroll.tval = TV_SCROLL as u8;
        scroll.kind = 5;
        let mut other = scroll;
        other.to_a = 1;
        assert!(!stackable(&scroll, &other), "a different variant is a different stack");
    }

    fn source(key: i64, slot: u8, capability: Capability, copies: i32, incumbent: bool) -> Entry {
        Entry { source: Some(Source { capability, renews: false, copies }), ..supply(key, slot, 0, incumbent) }
    }

    /// #1444: a stack that would replace the only source of its capability is
    /// valued as that capability's first source, not as a second one beside a
    /// stack that leaves.
    #[test]
    fn a_replacement_of_the_only_source_scores_as_the_first_source() {
        let target = Capability::Teleport.target();
        assert!(target > 1, "the shipped target fills with more than one copy");
        // Ten Scrolls of Teleportation, put outside earlier in the visit; a Staff of
        // Teleportation with `target` charges; a Glyph stack a little below a full
        // Teleportation source. One slot.
        let mut memory = Memory::default();
        memory.decided.push(([1, 0, 0, 0, 0, 0, 0], false));
        let glyph = Capability::Glyph;
        let glyph_copies = glyph.target();
        let entries = [
            source(1, 0, Capability::Teleport, 10.max(target + 1), true),
            source(2, 1, Capability::Teleport, target, false),
            source(3, 2, glyph, glyph_copies, false),
        ];
        let staff_alone = supply_score(Capability::Teleport, false, 0, target);
        let glyph_alone = supply_score(glyph, false, 0, glyph_copies);
        assert!(staff_alone > glyph_alone && supply_score(Capability::Teleport, false, 1, target) < glyph_alone,
            "the case needs the staff to win as the first source and lose as the second");
        let placed = place(&entries, &budget(16, 1), &memory, &Cover::of([]), false);
        assert_eq!(placed.inside, [false, true, false], "the staff is the only Teleportation source left");
        assert_eq!(placed.value[1], staff_alone, "valued as the first source");
    }

    /// #1444: a stack of the same worth as the only source it would replace is
    /// no move: the Home before and after holds the same Teleportation, so the
    /// margin keeps the incumbent (the static ranking scored the incumbent as
    /// the second source and swapped them).
    #[test]
    fn an_equal_replacement_of_the_only_source_moves_nothing() {
        let target = Capability::Teleport.target();
        let entries = [
            source(1, 0, Capability::Teleport, target, true),
            source(2, 1, Capability::Teleport, target + 1, false),
            source(3, 2, Capability::Glyph, Capability::Glyph.target(), true),
        ];
        let placed = place(&entries, &budget(16, 2), &Memory::default(), &Cover::of([]), false);
        assert_eq!(placed.inside, [true, false, true], "both Teleportation stacks are full: nothing to gain");
        // A source that adds more than the margin over the one it replaces does move.
        let entries = [
            source(1, 0, Capability::Teleport, 1, true),
            source(2, 1, Capability::Teleport, target, false),
            source(3, 2, Capability::Glyph, Capability::Glyph.target(), true),
        ];
        let small = supply_score(Capability::Teleport, false, 0, 1);
        let full = supply_score(Capability::Teleport, false, 0, target);
        assert!(full * 100 > small * 125, "the case needs a gain past the margin");
        let placed = place(&entries, &budget(16, 2), &Memory::default(), &Cover::of([]), false);
        assert_eq!(placed.inside, [false, true, true], "the full staff replaces the single scroll");
    }

    /// #1444: what a new stack adds to its capability is the value after the move
    /// less the value before: the first source in full, a larger stack moves the
    /// current one to second place, a third source adds nothing.
    #[test]
    fn a_new_stack_is_valued_by_what_it_adds_to_its_capability() {
        let t = Capability::Teleport;
        let target = t.target();
        assert_eq!(added_value(t, false, &[], target), supply_score(t, false, 0, target));
        assert_eq!(added_value(t, false, &[1], target),
            supply_score(t, false, 0, target) + supply_score(t, false, 1, 1) - supply_score(t, false, 0, 1));
        assert_eq!(added_value(t, false, &[target, target], 1), 0, "a third source");
        assert_eq!(added_value(t, true, &[], target), 0, "a spell renews it");
    }

    fn carried(qty: i32, gate_reserve: Option<i32>, keep_last_book: bool) -> KitItem {
        KitItem { home_role: Role::Device, home_room: None, keep_last_book, gate_reserve, protect_disposal: false,
            home_unwanted: false, home_limited: false, joins_pack: false, place: Place::Pack, slot: 0, kind: 1, qty,
            weight: 50, need: -1, reduction: 0, serves: 0, power: 0, proceeds: 0, sell_shop: -1, unknown: false,
            unknown_flavour: false, just_bought: false, cursed_spare: false, fuel: 0, wear: [0, 0], pinned: false }
    }

    /// PR #1479 review (P2), and its rereview: a carried stack competes with what
    /// the planner may deposit, by the paths that store it.
    #[test]
    fn a_carried_stack_competes_with_what_it_can_deposit() {
        let none = || -> i32 { panic!("no protection to measure") };
        assert_eq!(depositable(&carried(1, Some(1), false), None, none), 0, "a fully protected staff");
        assert_eq!(depositable(&carried(5, Some(2), false), None, none), 3);
        assert_eq!(depositable(&carried(5, None, false), None, none), 5);
        assert_eq!(depositable(&carried(3, None, true), None, none), 2, "a class book: the copy read stays");
        assert_eq!(depositable(&carried(1, None, true), None, none), 0);
        // The reserved scarce book: the planner stores one copy at a time.
        let mut book = carried(4, None, true);
        book.home_role = Role::Scarce;
        assert_eq!(depositable(&book, None, none), 1, "one copy of the reserved book, not qty - 1");
    }

    /// Rereview of #1479 (P2): a protected supply is no ban on storing; it
    /// competes with the copies its targets let go. A recent purchase is carried,
    /// unless it is the stash a purchase for Home is about to store.
    #[test]
    fn a_protected_surplus_is_a_candidate_and_a_recent_purchase_is_not() {
        let mut potion = carried(6, None, false);
        potion.protect_disposal = true;
        assert_eq!(depositable(&potion, None, || 4), 4, "four copies past the target go Home");
        assert_eq!(depositable(&potion, None, || 0), 0, "nothing past the target");
        assert_eq!(depositable(&potion, None, || 9), 6, "never more than the stack");
        // Rereview of #1479 (P2): a gate-reserve kind the departure-discard rules do not
        // know (Potions of Speed: removable 0) is banked above its gate floor all the same.
        let mut speed = carried(5, Some(2), false);
        speed.protect_disposal = true;
        assert_eq!(depositable(&speed, None, || 0), 3, "a gate stash counts by the gate floor alone");
        speed.gate_reserve = Some(5);
        assert_eq!(depositable(&speed, None, || 5), 0, "the gate keeps the whole stack");
        let mut bought = carried(3, None, false);
        bought.just_bought = true;
        assert_eq!(depositable(&bought, None, || 3), 0, "bought to carry: no slot");
        assert_eq!(depositable(&bought, Some(1), || 0), 1, "bought for Home: the copy waiting to be stored");
        bought.protect_disposal = true;
        assert_eq!(depositable(&bought, Some(2), || 0), 2, "whatever protects the kind");
        assert_eq!(depositable(&bought, Some(9), || 0), 3, "at most the stack");
    }

    /// PR #1479 review (P2): a staff or wand counts the charges the objects carry,
    /// the engine's split (`pval * amt / number`).
    #[test]
    fn a_device_counts_the_charges_it_carries() {
        let mut staff = crate::borg_item::blank_item();
        staff.tval = TV_STAFF as u8;
        staff.iqty = 2;
        staff.pval = 12;
        assert_eq!(copies_in(&staff, 1), 6);
        assert_eq!(copies_in(&staff, 2), 12);
        assert_eq!(copies_of(&staff), 12);
        let mut scroll = crate::borg_item::blank_item();
        scroll.tval = TV_SCROLL as u8;
        scroll.iqty = 5;
        assert_eq!(copies_in(&scroll, 3), 3);
        // One staff of six charges improves a capability whose second source holds
        // two; counted as one object it was a worthless third source.
        let t = Capability::Teleport;
        let held = [t.target().max(10), 2];
        assert_eq!(added_value(t, false, &held, 1), 0);
        let mut offer = staff;
        offer.iqty = 1;
        offer.pval = 6;
        assert!(added_value(t, false, &held, copies_in(&offer, 1)) > 0, "six charges replace the two-charge second source");
    }

    /// PR #1479 review (P3): a larger source that pushes a Home stack to a third
    /// source leaves that stack outside: it would hold a slot worth nothing.
    #[test]
    fn a_source_pushed_to_third_place_leaves_its_slot() {
        let t = Capability::Teleport;
        let target = t.target();
        let entries = [source(1, 0, t, 3, true), source(2, 1, t, 2, true), source(3, 2, t, target.max(4) + 1, false)];
        let placed = place(&entries, &budget(16, 3), &Memory::default(), &Cover::of([]), false);
        assert_eq!(placed.inside, [true, false, true], "the two-copy stack is now a third source");
        assert_eq!(placed.value[1], 0);
    }

    #[test]
    fn ties_break_by_weight_then_slot() {
        let gear = |key: i64, weight: i32, slot: u8| Entry { members: vec![slot as usize], group: Group::Gear,
            key: [key, 0, 0, 0, 0, 0, 0], incumbent: false, pinned: false, weight, slot, score: 10,
            item: Some(crate::borg_item::blank_item()), source: None };
        let entries = [gear(1, 30, 0), gear(2, 20, 1), gear(3, 20, 2)];
        let placed = place(&entries, &budget(1, 8), &Memory::default(), &Cover::of([]), false);
        assert_eq!(placed.inside, [false, true, false], "the lighter, then the earlier slot");
    }
}
