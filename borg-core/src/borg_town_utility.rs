//! Trip-relative, marginal final-kit utility (shadow model v5).
//!
//! Exposure scales demand, rather than imposing an item quota. The prior
//! flat/capped v4 model remains in borg_town_usefulness for historical replay.
//! The forecasting rates below are explicit policy estimates, not measured
//! probabilities. Destination and duration can be declared independently.

use std::collections::{BTreeMap, BTreeSet};
use crate::borg_town_home::Role;
use crate::borg_headers::borg_h::{BORG_TOWN_TARGET_DEPTH, BORG_TOWN_TRIP_TURNS, BORG_TOWN_W_GOLD,
    BORG_TOWN_DEPTH_GAIN, BORG_TOWN_EXPLORE_TURNS, BORG_TOWN_STAIR_TURNS, BORG_TOWN_FOOD_TURNS,
    BORG_TOWN_LIGHT_TURNS, BORG_TOWN_RISK, BORG_TOWN_HOME_DISCOUNT, BORG_TOWN_W_SPACE, BORG_TOWN_POWER_SCALE};
use crate::borg_headers::borg_trait_h::*;
use crate::borg_town_dispose::{Disposition, Freed, KitItem, Place};
use crate::borg_town_record::{StepInput, WareFact};
use crate::borg_town_solve::{Choice, Group, GroupKey, Limits};
use crate::borg_town_usefulness::{Need, Weights};
use crate::params::{value as param, Param};
use crate::state::BorgState;

/// Record utility and supply counts in thousandths. This prevents cheap
/// marginal improvements disappearing merely because weights are small.
pub const UNIT: i64 = 1000;

pub fn index(need: Need) -> usize {
    Need::ALL.iter().position(|&n| n == need).unwrap_or(0)
}

#[derive(Clone, Copy, Debug)]
pub struct Journey {
    pub depth: i64,
    pub turns: i64,
    pub walk: i64,
    pub level: i64,
    pub hp: i64,
    pub advancement: i64,
    food_turns: i64,
    light_turns: i64,
    risk: i64,
    power_scale: i64,
}
impl Journey {
    pub fn of(st: &BorgState) -> Self { Self::for_trip(st, None) }

    pub fn for_trip(st: &BorgState, forecast: Option<crate::borg_trip::PlannedTrip>) -> Self {
        let known = i64::from(st.borg.tr(BI_MAXDEPTH)).clamp(0, 100);
        let requested = i64::from(st.cfg(BORG_TOWN_TARGET_DEPTH));
        let depth = if requested > 0 { requested } else { forecast.map_or_else(
            || known + i64::from(st.cfg(BORG_TOWN_DEPTH_GAIN)).clamp(1, 100), |f| i64::from(f.depth_target)) }.clamp(1, 100);
        let advancement = (depth - known).max(1);
        let walk = 2 * i64::from(st.cfg(BORG_TOWN_STAIR_TURNS)).clamp(0, 1_000_000) * depth;
        let declared = i64::from(st.cfg(BORG_TOWN_TRIP_TURNS));
        let turns = if declared > 0 { declared } else { i64::from(st.cfg(BORG_TOWN_EXPLORE_TURNS)).clamp(1, 1_000_000) * advancement + walk }.clamp(1, 1_000_000);
        Self { depth, turns, walk, advancement,
            food_turns: i64::from(st.cfg(BORG_TOWN_FOOD_TURNS)).clamp(1, 1_000_000),
            light_turns: i64::from(st.cfg(BORG_TOWN_LIGHT_TURNS)).clamp(1, 1_000_000),
            risk: i64::from(st.cfg(BORG_TOWN_RISK)).clamp(0, 1_000_000),
            power_scale: i64::from(st.cfg(BORG_TOWN_POWER_SCALE)).clamp(1, 1_000_000_000),
            level: i64::from(st.borg.tr(BI_CLEVEL)).clamp(1, 50),
            hp: i64::from(st.borg.tr(BI_MAXHP)).max(1) }
    }

    pub(crate) fn fuel_goal(self, reserve: i64) -> i64 {
        self.turns.max(reserve)
    }

    pub(crate) fn exposure(self) -> i64 {
        (self.turns * self.depth * self.risk / (UNIT * self.level)).max(0)
    }

    fn demand(self, need: Need) -> i64 {
        match need {
            Need::Light => (self.turns * UNIT / self.light_turns).max(1),
            Need::Food => (self.turns * UNIT / self.food_turns).max(1),
            Need::Healing => self.hp * self.exposure(),
            Need::Escape => self.exposure(),
            Need::Trip | Need::Poison | Need::Knowledge => UNIT,
            Need::Power => self.power_scale * self.advancement,
        }
    }
}

/// Saturating coverage, with decreasing marginal value and no stock cap.
fn coverage(weight: i64, amount: i64, demand: i64) -> i64 {
    if weight <= 0 || amount <= 0 { return 0; }
    weight.saturating_mul(UNIT).saturating_mul(amount) / (amount + demand.max(1))
}

#[derive(Clone, Debug)]
pub struct Utility {
    pub capability: Option<crate::borg_town_capability::Model>,
    pub journey: Journey,
    pub weights: Weights,
    pub carried: [i64; 8],
    pub home: [i64; 8],
    sustainable: u8,
    poisoned: bool,
    cut: bool,
    cure_spell: bool,
    wound_cures: i64,
    poison_cures: i64,
    pub gold_weight: i64,
    home_discount: i64,
    pub(crate) space_weight: i64,
    /// borg-reborn-rs (#557): `town_recall_reserve`, the Word of Recall
    /// valued at the full trip weight each, whatever the depth.
    pub(crate) recall_reserve: i64,
    /// borg-reborn-rs (#1556): the short fundamental rows the dispositions made
    /// or held a pack slot for (`make_way`); empty when none. The step keeps the
    /// plan only if it acquires one of them (review of 7c8caf28, P1).
    pub(crate) made_way: Vec<usize>,
    /// borg-reborn-rs (#1556, re-review of 6870cb44, P1): the exchange behind it.
    pub(crate) way_pair: Option<WayPair>,
    /// borg-reborn-rs (review of #1583, P2): the kit rows `speed_group` shed
    /// together; the live adapter carries out all of them or none.
    pub(crate) speed_group: Vec<usize>,
    /// borg-reborn-rs (second re-review of #1583, P2): every kit row moved for
    /// speed (a speed cut or a group member): the live executor moves its
    /// planned copies in one command, one Home move a stack.
    pub(crate) speed_moves: Vec<usize>,
}
impl Utility {
    pub fn of(st: &BorgState, kit: &[KitItem], cure_spell: bool) -> Self {
        let t = |i| i64::from(st.borg.tr(i)).max(0);
        let j = Journey::of(st);
        // Sentinel traits encode a reusable capability. They are never
        // interpreted as a thousand physical consumables in this model.
        let mut sustainable = 0;
        for (need, trait_id) in [(Need::Food, BI_FOOD), (Need::Escape, BI_APHASE), (Need::Trip, BI_RECALL)] {
            if t(trait_id) >= 1000 { sustainable |= 1 << index(need); }
        }
        let potion = |trait_id, hp: i64| (t(trait_id) % 1000) * hp.min(j.hp) * UNIT;
        let mut carried = [0; 8];
        carried[index(Need::Light)] = i64::from(crate::borg_town_usefulness::carried_lights(st)) * UNIT;
        carried[index(Need::Food)] = (t(BI_FOOD) % 1000) * UNIT;
        carried[index(Need::Healing)] = potion(BI_ACLW, 20) + potion(BI_ACSW, 40) + potion(BI_ACCW, 60)
            + potion(BI_AHEAL, 300) + potion(BI_AEZHEAL, 1200) + potion(BI_ALIFE, j.hp);
        carried[index(Need::Poison)] = (t(BI_ACUREPOIS) + t(BI_ACCW) + t(BI_AHEAL) + t(BI_AEZHEAL) + t(BI_ALIFE)) * UNIT;
        carried[index(Need::Escape)] = (t(BI_APHASE) % 1000) * UNIT;
        carried[index(Need::Trip)] = (t(BI_RECALL) % 1000) * UNIT;
        if !kit.is_empty() {
            // Carried unknown flavours have no player-known HP capacity.
            // Physical potion stock comes from the known kit, not hidden
            // kind data or an inherited device sentinel in a trait.
            carried[index(Need::Healing)] = kit.iter().filter(|k| k.place == Place::Pack
                && !k.unknown_flavour && k.need == index(Need::Healing) as i8)
                .map(|k| k.reduction * i64::from(k.qty)).sum();
        }
        let mut home = [0; 8];
        // Live kit facts use the same physical units as purchase facts.
        // Replace food's inherited equal-copy counter with actual kit units.
        if kit.iter().any(|k| k.place == Place::Pack && k.need == index(Need::Food) as i8) {
            carried[index(Need::Food)] = kit.iter()
                .filter(|k| k.place == Place::Pack && k.need == index(Need::Food) as i8)
                .map(|k| k.reduction * i64::from(k.qty)).sum();
        }
        for k in kit.iter().filter(|k| k.place == Place::Home && !k.unknown_flavour) {
            if let Ok(n) = usize::try_from(k.need) {
                if let Some(x) = home.get_mut(n) { *x += k.reduction * i64::from(k.qty); }
            }
        }
        Self { capability: None, journey: j, weights: Weights::of(&st.core.cfg), carried, home, sustainable,
            wound_cures: t(BI_ACLW) + t(BI_ACSW) + t(BI_ACCW) + t(BI_AHEAL) + t(BI_AEZHEAL) + t(BI_ALIFE) + i64::from(cure_spell),
            poison_cures: t(BI_ACUREPOIS) + t(BI_ACCW) + t(BI_AHEAL) + t(BI_AEZHEAL) + t(BI_ALIFE) + i64::from(cure_spell),
            poisoned: t(BI_ISPOISONED) > 0, cut: t(BI_ISCUT) > 0, cure_spell,
            home_discount: i64::from(st.cfg(BORG_TOWN_HOME_DISCOUNT)).clamp(0, UNIT),
            space_weight: i64::from(st.cfg(BORG_TOWN_W_SPACE)).max(0),
            gold_weight: i64::from(st.cfg(BORG_TOWN_W_GOLD)).max(0) * UNIT,
            recall_reserve: i64::from(crate::params::value(crate::params::Param::town_recall_reserve)).max(0),
            made_way: Vec::new(), way_pair: None, speed_group: Vec::new(), speed_moves: Vec::new() }
    }

    pub fn total(&self, need: Need, amount: i64) -> i64 {
        if self.sustainable & (1 << index(need)) != 0 { return 0; }
        let w = self.weights.get(need);
        match need {
            Need::Poison if !self.poisoned || self.cure_spell => 0,
            Need::Poison => if amount > 0 { w * UNIT } else { 0 },
            // Recall buys avoided walking, not a mandatory pair of scrolls.
            // Its value tends to zero for a nearby destination, and rises
            // smoothly as returning on foot occupies more of the journey.
            // borg-reborn-rs (#557): the first `recall_reserve` scrolls are
            // worth the full weight each, at any depth: without one a shallow
            // Borg walks home, and the walk can fail (priest-1055640847).
            Need::Trip => crate::borg_town_capability::recall_value_scaled(
                coverage(w, amount, UNIT) * self.journey.walk / self.journey.turns.max(self.journey.walk),
            )
                .max(w * amount.min(self.recall_reserve * UNIT)),
            Need::Healing if self.cut && !self.cure_spell => {
                (coverage(w, amount, self.journey.demand(need)) * self.journey.exposure() / UNIT)
                    .max(if amount > 0 { w * UNIT } else { 0 })
            }
            Need::Food => coverage(w, amount, self.journey.demand(need)) * self.journey.demand(need) / UNIT,
            Need::Healing | Need::Escape => coverage(w, amount, self.journey.demand(need)) * self.journey.exposure() / UNIT,
            _ => coverage(w, amount, self.journey.demand(need)),
        }
    }

    pub fn add(&mut self, need: i8, units: i64) {
        if let Ok(n) = usize::try_from(need) {
            if let Some(x) = self.carried.get_mut(n) { *x += units; }
        }
    }

    pub fn gain(&self, need: Need, units: i64) -> i64 {
        let n = self.carried[index(need)];
        self.total(need, n + units) - self.total(need, n)
    }

    fn reserve(&self, need: Need, amount: i64) -> i64 {
        // Stored supplies retain an option for a later journey. Half the
        // priority discounts delay; this is a policy coefficient, not a
        // target quantity. Additional reserves have diminishing value.
        if need == Need::Poison { return 0; }
        let scale = if need == Need::Healing { self.journey.hp * UNIT } else { UNIT };
        coverage(self.weights.get(need), amount, scale) * self.home_discount / UNIT
    }

    fn reserve_gain(&self, need: Need, units: i64) -> i64 {
        let n = self.home[index(need)];
        self.reserve(need, n + units) - self.reserve(need, n)
    }

    pub fn power(&self, raw: i64) -> i64 {
        // borg-reborn-rs (#1503): gear weighs more with a large purse, from the
        // plan's own model row so a replay values it as the plan did.
        let rise = self.capability.as_ref().map_or(0, |m| m.gear_percent());
        coverage(self.weights.power.saturating_mul(100 + rise) / 100, raw.max(0), self.journey.demand(Need::Power))
    }

    fn change(&mut self, it: &KitItem, sign: i64) {
        if let Some(model) = &mut self.capability { model.change(it, sign); }
        if it.serves & (1 << index(Need::Healing)) != 0 { self.wound_cures += sign * i64::from(it.qty); }
        if it.serves & (1 << index(Need::Poison)) != 0 {
            self.poison_cures += sign * i64::from(it.qty);
            if it.need != index(Need::Poison) as i8 {
                self.carried[index(Need::Poison)] = (self.carried[index(Need::Poison)] + sign * i64::from(it.qty) * UNIT).max(0);
            }
        }
        if let Ok(n) = usize::try_from(it.need) {
            if let Some(v) = self.carried.get_mut(n) {
                *v = (*v + sign * it.reduction * i64::from(it.qty)).max(0);
            }
        }
    }

    fn keep(&self, it: &KitItem) -> i64 {
        if let Some(model) = &self.capability { return model.keep(it) + self.power(it.power); }
        let units = it.reduction * i64::from(it.qty);
        let v = usize::try_from(it.need).ok().and_then(|n| Need::ALL.get(n)).map_or(0, |&need| {
            let held = self.carried[index(need)];
            self.total(need, held) - self.total(need, (held - units).max(0))
        });
        v + self.power(it.power)
    }
}

/// Current model recognises the higher wound/poison potions too. Keep
/// the old helper unchanged so historical v4 records retain their semantics.
/// `readable`: whether the Borg can read a scroll now (`borg_item_use::can_read_now`,
/// passed in so this stays free of the engine).
pub fn urgent_needs(st: &BorgState, trip: &crate::borg_town_usefulness::Trip, readable: bool) -> Vec<Need> {
    let advanced_cure = [BI_AHEAL, BI_AEZHEAL, BI_ALIFE].iter().any(|&i| st.borg.tr(i) > 0);
    let mut out: Vec<Need> = crate::borg_town_usefulness::urgent_needs(st, trip).into_iter()
        .filter(|n| !advanced_cure || !matches!(n, Need::Healing | Need::Poison)).collect();
    if recall_urgent(st) { out.push(Need::Trip); }
    let hungry = st.borg.tr(BI_ISHUNGRY) != 0 || st.borg.tr(BI_ISWEAK) != 0;
    let edible = st.borg.tr(BI_FOOD_LO) + st.borg.tr(BI_FOOD_HI);
    if unreadable_hunger(hungry, edible, readable) && !out.contains(&Need::Food) {
        let rank = |n: Need| Need::ALL.iter().position(|&m| m == n);
        let at = out.iter().position(|&n| rank(n) > rank(Need::Food)).unwrap_or(out.len());
        out.insert(at, Need::Food);
    }
    out
}

/// borg-reborn-rs (#1564, review of 08f40938, P1): `BI_FOOD` counts the Remove
/// Hunger scrolls, but a scroll is not read in the dark, blind, confused or
/// amnesiac (`borg_item_use::can_read_with`), and the hunger spells fail alike.
/// Hungry or weak with nothing to eat (`edible`: the food `borg_trait` counts)
/// and unable to read, food is urgent, and only food that is eaten serves it
/// ([`urgent_food_served`]).
pub(crate) fn unreadable_hunger(hungry: bool, edible: i32, readable: bool) -> bool {
    hungry && edible < 1 && !readable
}

/// The urgent needs a Remove Hunger scroll serves while the Borg cannot read:
/// not food (#1564).
pub(crate) fn urgent_food_served(mut served: Vec<Need>, hunger_scroll: bool, readable: bool) -> Vec<Need> {
    if hunger_scroll && !readable { served.retain(|&n| n != Need::Food); }
    served
}

/// borg-reborn-rs (#859, owner: "Word of recall should have a high value"):
/// with `town_recall_urgent`, the first Word of Recall is urgent when the
/// next trip reaches the dive gate (`prepared_recall_depth`) and none is
/// carried: without it the Borg cannot dive, whatever else it buys.
pub(crate) fn recall_urgent(st: &BorgState) -> bool {
    let gate = urgent_recall_gate(param(Param::town_recall_urgent_depth), param(Param::prepared_recall_depth)); // borg-reborn-rs (#984)
    param(Param::town_recall_urgent) != 0
        && recall_gate_reached(Journey::of(st).depth, gate, st.borg.tr(BI_RECALL))
}

fn recall_gate_reached(trip_depth: i64, gate: i32, carried: i32) -> bool {
    gate > 0 && trip_depth >= i64::from(gate) && carried < 1
}

/// Opportunity cost of occupying pack room: the utility of finding an
/// unknown item spread across the room remaining. There is no fixed
/// pack reserve and encumbrance is still enforced by the solver.
pub(crate) fn burden(space_weight: i64, slots: i32, weight: i64, free_slots: i32, carry: i64) -> i64 {
    space_weight.max(0) * UNIT * i64::from(slots.max(0)) / (i64::from(free_slots.max(0)) + 1)
        + space_weight.max(0) * UNIT * weight.max(0) / carry.max(1)
}

/// borg-reborn-rs (#859, owner: "every time they leave they should leave
/// with some space for a few objects of a different kind"): the room a town
/// departure keeps free, as weight under the carry allowance and as pack
/// slots. Both zero (off) by default.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct Room {
    pub weight: i64,
    pub slots: i32,
}

pub(crate) fn departure_room() -> Room {
    Room {
        // borg-reborn-rs (#1577): with the carry cost there is no allowance to
        // keep room under (owner: "discarded").
        weight: if crate::borg_town_carry::enabled() { 0 } else { i64::from(param(Param::town_departure_free_weight)) },
        slots: param(Param::town_departure_free_slots),
    }
}

/// borg-reborn-rs (#1556): `town_overlap_make_way`, the rule that frees a pack
/// slot from a stack another carried stack already covers, for a short
/// fundamental supply: in town (`make_way`) and in the dungeon
/// (`borg_junk::borg_drop_hole`).
pub(crate) fn make_way_enabled() -> bool { param(Param::town_overlap_make_way) != 0 }

/// The storing settings `dispositions` reads, passed in so that tests can set
/// them (the registry gives tests its compiled defaults). A plan record
/// carries them from schema 13 (#957), so a replay stores as the visit did.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct Storing {
    /// #711: `town_store_only_overweight`.
    pub(crate) only_overweight: bool,
    /// #859: the departure room.
    pub(crate) room: Room,
    /// #859: `town_store_keep_min`.
    pub(crate) keep_min: i32,
    /// #557: `town_recall_reserve`, and the gold floor that makes it count
    /// (`buy_recall_from_gold`): together they set the Recall room the
    /// storing target adds (review of #962).
    pub(crate) recall_reserve: i32,
    pub(crate) recall_floor: i32,
    pub(crate) home_stack_limit: i32,
    /// #1435: `town_home_slot_groups`. Recorded in bit 1 of the
    /// `only_overweight` slot of a plan record's `storing` row.
    pub(crate) slot_groups: bool,
    /// #1556: `town_overlap_make_way`. Recorded in bit 2 of the
    /// `only_overweight` slot of a plan record's `storing` row.
    pub(crate) make_way: bool,
    /// #1654: `town_home_keep_unpaid`. Recorded in bit 3 of the
    /// `only_overweight` slot of a plan record's `storing` row.
    pub(crate) keep_unpaid: bool,
}

impl Storing {
    /// The process's settings: what a live solve uses.
    pub(crate) fn settings() -> Self {
        Storing {
            only_overweight: param(Param::town_store_only_overweight) != 0,
            room: departure_room(),
            keep_min: param(Param::town_store_keep_min),
            recall_reserve: param(Param::town_recall_reserve),
            recall_floor: crate::borg_store_buy::recall_purchase_floor(),
            home_stack_limit: param(Param::town_home_stack_limit),
            slot_groups: crate::borg_town_home_budget::enabled(),
            make_way: make_way_enabled(),
            keep_unpaid: param(Param::town_home_keep_unpaid) != 0,
        }
    }

    /// As a plan record writes them: `[free weight, free slots, keep_min,
    /// only_overweight, recall_reserve, recall_floor, home_stack_limit]`.
    pub(crate) fn to_array(self) -> [i64; 7] {
        [self.room.weight, i64::from(self.room.slots), i64::from(self.keep_min),
            i64::from(self.only_overweight) | i64::from(self.slot_groups) << 1 | i64::from(self.make_way) << 2
                | i64::from(self.keep_unpaid) << 3,
            i64::from(self.recall_reserve), i64::from(self.recall_floor), i64::from(self.home_stack_limit)]
    }

    pub(crate) fn from_array(a: [i64; 7]) -> Self {
        Storing {
            only_overweight: a[3] & 1 != 0,
            slot_groups: a[3] & 2 != 0,
            make_way: a[3] & 4 != 0,
            keep_unpaid: a[3] & 8 != 0,
            room: Room { weight: a[0], slots: a[1] as i32 },
            keep_min: a[2] as i32,
            recall_reserve: a[4] as i32,
            recall_floor: a[5] as i32,
            home_stack_limit: a[6] as i32,
        }
    }
}

/// Repeated copies of these known kinds are interchangeable at Home.
pub(crate) fn home_limited_kind(tval: u8) -> bool {
    use crate::headers::list_tvals_h::{TV_FLASK, TV_FOOD, TV_MUSHROOM, TV_POTION, TV_SCROLL};
    matches!(u32::from(tval), TV_FLASK | TV_FOOD | TV_MUSHROOM | TV_POTION | TV_SCROLL)
}

pub(crate) fn home_stack_limit() -> usize {
    param(Param::town_home_stack_limit) as usize
}

/// Work with physical copies and slots, rather than aggregate capability
/// estimates (which can include spells or substitute kinds).
fn home_stock(kit: &[KitItem]) -> (BTreeMap<u32, i32>, BTreeMap<u32, usize>) {
    let mut pack = BTreeMap::new();
    let mut home = BTreeMap::new();
    for item in kit.iter().filter(|item| item.home_limited && !item.unknown && !item.unknown_flavour) {
        match item.place {
            Place::Pack => *pack.entry(item.kind).or_default() += item.qty,
            Place::Home => *home.entry(item.kind).or_default() += 1,
        }
    }
    (pack, home)
}

fn usable_floor(u: &Utility, item: &KitItem, held: i32, minimum: i32) -> i32 {
    minimum.max(1).max(u.capability.as_ref().map_or(0, |model| model.home_stock_floor(item, held)))
}

/// #1318 (review of #1323): the reserved stack of a scarce dungeon book,
/// the one stack per kind `keep_last_book` protects. One copy is the Home
/// reserve; further copies in the same stack are surplus.
fn reserved_scarce_book(item: &KitItem) -> bool {
    item.home_role == Role::Scarce && item.keep_last_book
}

fn home_disposal_copies(input: &StepInput, u: &Utility, item: &KitItem) -> i32 {
    if input.urgent.iter().any(|purchase| {
        let candidate = &input.candidates[purchase.candidate];
        candidate.shop == 7 && candidate.slot == item.slot
    }) {
        return 0;
    }
    // Detect Invisible has independent pack protection. Only withdraw
    // surplus for disposal if every copy can go through native overflow.
    if input.revision >= 19 && item.protect_disposal && !item.home_unwanted
        && !item.home_room.is_some_and(|[_, _, acquire]| acquire == 0)
    {
        return 0;
    }
    let full_pack = input.limits.pack_slots <= 0;
    if let Some([carry, merge, _]) = item.home_room {
        let copies = item.qty.min(if full_pack { carry.min(merge) } else { carry });
        if input.revision < 16 && copies < item.qty { return 0; }
        return copies;
    }
    let blocked = u.capability.as_ref().is_some_and(|model| model.available.iter()
        .any(|r| r[0] == 7 && r[1] == i64::from(item.slot) && r[2] == 0));
    if blocked || full_pack && !item.joins_pack { 0 } else { item.qty }
}

/// borg-reborn-rs (#1654): with `town_home_keep_unpaid` (`Storing::keep_unpaid`), a Home stack the
/// pack covers (a surplus over `town_home_stack_limit`, a replaceable
/// Renewable or Common stack) is withdrawn for disposal only when the sale
/// pays gold or the Home needs the slot: the withdrawal is the slot's only
/// return. Under `birth_no_selling` a sale pays 0 (store.c:store_will_buy
/// and the kit's `proceeds`), so with a free Home slot the disposal changed
/// neither the carried supply nor the wallet and threw the Home's copies
/// away (a level-37 Mage sold 160 Phase Door for 0 with two to eight Home
/// slots free). A part of a stack frees no slot. `freed` counts the slots
/// this solve's earlier disposals already free.
fn unpaid_home_disposal(on: bool, input: &StepInput, item: &KitItem, qty: i32, freed: &Freed) -> bool {
    on && item.proceeds * i64::from(qty) / i64::from(item.qty.max(1)) <= 0
        && (qty < item.qty || input.home_slots + freed.home_slots > 0)
}

fn change_home_stock(u: &mut Utility, item: &KitItem, sign: i64) {
    if let Some(model) = &mut u.capability { model.change_home(item, sign); }
    if let Some(need) = usize::try_from(item.need).ok().and_then(|n| u.home.get_mut(n)) {
        *need = (*need + sign * item.reduction * i64::from(item.qty)).max(0);
    }
}

/// Clear deliberately unwanted stock ahead of small duplicate stacks.
/// After the withdrawal, the carried stack is sold or dropped.
fn prune_home(input: &StepInput, u: &mut Utility, limit: usize, minimum: i32, keep_unpaid: bool,
    pack: &BTreeMap<u32, i32>, home: &mut BTreeMap<u32, usize>,
    dispositions: (&mut [Disposition], &mut Vec<i32>, &mut Freed),
) {
    let (out, copies, freed) = dispositions;
    let mut order: Vec<_> = input.kit.iter().enumerate()
        .filter(|(_, item)| item.place == Place::Home && !item.pinned && (item.home_unwanted || item.home_limited)).collect();
    order.sort_by_key(|(_, item)| (!item.home_unwanted, item.qty, item.slot));
    let mut partial_stacks = BTreeMap::<u32, usize>::new();
    for (i, item) in order {
        let count = home.get(&item.kind).copied().unwrap_or(0);
        let held = pack.get(&item.kind).copied().unwrap_or(0);
        let pending = partial_stacks.get(&item.kind).copied().unwrap_or(0);
        let surplus = limit > 0 && count > limit + pending && held >= usable_floor(u, item, held, minimum);
        if !(item.home_unwanted || surplus)
            || item.unknown || item.unknown_flavour
            // Kind-level purchase history cannot make an existing surplus
            // Home stack a purchase. The carried reserve is checked above.
            || (item.just_bought && (input.revision < 17 || !surplus))
            || (item.sell_shop < 0 && !(input.revision >= 15 && item.home_unwanted))
        { continue; }
        // A recent shop purchase shields the merged pack stack from
        // ordinary sale. Leave surplus at Home until it can be disposed of.
        if input.revision >= 18 && !item.home_unwanted
            && input.kit.iter().any(|carried| carried.place == Place::Pack
                && carried.kind == item.kind && carried.just_bought)
        { continue; }
        let qty = home_disposal_copies(input, u, item);
        if qty <= 0 { continue; }
        // #1654: a known unwanted kind is cleared as before; a surplus stack
        // the pack covers stays while the Home has room and the sale pays 0.
        if !item.home_unwanted && unpaid_home_disposal(keep_unpaid, input, item, qty, freed) { continue; }
        out[i] = if item.sell_shop >= 0 { Disposition::Sell } else { Disposition::Drop };
        let proceeds = item.proceeds * i64::from(qty) / i64::from(item.qty);
        if qty == item.qty {
            if let Some(stacks) = home.get_mut(&item.kind) { *stacks -= 1; }
            freed.home_slots += 1;
        } else {
            // This slot stays occupied, but is already the next surplus
            // to finish. Keep the larger stacks reserved by the policy.
            *partial_stacks.entry(item.kind).or_default() += 1;
            copies.resize(input.kit.len(), 0);
            copies[i] = qty;
        }
        change_home_stock(u, &KitItem { qty, ..*item }, -1);
        freed.gold += proceeds;
    }
}

/// borg-reborn-rs (#1241): clear one low-priority stack per solve. Native room describes this
/// withdrawal; the next solve will see the actual pack and Home again.
fn prune_low_priority_home(
    input: &StepInput, u: &mut Utility, keep_unpaid: bool, out: &mut [Disposition],
    copies: &mut Vec<i32>, freed: &mut Freed,
) {
    let mut stock: Vec<_> = input.kit.iter().enumerate().filter(|(i, item)| {
        item.place == Place::Home && out[*i] == Disposition::Keep && !item.pinned
            && (item.home_role == Role::Reject || item.home_role == Role::Renewable
                || item.home_role == Role::Overflow
                || input.revision < 23 && item.home_role == Role::Common
                || reserved_scarce_book(item) && item.qty > 1)
    }).collect();
    stock.sort_by_key(|(_, item)| (item.home_role != Role::Reject, item.home_role != Role::Overflow, item.qty, item.slot));
    for (i, item) in stock {
        let book_surplus = reserved_scarce_book(item) && item.qty > 1;
        if item.just_bought || item.protect_disposal || item.keep_last_book && !book_surplus || item.unknown_flavour
            || input.revision >= 23 && item.unknown && item.home_role != Role::Reject
        {
            continue;
        }
        let pack = input.kit.iter().filter(|p| p.place == Place::Pack && p.kind == item.kind);
        if pack.clone().any(|p| p.just_bought) {
            continue;
        }
        let held: i32 = pack.map(|p| p.qty).sum();
        // Keep explicit kit reserves even when a spell supplies the same effect.
        // A replaceable convenience alone does not justify a Home slot.
        let needed = if item.home_role == Role::Common
            || input.revision >= 22 && item.home_role == Role::Renewable
        {
            u.capability.as_ref().map_or(0, |m| {
                let one = KitItem { qty: 1, ..*item };
                let first_useful = item.home_role == Role::Common && held == 0 && m.take(&one) > 0;
                i32::from(first_useful).max(m.home_stock_floor(item, held) - held)
            })
        } else { 0 };
        let other_home: i32 = input.kit.iter().enumerate().filter(|(j, other)| {
            *j != i && other.place == Place::Home && other.kind == item.kind
                && out[*j] == Disposition::Keep
        }).map(|(_, other)| other.qty).sum();
        let surplus = if book_surplus { item.qty - 1 } else { item.qty - (needed - other_home).max(0) };
        // An unsellable common stack that would merge with a needed carried
        // stack is safer left in Home. Reject gear has no carried reserve.
        let mut qty = home_disposal_copies(input, u, item).min(surplus);
        if item.home_role.common() && item.sell_shop < 0 && held > 0 {
            qty = 0;
        }
        if qty <= 0 {
            continue;
        }
        // #1654: Reject and Overflow stock is cleared as before; a replaceable
        // stack (and a book's extra copies) stays while the sale pays 0 and
        // the Home has room.
        if !matches!(item.home_role, Role::Reject | Role::Overflow) && unpaid_home_disposal(keep_unpaid, input, item, qty, freed) {
            continue;
        }
        out[i] = if item.sell_shop >= 0 { Disposition::Sell } else { Disposition::Drop };
        copies.resize(input.kit.len(), 0);
        copies[i] = qty;
        freed.home_slots += i32::from(qty == item.qty);
        freed.gold += item.proceeds * i64::from(qty) / i64::from(item.qty);
        change_home_stock(u, &KitItem { qty, ..*item }, -1);
        break;
    }
}

/// #1435: the plan was made with the Home slot groups.
pub(crate) fn grouped(input: &StepInput) -> bool {
    input.storing.is_some_and(|storing| storing.slot_groups)
}

/// Aim for a third of Home slots in scarce supplies. This only affects
/// priorities when choosing what to store or replace, never slot capacity.
pub(crate) fn home_supply_balance(input: &StepInput, out: &[Disposition]) -> Option<(i32, i32)> {
    if input.revision < crate::borg_town_record::HOME_BALANCE_SCHEMA { return None; }
    // #1435: with the slot groups the supply share is a hard budget (the roles
    // outside it are Overflow), not a goal.
    if grouped(input) { return None; }
    let mut capacity = input.home_slots;
    let mut supplies = 0;
    for (i, item) in input.kit.iter().enumerate() {
        let disposition = out.get(i).copied().unwrap_or(Disposition::Keep);
        capacity += i32::from(item.place == Place::Home);
        let remains = match item.place {
            Place::Home => disposition == Disposition::Keep,
            Place::Pack => disposition == Disposition::Store,
        };
        supplies += i32::from(remains && item.home_role.reserve_supply());
    }
    Some((supplies, capacity / 3))
}

/// Prefer a lower-priority stack that can leave in one withdrawal. Within
/// scarce supplies, a more valuable reserve can replace a weaker one.
pub(crate) fn home_replacement(input: &StepInput, u: &Utility, out: &[Disposition], kind: u32, priority: u8, future: i64) -> Option<usize> {
    let balance = home_supply_balance(input, out);
    let incoming_supply = Role::supply_rank(priority);
    input.kit.iter().enumerate().filter_map(|(i, item)| {
        let rank = item.home_role.rank();
        // #1435: with the slot groups a stack inside its group's budget is
        // never traded for one of the other group (the ranking decided).
        if grouped(input) && crate::borg_town_home_budget::group_of(item.home_role).is_some() {
            return None;
        }
        if item.place != Place::Home || out[i] != Disposition::Keep || item.pinned
            || item.kind == kind || item.just_bought || item.keep_last_book || item.protect_disposal
            || item.unknown && item.home_role != Role::Reject
            || input.kit.iter().any(|pack| pack.place == Place::Pack && pack.kind == item.kind
                && (pack.just_bought || item.sell_shop < 0 || item.home_room.is_some_and(|[_, merge, _]| merge > 0)))
            || home_disposal_copies(input, u, item) != item.qty
        {
            return None;
        }
        let value = u.power(item.power) + u.capability.as_ref().map_or(0, |model| {
            model.take(item) - model.reserve(item, -1, u.home_discount)
        });
        let mut promotes_supply = false;
        if let Some((supplies, goal)) = balance {
            let gear = item.home_role.gear();
            if !incoming_supply && item.home_role.reserve_supply() && supplies <= goal
                || incoming_supply && gear && item.power > 0
                || priority == Role::Scarce.rank() && gear && supplies >= goal && future <= value
            {
                return None;
            }
            promotes_supply = incoming_supply && supplies < goal && gear && item.power <= 0;
        }
        let gear_gain = if balance.is_some() && item.home_role.gear() { item.power } else { 0 };
        (promotes_supply || rank < priority || rank == priority && rank == Role::Scarce.rank() && future > value)
            .then_some(((rank, value, gear_gain, item.qty, item.slot), i))
    }).min_by_key(|(score, _)| *score).map(|(_, i)| i)
}

/// When Home and the carried kit cover a kind, its nonurgent offers
/// have no claim on the shopping budget. Use the after-disposition kit.
pub(crate) fn saturated_home_kinds(input: &StepInput, u: &Utility, dispositions: &[Disposition], copies: &[i32]) -> BTreeSet<u32> {
    let Some(storing) = input.storing.filter(|storing| storing.home_stack_limit > 0) else {
        return BTreeSet::new();
    };
    let (mut pack, mut home) = home_stock(input.kit);
    for (i, (item, &action)) in input.kit.iter().zip(dispositions).enumerate() {
        if !item.home_limited || item.unknown || item.unknown_flavour { continue; }
        let qty = copies.get(i).copied().filter(|&qty| qty > 0).unwrap_or(item.qty);
        match (item.place, action) {
            (Place::Pack, Disposition::Sell | Disposition::Store | Disposition::Drop) => {
                *pack.entry(item.kind).or_default() -= qty;
            }
            (Place::Home, Disposition::Take) => {
                *pack.entry(item.kind).or_default() += qty;
                *home.entry(item.kind).or_default() -= usize::from(qty == item.qty);
            }
            (Place::Home, Disposition::Sell | Disposition::Drop) => *home.entry(item.kind).or_default() -= usize::from(qty == item.qty),
            _ => {}
        }
        if action == Disposition::Store { *home.entry(item.kind).or_default() += 1; }
    }
    input.kit.iter().filter(|item| item.home_limited && !item.unknown && !item.unknown_flavour)
        .filter_map(|item| {
            let held = pack.get(&item.kind).copied().unwrap_or(0);
            (home.get(&item.kind).copied().unwrap_or(0) >= storing.home_stack_limit as usize
                && held >= usable_floor(u, item, held, storing.keep_min)).then_some(item.kind)
        }).collect()
}

/// What storing frees before the purchases: the departure room, plus the
/// room the Word of Recall reserve still needs (#859: a Borg with 20,000 gold
/// at the allowance could not take a 0.5 lb scroll, and the dive gate waited
/// for it). The purchases then leave the departure room free, so the scroll
/// fits on top of it. Off when the departure room is.
fn storing_target(input: &StepInput, u: &Utility, room: Room) -> Room {
    if room == Room::default() { return room; }
    let (weight, slots) = u.capability.as_ref()
        .map_or((0, 0), |m| crate::borg_town_capability::recall_room(m, u.recall_reserve, &input.candidates));
    // borg-reborn-rs (#1239): keep Recall's slot reserve under schema 21.
    Room {
        weight: room.weight + if input.shop_overloaded { 0 } else { weight },
        slots: room.slots + slots,
    }
}

/// The order the pack is visited in: lowest keep value per weight first. With
/// `town_store_keep_min` (#859, owner: "prefer objects that they have an
/// abundance of, typically healing potions and phase doors, ideally we want
/// to have variety in the backpack"), stacks with copies past the minimum come
/// first, priced by one copy: on a diminishing curve the tenth Cure Light
/// Wounds is worth little, the only Detect Invisible a lot.
fn store_order(input: &StepInput, u: &Utility, out: &[Disposition], surplus: impl Fn(&KitItem) -> bool) -> Vec<usize> {
    let mut pack: Vec<usize> = (0..input.kit.len()).filter(|&i| input.kit[i].place == Place::Pack).collect();
    let priced = |k: &KitItem| if surplus(k) { KitItem { qty: 1, ..*k } } else { *k };
    let spare = |k: &KitItem| k.home_role.reserve() && !k.just_bought && u.keep(k) == 0;
    let below_supply_goal = home_supply_balance(input, out).is_some_and(|(supply, goal)| supply < goal);
    pack.sort_by(|&a, &b| {
        let (ka, kb) = (priced(&input.kit[a]), priced(&input.kit[b]));
        let wa = (i64::from(ka.weight) * i64::from(ka.qty)).max(1);
        let wb = (i64::from(kb.weight) * i64::from(kb.qty)).max(1);
        let priority = |it: &KitItem| {
            if input.revision < 23 { return (false, 0); }
            (below_supply_goal && it.home_role.reserve_supply(), it.home_role.rank())
        };
        priority(&kb).cmp(&priority(&ka))
            .then_with(|| spare(&kb).cmp(&spare(&ka)))
            .then_with(|| surplus(&input.kit[b]).cmp(&surplus(&input.kit[a])))
            .then((i128::from(u.keep(&ka)) * i128::from(wb)).cmp(&(i128::from(u.keep(&kb)) * i128::from(wa))))
            .then(input.kit[a].slot.cmp(&input.kit[b].slot))
    });
    pack
}

/// borg-reborn-rs (#859): a pack stack of flasks of oil.
fn is_flask(st: &BorgState, it: &KitItem) -> bool {
    use crate::headers::list_tvals_h::TV_FLASK;
    it.place == Place::Pack && st.items.items.get(usize::from(it.slot))
        .is_some_and(|i| i.iqty > 0 && u32::from(i.tval) == TV_FLASK)
}

/// borg-reborn-rs (#831): a pack stack of Scrolls of Detect Invisible whose
/// flavour is known (an unknown flavour is a scroll nobody has read yet).
fn keeps_detect_invisible(st: &BorgState, it: &KitItem) -> bool {
    use crate::headers::list_tvals_h::TV_SCROLL;
    it.place == Place::Pack && !it.unknown_flavour && st.items.items.get(usize::from(it.slot))
        .is_some_and(|i| i.iqty > 0 && u32::from(i.tval) == TV_SCROLL && i32::from(i.sval) == st.item_val.sv_scroll_detect_invis)
}

/// Compare carrying, storing and selling on marginal utility, updating
/// the shared supply after EVERY disposition. The Home is a free option
/// for later trips even when the pack is not overweight.
#[cfg_attr(not(test), expect(dead_code))]
pub fn dispositions(input: &StepInput, u: &mut Utility, st: &BorgState) -> (Vec<Disposition>, Freed, Vec<i32>) {
    // #957: the record's settings when a replay has them; older records and
    // live solves read the process's.
    dispositions_by(input, u, st, input.storing.unwrap_or_else(Storing::settings))
}

/// borg-reborn-rs (#1556, review of 7c8caf28, P1): `dispositions`, with the
/// make-way rule only when `allow` (the step's second solve turns it off).
pub(crate) fn dispositions_allowing(input: &StepInput, u: &mut Utility, st: &BorgState, allow: bool) -> (Vec<Disposition>, Freed, Vec<i32>) {
    let storing = input.storing.unwrap_or_else(Storing::settings);
    dispositions_by(input, u, st, Storing { make_way: storing.make_way && allow, ..storing })
}

/// `dispositions` with `town_store_only_overweight` given (#711).
#[cfg(test)]
fn dispositions_with(input: &StepInput, u: &mut Utility, st: &BorgState, only_overweight: bool) -> (Vec<Disposition>, Freed, Vec<i32>) {
    dispositions_by(input, u, st, Storing { only_overweight, ..Storing::default() })
}

/// `dispositions` with the storing settings given.
/// The third value records explicit quantities for split and short-kit
/// moves. A zero or absent quantity denotes the whole stack.
fn dispositions_by(input: &StepInput, u: &mut Utility, st: &BorgState, storing: Storing) -> (Vec<Disposition>, Freed, Vec<i32>) {
    let Storing { only_overweight, room, keep_min, home_stack_limit, .. } = storing;
    let mut out = vec![Disposition::Keep; input.kit.len()];
    let mut freed = Freed::default();
    let mut copies: Vec<i32> = Vec::new();
    let carry = i64::from(st.borg.tr(BI_CARRY)).max(2) / 2;
    // borg-reborn-rs (#1577): with the carry cost there is no allowance. A
    // move is priced by the speed it costs or regains (`borg_town_carry`), and
    // the departure room keeps no weight (owner: discarded).
    let kit_load = carry_kit(input, st);
    let room = if kit_load.is_some() { Room { weight: 0, ..room } } else { room };
    let mut speed_pool: Vec<SpeedCandidate> = Vec::new();
    let limit = home_stack_limit.max(0) as usize;
    let ranked_home = input.revision >= 23;
    let (mut pack_counts, mut home_counts) = if limit > 0 { home_stock(input.kit) } else { Default::default() };
    // borg-reborn-rs (#1239): let the loadout pass make room at Home.
    if !input.departure && (limit > 0 || input.kit.iter().any(|item| item.home_unwanted)) {
        prune_home(input, u, limit, keep_min, storing.keep_unpaid, &pack_counts, &mut home_counts, (&mut out, &mut copies, &mut freed));
    }
    if input.revision >= 21 && !input.departure {
        prune_low_priority_home(input, u, storing.keep_unpaid, &mut out, &mut copies, &mut freed);
    }
    let mut home_free = input.home_slots + freed.home_slots;
    let target = storing_target(input, u, room);
    // A stack only frees a slot when all of it goes, so the surplus comes
    // first only when the pack is short of weight, not of slots.
    let surplus_first = keep_min > 0 && input.limits.pack_slots >= target.slots;
    let surplus = |k: &KitItem| surplus_first && k.qty > keep_min;
    // borg-reborn-rs (#859, re-review of #864): the minimum is a floor, not
    // only an order. While storing for weight, a stack that serves a need
    // (potions, scrolls, torches, food: `need` or `serves`) or a stack of
    // flasks of oil (owner: "check that flasks are taken"; oil serves no
    // `need`, its value is the capability model's) is kept whole once it is
    // down to `keep_min` copies: not stored, sold or dropped, so the live
    // path (one copy per solve, #507) stops there. An item that serves no
    // need (a lone armour piece) has no floor and can still go; short of
    // slots, whole stacks go.
    let floored = |k: &KitItem| surplus_first && k.qty <= keep_min && !k.unknown_flavour
        && (k.need >= 0 || k.serves != 0 || is_flask(st, k));
    for i in store_order(input, u, &out, surplus) {
        let whole = &input.kit[i];
        // Re-review of #1583 at d3a4a936 (P2): a row the visit cannot move stays.
        if whole.pinned { continue; }
        if whole.home_role == Role::Reject && !whole.just_bought
            || whole.home_unwanted && !whole.unknown && !whole.unknown_flavour
        {
            out[i] = if whole.sell_shop >= 0 { Disposition::Sell } else { Disposition::Drop };
            u.change(whole, -1);
            if let Some(held) = pack_counts.get_mut(&whole.kind) { *held -= whole.qty; }
            freed.pack_slots += 1;
            freed.weight += i64::from(whole.weight) * i64::from(whole.qty);
            if out[i] == Disposition::Sell { freed.gold += whole.proceeds; }
            continue;
        }
        // The copies past the minimum, when they go first. They travel with
        // the disposition (the third value returned), so the plan's action moves the
        // surplus and not the whole stack (#859, review F1). The live
        // executor still moves one copy and solves again (#507).
        let restore_keep = u.capability.as_ref().map_or(0, |model| model.restore_life_keep(whole));
        if restore_keep > 0 && restore_keep >= whole.qty { continue; }
        let held = pack_counts.get(&whole.kind).copied().unwrap_or(0);
        let capped = limit > 0 && whole.home_limited && !whole.unknown && !whole.unknown_flavour
            && home_counts.get(&whole.kind).copied().unwrap_or(0) >= limit;
        let capped_floor = if capped { (usable_floor(u, whole, held, keep_min) - (held - whole.qty)).max(0) } else { 0 };
        if capped && capped_floor >= whole.qty { continue; }
        // borg-reborn-rs (#1151, plan schema 20): a stack keeps the copies
        // every weighted reserve it serves still needs (the light reserve,
        // physical fuel counted; Phase Door, ranged, Restore Life, ...), and
        // the rest can go, stored, sold or dropped; before, a fuel stack was
        // skipped whole when all of it would undercut the light reserve.
        // Review of #1155: the floor is set before the move is priced, so a
        // six-scroll Phase Door reserve is neither stored nor sold down to
        // `town_store_keep_min`.
        let reserve = if input.revision >= 20 {
            u.capability.as_ref().map_or(0, |model| model.reserve_keep(whole))
        } else { 0 };
        // Rereview of #1417: the floor holds for any reserve stack, so a stack the
        // departure needs is not the first picked for weight or pack room.
        let gate_floor = whole.gate_reserve.map_or(0, |keep| keep.min(whole.qty));
        if reserve >= whole.qty || gate_floor >= whole.qty { continue; }
        // #1318 (review of #1323): from the reserved scarce book stack, one
        // copy goes to Home at a time; the rest stay carried.
        let book_floor = if reserved_scarce_book(whole) { whole.qty - 1 }
            else { i32::from(whole.keep_last_book && whole.qty > 1) };
        // #1417: a reserve kind keeps what the gates need and the Home does not still want.
        let gate_stash = whole.gate_reserve.is_some_and(|keep| keep < whole.qty);
        let floor = capped_floor.max(restore_keep).max(reserve).max(book_floor).max(gate_floor)
            .max(if surplus(whole) { keep_min } else { 0 });
        let qty = whole.qty - floor;
        let proceeds = if restore_keep > 0 || capped || reserve > 0 || book_floor > 0 {
            whole.proceeds * i64::from(qty) / i64::from(whole.qty)
        } else { whole.proceeds };
        let part = KitItem { qty, proceeds, ..*whole };
        let partial = floor > 0 && !whole.unknown_flavour;
        let it = if partial { &part } else { whole };
        if input.revision < 20 && u.capability.as_ref().is_some_and(|model| model.protects_fuel(whole)) {
            continue;
        }
        if floored(whole) { continue; }
        if it.unknown_flavour && !it.just_bought && (input.revision < 8 || it.sell_shop >= 0) {
            out[i] = if it.sell_shop >= 0 { Disposition::Sell } else { Disposition::Drop };
            u.change(it, -1);
            freed.pack_slots += 1;
            freed.weight += i64::from(it.weight) * i64::from(it.qty);
            if out[i] == Disposition::Sell { freed.gold += it.proceeds; }
            continue;
        }
        let loss = u.keep(it);
        let weight = i64::from(it.weight) * i64::from(it.qty);
        // #1577: with the carry cost, its slot alone; the speed its weight
        // costs is priced once, by the copies that regain it (`pays`).
        let cost = burden(u.space_weight, 1, if kit_load.is_some() { 0 } else { weight }, input.limits.pack_slots + freed.pack_slots, carry);
        // #1577: "over the allowance" becomes "its removal regains speed".
        let over = kit_load.map_or(input.limits.weight + freed.weight < 0, |k| k.reward(freed.weight, weight) > 0);
        let need = usize::try_from(it.need).ok().and_then(|n| Need::ALL.get(n)).copied();
        let future = u.capability.as_ref().map_or_else(
            || need.map_or(0, |n| u.reserve_gain(n, it.reduction * i64::from(it.qty))),
            |m| m.reserve(it, 1, u.home_discount)) + u.power(it.power) * u.home_discount / UNIT;
        // A worthless Home stack can pay for room even under no-selling.
        // Unknown durable items and this visit's purchases stay protected.
        let spare = if input.departure { None } else if ranked_home && it.home_role.rank() != 0 {
            (home_free <= 0 && it.home_role.reserve())
                .then(|| home_replacement(input, u, &out, it.kind, it.home_role.rank(), future)).flatten()
        } else { input.kit.iter().enumerate().find(|(j, k)| k.place == Place::Home
            && out[*j] == Disposition::Keep && !k.pinned && !k.home_role.reserve()
            && (!ranked_home || k.home_role.rank() == 0)
            && !u.capability.as_ref().is_some_and(|m| m.available.iter().any(|r| r[0] == 7 && r[1] == i64::from(k.slot) && r[2] == 0))
            && !(input.revision >= 9 && input.urgent.iter().any(|f| {
                let c = &input.candidates[f.candidate]; c.shop == 7 && c.slot == k.slot
            })) && !k.unknown && !k.just_bought && k.sell_shop >= 0
            && !k.keep_last_book && (input.revision < 19 || !k.protect_disposal)
            && u.power(k.power) == 0 && (if let Some(m) = &u.capability {
                m.take(k) == 0 && m.reserve(k, -1, u.home_discount) == 0
            } else { k.unknown_flavour ||
                usize::try_from(k.need).ok().and_then(|n| Need::ALL.get(n)).is_none_or(|&n| {
                    let units = k.reduction * i64::from(k.qty);
                    u.gain(n, units) == 0 && u.reserve(n, u.home[index(n)]) == u.reserve(n, (u.home[index(n)] - units).max(0))
                }) }) ).map(|(j, _)| j) };
        let home_cost = u.space_weight.max(0) * UNIT / (i64::from(home_free.max(0)) + 1);
        let loses_cure = (u.cut && it.serves & (1 << index(Need::Healing)) != 0 && u.wound_cures <= i64::from(it.qty))
            || (u.poisoned && it.serves & (1 << index(Need::Poison)) != 0 && u.poison_cures <= i64::from(it.qty));
        let urgent_loss = loses_cure || need.is_some_and(|n| {
            let left = u.carried[index(n)] - it.reduction * i64::from(it.qty);
            left <= 0 && match n {
                Need::Light => st.borg.tr(BI_LIGHT) < 1,
                Need::Food => st.borg.tr(BI_ISHUNGRY) != 0 || st.borg.tr(BI_ISWEAK) != 0,
                Need::Healing => u.cut && !u.cure_spell,
                Need::Poison => u.poisoned && !u.cure_spell,
                _ => false,
            }
        });
        // borg-reborn-rs (#831, owner: "selling detect invisible scrolls is
        // wrong in the first place, once identified"): a known Scroll of
        // Detect Invisible is carried, or stored while overweight, never
        // sold or dropped; the copy cap (`borg_town_max_non_missile_copies`)
        // still sends the copies past it away.
        // borg-reborn-rs (#1239): use the observed kit flag for departure. The replay's
        // compact list of types and quantities has no real slot or sval
        // data, which could otherwise protect an unrelated scroll.
        let potion_or_scroll_protected = if input.departure || capped {
            it.protect_disposal
        } else { keeps_detect_invisible(st, it) };
        // borg-reborn-rs (#1151, plan schema 20): an unknown pack item is
        // kept to learn its runes, but one known to be cursed that adds no
        // power is not worth carrying over the weight allowance (a CL17 Mage
        // at -12 speed carried a 25 lb cursed Lochaber Axe). It is stored if
        // it is worth that, else sold or dropped. An unknown item with no
        // known curse stays protected.
        let cursed_spare = input.revision >= 20 && it.cursed_spare && it.place == Place::Pack
            && u.power(it.power) == 0 && over;
        // borg-reborn-rs (#1239): departure may shed recently acquired surplus.
        // The same physical and modeled floors still protect the trip kit.
        let bought_surplus = input.departure && over
            && partial && whole.home_limited && (whole.need >= 0 || whole.serves != 0 || reserve > 0);
        let recent_purchase = it.just_bought && !bought_surplus;
        let protected = (it.unknown && !cursed_spare) || recent_purchase || urgent_loss || potion_or_scroll_protected
            || (whole.keep_last_book && !partial);
        // borg-reborn-rs (#651, plan schema 12): what this visit bought is
        // carried, not stored: a Cure Light Wounds bought to carry went to
        // the Home and was bought again (borg-cemetery#75).
        // borg-reborn-rs (#711, owner 2026-11-20: "only when it weighs too
        // much they should stash the object with less value at home, until
        // they are not overcarrying again"): with
        // `town_store_only_overweight`, a stack goes home only while the pack
        // is over its weight allowance. The pack is visited lowest keep value
        // per weight first, and `freed.weight` ends the storing once it is
        // under; a stack worth more kept for later than carried now stays.
        // borg-reborn-rs (#859): with `town_departure_free_weight` or
        // `town_departure_free_slots`, storing goes on until the departure
        // room (and the Recall reserve's) is free, not only to the allowance.
        let short_slots = target.slots > 0 && input.limits.pack_slots + freed.pack_slots < target.slots;
        let worth_more_at_home = !only_overweight && future - home_cost > loss - cost;
        // Different artifacts can share the same base kind (e.g. the
        // elemental daggers), but each artifact is already unique.
        let spare_is_unique = it.home_role.reserve() && (it.home_role == Role::Artifact
            || gate_stash
            || !input.kit.iter().enumerate().any(|(j, k)| {
                k.kind == it.kind && (k.place == Place::Home && out[j] == Disposition::Keep
                    || ranked_home && out[j] == Disposition::Store)
            }));
        // The copies join the stack Home already holds: no new slot.
        let merges_at_home = input.kit.iter().enumerate().any(|(j, k)| k.place == Place::Home
            && k.kind == it.kind && out[j] == Disposition::Keep);
        let stash_for_later = spare_is_unique && (loss <= cost || gate_stash)
            && (it.home_role.gear() || it.home_role == Role::LatePotion || gate_stash
                || future > (if ranked_home { 0 } else { home_cost }));
        let low_priority = if ranked_home { it.home_role == Role::Renewable } else { it.home_role.common() };
        let optional_stock = ranked_home && it.home_role == Role::Common;
        let useful_spare = !optional_stock || (future > home_cost && home_free > 0
            && !input.kit.iter().enumerate().any(|(j, k)| k.kind == it.kind
                && (k.place == Place::Home && out[j] == Disposition::Keep || out[j] == Disposition::Store)));
        // #1435: a stack outside the Home budget is carried (or sold), not stored.
        let outside_budget = it.home_role == Role::Overflow;
        let storable = !capped && !low_priority && useful_spare && !outside_budget && !(input.revision >= 12 && recent_purchase)
            && !urgent_loss && (input.revision < 6 || future > 0 || protected || loss > 0 || stash_for_later)
            && (home_free > 0 || spare.is_some() || gate_stash && merges_at_home);
        // borg-reborn-rs (#1577): the copies whose removal regains the most
        // speed over what they lose (kept for later at the Home when stored),
        // the reward counted once: (copies, reward, loss).
        let sheddable = !protected && (it.sell_shop >= 0 || it.fuel > 0 || !partial);
        // A stack no shop buys is dropped whole unless it is fuel (`execute_outside`).
        let whole_only = !storable && it.sell_shop < 0 && it.fuel <= 0;
        let pays = kit_load.filter(|_| storable || sheddable).and_then(|k| {
            k.best_cut(freed.weight, i64::from(it.weight), it.qty, |n| {
                if whole_only && n < it.qty { i64::MAX / 4 } else { speed_loss(u, it, n, storable, home_cost) }
            })
        });
        let overweight = short_slots || match kit_load {
            Some(_) => pays.is_some(),
            None => input.limits.weight + freed.weight < target.weight,
        };
        let store = storable
            && (stash_for_later || worth_more_at_home || overweight && (loss > 0 || future > 0 || protected));
        // borg-reborn-rs (#1151, plan schema 20): over the weight allowance
        // itself, with no room at Home, the copies past a stack's floor (the
        // light reserve, `town_store_keep_min`, the Restore Life reserve) are
        // excess: sold, or dropped when no shop buys them, the least
        // valuable per weight first until the pack is under its allowance.
        // The floor keeps every weighted reserve. A drop applies only to a
        // fuel stack, whose split the live executor carries out
        // (`execute_outside`); it drops other stacks whole.
        let excess = input.revision >= 20 && partial && (it.sell_shop >= 0 || it.fuel > 0)
            && kit_load.map_or(input.limits.weight + freed.weight < 0, |_| pays.is_some());
        let worthless = capped || loss <= cost && (future <= home_cost || low_priority || !useful_spare) && !it.home_role.reserve()
            && !(outside_budget && it.place == Place::Pack);
        let action = if store { Disposition::Store }
            else if !protected && (worthless || excess || bought_surplus) {
                if it.sell_shop >= 0 { Disposition::Sell } else { Disposition::Drop }
            } else { Disposition::Keep };
        // Second re-review of #1155: a drop whose split keeps a reserve is
        // planned only for a stack the live executor splits (a fuel stack,
        // Restore Life Levels, a kind at its Home limit: `execute_outside`).
        // It drops any other stack whole, so seven Phase Door with a reserve
        // of six and no buyer would all go: kept instead.
        let unsplittable = action == Disposition::Drop && partial && (reserve > 0 || book_floor > 0 || gate_floor > 0)
            && it.fuel <= 0 && restore_keep <= 0 && !capped && !input.departure;
        let action = if unsplittable { Disposition::Keep } else { action };
        // Review of #1583 (P1): a speed cut dropped from a stack the executor
        // cannot split (not fuel) would drop it whole: none, then.
        let split_drop = kit_load.is_some() && action == Disposition::Drop && it.fuel <= 0 && !worthless
            && pays.is_some_and(|(n, _, _)| n < whole.qty);
        let action = if split_drop { Disposition::Keep } else { action };
        out[i] = action;
        // Review of #1155: what goes only because the pack is over its
        // allowance is the copies that cover the deficit, not all past the
        // floor (one 2.2 lb torch for a 1 lb deficit, not thirty).
        let trimmed;
        // borg-reborn-rs (#1239): remove enough surplus to cover the deficit.
        let trim_to_deficit = bought_surplus && action != Disposition::Keep
            || excess && !worthless && matches!(action, Disposition::Sell | Disposition::Drop);
        // #1577: a move made for speed takes the copies that reach the band.
        let speed_cut = pays.filter(|_| action != Disposition::Keep && !worthless && !stash_for_later && !worth_more_at_home)
            .map(|(copies, _, _)| copies);
        if speed_cut.is_some() && !split_drop { u.speed_moves.push(i); }
        let (it, weight) = if let Some(n) = speed_cut.filter(|&n| n < it.qty) {
            trimmed = KitItem { qty: n, proceeds: whole.proceeds * i64::from(n) / i64::from(whole.qty), ..*it };
            (&trimmed, i64::from(it.weight) * i64::from(n))
        } else if trim_to_deficit && kit_load.is_none() {
            let deficit = -(input.limits.weight + freed.weight);
            let one = i64::from(it.weight.max(1));
            let need = i32::try_from(((deficit + one - 1) / one).max(1)).unwrap_or(i32::MAX);
            if need < it.qty {
                trimmed = KitItem { qty: need, proceeds: whole.proceeds * i64::from(need) / i64::from(whole.qty), ..*it };
                (&trimmed, one * i64::from(need))
            } else { (it, weight) }
        } else { (it, weight) };
        // #1577: a stack the speed pass may still shed with others.
        if action == Disposition::Keep && kit_load.is_some() && (storable && home_free > 0 || sheddable)
            && (storable && home_free > 0 || it.sell_shop >= 0 || it.fuel > 0 || it.qty == whole.qty)
        {
            speed_pool.push(SpeedCandidate { index: i, part: *it, storable: storable && home_free > 0,
                whole_qty: whole.qty, home_cost });
        }
        if action != Disposition::Keep {
            // #1577: a trimmed stack splits too.
            let partial = partial || it.qty < whole.qty;
            u.change(it, -1);
            if let Some(held) = pack_counts.get_mut(&it.kind) { *held -= it.qty; }
            freed.pack_slots += i32::from(!partial);
            freed.weight += weight;
            if partial {
                copies.resize(input.kit.len(), 0);
                copies[i] = it.qty;
            }
            if action == Disposition::Store {
                if home_free <= 0 {
                    if let Some(j) = spare {
                        out[j] = if input.kit[j].sell_shop >= 0 { Disposition::Sell } else { Disposition::Drop };
                        if input.revision >= 9 {
                            if let Some(m) = &mut u.capability { m.change_home(&input.kit[j], -1); }
                            if let Ok(n) = usize::try_from(input.kit[j].need) {
                                if let Some(v) = u.home.get_mut(n) { *v = (*v - input.kit[j].reduction * i64::from(input.kit[j].qty)).max(0); }
                            }
                        }
                        if limit > 0 && input.kit[j].home_limited {
                            if let Some(count) = home_counts.get_mut(&input.kit[j].kind) { *count -= 1; }
                        }
                        freed.home_slots += 1;
                        freed.gold += input.kit[j].proceeds;
                        home_free += 1;
                    }
                }
                home_free -= 1;
                freed.home_slots -= 1;
                if limit > 0 && it.home_limited { *home_counts.entry(it.kind).or_default() += 1; }
                change_home_stock(u, it, 1);
            } else if action == Disposition::Sell { freed.gold += it.proceeds; }
        }
    }
    // borg-reborn-rs (#1577): stacks no one of which regains a point alone,
    // shed together when they cross a band for more than they lose.
    if let Some(kit) = kit_load {
        speed_group(input, u, &kit, &speed_pool, &mut home_free, (&mut out, &mut copies, &mut freed), (&mut pack_counts, &mut home_counts, limit));
    }
    // borg-reborn-rs (#1556): a short fundamental supply that needs a slot the
    // pack no longer has takes it from a stack another carried stack covers.
    let way = if storing.make_way && !input.departure {
        make_way(input, u, room, limit, ranked_home, (&mut out, &mut freed, &mut home_free), (&mut pack_counts, &mut home_counts))
    } else { Vec::new() };
    u.made_way = way.clone();
    // Reprice each withdrawal against the kit after previous withdrawals;
    // several Home stacks must not all satisfy the same missing need.
    for (i, it) in input.kit.iter().enumerate().filter(|(_, it)| it.place == Place::Home) {
        if out[i] != Disposition::Keep || it.unknown_flavour || it.home_unwanted || it.pinned { continue; }
        let held = pack_counts.get(&it.kind).copied().unwrap_or(0);
        if limit > 0 && it.home_limited && home_counts.get(&it.kind).copied().unwrap_or(0) >= limit
            && held >= usable_floor(u, it, held, keep_min)
        { continue; }
        if input.revision >= 9 && u.capability.as_ref().is_some_and(|m|
            m.available.iter().any(|r| r[0] == 7 && r[1] == i64::from(it.slot) && r[2] == 0)) { continue; }
        // One urgent copy is already accounted for. Re-evaluate the remaining
        // stack after that native withdrawal, rather than taking it twice.
        if input.revision >= 9 && input.urgent.iter().any(|f| {
            let c = &input.candidates[f.candidate]; c.shop == 7 && c.slot == it.slot
        }) { continue; }
        let slots = input.limits.pack_slots + freed.pack_slots;
        // borg-reborn-rs (#1239): screen Home withdrawals for slots during shopping.
        let weight_room = if input.shop_overloaded || kit_load.is_some() { i64::MAX } else { input.limits.weight + freed.weight - room.weight };
        let short = if limit > 0 && it.home_limited { usable_floor(u, it, held, keep_min) - held } else { 0 };
        let withdrawal = it.home_room.filter(|_| short > 0)
            .map(|[carry, merge, acquire]| {
                let slot_room = if slots > room.slots { carry } else { merge.min(carry) };
                let by_weight = if it.weight > 0 { weight_room / i64::from(it.weight) } else { i64::from(it.qty) };
                let qty = i64::from(it.qty.min(short).min(slot_room).min(acquire)).min(by_weight);
                (qty as i32, merge)
            });
        let mut taken = *it;
        if let Some((qty, _)) = withdrawal {
            if qty <= 0 { continue; }
            taken.qty = qty;
        }
        // borg-reborn-rs (#1574, review of 48e12f72, P2, 2): a withdrawal takes no more
        // than the Home stack's carry, which the healing tier lowers to its allowance;
        // the split goes with the disposition, as a short-kit withdrawal's does.
        let carry_split = withdrawal.is_none() && it.home_room.is_some_and(|[carry, _, _]| carry > 0 && carry < it.qty);
        if carry_split { taken.qty = it.home_room.map_or(it.qty, |[carry, _, _]| carry); }
        let it = &taken;
        let weight = i64::from(it.weight) * i64::from(it.qty);
        let need = usize::try_from(it.need).ok().and_then(|n| Need::ALL.get(n)).copied();
        let units = it.reduction * i64::from(it.qty);
        let value = u.capability.as_ref().map_or_else(|| need.map_or(0, |n| u.gain(n, units)), |m| m.take(it)) + u.power(it.power);
        let future_loss = u.capability.as_ref().map_or_else(|| need.map_or(0, |n| {
            let h = u.home[index(n)];
            u.reserve(n, h) - u.reserve(n, (h - units).max(0))
        }), |m| -m.reserve(it, -1, u.home_discount)) + u.power(it.power) * u.home_discount / UNIT;
        let opening = i32::from(withdrawal.map_or(!it.joins_pack || input.revision < 9, |(qty, merge)| qty > merge));
        // #1577: with the carry cost, the speed its weight costs; review of
        // #1583 (P2): a gear row worn, with its speed and Strength change.
        let carried = kit_load.map_or(0, |k| if it.home_role.gear() { k.worn_added(freed.weight, weight, it.wear) }
            else { k.added(freed.weight, weight) });
        let cost = burden(u.space_weight, opening, if kit_load.is_some() { 0 } else { weight }, slots, carry) + carried;
        // borg-reborn-rs (#859): a withdrawal leaves the departure room free.
        let whole = it.qty == input.kit[i].qty;
        // Review of #1583 (P2): with the carry cost an upgrade is taken only
        // when wearing it is worth more than the speed the kit then costs.
        let wearable_upgrade = it.home_role.gear() && it.power > 0
            && (kit_load.is_none() || u.power(it.power) > carried);
        // #1556: the slot held for a short fundamental supply is not refilled
        // from the Home, unless by a stack of that supply.
        let way_source = !way.is_empty() && u.capability.as_ref()
            .is_some_and(|m| m.fundamental_copies(crate::borg_town_capability::HOME, i64::from(it.slot), &way, i64::from(it.qty)) > 0);
        let held = i32::from(!way.is_empty() && !way_source);
        // Review of 7c8caf28 (P1): the slot made or held for a short supply is that
        // supply's: a Home stack of it is taken when it adds anything there (its
        // gate worth included), the slot's burden being already paid.
        let way_take = way_source && value + u.capability.as_ref().map_or(0, |m|
            m.gate_bonus(crate::borg_town_capability::HOME, i64::from(it.slot), i64::from(it.qty))) > future_loss;
        if !input.departure && slots - room.slots - held >= opening && weight <= weight_room
            && (wearable_upgrade || value - cost > future_loss || way_take) {
            out[i] = Disposition::Take;
            if withdrawal.is_some() || carry_split {
                copies.resize(input.kit.len(), 0);
                copies[i] = it.qty;
            }
            if limit > 0 && it.home_limited { *pack_counts.entry(it.kind).or_default() += it.qty; }
            u.change(it, 1);
            change_home_stock(u, it, -1);
            if whole && limit > 0 && it.home_limited {
                if let Some(count) = home_counts.get_mut(&it.kind) { *count -= 1; }
            }
            freed.pack_slots -= opening;
            freed.home_slots += i32::from(whole);
            freed.weight -= weight;
        } else if !input.departure && whole && value == 0 && future_loss == 0 && !it.home_role.reserve() && !it.unknown && (input.revision < 6 || !it.just_bought)
            && !it.keep_last_book && (input.revision < 19 || !it.protect_disposal) && it.proceeds > 0 && it.sell_shop >= 0 {
            out[i] = Disposition::Sell;
            if input.revision >= 9 {
                if let Some(m) = &mut u.capability { m.change_home(it, -1); }
                if let Some(n) = need { u.home[index(n)] = (u.home[index(n)] - units).max(0); }
            }
            freed.home_slots += 1;
            freed.gold += it.proceeds;
        }
    }
    (out, freed, copies)
}

/// borg-reborn-rs (#1577): the kit the dispositions price against, with the
/// carry cost on: the recorded weight (equipment and pack) plus the urgent
/// purchases, and the weight limit.
pub(crate) fn carry_kit(input: &StepInput, st: &BorgState) -> Option<crate::borg_town_carry::Kit> {
    input.carry.map(|carry| crate::borg_town_carry::Kit {
        carry,
        weight: i64::from(st.borg.tr(BI_WEIGHT)) + urgent_weight(input),
        limit: i64::from(st.borg.tr(BI_CARRY)),
    })
}

/// The weight of the urgent purchases (one copy each), bought before the plan.
pub(crate) fn urgent_weight(input: &StepInput) -> i64 {
    input.urgent.iter().filter_map(|p| input.candidates.get(p.candidate)).map(|c| i64::from(c.weight)).sum()
}

/// What a kit stack carried now is worth, kept for later at the Home.
fn home_worth(u: &Utility, it: &KitItem) -> i64 {
    let need = usize::try_from(it.need).ok().and_then(|n| Need::ALL.get(n)).copied();
    u.capability.as_ref().map_or_else(
        || need.map_or(0, |n| u.reserve_gain(n, it.reduction * i64::from(it.qty))),
        |m| m.reserve(it, 1, u.home_discount)) + u.power(it.power) * u.home_discount / UNIT
}

/// borg-reborn-rs (#1577): what removing `copies` of a pack stack loses: its
/// keep value, less what the copies are still worth at the Home when stored
/// there (over the Home slot's own cost).
fn speed_loss(u: &Utility, it: &KitItem, copies: i32, stored: bool, home_cost: i64) -> i64 {
    let copies = copies.clamp(0, it.qty);
    if copies == 0 { return 0; }
    let part = KitItem { qty: copies, proceeds: it.proceeds * i64::from(copies) / i64::from(it.qty.max(1)), ..*it };
    let keep = u.keep(&part);
    let kept_for_later = if stored { (home_worth(u, &part) - home_cost).max(0) } else { 0 };
    (keep - kept_for_later).max(0)
}

/// borg-reborn-rs (#1577): a pack stack the dispositions kept that the speed
/// pass may still shed with others: the copies past its floors (`part`).
#[derive(Clone, Copy, Debug)]
struct SpeedCandidate {
    index: usize,
    part: KitItem,
    /// It may go to the Home (a free slot at the time).
    storable: bool,
    /// The whole stack's copies: a drop no shop takes, of a stack that is
    /// not fuel, goes whole (`execute_outside`), so it is legal only when
    /// `part` is the whole stack (review of #1583, P1).
    whole_qty: i32,
    home_cost: i64,
}

impl SpeedCandidate {
    /// Not stored, it is dropped whole (no shop buys it, not fuel).
    fn drops_whole(&self, store: bool) -> bool { !store && self.part.sell_shop < 0 && self.part.fuel <= 0 }
}

/// borg-reborn-rs (#1577, owner: "score groups of items together when
/// removing one alone would stay in the same speed band"): for each lower
/// band, the copies of the kept stacks that reach it for the least loss
/// (cheapest loss per pound first, then any copy the band does not need put
/// back), and the band whose reward most exceeds that loss. The reward is the
/// carry cost the band saves, counted once for the group. The copies go to
/// the Home while it has free slots and they are storable, else to a shop,
/// else they are dropped.
fn speed_group(input: &StepInput, u: &mut Utility, kit: &crate::borg_town_carry::Kit, pool: &[SpeedCandidate],
    home_free: &mut i32, (out, copies, freed): (&mut [Disposition], &mut Vec<i32>, &mut Freed),
    (pack_counts, home_counts, limit): (&mut BTreeMap<u32, i32>, &mut BTreeMap<u32, usize>, usize))
{
    use crate::borg_town_carry::{slowness, weight_to_band};
    if pool.is_empty() { return; }
    let now = kit.now(freed.weight);
    let lost = slowness(now, kit.limit);
    // At most as many stores as the Home has free slots.
    let stores = usize::try_from((*home_free).max(0)).unwrap_or(0);
    let loss = |c: &SpeedCandidate, n: i32, stored: bool| speed_loss(u, &c.part, n, stored, c.home_cost);
    let mut best: Option<(i64, Vec<(i32, bool)>)> = None;
    for band in (0..lost).rev() {
        let need = weight_to_band(now, kit.limit, band);
        let mut take = vec![(0i32, false); pool.len()];
        let mut removed = 0i64;
        let mut stored = 0usize;
        while removed < need {
            // The next step: one more copy, or the whole stack when it goes whole.
            let mut pick: Option<(usize, i32, bool, i64, i64)> = None;
            for (j, c) in pool.iter().enumerate() {
                let (n, s) = take[j];
                if n >= c.part.qty { continue; }
                let store = if n > 0 { s } else { c.storable && stored < stores };
                // Review of #1583 (P1): the legal quantity for the destination
                // chosen: a whole drop only of a whole stack, never past a floor.
                if c.drops_whole(store) && (n > 0 || c.part.qty < c.whole_qty) { continue; }
                let next = if c.drops_whole(store) { c.part.qty } else { n + 1 };
                let w = i64::from(c.part.weight.max(0)) * i64::from(next - n);
                if w <= 0 { continue; }
                let more = loss(c, next, store) - loss(c, n, store);
                let better = pick.is_none_or(|(_, _, _, l, pw)| i128::from(more) * i128::from(pw) < i128::from(l) * i128::from(w));
                if better { pick = Some((j, next, store, more, w)); }
            }
            let Some((j, next, store, _, w)) = pick else { break };
            if take[j].0 == 0 && store { stored += 1; }
            take[j] = (next, store);
            removed += w;
        }
        if removed < need { break; }
        // Put back what the band does not need, the dearest per pound first.
        for j in 0..pool.len() {
            let c = &pool[j];
            let w = i64::from(c.part.weight.max(0));
            while take[j].0 > 0 && w > 0 {
                let (n, s) = take[j];
                let back = if c.drops_whole(s) { n } else { 1 };
                if removed - w * i64::from(back) < need { break; }
                removed -= w * i64::from(back);
                take[j] = (n - back, s);
            }
        }
        let lost_value: i64 = pool.iter().zip(&take).map(|(c, &(n, s))| loss(c, n, s)).sum();
        let net = kit.reward(freed.weight, removed) - lost_value;
        if net > 0 && best.as_ref().is_none_or(|(b, _)| net > *b) {
            best = Some((net, take));
        }
    }
    let Some((_, take)) = best else { return };
    u.speed_group = pool.iter().zip(&take).filter(|(_, &(n, _))| n > 0).map(|(c, _)| c.index).collect();
    u.speed_moves.extend(u.speed_group.iter().copied());
    for (c, &(n, store)) in pool.iter().zip(&take) {
        if n <= 0 { continue; }
        let whole = &input.kit[c.index];
        let moved = KitItem { qty: n, proceeds: c.part.proceeds * i64::from(n) / i64::from(c.part.qty.max(1)), ..c.part };
        let action = if store { Disposition::Store } else if moved.sell_shop >= 0 { Disposition::Sell } else { Disposition::Drop };
        out[c.index] = action;
        u.change(&moved, -1);
        if let Some(held) = pack_counts.get_mut(&moved.kind) { *held -= n; }
        let split = n < whole.qty;
        freed.pack_slots += i32::from(!split);
        freed.weight += i64::from(moved.weight) * i64::from(n);
        if split {
            copies.resize(input.kit.len(), 0);
            copies[c.index] = n;
        }
        match action {
            Disposition::Store => {
                *home_free -= 1;
                freed.home_slots -= 1;
                if limit > 0 && moved.home_limited { *home_counts.entry(moved.kind).or_default() += 1; }
                change_home_stock(u, &moved, 1);
            }
            Disposition::Sell => freed.gold += moved.proceeds,
            _ => {}
        }
    }
}

/// borg-reborn-rs (#1556): where the supply a pack stack gives way for comes from.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum WaySource {
    /// A shop ware, by its candidate index.
    Shop(usize),
    /// A Home stack, by its kit index.
    Home(usize),
    /// An urgent purchase the pack had no room or weight for, by its candidate
    /// index (re-review of 6870cb44, P2): the live selector buys it first.
    Urgent(usize),
}

/// borg-reborn-rs (#1556, re-review of 6870cb44, P1): the one exchange a plan made:
/// the stack that gives way (a kit index), the supply it gives way for, and the net
/// gain of the exchange by the copies of that supply acquired (`net[k]`, k = 0..):
/// what the kit gains with those copies and without the stack, less what it would
/// have had keeping the stack (the copies that fitted anyway), less the gold. The
/// step keeps the plan only if it acquires that supply and `net` at the copies
/// acquired is above 0; the live adapter keeps both moves or neither.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct WayPair {
    pub(crate) disposal: usize,
    pub(crate) source: WaySource,
    pub(crate) net: Vec<i64>,
}

/// borg-reborn-rs (#1556, owner: "keep the stack that covers the shared need
/// best and free the other slot for the missing supply"; "weight is an where you
/// also choose to make room"): the make-way rule.
///
/// When a fundamental requirement row is short (`Model::short_fundamentals`: the
/// prepared Cure Critical Wounds row, the Recall and light reserves, food, and the
/// consumables the planned trip's depth gate lacks, the gate rows) and a source of
/// it does not fit the pack, for want of a slot or of weight, one kept pack stack
/// may give way. A source is a shop ware (not the Black Market), a Home stack, or
/// an urgent purchase the room did not allow (its slot and weight already taken
/// from the limits, its supply already counted: it is judged on the model without
/// that credit). The stack: one whose every capability another kept pack stack that
/// can act now also supplies (`Model::covers`), that supplies none of the short
/// rows and no reserve floor, and whose removal lets more of the source fit. The
/// exchange's net gain (`WayPair::net`) must be above 0: what the kit gains with
/// the copies that fit once the stack is gone (the gate's worth included,
/// `Model::gate_bonus`), less what it had with the copies that fitted anyway, less
/// the cash loss, less the stack's own loss (`Utility::keep`, power included). The
/// pair with the most net gain is chosen, so the stack that covers the shared need
/// best stays. It goes to the Home when the Home has room, else into a weaker Home
/// stack's place (`home_replacement`; with the pack full only a stack that leaves
/// the Home without a pack slot), else it is sold, or dropped when no shop buys it.
///
/// Returns the short rows while a slot is held for them (one made here, or one
/// still free for a source that needs it), so the Home withdrawals leave it for
/// their source; empty when nothing is held. The exchange is in `u.way_pair`.
fn make_way(input: &StepInput, u: &mut Utility, room: Room, limit: usize, ranked_home: bool,
    (out, freed, home_free): (&mut [Disposition], &mut Freed, &mut i32),
    (pack_counts, home_counts): (&mut BTreeMap<u32, i32>, &mut BTreeMap<u32, usize>)) -> Vec<usize> {
    use crate::borg_town_capability::{Model, HOME, PACK};
    let Some(model) = u.capability.as_ref() else { return Vec::new() };
    let gold = (input.limits.gold + freed.gold).max(0);
    let free = input.limits.pack_slots + freed.pack_slots - room.slots;
    let wroom = if input.shop_overloaded || input.carry.is_some() { i64::MAX / 4 } else { input.limits.weight + freed.weight - room.weight };
    // The model without the urgent purchases' credit, for an urgent source.
    let mut uncredited = model.clone();
    if input.revision >= 9 {
        for p in &input.urgent {
            let c = &input.candidates[p.candidate];
            for (id, n) in uncredited.units(i64::from(c.shop), i64::from(c.slot), 1) {
                uncredited.curves[id][3] = (uncredited.curves[id][3] - n).max(0);
            }
        }
    }
    let short = model.short_fundamentals();
    let urgent_short = uncredited.short_fundamentals();
    if short.is_empty() && urgent_short.is_empty() { return Vec::new(); }
    // A source: (where, scope, slot, most copies, price a copy, weight a copy, needs a slot).
    struct Src { from: WaySource, scope: i64, slot: i64, most: i64, price: i64, weight: i64, slots: bool }
    let mut sources: Vec<Src> = Vec::new();
    for (ci, c) in input.candidates.iter().enumerate() {
        // Re-review of 75fc7129 (P1): the copies offered before the live weight cap.
        let qty = c.qty.max(model.offer(c.shop, c.slot));
        if c.shop >= 7 || c.is_black_market() || qty <= 0 || ammo_tval(c.tval) { continue; }
        let afford = if c.price > 0 { gold / i64::from(c.price) } else { i64::from(qty) };
        let most = model.fundamental_copies(i64::from(c.shop), i64::from(c.slot), &short, i64::from(qty).min(afford));
        if most > 0 {
            sources.push(Src { from: WaySource::Shop(ci), scope: i64::from(c.shop), slot: i64::from(c.slot), most,
                price: i64::from(c.price), weight: i64::from(c.weight), slots: c.slots_cost > 0 });
        }
    }
    for (j, k) in input.kit.iter().enumerate() {
        if k.place != Place::Home || out[j] != Disposition::Keep || k.unknown_flavour || k.home_unwanted || k.pinned { continue; }
        let most = model.fundamental_copies(HOME, i64::from(k.slot), &short, i64::from(k.qty));
        if most > 0 {
            sources.push(Src { from: WaySource::Home(j), scope: HOME, slot: i64::from(k.slot), most, price: 0,
                weight: i64::from(k.weight), slots: !k.joins_pack });
        }
    }
    // An urgent purchase the room did not allow (its slot and weight are already
    // taken from the limits).
    let blocked = free < 0 || wroom < 0;
    // Re-review of 75fc7129 (P2): a free urgent Home stack (shop 7) as well as a
    // shop's; the live Home checks already cleared its offer.
    for p in input.urgent.iter().filter(|_| blocked) {
        let c = &input.candidates[p.candidate];
        if c.shop > 7 || uncredited.fundamental_copies(i64::from(c.shop), i64::from(c.slot), &urgent_short, 1) == 0 { continue; }
        sources.push(Src { from: WaySource::Urgent(p.candidate), scope: i64::from(c.shop), slot: i64::from(c.slot),
            most: 1, price: 0, weight: 0, slots: false });
    }
    if sources.is_empty() { return Vec::new(); }
    // The most copies of a source that fit with `slot` more free slots and `weight`
    // more weight room.
    let fit = |s: &Src, slot: i32, weight: i64| -> i64 {
        if let WaySource::Urgent(_) = s.from { return i64::from(free + slot >= 0 && wroom + weight >= 0); }
        if s.slots && free + slot < 1 { return 0; }
        let room = wroom + weight;
        if s.weight <= 0 { s.most } else { (room / s.weight).clamp(0, s.most) }
    };
    // A slot-needing source that fits now: the slot is held for it.
    let holds = sources.iter().any(|s| s.slots && !matches!(s.from, WaySource::Urgent(_)) && fit(s, 0, 0) > 0);
    let worth = |m: &Model, s: &Src, k: i64| -> i64 {
        if k <= 0 { return 0; }
        let value = match s.from {
            WaySource::Home(j) => m.take(&KitItem { qty: k as i32, ..input.kit[j] }),
            _ => m.gain(&m.units(s.scope, s.slot, k)),
        } + m.gate_bonus(s.scope, s.slot, k);
        let spent = s.price * k;
        value - u.gold_weight.saturating_mul(spent) / (gold - spent).max(0).saturating_add(1)
    };
    let kept = |j: usize, k: &KitItem| k.place == Place::Pack && out[j] == Disposition::Keep;
    let mut best: Option<(i64, usize, usize, Vec<i64>)> = None;
    for (i, b) in input.kit.iter().enumerate() {
        if !kept(i, b) || b.pinned || b.unknown || b.unknown_flavour || b.just_bought || b.keep_last_book || b.protect_disposal
            || b.gate_reserve.is_some() || b.home_role == Role::Artifact
            || model.reserve_keep(b) > 0 || model.restore_life_keep(b) > 0 { continue; }
        let caps = model.capabilities(PACK, i64::from(b.slot));
        if caps.is_empty() || caps.iter().any(|id| short.contains(id) || urgent_short.contains(id)) { continue; }
        let covered = caps.iter().all(|cap| input.kit.iter().enumerate().any(|(j, k)| j != i && kept(j, k)
            && model.covers((PACK, i64::from(k.slot)), (PACK, i64::from(b.slot)))
            && model.capabilities(PACK, i64::from(k.slot)).contains(cap)));
        if !covered { continue; }
        let loss = u.keep(b);
        let freed_weight = i64::from(b.weight) * i64::from(b.qty);
        for (si, s) in sources.iter().enumerate() {
            let (now, after) = (fit(s, 0, 0), fit(s, 1, freed_weight));
            if after <= now { continue; }
            let base = if let WaySource::Urgent(_) = s.from { &uncredited } else { model };
            let mut without = base.clone();
            without.change(b, -1);
            // Keeping the stack, the copies that fit anyway; giving way, up to `after`.
            let net: Vec<i64> = (0..=after).map(|k| worth(&without, s, k) - worth(base, s, k.min(now)) - loss).collect();
            let score = net[after as usize];
            if score > 0 && best.as_ref().is_none_or(|(b, ..)| score > *b) { best = Some((score, i, si, net)); }
        }
    }
    let Some((_, i, si, net)) = best else { return if holds { short } else { Vec::new() } };
    let source = sources[si].from;
    let held = if let WaySource::Urgent(_) = source { urgent_short } else { short };
    u.way_pair = Some(WayPair { disposal: i, source, net });
    let it = input.kit[i];
    let capped = limit > 0 && it.home_limited && home_counts.get(&it.kind).copied().unwrap_or(0) >= limit;
    let storable = it.home_role != Role::Reject && it.home_role != Role::Overflow && !it.home_unwanted && !capped;
    let future = u.capability.as_ref().map_or(0, |m| m.reserve(&it, 1, u.home_discount)) + u.power(it.power) * u.home_discount / UNIT;
    let spare = (storable && *home_free <= 0 && ranked_home)
        .then(|| home_replacement(input, u, out, it.kind, it.home_role.rank(), future)).flatten();
    let action = if storable && (*home_free > 0 || spare.is_some()) { Disposition::Store }
        else if it.sell_shop >= 0 { Disposition::Sell } else { Disposition::Drop };
    out[i] = action;
    u.change(&it, -1);
    if let Some(n) = pack_counts.get_mut(&it.kind) { *n -= it.qty; }
    freed.pack_slots += 1;
    freed.weight += i64::from(it.weight) * i64::from(it.qty);
    match action {
        Disposition::Store => {
            if let Some(j) = spare {
                let gone = input.kit[j];
                out[j] = if gone.sell_shop >= 0 { Disposition::Sell } else { Disposition::Drop };
                change_home_stock(u, &gone, -1);
                if limit > 0 && gone.home_limited {
                    if let Some(count) = home_counts.get_mut(&gone.kind) { *count -= 1; }
                }
                freed.home_slots += 1;
                freed.gold += gone.proceeds;
                *home_free += 1;
            }
            *home_free -= 1;
            freed.home_slots -= 1;
            if limit > 0 && it.home_limited { *home_counts.entry(it.kind).or_default() += 1; }
            change_home_stock(u, &it, 1);
        }
        Disposition::Sell => freed.gold += it.proceeds,
        _ => {}
    }
    held
}

fn ammo_tval(tval: u8) -> bool {
    use crate::headers::list_tvals_h::{TV_ARROW, TV_BOLT, TV_SHOT};
    matches!(u32::from(tval), TV_ARROW | TV_BOLT | TV_SHOT)
}

/// Merge substitute supplies into one group per NEED. Every option is
/// evaluated on aggregate coverage; buying CLW and CSW cannot both earn
/// the same full Healing weight. Keep all pure-kind options plus a
/// deterministic mixed path (best next marginal gain per gold). This is
/// an explicit feasible option set, not an exhaustive joint optimum.
pub fn shared_groups(groups: Vec<Group>, input: &StepInput, candidates: &[crate::borg_town_stock::Candidate], u: &Utility, limits: &Limits, st: &BorgState) -> Vec<Group> {
    let facts: BTreeMap<_, _> = input.facts.iter().map(|f| ((f.shop, f.slot), f)).collect();
    let mut by_need: BTreeMap<u8, Vec<Group>> = BTreeMap::new();
    let mut out = Vec::new();
    let input = StepInput { carry: None,
        departure: false,
        shop_overloaded: input.shop_overloaded,
        revision: input.revision, capability: input.capability, utility: input.utility, candidates: candidates.to_vec(), facts: input.facts, tryon: input.tryon, limits: input.limits,
        black_market_reserve: input.black_market_reserve, black_market_percentage: input.black_market_percentage, urgent: input.urgent.clone(), params: input.params, traits: input.traits, power: input.power, carried: input.carried, storing: input.storing,
        cure_spell: input.cure_spell, reads_now: input.reads_now, kit: input.kit, home_slots: input.home_slots };
    let input = &input;
    for group in groups {
        let need = group.options.iter().skip(1).flat_map(|o| &o.picks).next()
            .and_then(|&(i, _)| facts.get(&(input.candidates[i].shop, input.candidates[i].slot)))
            .filter(|f| f.need >= 0).map(|f| f.need as u8);
        if !matches!(group.key, GroupKey::Slot(_)) {
            if let Some(n) = need { by_need.entry(n).or_default().push(group); continue; }
        }
        out.push(group);
    }
    for (n, groups) in by_need {
        let mut options = vec![Choice::default()];
        for g in &groups {
            for oi in 1..g.options.len() {
                options.push(combine(std::slice::from_ref(g), &[oi], input, &facts, u, limits, st));
            }
        }
        let mut positions = vec![0; groups.len()];
        loop {
            let current = combine(&groups, &positions, input, &facts, u, limits, st);
            let mut best: Option<(usize, usize, Choice)> = None;
            for (gi, group) in groups.iter().enumerate() {
                let oi = positions[gi] + 1;
                if oi >= group.options.len() { continue; }
                positions[gi] = oi;
                let next = combine(&groups, &positions, input, &facts, u, limits, st);
                positions[gi] -= 1;
                let gain = next.value - current.value;
                let price = (next.cost - current.cost).max(1);
                let bm: i64 = next.picks.iter().filter(|&&(i, _)| input.candidates[i].is_black_market())
                    .map(|&(i, k)| i64::from(input.candidates[i].price) * i64::from(k)).sum();
                let market_budget = crate::borg_town_budget::black_market_budget(limits.gold, input.black_market_reserve, input.black_market_percentage, u.weights.caution);
                if ((u.weights.caution > 0 || input.black_market_reserve > 0 || input.black_market_percentage >= 0) && bm > market_budget) || gain <= 0 || next.cost > limits.gold || next.weight > limits.weight || next.slots > limits.pack_slots { continue; }
                if best.as_ref().is_none_or(|(_, _, b)| i128::from(gain) * i128::from((b.cost - current.cost).max(1))
                    > i128::from(b.value - current.value) * i128::from(price)) {
                    best = Some((gi, oi, next));
                }
            }
            let Some((gi, oi, choice)) = best else { break; };
            positions[gi] = oi;
            options.push(choice);
        }
        out.push(Group { key: GroupKey::Need(n), options });
    }
    out
}

fn combine(groups: &[Group], pos: &[usize], input: &StepInput, facts: &BTreeMap<(u8, u8), &WareFact>, u: &Utility, limits: &Limits, st: &BorgState) -> Choice {
    let picks: Vec<_> = groups.iter().zip(pos).flat_map(|(g, &o)| g.options[o].picks.clone()).collect();
    let mut units = [0; 8];
    let mut learned = BTreeSet::new();
    let mut classes = BTreeSet::new();
    let mut choice = Choice { picks, ..Choice::default() };
    for &(i, count) in &choice.picks {
        let c = &input.candidates[i];
        choice.cost += i64::from(count) * i64::from(c.price);
        choice.weight += i64::from(count) * i64::from(c.weight);
        if c.slots_cost > 0 { classes.insert(c.class); }
        if let Some(f) = facts.get(&(c.shop, c.slot)) {
            if let Ok(n) = usize::try_from(f.need) { units[n] += f.reduction * i64::from(count); }
            if f.serves & (1 << index(Need::Knowledge)) != 0 { learned.insert(f.kind); }
        }
    }
    choice.slots = classes.len() as i32;
    choice.value = Need::ALL.iter().enumerate().map(|(i, &n)| u.gain(n, units[i])).sum::<i64>()
        + learned.len() as i64 * u.weights.knowledge.max(0) * UNIT
        - burden(u.space_weight, choice.slots, if input.carry.is_some() { 0 } else { choice.weight }, limits.pack_slots, i64::from(st.borg.tr(BI_CARRY)).max(2) / 2);
    choice
}

pub fn purchase_value(u: &Utility, f: Option<&&WareFact>, copies: i32) -> i64 {
    f.and_then(|f| usize::try_from(f.need).ok().and_then(|i| Need::ALL.get(i)).map(|&n| u.gain(n, f.reduction * i64::from(copies)))).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::borg_headers::borg_h::BORG_TOWN_W_GOLD;
    use crate::borg_town_record::{PARAMS, StepInput};
    use crate::borg_town_solve::{solve_cash, Choice};

    fn state(depth: i32, level: i32, hp: i32) -> BorgState {
        let mut st = BorgState::default();
        st.core.cfg = crate::borg_init::BORG_SETTINGS.iter().map(|s| s.default_value).collect();
        st.borg.trait_ = vec![0; BI_MAX as usize];
        st.borg.trait_[BI_MAXDEPTH as usize] = depth;
        st.borg.trait_[BI_CLEVEL as usize] = level;
        st.borg.trait_[BI_MAXHP as usize] = hp;
        st.borg.trait_[BI_CARRY as usize] = 2000;
        st
    }

    #[test]
    fn destination_and_duration_express_ambition_independently() {
        let mut st = state(0, 1, 20);
        let initial = Journey::of(&st);
        assert_eq!(initial.depth, 1, "no invented five-level first dive");
        st.core.cfg[BORG_TOWN_TARGET_DEPTH as usize] = 2;
        st.core.cfg[BORG_TOWN_TRIP_TURNS as usize] = 4000;
        let explicit = Journey::of(&st);
        assert_eq!((explicit.depth, explicit.turns), (2, 4000));
        st.core.cfg[BORG_TOWN_TARGET_DEPTH as usize] = 30;
        assert_eq!(Journey::of(&st).turns, 4000);
    }

    #[test]
    fn longer_and_more_dangerous_trips_raise_supply_utility_without_quotas() {
        let mut st = state(0, 1, 20);
        let short = Utility::of(&st, &[], false);
        st.core.cfg[BORG_TOWN_TRIP_TURNS as usize] = 6000;
        let long = Utility::of(&st, &[], false);
        for n in [Need::Food, Need::Healing, Need::Escape] {
            let units = if n == Need::Healing { 20 * UNIT } else { UNIT };
            assert!(long.gain(n, units) > short.gain(n, units), "{n:?}");
        }
        st.core.cfg[BORG_TOWN_TARGET_DEPTH as usize] = 10;
        let danger = Utility::of(&st, &[], false);
        assert!(danger.gain(Need::Healing, 20 * UNIT) > long.gain(Need::Healing, 20 * UNIT));
        assert!(danger.gain(Need::Escape, UNIT) > long.gain(Need::Escape, UNIT));
        assert!(long.total(Need::Food, 20 * UNIT) > long.total(Need::Food, 10 * UNIT), "no hard ten-food cap");
    }

    #[test]
    fn marginal_value_decreases_and_healing_strength_tracks_hp() {
        let st = state(20, 20, 200);
        let u = Utility::of(&st, &[], false);
        for n in [Need::Food, Need::Healing, Need::Escape, Need::Trip] {
            let unit = if n == Need::Healing { 20 * UNIT } else { UNIT };
            let gains: Vec<_> = (0..10).map(|k| u.total(n, (k + 1) * unit) - u.total(n, k * unit)).collect();
            assert!(gains.windows(2).all(|x| x[1] <= x[0] + 1), "{n:?}: {gains:?}");
        }
        assert!(u.gain(Need::Healing, 60 * UNIT) > u.gain(Need::Healing, 20 * UNIT));
        let novice = Utility::of(&state(0, 1, 20), &[], false);
        assert!(novice.gain(Need::Healing, 20 * UNIT) > u.gain(Need::Healing, 20 * UNIT));
    }

    #[test]
    fn capability_sentinels_are_not_a_thousand_potions() {
        let mut st = state(10, 10, 100);
        st.borg.trait_[BI_ACLW as usize] = 1001;
        st.borg.trait_[BI_RECALL as usize] = 1000;
        let u = Utility::of(&st, &[], false);
        assert_eq!(u.carried[index(Need::Healing)], 20 * UNIT);
        assert_eq!(u.gain(Need::Trip, UNIT), 0, "usable recall spell substitutes for scrolls");
        assert!(u.gain(Need::Healing, 20 * UNIT) > 0, "a device/spell is not mana-free potion stock");
    }

    fn input<'a>(kit: &'a [KitItem]) -> StepInput<'a> {
        StepInput { carry: None, departure: false, shop_overloaded: false, storing: None, revision: 7, capability: None, utility: true, black_market_reserve: 0, black_market_percentage: -1, candidates: Vec::new(), facts: &[], tryon: &[],
            limits: Limits { gold: 300, pack_slots: 15, weight: 1000 }, urgent: Vec::new(),
            params: [0; PARAMS], traits: &[], power: 0, carried: &[], cure_spell: false, reads_now: false, kit, home_slots: 20 }
    }

    fn recall(place: Place) -> KitItem {
        KitItem { home_role: Default::default(), home_room: None, keep_last_book: false, gate_reserve: None, protect_disposal: false, home_unwanted: false, home_limited: false, joins_pack: false, place, slot: 0, kind: 42, qty: 1, weight: 5, need: index(Need::Trip) as i8,
            reduction: UNIT, serves: 0, power: 0, proceeds: 0, sell_shop: 4, unknown: false, unknown_flavour: false, just_bought: false, cursed_spare: false, fuel: 0, wear: [0, 0], pinned: false }
    }

    #[test]
    fn full_priest_home_releases_low_priority_stacks_and_keeps_a_slot_for_gear() {
        use crate::borg_town_record::{action, first_executable_action, step, PLAN_SCHEMA};
        let st = state(9, 20, 160);
        let idle = KitItem { home_role: Role::Gear, need: -1, reduction: 0,
            sell_shop: -1, ..recall(Place::Home) };
        let mut kit: Vec<_> = (0..24).map(|slot| KitItem {
            slot, kind: 100 + u32::from(slot), ..idle
        }).collect();
        kit[0] = KitItem { home_role: Role::Renewable, kind: 1, qty: 38, sell_shop: 4, ..kit[0] };
        kit[1] = KitItem { home_role: Role::Renewable, kind: 1, qty: 3, sell_shop: 4, ..kit[1] };
        kit[2] = KitItem { home_role: Role::Renewable, qty: 27, sell_shop: 4, ..kit[2] };
        kit[3] = KitItem { home_role: Role::Common, qty: 3, sell_shop: 4, ..kit[3] };
        kit[4] = KitItem { slot: 4, ..recall(Place::Home) };
        kit[5] = KitItem { home_role: Role::Device, weight: 20, ..kit[5] };
        kit[23] = KitItem { home_role: Role::Reject, sell_shop: -1, ..kit[23] };
        let spare = KitItem { place: Place::Pack, kind: 200, ..idle };
        kit.push(spare);
        let storing = Storing { only_overweight: true, home_stack_limit: 2, ..Storing::default() };

        let decide = |kit: &[KitItem], home_slots, pack_slots| {
            let mut inp = input(kit);
            inp.revision = PLAN_SCHEMA;
            inp.home_slots = home_slots;
            inp.limits.pack_slots = pack_slots;
            inp.storing = Some(storing);
            let mut out = step(&inp);
            let mut u = Utility::of(&st, kit, false);
            (out.dispositions, out.freed, out.copies) = dispositions_by(&inp, &mut u, &st, storing);
            let selected = first_executable_action(&[], &[], &out, &[], kit, home_slots, pack_slots, 1000);
            (out.dispositions, out.freed, selected)
        };
        let (actions, freed, chosen) = decide(&kit, 0, 7);
        assert_eq!(chosen.0, action::DROP_HOME);
        assert_eq!(chosen.1, [7, 23, 1, 0]);
        assert!(matches!(actions[4], Disposition::Keep | Disposition::Take), "Recall");
        assert_eq!(actions[5], Disposition::Keep, "charged device");
        assert_eq!(actions[6], Disposition::Keep, "alternate equipment");
        assert_eq!(actions[23], Disposition::Drop);
        assert_eq!(actions[24], Disposition::Store);
        assert_eq!(freed.home_slots, 0, "the spare takes the freed slot");
        let mut withdrawn = kit.remove(23);
        withdrawn.place = Place::Pack;
        withdrawn.slot = 1;
        kit.push(withdrawn);
        assert_eq!(decide(&kit, 1, 6).2.0, action::DROP);
        kit.pop();
        assert_eq!(decide(&kit, 1, 7).2.0, action::STORE);
        kit.pop();
        assert_eq!(decide(&kit, 1, 7).2.0, action::SELL_HOME);

        // A known curse takes precedence over unloading pack weight, even
        // before the inferior spare's remaining runes are identified.
        let bad_pack = [KitItem { unknown: true, ..withdrawn }];
        let mut inp = input(&bad_pack);
        inp.revision = PLAN_SCHEMA;
        inp.limits.weight = -300;
        let mut u = Utility::of(&st, &bad_pack, false);
        assert_eq!(dispositions_by(&inp, &mut u, &st, storing).0, [Disposition::Drop]);
    }

    #[test]
    fn an_upgrade_can_be_taken_from_a_full_home() {
        let st = state(9, 20, 160);
        let upgrade = KitItem { home_role: Role::Gear, power: 200000, need: -1,
            reduction: 0, ..recall(Place::Home) };
        let kit = [upgrade];
        let mut inp = input(&kit);
        inp.revision = crate::borg_town_record::PLAN_SCHEMA;
        inp.home_slots = 0;
        let mut u = Utility::of(&st, &kit, false);
        let (out, freed, _) = dispositions_by(&inp, &mut u, &st, Storing::default());
        assert_eq!(out, [Disposition::Take]);
        assert_eq!(freed.home_slots, 1);
    }

    #[test]
    fn renewable_home_stock_respects_the_explicit_reserve() {
        use crate::borg_town_capability::{Model, HOME};
        let st = state(9, 20, 160);
        let kit = [KitItem { home_role: Role::Renewable, qty: 3, need: -1, reduction: 0,
            home_room: Some([3, 0, 3]), ..recall(Place::Home) }];
        let mut inp = input(&kit);
        inp.revision = crate::borg_town_record::PLAN_SCHEMA;
        inp.limits.weight = 0;

        let solve = |inp: &StepInput, demand| {
            let mut u = Utility::of(&st, &kit, false);
            u.capability = Some(Model { available: Vec::new(), packing: None,
                curves: vec![[0, 100 * UNIT, demand, 0, 3 * UNIT]],
                supplies: vec![[HOME, 0, 0, UNIT]],
            });
            dispositions_by(inp, &mut u, &st, Storing::default())
        };

        let (out, freed, copies) = solve(&inp, -UNIT);
        assert_eq!(out, [Disposition::Sell]);
        assert_eq!(copies, [2]);
        assert_eq!(freed.home_slots, 0);

        let (_, freed, copies) = solve(&inp, UNIT);
        assert_eq!(copies, [3], "convenience value without a floor yields the slot");
        assert_eq!(freed.home_slots, 1);

        inp.revision = 21;
        let (_, _, copies) = solve(&inp, -UNIT);
        assert_eq!(copies, [3], "schema 21 keeps its original decisions");
    }

    #[test]
    fn home_cleanup_keeps_the_last_useful_common_copy_and_leaves_room_if_no_offer() {
        use crate::borg_town_capability::Model;
        use crate::borg_town_record::{action, first_executable_action, step, PLAN_SCHEMA};
        let st = state(9, 20, 160);
        let stock = KitItem { home_role: Role::Common, qty: 3, need: -1, reduction: 0,
            home_room: Some([3, 0, 3]), ..recall(Place::Home) };
        let model = Model { available: Vec::new(), packing: None,
            curves: vec![[0, 100 * UNIT, -UNIT, 0, 3 * UNIT]],
            supplies: vec![[crate::borg_town_capability::HOME, 0, 0, UNIT]],
        };
        let kit = [stock];
        let mut inp = input(&kit);
        inp.revision = 22;
        inp.capability = Some(&model);
        inp.limits.weight = 0;
        let mut u = Utility::of(&st, &kit, false);
        u.capability = Some(model.clone());
        let (out, freed, copies) = dispositions_by(&inp, &mut u, &st, Storing::default());
        assert_eq!(out, [Disposition::Sell]);
        assert_eq!(copies, [2]);
        assert_eq!(freed.home_slots, 0, "the last copy still occupies its slot");

        let no_stock: [KitItem; 0] = [];
        let mut inp = input(&no_stock);
        inp.revision = PLAN_SCHEMA;
        let out = step(&inp);
        assert_eq!(first_executable_action(&[], &[], &out, &[], &[], 2, 7, 100).0, action::LEAVE);
    }

    #[test]
    fn a_full_home_makes_room_for_light_gear_before_parting_with_scarce_supplies() {
        use crate::borg_town_record::{action, first_executable_action, step, PLAN_SCHEMA};
        let st = state(10, 20, 160);
        let stock = KitItem { need: -1, reduction: 0, ..recall(Place::Home) };
        let device = KitItem { home_role: Role::Device, kind: 1, slot: 0, ..stock };
        let intermittent = KitItem { home_role: Role::Common, kind: 2, slot: 1, qty: 7, ..stock };
        let heavy = KitItem { home_role: Role::Gear, kind: 3, slot: 2, weight: 150, ..stock };
        let light = KitItem { home_role: Role::LightGear, kind: 4, place: Place::Pack, weight: 20, ..stock };
        let kit = [device, intermittent, heavy, light];
        let mut inp = input(&kit);
        inp.revision = PLAN_SCHEMA;
        inp.home_slots = 0;
        inp.storing = Some(Storing { only_overweight: true, ..Storing::default() });
        let mut out = step(&inp);
        let mut u = Utility::of(&st, &kit, false);
        (out.dispositions, out.freed, out.copies) = dispositions(&inp, &mut u, &st);
        assert_eq!(out.dispositions, [Disposition::Keep, Disposition::Sell, Disposition::Keep, Disposition::Store]);
        let chosen = first_executable_action(&[], &[], &out, &[], &kit, 0, 15, 1000);
        assert_eq!((chosen.0, chosen.1), (action::SELL_HOME, [4, 1, 7, 0]));
    }

    #[test]
    fn full_home_trades_the_worst_spare_for_a_priority_potion() {
        use crate::borg_town_record::PLAN_SCHEMA;
        let st = state(10, 23, 160);
        let gear = KitItem { home_role: Role::SpareWeapon, need: -1, reduction: 0, ..recall(Place::Home) };
        let kit = [
            KitItem { kind: 1, slot: 0, power: -100, ..gear },
            KitItem { kind: 2, slot: 1, power: -200, ..gear },
            KitItem { kind: 3, slot: 2, home_role: Role::Artifact, protect_disposal: true, ..gear },
            KitItem { kind: 4, slot: 0, place: Place::Pack, home_role: Role::LatePotion, ..gear },
        ];
        let mut inp = input(&kit);
        inp.revision = PLAN_SCHEMA;
        inp.home_slots = 0;
        let mut u = Utility::of(&st, &kit, false);
        let (actions, _, _) = dispositions(&inp, &mut u, &st);
        assert_eq!(actions, [Disposition::Keep, Disposition::Sell, Disposition::Keep, Disposition::Store]);
    }

    #[test]
    fn the_supply_share_guides_replacement_without_limiting_storage() {
        use crate::borg_town_record::PLAN_SCHEMA;
        let st = state(10, 23, 160);
        let stock = KitItem { need: -1, reduction: 0, ..recall(Place::Home) };
        let gear = KitItem { home_role: Role::Gear, power: -10, ..stock };
        let mut kit: Vec<_> = (0..24).map(|slot| KitItem { kind: u32::from(slot), slot, ..gear }).collect();
        let out = vec![Disposition::Keep; kit.len()];
        for (stocked, expected) in [(7, Some(7)), (8, None), (9, None)] {
            for item in &mut kit[..stocked] { item.home_role = Role::Device; }
            let mut inp = input(&kit);
            inp.revision = PLAN_SCHEMA;
            inp.home_slots = 0;
            let u = Utility::of(&st, &kit, false);
            assert_eq!(home_supply_balance(&inp, &out), Some((stocked as i32, 8)));
            assert_eq!(home_replacement(&inp, &u, &out, 100, Role::Device.rank(), 0), expected);
            assert!(home_replacement(&inp, &u, &out, 100, Role::LatePotion.rank(), 1).is_some());
        }
    }

    /// #1317 (review of #1322): a resist swap stored at Home adds no power
    /// below the swap depth (`borg_trait_swap.rs`). At a full Home below the
    /// supply share, an incoming priority potion replaces expendable stock;
    /// the swap, protected by the ranked plan as `kit_of` marks it, stays.
    #[test]
    fn a_priority_potion_replaces_expendable_stock_not_a_zero_power_resist_swap() {
        use crate::borg_town_record::PLAN_SCHEMA;
        let st = state(10, 23, 160);
        let stock = KitItem { need: -1, reduction: 0, ..recall(Place::Home) };
        let swap = KitItem { home_role: Role::Gear, power: 0, protect_disposal: true, kind: 1, slot: 0, ..stock };
        let common = KitItem { home_role: Role::Common, kind: 2, slot: 1, qty: 3, sell_shop: 4, ..stock };
        let filler = KitItem { home_role: Role::Gear, power: -50, protect_disposal: true, ..stock };
        let mut kit = vec![swap, common];
        kit.extend((2..24).map(|slot| KitItem { kind: 1 + u32::from(slot), slot, ..filler }));
        let potion = KitItem { place: Place::Pack, home_role: Role::LatePotion, kind: 99, slot: 0, sell_shop: -1, ..stock };
        kit.push(potion);
        let mut inp = input(&kit);
        inp.revision = PLAN_SCHEMA;
        inp.home_slots = 0;
        let out = vec![Disposition::Keep; kit.len()];
        let u = Utility::of(&st, &kit, false);
        assert_eq!(home_supply_balance(&inp, &out), Some((0, 8)), "below the supply share");
        assert_eq!(home_replacement(&inp, &u, &out, potion.kind, Role::LatePotion.rank(), 1), Some(1),
            "the Common stack is the replacement, not the swap");
        let mut u = Utility::of(&st, &kit, false);
        let (actions, _, _) = dispositions(&inp, &mut u, &st);
        assert_eq!((actions[0], actions[1], actions[24]), (Disposition::Keep, Disposition::Sell, Disposition::Store),
            "{actions:?}");
        assert!(actions[2..24].iter().all(|&a| a == Disposition::Keep), "{actions:?}");

        // With no expendable stock left, the zero-power swap is promoted
        // unless the ranked plan protects it: the case this guards.
        kit[1] = KitItem { kind: 2, slot: 1, ..filler };
        for (protected, expected) in [(true, None), (false, Some(0))] {
            kit[0].protect_disposal = protected;
            let mut inp = input(&kit);
            inp.revision = PLAN_SCHEMA;
            inp.home_slots = 0;
            let u = Utility::of(&st, &kit, false);
            assert_eq!(home_replacement(&inp, &u, &out, potion.kind, Role::LatePotion.rank(), 1), expected,
                "protected {protected}");
        }
    }

    /// #1435: a full Home with the slot groups. A stack the budget put at
    /// Overflow is cleared at Home and never stored from the pack; a stack
    /// inside its group's budget is not traded for one of the other group.
    #[test]
    fn the_slot_groups_clear_overflow_and_keep_every_admitted_stack() {
        use crate::borg_town_record::PLAN_SCHEMA;
        let st = state(10, 23, 160);
        let stock = KitItem { need: -1, reduction: 0, sell_shop: 4, ..recall(Place::Home) };
        let gear = KitItem { home_role: Role::Gear, power: 0, ..stock };
        let mut kit: Vec<_> = (0..24).map(|slot| KitItem { kind: 10 + u32::from(slot), slot, ..gear }).collect();
        // The 24 Home slots: 16 gear, 7 supplies and one stack outside the budget.
        for item in &mut kit[16..23] { item.home_role = Role::Scarce; }
        kit[23].home_role = Role::Overflow;
        let incoming = KitItem { place: Place::Pack, slot: 0, kind: 99, home_role: Role::Scarce, sell_shop: -1, ..stock };
        kit.push(incoming);
        let grouped = Storing { only_overweight: true, slot_groups: true, ..Storing::default() };
        let mut inp = input(&kit);
        inp.revision = PLAN_SCHEMA;
        inp.home_slots = 0;
        inp.storing = Some(grouped);
        let mut u = Utility::of(&st, &kit, false);
        let (actions, _, _) = dispositions(&inp, &mut u, &st);
        assert_eq!(actions[23], Disposition::Sell, "the Overflow stack is cleared: {actions:?}");
        assert!(actions[..23].iter().all(|&a| a == Disposition::Keep), "{actions:?}");
        // With every Home stack inside, a full Home takes no trade of gear for a supply.
        kit[23].home_role = Role::Gear;
        let inp = StepInput { carry: None, storing: Some(grouped), revision: PLAN_SCHEMA, home_slots: 0, ..input(&kit) };
        let out = vec![Disposition::Keep; kit.len()];
        let u = Utility::of(&st, &kit, false);
        assert_eq!(home_supply_balance(&inp, &out), None, "the share is a budget, not a goal");
        assert_eq!(home_replacement(&inp, &u, &out, 99, Role::LatePotion.rank(), 1), None,
            "no admitted stack is replaced by the other group");
        // The same Home without the groups trades a zero-power gear piece for the potion.
        let single = StepInput { carry: None, storing: Some(Storing { slot_groups: false, ..grouped }), ..inp };
        assert!(home_replacement(&single, &u, &out, 99, Role::LatePotion.rank(), 1).is_some());
        // A carried Overflow stack is not stored.
        kit[23].home_role = Role::Reject;
        kit[24].home_role = Role::Overflow;
        kit[16].home_role = Role::Reject;
        let mut inp = input(&kit);
        inp.revision = PLAN_SCHEMA;
        inp.home_slots = 1;
        inp.storing = Some(Storing { only_overweight: false, slot_groups: true, ..Storing::default() });
        let mut u = Utility::of(&st, &kit, false);
        let (actions, _, _) = dispositions(&inp, &mut u, &st);
        assert_ne!(actions[24], Disposition::Store, "a stack outside the budget is not stored: {actions:?}");
    }

    /// #1417: a second deposit of a reserve kind. Home holds Teleportation and
    /// is full; the carried copies the pack does not need are stored into that
    /// stack. With the pack at its keep, or without the reserve, nothing moves.
    #[test]
    fn a_reserve_kind_below_its_target_is_stored_into_the_stack_home_holds() {
        use crate::borg_town_record::PLAN_SCHEMA;
        let st = state(10, 23, 160);
        let stock = KitItem { need: -1, reduction: 0, sell_shop: -1, ..recall(Place::Home) };
        let teleport = KitItem { home_role: Role::Scarce, kind: 7, qty: 2, slot: 0, ..stock };
        let filler = KitItem { home_role: Role::Gear, power: 50, protect_disposal: true, ..stock };
        let mut kit = vec![teleport];
        kit.extend((1..24).map(|slot| KitItem { kind: 100 + u32::from(slot), slot, ..filler }));
        let carried = KitItem { place: Place::Pack, slot: 0, qty: 3, ..teleport };
        kit.push(carried);
        let store = |kit: &[KitItem], only_overweight: bool| {
            let mut inp = input(kit);
            inp.revision = PLAN_SCHEMA;
            inp.home_slots = 0;
            inp.storing = Some(Storing { only_overweight, ..Storing::default() });
            let mut u = Utility::of(&st, kit, false);
            let (actions, _, copies) = dispositions(&inp, &mut u, &st);
            (actions[24], copies.get(24).copied().unwrap_or(0))
        };
        assert_eq!(store(&kit, false).0, Disposition::Keep, "today: one Home stack per kind");
        // Home wants every copy beyond the pack's keep of 1: two go.
        kit[24].gate_reserve = Some(1);
        assert_eq!(store(&kit, true), (Disposition::Store, 2), "stored although not overweight");
        // The pack keeps everything when Home is at the target.
        kit[24].gate_reserve = Some(3);
        assert_eq!(store(&kit, true).0, Disposition::Keep, "nothing more is wanted");
    }

    /// #1318: a spare dungeon book is Scarce. An incoming intermittent
    /// spare never replaces it; a scarce reserve may, as for other supplies.
    #[test]
    fn a_spare_dungeon_book_survives_an_incoming_common_item() {
        use crate::borg_town_record::PLAN_SCHEMA;
        let st = state(10, 23, 160);
        let stock = KitItem { need: -1, reduction: 0, ..recall(Place::Home) };
        let book = KitItem { home_role: Role::Scarce, kind: 1, slot: 0, ..stock };
        let gear = KitItem { home_role: Role::Gear, power: 50, protect_disposal: true, ..stock };
        let mut kit = vec![book];
        kit.extend((1..24).map(|slot| KitItem { kind: 1 + u32::from(slot), slot, ..gear }));
        let out = vec![Disposition::Keep; kit.len()];
        let mut inp = input(&kit);
        inp.revision = PLAN_SCHEMA;
        inp.home_slots = 0;
        let u = Utility::of(&st, &kit, false);
        assert_eq!(home_replacement(&inp, &u, &out, 100, Role::Common.rank(), 0), None);
        assert_eq!(home_replacement(&inp, &u, &out, 100, Role::Renewable.rank(), 0), None);
    }

    /// #1318 (review of #1323): from the reserved stack of a scarce dungeon
    /// book, one copy goes to Home; a Home stack of several keeps one.
    #[test]
    fn one_dungeon_book_copy_is_the_home_reserve() {
        use crate::borg_town_record::PLAN_SCHEMA;
        let st = state(10, 23, 160);
        let book = KitItem { home_role: Role::Scarce, keep_last_book: true, need: -1, reduction: 0,
            kind: 7, slot: 0, qty: 3, sell_shop: -1, power: 10, ..recall(Place::Pack) };
        let solve = |kit: &[KitItem], home_slots: i32| {
            let mut inp = input(kit);
            inp.revision = PLAN_SCHEMA;
            inp.home_slots = home_slots;
            // Over the weight allowance, the weight-driven storing applies.
            inp.limits.weight = -1000;
            let mut u = Utility::of(&st, kit, false);
            dispositions(&inp, &mut u, &st)
        };
        let (actions, _, copies) = solve(&[book], 5);
        assert_eq!(actions, [Disposition::Store], "the spare goes to Home");
        assert_eq!(copies, [1], "one copy, not the stack less one");

        let home = KitItem { place: Place::Home, home_room: Some([3, 3, 3]), ..book };
        let (actions, _, copies) = solve(&[home], 5);
        assert_eq!(actions, [Disposition::Drop], "copies beyond the reserve leave Home");
        assert_eq!(copies, [2]);
        let (actions, _, _) = solve(&[KitItem { qty: 1, ..home }], 5);
        assert_eq!(actions, [Disposition::Keep], "a single Home copy is the reserve");
    }

    /// #1318 (second review of #1323): with the same book in two Home stacks,
    /// the Scarce stack is the reserve, and the other stack and the copies
    /// above one leave over successive solves.
    #[test]
    fn two_home_stacks_of_one_dungeon_book_keep_one_copy() {
        use crate::borg_town_record::PLAN_SCHEMA;
        let st = state(10, 23, 160);
        let first = KitItem { home_role: Role::Scarce, keep_last_book: true, need: -1, reduction: 0,
            kind: 7, slot: 0, qty: 3, sell_shop: -1, place: Place::Home, home_room: Some([3, 3, 3]),
            ..recall(Place::Home) };
        let second = KitItem { home_role: Role::Renewable, slot: 1, qty: 1, home_room: Some([1, 1, 1]), ..first };
        let mut kit = [first, second];
        crate::borg_town_shadow::reserve_books(&mut kit);
        assert!(kit[0].keep_last_book && !kit[1].keep_last_book, "the Scarce stack is the reserve");
        let solve = |kit: &[KitItem]| {
            let mut inp = input(kit);
            inp.revision = PLAN_SCHEMA;
            inp.home_slots = 5;
            let mut u = Utility::of(&st, kit, false);
            dispositions(&inp, &mut u, &st)
        };
        let (actions, _, _) = solve(&kit);
        assert_eq!(actions, [Disposition::Keep, Disposition::Drop], "the second stack leaves first");
        let (actions, _, copies) = solve(&kit[..1]);
        assert_eq!((actions[0], copies[0]), (Disposition::Drop, 2), "then the copies above one");
    }

    #[test]
    fn the_last_empty_slot_goes_to_scarce_stock_ahead_of_a_normal_shop_spare() {
        use crate::borg_town_record::PLAN_SCHEMA;
        let st = state(10, 20, 160);
        let optional = KitItem { home_role: Role::Common, kind: 1, slot: 0, ..recall(Place::Pack) };
        let scarce = KitItem { home_role: Role::Scarce, kind: 2, slot: 1, ..optional };
        let kit = [optional, scarce];
        let mut inp = input(&kit);
        inp.revision = PLAN_SCHEMA;
        inp.limits.weight = -1000;
        inp.home_slots = 1;
        let mut u = Utility::of(&st, &kit, false);
        u.space_weight = 0;
        let (actions, _, _) = dispositions(&inp, &mut u, &st);
        assert_eq!(actions[1], Disposition::Store);
        assert_ne!(actions[0], Disposition::Store);

        for (role, stores) in [(Role::Common, true), (Role::Renewable, false)] {
            let stock = [KitItem { home_role: role, ..optional }];
            let mut inp = input(&stock);
            inp.revision = PLAN_SCHEMA;
            inp.limits.weight = -1000;
            inp.home_slots = 1;
            let mut u = Utility::of(&st, &stock, false);
            u.space_weight = 0;
            assert_eq!(dispositions(&inp, &mut u, &st).0[0] == Disposition::Store, stores);
        }
    }

    #[test]
    fn unknown_flavour_requires_a_buyer_and_is_never_dropped_for_learning() {
        let st = state(0, 1, 20);
        let unknown = KitItem { joins_pack: false, need: -1, reduction: 0, unknown: true,
            unknown_flavour: true, sell_shop: -1, ..recall(Place::Pack) };
        let kit = [unknown];
        let mut inp = input(&kit);
        inp.revision = 8;
        inp.home_slots = 0;
        let mut u = Utility::of(&st, inp.kit, false);
        assert_eq!(dispositions(&inp, &mut u, &st).0, [Disposition::Keep]);
        inp.home_slots = 20;
        let mut u = Utility::of(&st, inp.kit, false);
        assert_eq!(dispositions(&inp, &mut u, &st).0, [Disposition::Store]);
        // Historical records retain their original decision.
        inp.revision = 7;
        let mut u = Utility::of(&st, inp.kit, false);
        assert_eq!(dispositions(&inp, &mut u, &st).0, [Disposition::Drop]);
        let sale = [KitItem { joins_pack: false, sell_shop: 4, ..unknown }];
        let mut inp = input(&sale);
        inp.revision = 8;
        let mut u = Utility::of(&st, inp.kit, false);
        assert_eq!(dispositions(&inp, &mut u, &st).0, [Disposition::Sell]);
        // Stashing the item cannot be recorded as a learning sale.
        let home = [KitItem { joins_pack: false, place: Place::Home, ..unknown }];
        let mut inp = input(&home);
        inp.revision = 8;
        let mut u = Utility::of(&st, inp.kit, false);
        assert_eq!(dispositions(&inp, &mut u, &st).0, [Disposition::Keep]);
    }

    #[test]
    fn what_this_visit_bought_is_not_stored() {
        // #651: the shallow Recall below is stored; bought this visit, it
        // stays in the pack from plan schema 12 on.
        let mut st = state(0, 1, 20);
        st.borg.trait_[BI_RECALL as usize] = 1;
        let kit = [KitItem { just_bought: true, ..recall(Place::Pack) }];
        let mut inp = input(&kit);
        inp.revision = 12;
        let mut u = Utility::of(&st, &kit, false);
        assert_eq!(dispositions(&inp, &mut u, &st).0, [Disposition::Keep]);
        // Historical records keep their decision.
        inp.revision = 11;
        let mut u = Utility::of(&st, &kit, false);
        assert_eq!(dispositions(&inp, &mut u, &st).0, [Disposition::Store]);
        // Review of #654: the reported shape, a stack bought unaware (the
        // flavour learned on purchase) and still flagged unknown.
        let unaware = [KitItem { just_bought: true, need: -1, reduction: 0, unknown: true,
            unknown_flavour: true, sell_shop: -1, ..recall(Place::Pack) }];
        let mut inp = input(&unaware);
        inp.revision = 11;
        let mut u = Utility::of(&st, inp.kit, false);
        assert_eq!(dispositions(&inp, &mut u, &st).0, [Disposition::Store]);
        inp.revision = 12;
        let mut u = Utility::of(&st, inp.kit, false);
        assert_eq!(dispositions(&inp, &mut u, &st).0, [Disposition::Keep]);
    }

    /// #711 (owner): with `town_store_only_overweight`, nothing goes home
    /// while the pack is within its weight allowance; over it, the stacks
    /// with the least keep value per weight go home until it is under.
    #[test]
    fn only_an_overweight_pack_stores_the_least_valuable_first() {
        let mut st = state(0, 1, 20);
        st.borg.trait_[BI_RECALL as usize] = 1;
        // The shallow Recall goes home today even with room (the test below).
        let kit = [recall(Place::Pack)];
        let mut u = Utility::of(&st, &kit, false);
        assert_eq!(dispositions_with(&input(&kit), &mut u, &st, false).0, [Disposition::Store], "today");
        let mut u = Utility::of(&st, &kit, false);
        assert_eq!(dispositions_with(&input(&kit), &mut u, &st, true).0, [Disposition::Keep], "within the allowance");
        // Over the allowance by 3: one 5-weight stack is enough, the one
        // worth least per weight (the shallow Recall, worth nothing now).
        let food = KitItem { slot: 1, kind: 43, weight: 5, need: index(Need::Food) as i8, ..recall(Place::Pack) };
        let kit = [recall(Place::Pack), food];
        let mut inp = input(&kit);
        inp.limits.weight = -3;
        let mut u = Utility::of(&st, &kit, false);
        let (d, freed, _) = dispositions_with(&inp, &mut u, &st, true);
        assert_eq!(d.iter().filter(|&&x| x == Disposition::Store).count(), 1, "{d:?}");
        assert_eq!(d[0], Disposition::Store, "the least valuable goes: {d:?}");
        assert!(inp.limits.weight + freed.weight >= 0, "under the allowance after it");
        // Review of #714: the public entry point reads the switch the right
        // way round (at the value the registry gives this test process).
        let kit = [recall(Place::Pack)];
        let on = crate::params::value(crate::params::Param::town_store_only_overweight) != 0;
        let mut u = Utility::of(&st, &kit, false);
        let public = dispositions(&input(&kit), &mut u, &st).0;
        let mut u = Utility::of(&st, &kit, false);
        assert_eq!(public, dispositions_with(&input(&kit), &mut u, &st, on).0);
        let mut u = Utility::of(&st, &kit, false);
        assert_ne!(public, dispositions_with(&input(&kit), &mut u, &st, !on).0, "the switch changes this case");
    }

    #[test]
    fn shallow_recall_is_stored_even_with_room_and_deep_recall_is_taken() {
        let mut st = state(0, 1, 20);
        st.borg.trait_[BI_RECALL as usize] = 1;
        let kit = [recall(Place::Pack)];
        let mut u = Utility::of(&st, &kit, false);
        let (actions, freed, _) = dispositions(&input(&kit), &mut u, &st);
        assert_eq!(actions, [Disposition::Store]);
        assert_eq!((freed.gold, freed.home_slots), (0, -1), "no sale or purchase needed");
        assert_eq!(u.carried[index(Need::Trip)], 0);
        let mut st = state(29, 20, 200);
        st.core.cfg[BORG_TOWN_TARGET_DEPTH as usize] = 30;
        let kit = [recall(Place::Home)];
        let mut u = Utility::of(&st, &kit, false);
        let (actions, _, _) = dispositions(&input(&kit), &mut u, &st);
        assert_eq!(actions, [Disposition::Take]);
    }

    #[test]
    fn shallow_recall_loses_to_saving_gold_and_a_useful_wound_potion() {
        // The soft gold price at borg-rs's 25 (the compiled default is 0
        // since #493): saving gold still beats a shallow recall when priced.
        let mut st = state(0, 1, 20);
        st.core.cfg[BORG_TOWN_W_GOLD as usize] = 25;
        let u = Utility::of(&st, &[], false);
        let groups = [
            Group { key: GroupKey::Need(index(Need::Trip) as u8), options: vec![Choice::default(), Choice {
                cost: 150, value: u.gain(Need::Trip, UNIT), ..Choice::default() }] },
            Group { key: GroupKey::Need(index(Need::Healing) as u8), options: vec![Choice::default(), Choice {
                cost: 20, value: u.gain(Need::Healing, 20 * UNIT), ..Choice::default() }] },
        ];
        let s = solve_cash(&groups, &Limits { gold: 300, pack_slots: 15, weight: 1000 }, u.gold_weight);
        assert_eq!(s.chosen, [0, 1]);
        assert_eq!(s.cost, 20);
        assert!(s.optimal);
    }

    /// #557: with `town_recall_reserve` 1, the shallow Recall that loses to
    /// saving gold above is bought, and a carried one is kept in the pack.
    #[test]
    fn a_recall_reserve_buys_and_keeps_a_shallow_recall() {
        let mut st = state(0, 1, 20);
        st.core.cfg[BORG_TOWN_W_GOLD as usize] = 25;
        let mut u = Utility::of(&st, &[], false);
        u.recall_reserve = 1;
        assert_eq!(u.gain(Need::Trip, UNIT), 50 * UNIT, "the first scroll is worth the full weight");
        let groups = [
            Group { key: GroupKey::Need(index(Need::Trip) as u8), options: vec![Choice::default(), Choice {
                cost: 150, value: u.gain(Need::Trip, UNIT), ..Choice::default() }] },
            Group { key: GroupKey::Need(index(Need::Healing) as u8), options: vec![Choice::default(), Choice {
                cost: 20, value: u.gain(Need::Healing, 20 * UNIT), ..Choice::default() }] },
        ];
        let s = solve_cash(&groups, &Limits { gold: 300, pack_slots: 15, weight: 1000 }, u.gold_weight);
        assert_eq!(s.chosen, [1, 1], "the Recall is bought with the potion");

        st.borg.trait_[BI_RECALL as usize] = 1;
        let kit = [recall(Place::Pack)];
        let mut u = Utility::of(&st, &kit, false);
        u.recall_reserve = 1;
        let (actions, _, _) = dispositions(&input(&kit), &mut u, &st);
        assert_eq!(actions, [Disposition::Keep], "the reserve scroll stays in the pack");
    }

    #[test]
    fn urgent_only_cure_cannot_be_stored_or_sold() {
        let mut st = state(0, 1, 20);
        st.borg.trait_[BI_ISCUT as usize] = 1;
        st.borg.trait_[BI_ACLW as usize] = 1;
        let kit = [KitItem { joins_pack: false, need: index(Need::Healing) as i8, reduction: 20 * UNIT, ..recall(Place::Pack) }];
        let mut u = Utility::of(&st, &kit, false);
        let mut inp = input(&kit);
        inp.limits.weight = -100;
        assert_eq!(dispositions(&inp, &mut u, &st).0, [Disposition::Keep]);
    }

    #[test]
    fn zoo_rates_change_forecasts_and_choices() {
        let mut st = state(0, 1, 20);
        let base = Utility::of(&st, &[], false);
        st.core.cfg[BORG_TOWN_DEPTH_GAIN as usize] = 4;
        assert_eq!(Journey::of(&st).depth, 4);
        st.core.cfg[BORG_TOWN_TARGET_DEPTH as usize] = 1;
        st.core.cfg[BORG_TOWN_EXPLORE_TURNS as usize] = 500;
        assert_eq!(Journey::of(&st).turns, 600);
        st.core.cfg[BORG_TOWN_STAIR_TURNS as usize] = 100;
        assert_eq!(Journey::of(&st).walk, 200);
        st.core.cfg[BORG_TOWN_TRIP_TURNS as usize] = 1100;
        st.core.cfg[BORG_TOWN_FOOD_TURNS as usize] = 6000;
        assert!(Utility::of(&st, &[], false).gain(Need::Food, UNIT) < base.gain(Need::Food, UNIT));
        st.core.cfg[BORG_TOWN_LIGHT_TURNS as usize] = 10000;
        assert!(Utility::of(&st, &[], false).gain(Need::Light, UNIT) > base.gain(Need::Light, UNIT));
        st.core.cfg[BORG_TOWN_RISK as usize] = 2000;
        assert!(Utility::of(&st, &[], false).gain(Need::Healing, 20 * UNIT) > base.gain(Need::Healing, 20 * UNIT));
        st.core.cfg[BORG_TOWN_RISK as usize] = 0;
        assert_eq!(Utility::of(&st, &[], false).gain(Need::Healing, 20 * UNIT), 0);
        st.core.cfg[BORG_TOWN_POWER_SCALE as usize] = 80000;
        assert!(Utility::of(&st, &[], false).power(40000) < base.power(40000));
        st.borg.trait_[BI_RECALL as usize] = 1;
        st.core.cfg[BORG_TOWN_HOME_DISCOUNT as usize] = 0;
        st.core.cfg[BORG_TOWN_W_SPACE as usize] = 0;
        let kit = [recall(Place::Pack)];
        let mut u = Utility::of(&st, &kit, false);
        assert_eq!(dispositions(&input(&kit), &mut u, &st).0, [Disposition::Keep]);
        st.core.cfg[BORG_TOWN_HOME_DISCOUNT as usize] = 1000;
        let mut u = Utility::of(&st, &kit, false);
        assert_eq!(dispositions(&input(&kit), &mut u, &st).0, [Disposition::Store]);
    }

    #[test]
    fn substitute_potions_share_one_aggregate_utility_curve() {
        use crate::borg_town_stock::Candidate;
        let st = state(9, 10, 100);
        let u = Utility::of(&st, &[], false);
        let candidate = |kind, slot, price| Candidate { shop: 4, slot, kind, tval: 1, sval: 0,
            price, qty: 2, weight: 4, slots_cost: 1, stack_count: 0, class: slot as u16 };
        let candidates = vec![candidate(100, 0, 20), candidate(101, 1, 35)];
        let facts = [WareFact { home_value: 0, shop: 4, slot: 0, kind: 100, class: 0, slots_cost: 1, weight: 4,
            need: index(Need::Healing) as i8, reduction: 20 * UNIT, serves: 0 },
            WareFact { home_value: 0, shop: 4, slot: 1, kind: 101, class: 1, slots_cost: 1, weight: 4,
            need: index(Need::Healing) as i8, reduction: 40 * UNIT, serves: 0 }];
        let mut inp = input(&[]);
        inp.candidates = candidates.clone();
        inp.facts = &facts;
        let groups: Vec<_> = candidates.iter().enumerate().map(|(i, c)| Group {
            key: GroupKey::Class(c.class), options: vec![Choice::default(), Choice {
                picks: vec![(i, 1)], cost: i64::from(c.price), slots: 1, weight: 4,
                value: u.gain(Need::Healing, facts[i].reduction) }] }).collect();
        let shared = shared_groups(groups, &inp, &candidates, &u, &inp.limits, &st);
        assert_eq!(shared.len(), 1, "two kinds are alternatives for one need");
        let mixed = shared[0].options.iter().find(|o| o.picks.len() == 2).expect("mixed option");
        let independent = u.gain(Need::Healing, 20 * UNIT) + u.gain(Need::Healing, 40 * UNIT);
        assert!(mixed.value < independent, "cannot count the same coverage twice");
        assert!(mixed.value <= u.gain(Need::Healing, 60 * UNIT));
    }

    #[test]
    fn a_secondary_poison_cure_is_protected_even_with_surplus_healing() {
        let mut st = state(0, 1, 20);
        st.borg.trait_[BI_ISPOISONED as usize] = 1;
        st.borg.trait_[BI_ACCW as usize] = 1;
        st.borg.trait_[BI_ACLW as usize] = 50;
        let kit = [KitItem { joins_pack: false, need: index(Need::Healing) as i8, reduction: 20 * UNIT,
            serves: (1 << index(Need::Healing)) | (1 << index(Need::Poison)), ..recall(Place::Pack) }];
        let mut u = Utility::of(&st, &kit, false);
        let mut inp = input(&kit);
        inp.limits.weight = -100;
        assert_eq!(dispositions(&inp, &mut u, &st).0, [Disposition::Keep]);
    }

    #[test]
    fn a_current_cut_does_not_reduce_the_coming_trips_healing_utility() {
        let mut st = state(29, 20, 200);
        st.core.cfg[BORG_TOWN_TRIP_TURNS as usize] = 10000;
        let healthy = Utility::of(&st, &[], false);
        st.borg.trait_[BI_ISCUT as usize] = 1;
        let cut = Utility::of(&st, &[], false);
        for hp in [20, 100, 500, 2000] {
            assert!(cut.total(Need::Healing, hp * UNIT) >= healthy.total(Need::Healing, hp * UNIT));
        }
    }

    /// #1564 (review of 08f40938, P1): a hungry Borg whose only food is Remove
    /// Hunger scrolls it cannot read (dark, blind, confused, amnesiac) needs food
    /// now, and a scroll on offer does not serve it: the urgent pass buys the
    /// ration. Readable, or with food to eat, nothing changes.
    #[test]
    fn unreadable_remove_hunger_leaves_food_urgent() {
        use crate::borg_town_budget::Budget;
        use crate::borg_town_stock::Candidate;
        assert!(unreadable_hunger(true, 0, false), "hungry, scrolls only, unreadable");
        assert!(!unreadable_hunger(true, 0, true), "readable: the scrolls feed it");
        assert!(!unreadable_hunger(true, 1, false), "a ration to eat");
        assert!(!unreadable_hunger(false, 0, false), "not hungry");
        // Five Remove Hunger scrolls and no food, hungry: BI_FOOD is 5.
        let mut st = state(20, 20, 200);
        st.borg.trait_[BI_FOOD as usize] = 5;
        st.borg.trait_[BI_ISHUNGRY as usize] = 1;
        let trip = crate::borg_town_usefulness::Trip::of(&st);
        assert!(urgent_needs(&st, &trip, false).contains(&Need::Food), "blind: food is urgent");
        assert!(!urgent_needs(&st, &trip, true).contains(&Need::Food), "readable: the scrolls feed it");
        st.borg.trait_[BI_FOOD_LO as usize] = 1;
        assert!(!urgent_needs(&st, &trip, false).contains(&Need::Food), "a food to eat");
        assert_eq!(urgent_food_served(vec![Need::Food], true, false), Vec::<Need>::new());
        assert_eq!(urgent_food_served(vec![Need::Food], true, true), [Need::Food]);
        assert_eq!(urgent_food_served(vec![Need::Food], false, false), [Need::Food]);
        // The live budget's urgent pass: a 3-gold scroll and a 4-gold ration on
        // offer; blind, the ration is bought; readable, the cheaper scroll.
        let ware = |kind: u32, shop: u8, price: i32| Candidate { kind, shop, slot: 0, tval: 0, sval: 0, qty: 5, price, weight: 10,
            slots_cost: 1, stack_count: 0, class: kind as u16 };
        // The scroll (kind 1, the Alchemist) is the cheaper, so only readability decides.
        let stock = crate::borg_town_stock::Stock { candidates: vec![ware(1, 5, 3), ware(2, 0, 4)], ..Default::default() };
        let facts = crate::borg_town_budget::Facts { gold: 100, pack_capacity: 23, home_capacity: 24, carry: 2000, weight: 0 };
        for (readable, want) in [(false, 2), (true, 1)] {
            let b = Budget::build(&facts, &stock, &[Need::Food], |c| urgent_food_served(vec![Need::Food], c.kind == 1, readable));
            assert_eq!(b.urgent.iter().map(|u| stock.candidates[u.candidate].kind).collect::<Vec<_>>(), [want], "readable {readable}");
            assert!(b.unmet.is_empty());
        }
    }

    #[test]
    fn advanced_healing_already_cures_current_cut_and_poison() {
        let mut st = state(20, 20, 200);
        st.borg.trait_[BI_ISCUT as usize] = 1;
        st.borg.trait_[BI_ISPOISONED as usize] = 1;
        st.borg.trait_[BI_AHEAL as usize] = 1;
        let trip = crate::borg_town_usefulness::Trip::of(&st);
        let needs = urgent_needs(&st, &trip, true);
        assert!(!needs.contains(&Need::Healing) && !needs.contains(&Need::Poison));
        assert!(crate::borg_town_usefulness::urgent_needs(&st, &trip).contains(&Need::Healing), "legacy helper unchanged");
    }

    #[test]
    fn a_known_detect_invisible_scroll_is_never_sold() {
        // #831 (owner): worth nothing to the plan (no need, no power) and
        // sellable, a known Scroll of Detect Invisible is still kept (or stored); the
        // same stack in another kind is sold.
        let mut st = state(0, 1, 20);
        st.item_val.sv_scroll_detect_invis = 31;
        let scroll = KitItem { joins_pack: false, need: -1, reduction: 0, sell_shop: 4, ..recall(Place::Pack) };
        let kit = [scroll];
        let mut u = Utility::of(&st, &kit, false);
        assert_eq!(dispositions(&input(&kit), &mut u, &st).0, [Disposition::Sell], "any other worthless stack");
        st.items.items.push(crate::borg_item::blank_item());
        st.items.items[0].tval = crate::headers::list_tvals_h::TV_SCROLL as u8;
        st.items.items[0].sval = 31;
        st.items.items[0].iqty = 1;
        let mut u = Utility::of(&st, &kit, false);
        let kept = dispositions(&input(&kit), &mut u, &st).0[0];
        assert!(matches!(kept, Disposition::Keep | Disposition::Store), "Detect Invisible is never sold or dropped: {kept:?}");
        let unread = [KitItem { unknown_flavour: true, ..scroll }];
        let mut u = Utility::of(&st, &unread, false);
        assert_eq!(dispositions(&input(&unread), &mut u, &st).0, [Disposition::Sell], "not yet identified: sold as before");
    }

    #[test]
    fn unknown_flavours_do_not_count_as_known_healing_or_get_stored_by_hidden_kind() {
        let mut st = state(0, 1, 20);
        st.borg.trait_[BI_ACLW as usize] = 5;
        let unknown = KitItem { joins_pack: false, need: -1, reduction: 0, unknown_flavour: true, ..recall(Place::Pack) };
        let kit = [unknown];
        let mut u = Utility::of(&st, &kit, false);
        assert_eq!(u.carried[index(Need::Healing)], 0);
        assert_eq!(dispositions(&input(&kit), &mut u, &st).0, [Disposition::Sell]);
        let home = [KitItem { joins_pack: false, place: Place::Home, ..unknown }];
        let mut u = Utility::of(&st, &home, false);
        assert_eq!(dispositions(&input(&home), &mut u, &st).0, [Disposition::Keep], "unaware Home stock is no known supply");
    }

    #[test]
    fn full_home_frees_worthless_stock_for_needed_storage_without_gold() {
        let mut st = state(0, 1, 20);
        st.borg.trait_[BI_FOOD as usize] = 1;
        let junk = KitItem { joins_pack: false, place: Place::Home, need: -1, reduction: 0, ..recall(Place::Pack) };
        let heavy = KitItem { joins_pack: false, slot: 1, need: index(Need::Food) as i8, weight: 2000, ..recall(Place::Pack) };
        let kit = [junk, heavy];
        let mut u = Utility::of(&st, &kit, false);
        let mut inp = input(&kit);
        inp.home_slots = 0;
        inp.limits.weight = -1900;
        let (actions, freed, _) = dispositions(&inp, &mut u, &st);
        assert_eq!(actions, [Disposition::Sell, Disposition::Store]);
        assert_eq!((freed.gold, freed.home_slots, freed.weight), (0, 0, 2000));
    }

    #[test]
    fn overweight_gear_stores_the_lowest_utility_per_weight_first() {
        let st = state(0, 1, 20);
        let a = KitItem { joins_pack: false, need: -1, reduction: 0, weight: 100, power: 200000, ..recall(Place::Pack) };
        let b = KitItem { joins_pack: false, slot: 1, power: 40000, ..a };
        let c = KitItem { joins_pack: false, slot: 2, weight: 10, ..b };
        let kit = [a, b, c];
        let mut u = Utility::of(&st, &kit, false);
        let mut inp = input(&kit);
        inp.limits.weight = -50;
        assert_eq!(dispositions(&inp, &mut u, &st).0, [Disposition::Keep, Disposition::Store, Disposition::Keep]);
    }

    #[test]
    fn gold_weight_is_an_explicit_priority_not_a_reserved_fraction() {
        let mut st = state(0, 1, 20);
        st.core.cfg[BORG_TOWN_W_GOLD as usize] = 0;
        assert_eq!(Utility::of(&st, &[], false).gold_weight, 0);
    }
    #[test]
    fn overweight_priest_can_retrieve_an_ordinary_home_supply() {
        let mut st = state(4, 20, 120);
        st.core.cfg[BORG_TOWN_W_SPACE as usize] = 0;
        let kit = [KitItem { qty: 2, ..recall(Place::Home) }];
        let mut inp = input(&kit);
        inp.limits.weight = -104;
        let solve = |revision| {
            inp.revision = revision;
            inp.shop_overloaded = revision == 21;
            let mut u = Utility::of(&st, &kit, false);
            u.home_discount = 0;
            dispositions(&inp, &mut u, &st).0
        };
        let mut solve = solve;
        assert_eq!(solve(20), [Disposition::Keep]);
        assert_eq!(solve(21), [Disposition::Take]);
    }

    #[test]
    fn departure_can_sell_purchased_recall_surplus_and_keeps_the_reserve() {
        let mut st = state(8, 20, 120);
        // Recorded traits reconstruct a compact list with scroll sval zero.
        // Its apparent match to Detect Invisible does not describe this kit slot.
        let mut rebuilt = crate::borg_item::blank_item();
        rebuilt.tval = crate::headers::list_tvals_h::TV_SCROLL as u8;
        st.items.items.push(rebuilt);
        let kit = [KitItem { qty: 18, home_limited: true, just_bought: true, ..recall(Place::Pack) }];
        let mut inp = input(&kit);
        inp.revision = 21;
        inp.shop_overloaded = true;
        inp.home_slots = 0;
        inp.limits.weight = -52;
        let storing = Storing { only_overweight: true, keep_min: 3, ..Storing::default() };
        let mut u = Utility::of(&st, &kit, false);
        assert_eq!(dispositions_by(&inp, &mut u, &st, storing).0, [Disposition::Keep]);
        inp.departure = true;
        let mut u = Utility::of(&st, &kit, false);
        let (actions, freed, copies) = dispositions_by(&inp, &mut u, &st, storing);
        assert_eq!(actions, [Disposition::Sell]);
        assert_eq!(copies, [11]);
        assert_eq!(freed.weight, 55);
        assert!(kit[0].qty - copies[0] >= storing.keep_min);

        let no_buyer = [KitItem { sell_shop: -1, ..kit[0] }];
        inp.kit = &no_buyer;
        let mut u = Utility::of(&st, &no_buyer, false);
        let (actions, freed, copies) = dispositions_by(&inp, &mut u, &st, storing);
        assert_eq!(actions, [Disposition::Drop]);
        assert_eq!((freed.weight, copies[0]), (55, 11));

        let protected = [KitItem { protect_disposal: true, ..no_buyer[0] }];
        inp.kit = &protected;
        let mut u = Utility::of(&st, &protected, false);
        assert_eq!(dispositions_by(&inp, &mut u, &st, storing).0, [Disposition::Keep]);
    }

    #[test]
    fn a_home_join_can_be_withdrawn_into_a_full_pack() {
        let mut st=state(10,10,100);st.core.cfg[BORG_TOWN_W_SPACE as usize]=0;
        let kit=[KitItem {joins_pack:true,just_bought:true,..recall(Place::Home)}];
        let mut inp=input(&kit);inp.revision=9;inp.limits.pack_slots=0;
        let mut u=Utility::of(&st,&kit,false);u.home_discount=0;
        let (d,freed,_)=dispositions(&inp,&mut u,&st);assert_eq!(d,[Disposition::Take]);assert_eq!(freed.pack_slots,0);
        let kit=[KitItem {joins_pack:false,..kit[0]}];let mut inp=input(&kit);inp.revision=9;inp.limits.pack_slots=0;
        let mut u=Utility::of(&st,&kit,false);u.home_discount=0;
        assert_eq!(dispositions(&inp,&mut u,&st).0,[Disposition::Keep]);
    }
    #[test]
    fn a_shared_forecast_preserves_declared_overrides_for_town_and_throwing() {
        let mut st=state(0,1,20);
        let forecast=crate::borg_trip::PlannedTrip {depth_target:12,levels:1,recall_scrolls:0,recall_carry:0};
        let town=Journey::for_trip(&st,Some(forecast));assert_eq!(town.depth,12);
        st.core.cfg[BORG_TOWN_TARGET_DEPTH as usize]=2;st.core.cfg[BORG_TOWN_TRIP_TURNS as usize]=777;
        let explicit=Journey::for_trip(&st,Some(forecast));assert_eq!((explicit.depth,explicit.turns),(2,777));
    }


    /// borg-reborn-rs (#451): a carried Remove Hunger scroll supplies
    /// nutrition (35: 50 to a hungry 15 percent), so the planner keeps it
    /// below the food floor; valued at nothing it was stored or sold in the
    /// visit that bought it.
    #[test]
    fn a_carried_remove_hunger_scroll_is_kept_while_food_is_short() {
        use crate::borg_town_capability::{Model, PACK};
        let st = state(0, 1, 20);
        let scroll = KitItem { joins_pack: false, need: -1, reduction: 0, weight: 5, sell_shop: 5, proceeds: 5, ..recall(Place::Pack) };
        let kit = [scroll];
        let floor = 5 * UNIT;
        let model = |units: i64| {
            let mut curves: Vec<[i64; 5]> = (0..58).map(|i| [i as i64, 0, UNIT, 0, 0]).collect();
            // the food floor: a requirement linear up to five rations' nutrition
            curves[1] = [1, 100 * floor, -(crate::borg_town_capability::RATION_NUTRITION * floor), units, 0];
            Model { available: Vec::new(), packing: None, curves,
                supplies: if units > 0 { vec![[PACK, 0, 1, units]] } else { Vec::new() } }
        };
        let mut u = Utility::of(&st, &kit, false);
        u.capability = Some(model(35 * UNIT));
        assert_eq!(dispositions(&input(&kit), &mut u, &st).0, [Disposition::Keep]);
        // worth nothing (before #451): sold at once
        let mut u = Utility::of(&st, &kit, false);
        u.capability = Some(model(0));
        assert_eq!(dispositions(&input(&kit), &mut u, &st).0, [Disposition::Sell]);
    }

    /// borg-reborn-rs (#452): a known Potion of Speed is an emergency
    /// reserve, valued per potion like the escapes (exposure), so the
    /// planner keeps it while the pack has room. Valued as 20+2d10 turns
    /// of buff against the whole trip (the old curve) it was about one
    /// percent of the demand, under its slot's burden, and was sold.
    #[test]
    fn a_known_speed_potion_is_kept_while_the_pack_has_room() {
        use crate::borg_town_capability::{Model, PACK};
        use crate::borg_headers::borg_h::{BORG_TOWN_W_ESCAPE, BORG_TOWN_W_SUPPORT};
        const SPEED: usize = 16;
        // the measured arm's trip: 100000 turns
        let mut st = state(5, 25, 100);
        st.core.cfg[BORG_TOWN_TRIP_TURNS as usize] = 100_000;
        let journey = Journey::of(&st);
        let exposure = journey.exposure();
        let weight = i64::from(st.cfg(BORG_TOWN_W_ESCAPE)) * exposure;
        let potion = KitItem { joins_pack: false, need: -1, reduction: 0, weight: 4, sell_shop: 5, proceeds: 40, ..recall(Place::Pack) };
        let kit = [potion];
        let model = |curve: [i64; 5], units: i64| {
            let mut curves: Vec<[i64; 5]> = (0..58).map(|i| [i as i64, 0, UNIT, 0, 0]).collect();
            curves[SPEED] = curve;
            Model { available: Vec::new(), packing: None, curves, supplies: vec![[PACK, 0, SPEED as i64, units]] }
        };
        // the pack has room (limits.pack_slots is 15): kept, not sold or stored
        let mut u = Utility::of(&st, &kit, false);
        u.capability = Some(model([SPEED as i64, weight, exposure, UNIT, 0], UNIT));
        let mut inp = input(&kit);
        inp.revision = 9;
        assert_eq!(dispositions(&inp, &mut u, &st).0, [Disposition::Keep]);
        // several potions: the stack is kept whole
        let stack = [KitItem { qty: 4, ..kit[0] }];
        let mut u = Utility::of(&st, &stack, false);
        u.capability = Some(model([SPEED as i64, weight, exposure, 4 * UNIT, 0], UNIT));
        let mut inp = input(&stack);
        inp.revision = 9;
        assert_eq!(dispositions(&inp, &mut u, &st).0, [Disposition::Keep]);
        // the old valuation, 31 turns of buff against the trip: sold
        let ordinary = i64::from(st.cfg(BORG_TOWN_W_SUPPORT)) * exposure;
        let mut u = Utility::of(&st, &kit, false);
        u.capability = Some(model([SPEED as i64, ordinary, journey.turns * UNIT, 31 * UNIT, 0], 31 * UNIT));
        let mut inp = input(&kit);
        inp.revision = 9;
        assert_ne!(dispositions(&inp, &mut u, &st).0, [Disposition::Keep]);
    }

    /// #859 (owner): a pack at its allowance makes the departure room by
    /// storing, the surplus of its abundant stack first: the variety stays.
    #[test]
    fn the_departure_room_is_made_from_the_surplus_first() {
        let mut st = state(0, 1, 20);
        st.borg.trait_[BI_ACLW as usize] = 12;
        st.borg.trait_[BI_APHASE as usize] = 1;
        let potions = KitItem { slot: 0, kind: 50, qty: 12, weight: 4, need: index(Need::Healing) as i8,
            reduction: 20 * UNIT, ..recall(Place::Pack) };
        let phase = KitItem { slot: 1, kind: 51, qty: 1, weight: 5, need: index(Need::Escape) as i8, ..recall(Place::Pack) };
        let kit = [potions, phase];
        let mut inp = input(&kit);
        inp.limits.weight = 0;
        let storing = |keep_min| Storing { only_overweight: true, room: Room { weight: 30, slots: 0 }, keep_min, ..Storing::default() };
        // Off: nothing goes, the pack is within its allowance.
        let mut u = Utility::of(&st, &kit, false);
        assert_eq!(dispositions_by(&inp, &mut u, &st, Storing { only_overweight: true, ..Storing::default() }).0,
            [Disposition::Keep, Disposition::Keep]);
        // With the room and three copies kept: nine potions free 36, the
        // Phase Door stays, and no slot is freed (the stack stays).
        let mut u = Utility::of(&st, &kit, false);
        let (d, freed, copies) = dispositions_by(&inp, &mut u, &st, storing(3));
        assert_eq!(d, [Disposition::Store, Disposition::Keep], "the surplus goes first");
        assert_eq!((freed.weight, freed.pack_slots), (36, 0));
        assert_eq!(copies, [9, 0], "the nine travel with the disposition");
        // A minimum at or past the stack: the stack is floored and stays.
        let mut u = Utility::of(&st, &kit, false);
        let (d, freed, _) = dispositions_by(&inp, &mut u, &st, storing(12));
        assert_eq!((d[0], freed.pack_slots), (Disposition::Keep, 0), "the floor keeps it whole");
    }

    /// #957 (review of #962): the step's entry point stores as the record's
    /// settings say, not the process's: the same kit with the departure
    /// room recorded stores the surplus, and with none recorded keeps it.
    #[test]
    fn the_recorded_storing_settings_decide_the_dispositions() {
        let mut st = state(0, 1, 20);
        st.borg.trait_[BI_ACLW as usize] = 12;
        st.borg.trait_[BI_APHASE as usize] = 1;
        let potions = KitItem { slot: 0, kind: 50, qty: 12, weight: 4, need: index(Need::Healing) as i8,
            reduction: 20 * UNIT, ..recall(Place::Pack) };
        let phase = KitItem { slot: 1, kind: 51, qty: 1, weight: 5, need: index(Need::Escape) as i8, ..recall(Place::Pack) };
        let kit = [potions, phase];
        let mut inp = input(&kit);
        inp.limits.weight = 0;
        inp.storing = Some(Storing { only_overweight: true, room: Room { weight: 30, slots: 0 }, keep_min: 3, ..Storing::default() });
        let mut u = Utility::of(&st, &kit, false);
        assert_eq!(dispositions(&inp, &mut u, &st).0, [Disposition::Store, Disposition::Keep]);
        inp.storing = Some(Storing { only_overweight: true, ..Storing::default() });
        let mut u = Utility::of(&st, &kit, false);
        assert_eq!(dispositions(&inp, &mut u, &st).0, [Disposition::Keep, Disposition::Keep]);
    }

    /// #859 (re-review of #864): the live path stores one copy per solve
    /// (#507). Solved again at every count, a stack of 12 with three kept
    /// goes down to three and stops there, freeing no slot; the minimum is a
    /// floor, not only an order.
    #[test]
    fn the_live_walk_stops_at_the_minimum() {
        let mut st = state(0, 1, 20);
        let storing = Storing { only_overweight: true, room: Room { weight: 30, slots: 0 }, keep_min: 3, ..Storing::default() };
        let mut stored_at = Vec::new();
        for qty in (1..=12).rev() {
            st.borg.trait_[BI_ACLW as usize] = qty;
            let potions = KitItem { slot: 0, kind: 50, qty, weight: 4, need: index(Need::Healing) as i8,
                reduction: 20 * UNIT, ..recall(Place::Pack) };
            let kit = [potions];
            let mut inp = input(&kit);
            inp.limits.weight = 0;
            let mut u = Utility::of(&st, &kit, false);
            let (d, freed, _) = dispositions_by(&inp, &mut u, &st, storing);
            if d[0] == Disposition::Store {
                stored_at.push(qty);
                assert_eq!(freed.pack_slots, 0, "a stack that stays frees no slot ({qty} copies)");
            }
        }
        assert_eq!(stored_at, (4..=12).rev().collect::<Vec<_>>(), "stored down to the minimum, never below it");
    }

    /// #859: the floor is for stacks that serve a need. A lone item that
    /// serves none (an armour piece) still goes home while the pack is short
    /// of weight.
    #[test]
    fn an_item_that_serves_no_need_has_no_floor() {
        let st = state(0, 1, 20);
        let armour = KitItem { slot: 0, kind: 70, qty: 1, weight: 200, need: -1, serves: 0, reduction: 0,
            power: 0, ..recall(Place::Pack) };
        let kit = [armour];
        let mut inp = input(&kit);
        inp.limits.weight = -100;
        let storing = |keep_min| Storing { only_overweight: true, room: Room { weight: 30, slots: 0 }, keep_min, ..Storing::default() };
        let mut u = Utility::of(&st, &kit, false);
        let off = dispositions_by(&inp, &mut u, &st, storing(0)).0[0];
        let mut u = Utility::of(&st, &kit, false);
        let on = dispositions_by(&inp, &mut u, &st, storing(3)).0[0];
        assert_eq!(on, off, "the minimum changes nothing for an item that serves no need");
    }

    /// #859 (owner: "check that flasks are taken"): oil serves no `need`,
    /// but a stack of flasks is floored too. Walked one solve per copy, 12
    /// flasks go home down to three; at three or fewer they are kept, not
    /// stored, sold or dropped (the re-review of `c2dc7793` found three
    /// flasks sold).
    #[test]
    fn flasks_are_floored_too() {
        let mut st = state(0, 1, 20);
        st.items.items.push(crate::borg_item::blank_item());
        st.items.items[0].tval = crate::headers::list_tvals_h::TV_FLASK as u8;
        let storing = Storing { only_overweight: true, room: Room { weight: 30, slots: 0 }, keep_min: 3, ..Storing::default() };
        let mut gone = Vec::new();
        for qty in (1..=12).rev() {
            st.items.items[0].iqty = qty as u8;
            let oil = KitItem { slot: 0, kind: 80, qty, weight: 10, need: -1, serves: 0, reduction: 0,
                sell_shop: 1, ..recall(Place::Pack) };
            let kit = [oil];
            let mut inp = input(&kit);
            inp.limits.weight = 0;
            let mut u = Utility::of(&st, &kit, false);
            let d = dispositions_by(&inp, &mut u, &st, storing).0[0];
            if d != Disposition::Keep { gone.push(qty); }
        }
        assert_eq!(gone, (4..=12).rev().collect::<Vec<_>>(), "flasks leave down to the minimum, never below it");
    }

    #[test]
    fn unwanted_treasure_scrolls_make_room_for_a_useful_staple() {
        let st = state(9, 26, 198);
        let treasure = KitItem { protect_disposal: false, home_unwanted: true, home_limited: true, kind: 78, qty: 20,
            need: -1, reduction: 0, proceeds: 0, sell_shop: 4, ..recall(Place::Pack) };
        let useful = KitItem { protect_disposal: false, home_limited: true, kind: 51, slot: 1, qty: 4,
            need: index(Need::Escape) as i8, reduction: UNIT, ..recall(Place::Pack) };
        let at_home = KitItem { place: Place::Home, qty: 40, joins_pack: true, ..treasure };
        let kit = [treasure, useful, at_home];
        let mut inp = input(&kit);
        inp.home_slots = 0;
        inp.limits.pack_slots = 2;
        inp.limits.weight = -300;
        let storing = Storing { only_overweight: true, ..Storing::default() };
        let mut u = Utility::of(&st, &kit, false);
        let (out, _, _) = dispositions_by(&inp, &mut u, &st, storing);
        assert_eq!(out, [Disposition::Sell, Disposition::Store, Disposition::Sell]);
        let unmapped = KitItem { unknown: true, unknown_flavour: true, sell_shop: -1, ..at_home };
        let kit = [unmapped];
        let inp = input(&kit);
        let mut u = Utility::of(&st, &kit, false);
        assert_eq!(dispositions_by(&inp, &mut u, &st, storing).0, [Disposition::Keep]);
    }

    #[test]
    fn unsellable_home_stock_is_withdrawn_and_then_dropped() {
        use crate::borg_town_record::{action, first_executable_action, step};
        let st = state(9, 26, 198);
        let poison = KitItem { slot: 3, kind: 79, qty: 4, home_unwanted: true,
            home_limited: true, home_room: Some([4, 0, 4]), sell_shop: -1, need: -1,
            reduction: 0, ..recall(Place::Home) };
        let select = |kit: &[KitItem], revision, slots| {
            let mut inp = input(kit);
            inp.revision = revision;
            inp.limits.pack_slots = slots;
            let storing = Storing::default();
            let mut u = Utility::of(&st, kit, false);
            let mut out = step(&inp);
            (out.dispositions, out.freed, out.copies) = dispositions_by(&inp, &mut u, &st, storing);
            let (code, at, _, _) = first_executable_action(&[], &[], &out, &[], kit, 0, slots, 20);
            (code, at, out.freed)
        };
        let (code, at, freed) = select(&[poison], 15, 1);
        assert_eq!((code, at), (action::DROP_HOME, [7, 3, 4, 0]));
        assert_eq!(freed.home_slots, 1);
        assert_eq!(freed.gold, 0);
        assert_eq!(select(&[poison], 15, 0).0, action::LEAVE, "requires native pack room");
        assert_eq!(select(&[poison], 14, 1).0, action::LEAVE, "preserve the old replay decision");
        let carried = KitItem { slot: 1, place: Place::Pack, home_room: None, ..poison };
        let (code, at, freed) = select(&[carried], 15, 0);
        assert_eq!((code, at), (action::DROP, [-1, 1, 4, 0]));
        assert_eq!(freed.pack_slots, 1);
    }

    #[test]
    fn two_home_stacks_protect_the_carried_floor_and_release_the_rest() {
        let mut st = state(9, 26, 198);
        st.borg.trait_[BI_APHASE as usize] = 20;
        let pack = KitItem { home_role: Default::default(), home_room: None, protect_disposal: false, home_unwanted: false, home_limited: true, kind: 51, qty: 20, need: index(Need::Escape) as i8,
            reduction: UNIT, sell_shop: 4, proceeds: 0, ..recall(Place::Pack) };
        let home = KitItem { place: Place::Home, qty: 40, joins_pack: true, ..pack };
        let kit = [pack, home, KitItem { slot: 1, ..home }, KitItem { slot: 2, qty: 19, ..home }];
        let mut inp = input(&kit);
        let storing = Storing { keep_min: 6, home_stack_limit: 2, ..Storing::default() };
        inp.storing = Some(storing);
        inp.limits.pack_slots = 2;
        let mut u = Utility::of(&st, &kit, false);
        let (actions, freed, copies) = dispositions_by(&inp, &mut u, &st, storing);
        assert_eq!(actions, [Disposition::Sell, Disposition::Keep, Disposition::Keep, Disposition::Sell]);
        assert_eq!(copies[0], 14);
        assert_eq!(freed.pack_slots, 0, "the carried reserve keeps its slot");
        assert_eq!(freed.home_slots, 1);
        assert_eq!(freed.gold, 0, "the no-selling birth option still accepts excess");
        assert_eq!(saturated_home_kinds(&inp, &u, &actions, &copies), BTreeSet::from([51]));
    }

    #[test]
    fn a_capped_home_can_replenish_a_short_kit_and_leave_other_kinds_available() {
        let mut st = state(9, 26, 198);
        st.borg.trait_[BI_APHASE as usize] = 2;
        let phase = KitItem { home_role: Default::default(), home_room: None, protect_disposal: false, home_unwanted: false, home_limited: true, kind: 51, qty: 2,
            need: index(Need::Escape) as i8, reduction: UNIT, ..recall(Place::Pack) };
        let home = KitItem { place: Place::Home, qty: 6, home_room: Some([6, 4, 35]), ..phase };
        let food = KitItem { kind: 52, qty: 1, ..phase };
        let kit = [phase, home, KitItem { slot: 1, ..home }, food];
        let mut inp = input(&kit);
        let storing = Storing { keep_min: 6, home_stack_limit: 2, ..Storing::default() };
        inp.storing = Some(storing);
        inp.revision = 15;
        inp.limits.pack_slots = 0;
        inp.limits.weight = 20;
        let mut u = Utility::of(&st, &kit, false);
        u.home_discount = 0;
        u.space_weight = 0;
        let (actions, freed, copies) = dispositions_by(&inp, &mut u, &st, storing);
        assert_eq!(&actions[..3], &[Disposition::Keep, Disposition::Take, Disposition::Keep]);
        assert_eq!(copies[1], 4);
        assert_eq!(freed.weight, -20);
        assert_eq!(freed.home_slots, 0, "the two remaining copies still occupy the Home slot");
        assert_eq!(freed.pack_slots, 0, "all four copies join the carried stack");
        assert_eq!(saturated_home_kinds(&inp, &u, &actions, &copies), BTreeSet::from([51]));
        use crate::borg_town_record::{action, first_executable_action, step};
        let mut out = step(&inp);
        out.dispositions = actions;
        out.copies = copies;
        let (code, at, _, _) = first_executable_action(&[], &[], &out, &[], &kit, 0, 0, 20);
        assert_eq!((code, at[1], at[2]), (action::TAKE_HOME, i64::from(home.slot), 4));
    }

    #[test]
    fn topping_up_from_home_still_allows_the_surplus_to_be_sold() {
        use crate::borg_town_shadow::kit_just_bought;
        use crate::borg_store::BORG_HOME;
        use crate::headers::list_tvals_h::TV_SCROLL;

        let mut st = state(9, 26, 198);
        let mut item = crate::borg_item::blank_item();
        item.tval = TV_SCROLL as u8;
        item.sval = 12;
        let phase = KitItem { kind: 51, qty: 2, home_limited: true,
            need: index(Need::Escape) as i8, ..recall(Place::Pack) };
        let home = KitItem { place: Place::Home, home_room: Some([19, 19, 19]), qty: 19, ..phase };
        let storing = Storing { keep_min: 6, home_stack_limit: 2, ..Storing::default() };
        let solve = |st: &BorgState, kit: &[KitItem], revision| {
            let mut inp = input(kit);
            inp.revision = revision;
            inp.storing = Some(storing);
            let mut u = Utility::of(st, kit, false);
            u.home_discount = 0;
            u.space_weight = 0;
            dispositions_by(&inp, &mut u, st, storing)
        };
        let observe = |st: &BorgState, held, surplus| [
            KitItem { qty: held, just_bought: kit_just_bought(st, &item, Place::Pack, true), ..phase },
            KitItem { qty: surplus, just_bought: kit_just_bought(st, &item, Place::Home, false), ..home },
            KitItem { slot: 1, qty: 40, just_bought: kit_just_bought(st, &item, Place::Home, false), ..home },
            KitItem { slot: 2, qty: 40, just_bought: kit_just_bought(st, &item, Place::Home, false), ..home },
        ];

        st.borg.trait_[BI_APHASE as usize] = 2;
        let (actions, _, copies) = solve(&st, &observe(&st, 2, 19), 18);
        assert_eq!(actions, [Disposition::Keep, Disposition::Take, Disposition::Keep, Disposition::Keep]);
        assert_eq!(copies[1], 4);

        st.buy.bought_item_num = 1;
        st.buy.bought_item_store[0] = BORG_HOME as i32;
        st.buy.bought_item_tval[0] = i32::from(item.tval);
        st.buy.bought_item_sval[0] = i32::from(item.sval);
        assert!(kit_just_bought(&st, &item, Place::Pack, false), "uncapped keepers keep the usual protection");
        st.borg.trait_[BI_APHASE as usize] = 6;
        let kit = observe(&st, 6, 15);
        let (actions, freed, _) = solve(&st, &kit, 18);
        assert_eq!(actions, [Disposition::Keep, Disposition::Sell, Disposition::Keep, Disposition::Keep]);
        assert_eq!(freed.home_slots, 1);
        assert_eq!(solve(&st, &kit, 16).0, [Disposition::Keep; 4]);

        // The sale withdrawal itself does not replace the keeper history.
        st.borg.trait_[BI_APHASE as usize] = 21;
        let kit = [observe(&st, 21, 15)[0],
            KitItem { slot: 1, qty: 40, ..home }, KitItem { slot: 2, qty: 40, ..home }];
        let (actions, freed, copies) = solve(&st, &kit, 18);
        assert_eq!(actions, [Disposition::Sell, Disposition::Keep, Disposition::Keep]);
        assert_eq!(copies[0], 15, "the six-scroll reserve stays carried");
        assert_eq!(freed.pack_slots, 0);

        st.buy.bought_item_store[0] = 4;
        st.borg.trait_[BI_APHASE as usize] = 6;
        let kit = observe(&st, 6, 15);
        assert!(kit[0].just_bought, "actual shop purchases stay protected");
        let (actions, freed, _) = solve(&st, &kit, 18);
        assert_eq!(actions, [Disposition::Keep; 4], "do not withdraw stock the pack cannot sell");
        assert_eq!(freed.home_slots, 0);
        assert_eq!(solve(&st, &kit, 17).0[1], Disposition::Sell, "schema 17 keeps its recorded decision");

        st.buy.bought_item_num = 0;
        assert_eq!(solve(&st, &observe(&st, 6, 15), 18).0[1], Disposition::Sell,
            "cleanup resumes when the purchase history clears");
    }

    #[test]
    fn home_disposal_uses_native_room_even_at_the_acquisition_cap() {
        use crate::borg_town_capability::Model;
        let st = state(9, 26, 198);
        let pack = KitItem { home_unwanted: false, home_limited: true, protect_disposal: true, kind: 51, qty: 35,
            sell_shop: 4, proceeds: 0, ..recall(Place::Pack) };
        let home = KitItem { place: Place::Home, qty: 7, home_room: Some([7, 0, 0]), ..pack };
        let storing = Storing { home_stack_limit: 2, ..Storing::default() };
        for (room, expected) in [(Some([7, 0, 0]), Disposition::Sell),
            (Some([0, 0, 0]), Disposition::Keep), (None, Disposition::Keep)] {
            let kit = [pack, home, KitItem { slot: 1, ..home }, KitItem { slot: 2, qty: 5, home_room: room, ..home }];
            let mut inp = input(&kit);
            inp.limits.pack_slots = 1;
            let mut u = Utility::of(&st, &kit, false);
            u.capability = Some(Model { available: vec![[7, 2, 0]], packing: None,
                curves: Vec::new(), supplies: Vec::new() });
            assert_eq!(dispositions_by(&inp, &mut u, &st, storing).0[3], expected);
        }
    }

    #[test]
    fn protected_detection_surplus_waits_until_all_withdrawn_copies_can_overflow() {
        let st = state(9, 26, 198);
        let pack = KitItem { home_limited: true, protect_disposal: true, kind: 51,
            qty: 10, need: index(Need::Escape) as i8, ..recall(Place::Pack) };
        let home = KitItem { place: Place::Home, qty: 7, joins_pack: true, ..pack };
        let storing = Storing { home_stack_limit: 2, ..Storing::default() };
        for (held, acquire, expected) in [(10, 7, Disposition::Keep), (34, 1, Disposition::Keep),
            (35, 0, Disposition::Sell)] {
            let kit = [KitItem { qty: held, ..pack }, KitItem { home_role: Default::default(), home_room: Some([7, 7, acquire]), ..home },
                KitItem { slot: 1, qty: 40, ..home }, KitItem { slot: 2, qty: 40, ..home }];
            let mut inp = input(&kit);
            inp.revision = 19;
            inp.storing = Some(storing);
            let mut u = Utility::of(&st, &kit, false);
            let (actions, freed, _) = dispositions_by(&inp, &mut u, &st, storing);
            assert_eq!(actions, [Disposition::Keep, expected, Disposition::Keep, Disposition::Keep]);
            assert_eq!(freed.home_slots, i32::from(expected == Disposition::Sell));
            inp.revision = 18;
            let mut u = Utility::of(&st, &kit, false);
            assert_eq!(dispositions_by(&inp, &mut u, &st, storing).0[1], Disposition::Sell);
        }
    }

    #[test]
    fn surplus_disposal_with_a_full_pack_preserves_the_home_slot_until_empty() {
        use crate::borg_town_capability::Model;
        use crate::borg_town_record::{action, first_executable_action, step};
        let st = state(9, 26, 198);
        let pack = KitItem { home_limited: true, home_unwanted: false, protect_disposal: true, kind: 51, qty: 35,
            sell_shop: 4, need: index(Need::Escape) as i8, proceeds: 0, ..recall(Place::Pack) };
        let home = KitItem { place: Place::Home, qty: 40, home_room: Some([5, 5, 0]), ..pack };
        let storing = Storing { home_stack_limit: 2, ..Storing::default() };
        for (qty, expected, freed_slots) in [(7, 5, 0), (2, 2, 1)] {
            let kit = [pack, home, KitItem { slot: 1, ..home },
                KitItem { slot: 2, qty, joins_pack: qty <= 5, ..home }];
            let mut inp = input(&kit);
            inp.revision = 19;
            inp.storing = Some(storing);
            inp.limits.pack_slots = 0;
            inp.home_slots = 0;
            let mut u = Utility::of(&st, &kit, false);
            u.capability = Some(Model { available: vec![[7, 2, 0]], packing: None,
                curves: Vec::new(), supplies: Vec::new() });
            let mut out = step(&inp);
            (out.dispositions, out.freed, out.copies) = dispositions_by(&inp, &mut u, &st, storing);
            assert_eq!(out.dispositions, [Disposition::Keep, Disposition::Keep, Disposition::Keep, Disposition::Sell]);
            assert_eq!(out.freed.home_slots, freed_slots);
            assert_eq!(out.freed.pack_slots, 0);
            assert_eq!(out.freed.gold, 0);
            let (code, at, _, _) = first_executable_action(&[], &[], &out, &[], &kit, 0, 0, 20);
            assert_eq!((code, at), (action::SELL_HOME, [4, 2, expected, 0]));
            assert_eq!(saturated_home_kinds(&inp, &u, &out.dispositions, &out.copies), BTreeSet::from([51]));
            if qty == 7 {
                inp.revision = 15;
                assert_eq!(dispositions_by(&inp, &mut u, &st, storing).0[3], Disposition::Keep);
            }
        }
    }

    /// #1654 (borg-zoo#886): a level-37 Mage carrying 6 Phase Door with four
    /// Home stacks of 40 and the Home not full. Under `birth_no_selling` the
    /// sale pays 0, so with `keep_unpaid` no stack leaves the Home: not the
    /// two over `home_stack_limit` (`prune_home`), not the replaceable rest
    /// (`prune_low_priority_home`). A full Home still frees one slot; a sale
    /// that pays, and a harmful stack, go as before.
    #[test]
    fn an_unpaid_home_disposal_waits_until_the_home_needs_the_slot() {
        use crate::borg_town_record::PLAN_SCHEMA;
        let st = state(9, 26, 198);
        let pack = KitItem { home_role: Role::Renewable, home_limited: true, kind: 185, qty: 6, weight: 5,
            need: index(Need::Escape) as i8, sell_shop: 4, proceeds: 0, ..recall(Place::Pack) };
        let home = KitItem { place: Place::Home, slot: 13, qty: 40, ..pack };
        let kit_of = |home: KitItem| [pack, home, KitItem { slot: 14, ..home }, KitItem { slot: 15, ..home },
            KitItem { slot: 16, ..home }];
        let solve = |kit: &[KitItem], home_slots: i32, keep_unpaid: bool| {
            let storing = Storing { keep_min: 3, home_stack_limit: 2, keep_unpaid, ..Storing::default() };
            let mut inp = input(kit);
            inp.revision = PLAN_SCHEMA;
            inp.storing = Some(storing);
            inp.home_slots = home_slots;
            let mut u = Utility::of(&st, kit, false);
            let (actions, freed, _) = dispositions_by(&inp, &mut u, &st, storing);
            (actions, freed)
        };
        // The Home rows; the carried stack's own disposition is not this rule's.
        let sold = |actions: &[Disposition]| actions[1..].iter().filter(|&&a| a == Disposition::Sell).count();
        let kit = kit_of(home);

        let (before, _) = solve(&kit, 2, false);
        assert!(sold(&before) >= 1, "the earlier play sells Home Phase Door for 0: {before:?}");

        let (after, freed) = solve(&kit, 2, true);
        assert_eq!(after[1..], [Disposition::Keep; 4], "the Home has room and the sale pays nothing");
        assert_eq!((freed.home_slots, freed.gold), (0, 0));

        let (full, freed) = solve(&kit, 0, true);
        assert_eq!(sold(&full), 1, "a full Home frees one slot, no more: {full:?}");
        assert_eq!(freed.home_slots, 1);

        let paid = kit_of(KitItem { proceeds: 600, ..home });
        assert_eq!(solve(&paid, 2, true).0, solve(&paid, 2, false).0, "a sale that pays is unchanged");

        let reject = kit_of(KitItem { home_role: Role::Reject, home_limited: false, kind: 300, ..home });
        assert_eq!(solve(&reject, 2, true).0, solve(&reject, 2, false).0, "harmful stock is cleared as before");
    }

    /// #859 (review F1): the plan's first action stores the surplus the
    /// disposition priced, and the whole stack when nothing is split.
    #[test]
    fn the_first_store_action_moves_the_surplus_not_the_stack() {
        use crate::borg_town_record::{action, first_action, step};
        let mut st = state(0, 1, 20);
        st.borg.trait_[BI_ACLW as usize] = 12;
        let potions = KitItem { slot: 3, kind: 50, qty: 12, weight: 4, need: index(Need::Healing) as i8,
            reduction: 20 * UNIT, ..recall(Place::Pack) };
        let first_store = |kit: &[KitItem], keep_min: i32| {
            let mut inp = input(kit);
            inp.limits.weight = 0;
            let mut out = step(&inp);
            let mut u = Utility::of(&st, kit, false);
            let (d, _, copies) = dispositions_by(&inp, &mut u, &st,
                Storing { only_overweight: true, room: Room { weight: 30, slots: 0 }, keep_min, ..Storing::default() });
            out.dispositions = d;
            out.copies = copies;
            first_action(&inp.candidates, &[], &out, &[], kit)
        };
        let kit = [potions];
        let (code, at, _, _) = first_store(&kit, 3);
        assert_eq!((code, at[1], at[2]), (action::STORE, 3, 9), "twelve copies, three kept: nine go");
        let (code, at, _, _) = first_store(&kit, 0);
        assert_eq!((code, at[2]), (action::STORE, 12), "keep_min 0: the whole stack");
        // An unknown flavour is never split: it is sold whole, as before.
        let unknown = [KitItem { need: -1, reduction: 0, unknown: true, unknown_flavour: true, ..potions }];
        let (code, at, _, _) = first_store(&unknown, 3);
        assert_eq!((code, at[2]), (action::SELL, 12), "an unknown flavour is not split");
    }

    /// #859: short of slots, whole stacks go until the room is free.
    #[test]
    fn the_departure_room_frees_slots_with_whole_stacks() {
        let st = state(0, 1, 20);
        let kit: Vec<KitItem> = (0..3).map(|i| KitItem { slot: i, kind: 60 + u32::from(i), qty: 5, weight: 5,
            need: index(Need::Food) as i8, ..recall(Place::Pack) }).collect();
        let mut inp = input(&kit);
        inp.limits.pack_slots = 0;
        let mut u = Utility::of(&st, &kit, false);
        let (_, freed, _) = dispositions_by(&inp, &mut u, &st,
            Storing { only_overweight: true, room: Room { weight: 0, slots: 2 }, keep_min: 3, ..Storing::default() });
        assert_eq!(freed.pack_slots, 2, "two stacks, not their surplus");
    }

    /// #1574 (review of 48e12f72, P2, 2): a Home stack whose carry the healing tier
    /// lowered is withdrawn only to that many copies, and the split travels with it.
    #[test]
    fn a_withdrawal_takes_no_more_than_the_home_carry() {
        let mut st = state(29, 20, 200);
        st.core.cfg[BORG_TOWN_TARGET_DEPTH as usize] = 30;
        let kit = [KitItem { qty: 3, home_room: Some([1, 0, 3]), ..recall(Place::Home) }];
        let mut inp = input(&kit);
        inp.limits.weight = 40;
        let mut u = Utility::of(&st, &kit, false);
        let (out, _, copies) = dispositions_by(&inp, &mut u, &st, Storing::default());
        assert_eq!((out, copies), (vec![Disposition::Take], vec![1]), "one copy of three");
    }

    /// #859: a withdrawal from the Home leaves the departure room free.
    #[test]
    fn a_withdrawal_leaves_the_departure_room_free() {
        let mut st = state(29, 20, 200);
        st.core.cfg[BORG_TOWN_TARGET_DEPTH as usize] = 30;
        let kit = [recall(Place::Home)];
        let mut inp = input(&kit);
        inp.limits.weight = 40;
        let mut u = Utility::of(&st, &kit, false);
        assert_eq!(dispositions_by(&inp, &mut u, &st, Storing::default()).0, [Disposition::Take]);
        let mut u = Utility::of(&st, &kit, false);
        assert_eq!(dispositions_by(&inp, &mut u, &st,
            Storing { room: Room { weight: 40, slots: 0 }, ..Storing::default() }).0, [Disposition::Keep]);
    }

    /// #859: storing makes room for the Recall the reserve still needs on
    /// top of the departure room (a Borg with 20,000 gold at its allowance
    /// could not take a 0.5 lb scroll). Off with the room.
    #[test]
    fn storing_makes_room_for_the_recall_reserve_too() {
        let st = state(0, 1, 20);
        let recall = crate::borg_town_capability::NAMES.iter().position(|&n| n == "Recall").unwrap();
        let mut u = Utility::of(&st, &[], false);
        u.capability = Some(crate::borg_town_capability::Model { available: Vec::new(), packing: None,
            curves: (0..crate::borg_town_capability::NAMES.len()).map(|i| [i as i64, 0, UNIT, 0, 0]).collect(),
            supplies: vec![[5, 3, recall as i64, UNIT]] });
        u.recall_reserve = 1;
        let mut inp = input(&[]);
        inp.candidates = vec![crate::borg_town_stock::Candidate { shop: 5, slot: 3, kind: 1, tval: 0, sval: 0, price: 125,
            qty: 4, weight: 5, slots_cost: 1, stack_count: 0, class: 0 }];
        assert_eq!(storing_target(&inp, &u, Room { weight: 30, slots: 2 }), Room { weight: 35, slots: 3 });
        inp.revision = 21;
        inp.shop_overloaded = true;
        assert_eq!(storing_target(&inp, &u, Room { weight: 30, slots: 2 }), Room { weight: 30, slots: 3 });
        assert_eq!(storing_target(&inp, &u, Room::default()), Room::default());
    }

    /// #1151: the observed kit of a CL17 Gnome Mage at -12 speed (game 14,
    /// turn 9,221,029; borg-cemetery scenario
    /// mage-overweight-cursed-kit-9221204): 34 spare Wooden Torches of 5,000
    /// turns against a 20,000-turn reserve, a cursed Lochaber Axe {cursed,
    /// ??}, a Dagger {??} with no known curse, three Phase Door, a full Home,
    /// and 99.3 lb over the departure room with the shipped storing
    /// settings. Schema 20 keeps four torches and lets thirty go, and lets
    /// the axe go; the dagger, unknown and not known cursed, stays. Schema 19
    /// (the recorded visit) kept everything.
    #[test]
    fn an_overweight_mage_unloads_surplus_torches_and_a_cursed_spare() {
        use crate::borg_town_capability::{Model, NAMES, PACK};
        let light = NAMES.iter().position(|&n| n == "light turns").unwrap();
        let st = state(5, 17, 105);
        let torch_turns = 5000 * UNIT;
        let torches = KitItem { slot: 6, kind: 300, qty: 34, weight: 22, need: -1, reduction: 0,
            sell_shop: 0, fuel: torch_turns, ..recall(Place::Pack) };
        let axe = KitItem { slot: 20, kind: 301, qty: 1, weight: 250, need: -1, reduction: 0,
            sell_shop: -1, unknown: true, cursed_spare: true, ..recall(Place::Pack) };
        let dagger = KitItem { slot: 15, kind: 302, qty: 1, weight: 12, need: -1, reduction: 0,
            sell_shop: -1, unknown: true, ..recall(Place::Pack) };
        let phase = KitItem { slot: 5, kind: 303, qty: 3, weight: 5, need: index(Need::Escape) as i8,
            ..recall(Place::Pack) };
        let kit = [torches, axe, dagger, phase];
        let model = || {
            let mut curves: Vec<[i64; 5]> = (0..NAMES.len()).map(|i| [i as i64, 0, UNIT, 0, 0]).collect();
            curves[light] = [light as i64, 100 * UNIT, -4 * torch_turns, 34 * torch_turns, 0];
            Model { available: Vec::new(), packing: None, curves, supplies: vec![[PACK, 6, light as i64, torch_turns]] }
        };
        let shipped = Storing { only_overweight: true, room: Room { weight: 50, slots: 2 }, keep_min: 3,
            home_stack_limit: 2, ..Storing::default() };
        let solve = |revision: i64| {
            let mut inp = input(&kit);
            inp.revision = revision;
            inp.home_slots = 0;
            inp.limits.weight = -943;
            let mut u = Utility::of(&st, &kit, false);
            u.capability = Some(model());
            dispositions_by(&inp, &mut u, &st, shipped)
        };
        let (d, freed, copies) = solve(20);
        assert_eq!(d[0], Disposition::Sell, "the surplus torches go");
        assert_eq!(copies[0], 30, "four torches cover the 20,000-turn reserve");
        assert_eq!(d[1], Disposition::Drop, "the cursed spare goes");
        assert_eq!(d[2], Disposition::Keep, "an unknown item with no known curse stays");
        assert_eq!(freed.weight, 30 * 22 + 250);
        assert_eq!(freed.pack_slots, 1, "the torch stack keeps its slot");
        let (d, freed, _) = solve(19);
        assert_eq!(&d[..3], &[Disposition::Keep; 3], "the recorded visit kept the kit");
        assert_eq!(freed.weight, 0);
        // Within the allowance (only the departure room short) with a full
        // Home: no sale and no drop, the cursed spare is not junk yet.
        let mut inp = input(&kit);
        inp.revision = 20;
        inp.home_slots = 0;
        inp.limits.weight = 20;
        let mut u = Utility::of(&st, &kit, false);
        u.capability = Some(model());
        let (d, freed, _) = dispositions_by(&inp, &mut u, &st, shipped);
        assert_eq!(&d[..3], &[Disposition::Keep; 3], "nothing is sold or dropped within the allowance");
        assert_eq!(freed.weight, 0);
        // With room at Home, the surplus torches are stored (the cursed
        // spare is worth nothing there and goes).
        inp.home_slots = 5;
        inp.limits.weight = -943;
        let mut u = Utility::of(&st, &kit, false);
        u.capability = Some(model());
        let (d, _, copies) = dispositions_by(&inp, &mut u, &st, shipped);
        assert_eq!((d[0], copies[0]), (Disposition::Store, 30));
        assert_eq!(d[1], Disposition::Drop);
    }

    #[test]
    fn class_book_reserve_keeps_one_copy_and_allows_spares_to_be_sold() {
        let st = state(5, 17, 105);
        let book = KitItem { keep_last_book: true, need: -1, reduction: 0,
            proceeds: 100, ..recall(Place::Pack) };
        let solve = |kit: &[KitItem]| {
            let mut inp = input(kit);
            inp.home_slots = 0;
            let mut u = Utility::of(&st, kit, false);
            dispositions_with(&inp, &mut u, &st, true)
        };
        assert_eq!(solve(&[book]).0, [Disposition::Keep]);
        let (dispositions, freed, copies) = solve(&[KitItem { qty: 2, ..book }]);
        assert_eq!(dispositions, [Disposition::Sell]);
        assert_eq!(copies, [1]);
        assert_eq!(freed.gold, 50);
        let home = KitItem { place: Place::Home, ..book };
        let spare = KitItem { keep_last_book: false, gate_reserve: None, ..book };
        assert_eq!(solve(&[spare, home]).0, [Disposition::Sell, Disposition::Keep]);
        assert_eq!(solve(&[KitItem { qty: 2, sell_shop: -1, ..book }]).0, [Disposition::Keep]);
    }

    /// #1151 (review of #1155): selling for weight keeps every reserve. An
    /// overweight Borg with six Phase Door against a reserve of six, a full
    /// Home and `town_store_keep_min` 3 keeps all six (the excess rule sold
    /// three). Torches no shop buys drop only the copies past the light
    /// reserve, and an unsplittable stack with no buyer is not dropped
    /// for weight.
    #[test]
    fn selling_for_weight_keeps_every_reserve() {
        use crate::borg_town_capability::{Model, NAMES, PACK};
        let col = |name: &str| NAMES.iter().position(|&n| n == name).unwrap();
        let (phase, reserve, light) = (col("phase"), 61, col("light turns"));
        let st = state(5, 17, 105);
        let scrolls = KitItem { slot: 5, kind: 303, qty: 6, weight: 5, need: -1, reduction: 0,
            sell_shop: 5, ..recall(Place::Pack) };
        let model = |reserve_units: i64| {
            let mut curves: Vec<[i64; 5]> = (0..NAMES.len()).map(|i| [i as i64, 0, UNIT, 0, 0]).collect();
            curves[phase] = [phase as i64, 100 * UNIT, 10 * UNIT, 6 * UNIT, 0];
            curves[reserve] = [reserve as i64, 100 * UNIT, -reserve_units, 6 * UNIT, 0];
            Model { available: Vec::new(), packing: None, curves,
                supplies: vec![[PACK, 5, phase as i64, UNIT], [PACK, 5, reserve as i64, UNIT]] }
        };
        let shipped = Storing { only_overweight: true, room: Room { weight: 50, slots: 2 }, keep_min: 3,
            home_stack_limit: 2, ..Storing::default() };
        let solve = |kit: &[KitItem], m: Model| {
            let mut inp = input(kit);
            inp.revision = 20;
            inp.home_slots = 0;
            inp.limits.weight = -943;
            let mut u = Utility::of(&st, kit, false);
            u.capability = Some(m);
            dispositions_by(&inp, &mut u, &st, shipped)
        };
        let kit = [scrolls];
        let (d, freed, _) = solve(&kit, model(6 * UNIT));
        assert_eq!((d[0], freed.weight), (Disposition::Keep, 0), "the reserve of six stays");
        // A reserve of three: the floor covers it, so the three past it are excess.
        let (d, _, copies) = solve(&kit, model(3 * UNIT));
        assert_eq!((d[0], copies[0]), (Disposition::Sell, 3));
        // No buyer for a stack that the executor drops whole: not dropped for weight.
        let unsold = [KitItem { sell_shop: -1, ..scrolls }];
        let (d, _, _) = solve(&unsold, model(3 * UNIT));
        assert_ne!(d[0], Disposition::Drop, "a split drop would lose the floor");
        // Torches no shop buys: the copies past the light reserve are dropped.
        let torch_turns = 5000 * UNIT;
        let torches = [KitItem { slot: 6, kind: 300, qty: 34, weight: 22, need: -1, reduction: 0,
            sell_shop: -1, fuel: torch_turns, ..recall(Place::Pack) }];
        let mut curves: Vec<[i64; 5]> = (0..NAMES.len()).map(|i| [i as i64, 0, UNIT, 0, 0]).collect();
        curves[light] = [light as i64, 100 * UNIT, -4 * torch_turns, 34 * torch_turns, 0];
        let m = Model { available: Vec::new(), packing: None, curves, supplies: vec![[PACK, 6, light as i64, torch_turns]] };
        let (d, _, copies) = solve(&torches, m.clone());
        assert_eq!((d[0], copies[0]), (Disposition::Drop, 30));
        // Re-review of #1155: 1 lb over the allowance, one 2.2 lb torch covers
        // the deficit; the other 29 past the reserve stay.
        let mut inp = input(&torches);
        inp.revision = 20;
        inp.home_slots = 0;
        inp.limits.weight = -10;
        let mut u = Utility::of(&st, &torches, false);
        u.capability = Some(m);
        let (d, freed, copies) = dispositions_by(&inp, &mut u, &st, shipped);
        assert_eq!((d[0], copies[0], freed.weight), (Disposition::Drop, 1, 22));
        // Re-review of #1155: the reserve is the floor before the move is
        // priced. With room at Home, six Phase Door against a reserve of six
        // are not stored down to `town_store_keep_min`.
        let mut inp = input(&kit);
        inp.revision = 20;
        inp.home_slots = 5;
        inp.limits.weight = -943;
        let mut u = Utility::of(&st, &kit, false);
        u.capability = Some(model(6 * UNIT));
        let (d, freed, _) = dispositions_by(&inp, &mut u, &st, shipped);
        assert_eq!((d[0], freed.weight), (Disposition::Keep, 0), "the reserve is not stored");
        // Nine against a reserve of six, full Home: the three past it are
        // true surplus, sold for weight.
        let nine = [KitItem { qty: 9, ..scrolls }];
        let mut nine_model = model(6 * UNIT);
        nine_model.curves[reserve][3] = 9 * UNIT;
        nine_model.curves[phase][3] = 9 * UNIT;
        let (d, _, copies) = solve(&nine, nine_model);
        assert_eq!((d[0], copies[0]), (Disposition::Sell, 3));
        // Second re-review of #1155: seven Phase Door against a reserve of
        // six, no buyer, a full Home, within the allowance: the executor
        // would drop all seven, so the surplus copy is not planned as a drop.
        let seven = [KitItem { qty: 7, sell_shop: -1, ..scrolls }];
        let mut seven_model = model(6 * UNIT);
        seven_model.curves[reserve][3] = 7 * UNIT;
        seven_model.curves[phase][3] = 7 * UNIT;
        seven_model.curves[phase][1] = 0; // a copy past the reserve worth less than its burden
        for limit in [-943, 100] {
            let mut inp = input(&seven);
            inp.revision = 20;
            inp.home_slots = 0;
            inp.limits.weight = limit;
            let mut u = Utility::of(&st, &seven, false);
            u.capability = Some(seven_model.clone());
            let (d, _, _) = dispositions_by(&inp, &mut u, &st, shipped);
            assert_eq!(d[0], Disposition::Keep, "weight room {limit}");
        }
    }

    /// #859: the first Recall is urgent once the next trip reaches the dive
    /// gate and none is carried; never with the gate off.
    #[test]
    fn the_first_recall_is_urgent_at_the_dive_gate() {
        assert!(recall_gate_reached(5, 5, 0));
        assert!(recall_gate_reached(9, 5, 0));
        assert!(!recall_gate_reached(4, 5, 0), "the trip stays above the gate");
        assert!(!recall_gate_reached(5, 5, 1), "one is carried");
        assert!(!recall_gate_reached(5, 0, 0), "no gate");
    }

}

/// borg-reborn-rs (#984): the trip depth from which `recall_urgent` makes the
/// first Word of Recall urgent: `town_recall_urgent_depth`, or the dive gate
/// (`prepared_recall_depth`, #859) when it is 0. The dive gate itself is not
/// moved. 312081895 left town at 235 gold for a DL2 trip with none: above
/// the dive gate, the floor (`buy_recall_from_gold`) left no copy to buy,
/// and with the floor off the solve still spent the gold on other supplies.
fn urgent_recall_gate(urgent_depth: i32, dive_gate: i32) -> i32 {
    if urgent_depth > 0 { urgent_depth } else { dive_gate }
}

#[cfg(test)]
mod urgent_recall_depth_tests {
    use super::{recall_gate_reached, urgent_recall_gate};

    #[test]
    fn the_urgent_recall_depth_moves_only_the_urgent_gate() {
        assert_eq!(urgent_recall_gate(0, 5), 5, "0: the dive gate, as #859");
        assert_eq!(urgent_recall_gate(1, 5), 1);
        assert!(!recall_gate_reached(2, urgent_recall_gate(0, 5), 0), "today: a DL2 trip stays above the gate");
        assert!(recall_gate_reached(2, urgent_recall_gate(1, 5), 0), "from DL1: a DL2 trip with none carried (312081895)");
        assert!(!recall_gate_reached(2, urgent_recall_gate(1, 5), 1), "one is carried");
        assert!(!recall_gate_reached(0, urgent_recall_gate(1, 5), 0), "no trip into the dungeon");
    }
}

/// borg-reborn-rs (#1556): the make-way rule, on a model built by hand.
#[cfg(test)]
mod make_way_tests {
    use super::*;
    use crate::borg_town_capability::{Model, ACTION, ACTS_NOW, BLIND, CONFUSION, GATE, HEAL, HOME, IDLE, NAMES, PACK,
        PHASE, PHASE_RESERVE, PREP_CCW, RECALL, RECALL_RESERVE, ROD_READY, TELEPORT};
    use crate::borg_town_record::step;
    use crate::borg_town_record::PARAMS;
    use crate::borg_town_stock::Candidate;

    fn state() -> BorgState {
        let mut st = BorgState::default();
        st.core.cfg = crate::borg_init::BORG_SETTINGS.iter().map(|s| s.default_value).collect();
        st.borg.trait_ = vec![0; BI_MAX as usize];
        st.borg.trait_[BI_MAXDEPTH as usize] = 6;
        st.borg.trait_[BI_CLEVEL as usize] = 27;
        st.borg.trait_[BI_MAXHP as usize] = 250;
        st.borg.trait_[BI_CARRY as usize] = 2000;
        st
    }

    fn stack(slot: u8, kind: u32) -> KitItem {
        KitItem { home_role: Role::Device, home_room: None, protect_disposal: false, keep_last_book: false, gate_reserve: None,
            home_unwanted: false, home_limited: false, joins_pack: false, place: Place::Pack, slot, kind, qty: 1, weight: 15,
            need: -1, reduction: 0, serves: 0, power: 0, proceeds: 0, sell_shop: 5, unknown: false, unknown_flavour: false,
            just_bought: false, cursed_spare: false, fuel: 0, wear: [0, 0], pinned: false }
    }

    fn ware(shop: u8, slot: u8, kind: u32, price: i32) -> Candidate {
        Candidate { shop, slot, kind, tval: 0, sval: 0, price, qty: 5, weight: 4, slots_cost: 1, stack_count: 0, class: 0 }
    }

    /// Curves for every row, all off; then `rows` as [id, weight, demand].
    fn model(rows: &[(usize, i64, i64)], supplies: &[[i64; 4]]) -> Model {
        let mut curves: Vec<[i64; 5]> = (0..NAMES.len() as i64).map(|i| [i, 0, 0, 0, 0]).collect();
        for &(id, weight, demand) in rows { curves[id][1] = weight; curves[id][2] = demand; }
        for s in supplies.iter().filter(|s| s[0] == PACK) { curves[s[2] as usize][3] += s[3]; }
        for s in supplies.iter().filter(|s| s[0] == HOME) { curves[s[2] as usize][4] += s[3]; }
        Model { available: Vec::new(), packing: None, curves, supplies: supplies.to_vec() }
    }

    fn input<'a>(kit: &'a [KitItem], candidates: Vec<Candidate>, model: &'a Model) -> StepInput<'a> {
        StepInput { carry: None, departure: false, shop_overloaded: false, storing: None, revision: 23, capability: Some(model), utility: true,
            black_market_reserve: 0, black_market_percentage: -1, candidates, facts: &[], tryon: &[],
            limits: Limits { gold: 1000, pack_slots: 0, weight: 1000 }, urgent: Vec::new(),
            params: [0; PARAMS], traits: &[], power: 0, carried: &[], cure_spell: false, reads_now: false, kit, home_slots: 5 }
    }

    fn decide(inp: &StepInput, model: &Model, on: bool) -> (Vec<Disposition>, Freed) {
        let st = state();
        let mut u = Utility::of(&st, inp.kit, false);
        u.capability = Some(model.clone());
        u.space_weight = 0;
        u.home_discount = 0;
        u.gold_weight = 0;
        let storing = Storing { only_overweight: true, make_way: on, ..Storing::default() };
        let (out, freed, _) = dispositions_by(inp, &mut u, &st, storing);
        (out, freed)
    }

    const U: i64 = UNIT;
    /// The recorded kit (#1556): a Staff and a Rod of Curing, a Phase Door stack,
    /// no Cure Critical Wounds, a full pack; the Alchemist sells the potion.
    fn curing(staff: i64, rod: i64) -> Model {
        model(&[(PREP_CCW, 2000, -2 * U), (BLIND, 400, U), (CONFUSION, 400, U), (HEAL, 300, 60 * U), (PHASE, 300, U)],
            &[[PACK, 0, BLIND as i64, staff], [PACK, 0, CONFUSION as i64, staff], [PACK, 0, ACTION as i64, ACTS_NOW],
              [PACK, 1, BLIND as i64, rod], [PACK, 1, CONFUSION as i64, rod], [PACK, 1, ACTION as i64, ROD_READY],
              [PACK, 2, PHASE as i64, 5 * U],
              [5, 0, PREP_CCW as i64, U], [5, 0, BLIND as i64, U], [5, 0, CONFUSION as i64, U], [5, 0, HEAL as i64, 60 * U]])
    }

    #[test]
    fn a_redundant_curing_stack_gives_way_to_cure_critical_wounds() {
        let kit = [stack(0, 1), stack(1, 2), stack(2, 3)];
        let m = curing(6 * U, U);
        let inp = input(&kit, vec![ware(5, 0, 9, 200)], &m);
        let (out, _) = decide(&inp, &m, false);
        assert_eq!(out, [Disposition::Keep; 3], "off: the full pack keeps both");
        let (out, freed) = decide(&inp, &m, true);
        assert_eq!(out, [Disposition::Keep, Disposition::Store, Disposition::Keep],
            "the stack that adds least to the shared need goes to the Home; Phase Door, unique, stays");
        assert_eq!((freed.pack_slots, freed.home_slots), (1, -1));
        // Review of 7c8caf28 (P2): a rod never stands in for the staff the urgent
        // blindness and confusion routines use, even when it covers more: the rod
        // is the one that can go.
        let m = curing(U, 6 * U);
        let (out, _) = decide(&input(&kit, vec![ware(5, 0, 9, 200)], &m), &m, true);
        assert_eq!(out, [Disposition::Keep, Disposition::Store, Disposition::Keep]);
    }

    #[test]
    fn only_a_stack_that_can_act_now_covers_another() {
        let kit = [stack(0, 1), stack(1, 2), stack(2, 3)];
        // An empty staff (slot 0) covers nothing, and acts no more than a rod: the
        // ready rod covers it, so the empty staff is the one that goes.
        let mut m = curing(6 * U, U);
        m.supplies.retain(|r| !(r[0] == PACK && r[1] == 0 && r[2] == ACTION as i64));
        m.supplies.push([PACK, 0, ACTION as i64, IDLE]);
        assert!(!m.covers((PACK, 0), (PACK, 1)) && m.covers((PACK, 1), (PACK, 0)));
        assert_eq!(decide(&input(&kit, vec![ware(5, 0, 9, 200)], &m), &m, true).0,
            [Disposition::Store, Disposition::Keep, Disposition::Keep]);
        // A charging rod covers nothing either, a ready rod another rod.
        let rods = |first: i64| {
            let mut m = curing(6 * U, U);
            m.supplies.retain(|r| r[2] != ACTION as i64);
            m.supplies.extend([[PACK, 0, ACTION as i64, first], [PACK, 1, ACTION as i64, ROD_READY]]);
            m
        };
        assert!(rods(ROD_READY).covers((PACK, 0), (PACK, 1)), "a ready rod covers a rod");
        assert!(!rods(IDLE).covers((PACK, 0), (PACK, 1)), "a charging rod does not");
        assert!(!rods(ROD_READY).covers((PACK, 1), (PACK, 2)), "a rod does not cover a staff, wand or consumable");
        assert_eq!(rods(IDLE).redundant_pack_stack(&[(0, 1), (1, 1)], &[0, 1, 2]), Some(0),
            "the dungeon: the charging rod is covered by the ready one, not the other way round");
    }

    /// Steps the full plan (purchases included) with the make-way rule on.
    fn plan(inp: &StepInput, model: &Model) -> crate::borg_town_record::StepOutput {
        let storing = Storing { only_overweight: true, make_way: true, ..Storing::default() };
        let inp = StepInput { carry: None, storing: Some(storing), capability: Some(model), candidates: inp.candidates.clone(), urgent: Vec::new(), ..*inp };
        step(&inp)
    }

    #[test]
    fn a_stack_gives_way_only_when_the_plan_acquires_the_supply() {
        let kit = [stack(0, 1), stack(1, 2), stack(2, 3)];
        let m = curing(6 * U, U);
        let bought = |out: &crate::borg_town_record::StepOutput| out.solution.chosen.iter().enumerate()
            .any(|(g, &o)| out.groups[g].options[o].picks.iter().any(|&(i, n)| i == 0 && n > 0));
        let inp = input(&kit, vec![ware(5, 0, 9, 200)], &m);
        let out = plan(&inp, &m);
        assert_eq!(out.dispositions, [Disposition::Keep, Disposition::Store, Disposition::Keep]);
        assert!(bought(&out), "the potion is in the plan");
        // The potion is too heavy for the allowance: the solver cannot buy it, so
        // the rod stays (review of 7c8caf28, P1).
        let mut heavy = input(&kit, vec![Candidate { weight: 5000, ..ware(5, 0, 9, 200) }], &m);
        heavy.limits.weight = 100;
        let out = plan(&heavy, &m);
        assert_eq!(out.dispositions, [Disposition::Keep; 3]);
        assert!(!bought(&out));
    }

    #[test]
    fn a_home_source_is_taken_into_the_slot_made_for_it() {
        let home = KitItem { place: Place::Home, slot: 4, kind: 9, qty: 2, ..stack(4, 9) };
        let kit = [stack(0, 1), stack(1, 2), stack(2, 3), home];
        let mut m = curing(6 * U, U);
        m.supplies.extend([[HOME, 4, PREP_CCW as i64, U], [HOME, 4, BLIND as i64, U], [HOME, 4, CONFUSION as i64, U]]);
        let inp = input(&kit, Vec::new(), &m);
        let mut out = plan(&inp, &m);
        assert_eq!(out.dispositions, [Disposition::Keep, Disposition::Store, Disposition::Keep, Disposition::Take]);
        // With the Home stack's withdrawal blocked by weight, nothing moves.
        let mut heavy_kit = kit;
        heavy_kit[3].weight = 5000;
        let mut heavy = input(&heavy_kit, Vec::new(), &m);
        heavy.limits.weight = 100;
        out = plan(&heavy, &m);
        assert_eq!(out.dispositions, [Disposition::Keep; 4]);
    }

    #[test]
    fn an_unrelated_acquisition_does_not_validate_the_exchange() {
        // Re-review of 6870cb44 (P1): the rod is stored for a Cure Critical Wounds
        // that only fits once it is gone. The Home ration (food short too) takes the
        // weight first, so the solver cannot buy the potion: the ration is not the
        // exchange's supply, so the rod stays.
        let food = GATE + 1;
        let mut m = curing(6 * U, U);
        m.curves[food] = [food as i64, 2000, -U, 0, 0];
        m.supplies.extend([[HOME, 4, food as i64, U]]);
        let ration = KitItem { place: Place::Home, slot: 4, kind: 20, weight: 30, joins_pack: true, ..stack(4, 20) };
        let kit = [stack(0, 1), stack(1, 2), stack(2, 3), ration];
        let mut inp = input(&kit, vec![Candidate { weight: 40, ..ware(5, 0, 9, 200) }], &m);
        inp.limits.weight = 30;
        let out = plan(&inp, &m);
        assert_eq!(out.dispositions[1], Disposition::Keep, "the rod stays: {:?}", out.dispositions);
        assert!(out.made_way.is_none());
    }

    #[test]
    fn a_blocked_urgent_supply_can_have_a_stack_give_way() {
        // Re-review of 6870cb44 (P2): an urgent ration whose slot the full pack
        // does not have (the budget took it: -1 slot) and whose food it already
        // counted. Judged without that credit, the redundant rod makes the room.
        let food = GATE + 1;
        let mut m = curing(6 * U, U);
        m.curves[food] = [food as i64, 2000, -U, 0, 0];
        m.supplies.extend([[1, 0, food as i64, U]]);
        let kit = [stack(0, 1), stack(1, 2), stack(2, 3)];
        let mut inp = input(&kit, vec![ware(1, 0, 20, 3)], &m);
        inp.urgent = vec![crate::borg_town_budget::UrgentPurchase { candidate: 0, needs: vec![Need::Food] }];
        inp.limits.pack_slots = -1;
        let storing = Storing { only_overweight: true, make_way: true, ..Storing::default() };
        let inp = StepInput { carry: None, storing: Some(storing), ..inp };
        let out = step(&inp);
        assert_eq!(out.dispositions, [Disposition::Keep, Disposition::Store, Disposition::Keep]);
        assert!(matches!(out.made_way.as_ref().map(|p| p.source), Some(crate::borg_town_utility::WaySource::Urgent(0))));
        let off = StepInput { carry: None, storing: Some(Storing { make_way: false, ..storing }), ..inp };
        assert_eq!(step(&off).dispositions, [Disposition::Keep; 3], "off: both stay");
    }

    #[test]
    fn weight_is_room_too() {
        // Owner, 2026-11-29: "weight is an where you also choose to make room": two
        // staves doing the same thing, no Cure Critical Wounds, slots free but no
        // weight left for the potion: one staff goes.
        let mut m = curing(6 * U, U);
        m.supplies.retain(|r| r[2] != ACTION as i64);
        m.supplies.extend([[PACK, 0, ACTION as i64, ACTS_NOW], [PACK, 1, ACTION as i64, ACTS_NOW]]);
        let staff = |slot, kind| KitItem { weight: 50, ..stack(slot, kind) };
        let kit = [staff(0, 1), staff(1, 2), stack(2, 3)];
        let mut inp = input(&kit, vec![ware(5, 0, 9, 200)], &m);
        inp.limits.pack_slots = 5;
        inp.limits.weight = 2;
        let out = plan(&inp, &m);
        assert_eq!(out.dispositions, [Disposition::Keep, Disposition::Store, Disposition::Keep]);
        let net = &out.made_way.as_ref().unwrap().net;
        assert!(net.len() > 2 && net[2] > 0, "two potions fit once a staff is gone: {net:?}");
        // With the weight room, nothing goes.
        inp.limits.weight = 1000;
        assert_eq!(plan(&inp, &m).dispositions, [Disposition::Keep; 3]);
    }

    #[test]
    fn a_home_supply_the_weight_cap_hid_can_be_made_room_for() {
        // Review of 04165184 (P2): 0.2 lb free, Cure Critical Wounds at the Home at
        // 0.4 lb a potion, a kind the Home stack limit governs (so the withdrawal
        // is sized by the kit row's copies). The row records the copies before the
        // live weight cap; storing a 5 lb staff lets them fit, so the staff goes and
        // the potions are taken.
        let mut m = curing(6 * U, U);
        m.supplies.retain(|r| r[2] != ACTION as i64);
        m.supplies.extend([[PACK, 0, ACTION as i64, ACTS_NOW], [PACK, 1, ACTION as i64, ACTS_NOW],
            [HOME, 4, PREP_CCW as i64, U], [HOME, 4, HEAL as i64, 60 * U]]);
        let staff = |slot, kind| KitItem { weight: 50, ..stack(slot, kind) };
        let potions = |acquire| KitItem { place: Place::Home, slot: 4, kind: 9, qty: 3, weight: 4, joins_pack: false,
            home_limited: true, home_room: Some([3, 3, acquire]), ..stack(4, 9) };
        let storing = Storing { only_overweight: true, make_way: true, home_stack_limit: 2, keep_min: 3, ..Storing::default() };
        let run = |kit: &[KitItem]| {
            let mut inp = input(kit, Vec::new(), &m);
            inp.limits.pack_slots = 5;
            inp.limits.weight = 2;
            step(&StepInput { storing: Some(storing), capability: Some(&m), ..inp }).dispositions
        };
        let kit = [staff(0, 1), staff(1, 2), stack(2, 3), potions(3)];
        assert_eq!(run(&kit), [Disposition::Keep, Disposition::Store, Disposition::Keep, Disposition::Take]);
        // The old snapshot, capped by the live weight (no copy fits): nothing moves.
        let capped = [kit[0], kit[1], kit[2], potions(0)];
        assert_eq!(run(&capped), [Disposition::Keep; 4]);
        // Re-review of b02223d6 (P2): a full pack (no slot now, the native carry
        // capacity 0 before the fix) whose plan frees one: the row records the
        // stack as carriable once a slot frees, and the exchange stands.
        let full = |carry| [kit[0], kit[1], kit[2], KitItem { home_room: Some([carry, 0, 3]), ..potions(3) }];
        let run_full = |kit: &[KitItem]| {
            let mut inp = input(kit, Vec::new(), &m);
            inp.limits.pack_slots = 0;
            inp.limits.weight = 2;
            step(&StepInput { storing: Some(storing), capability: Some(&m), ..inp }).dispositions
        };
        assert_eq!(run_full(&full(3)), [Disposition::Keep, Disposition::Store, Disposition::Keep, Disposition::Take]);
        assert_eq!(run_full(&full(0)), [Disposition::Keep; 4], "the old row: nothing moves");
        // Re-review of #1561 at 2f6cd3c5 (P2): one copy fits now by merging (merge 1),
        // but the freed slot takes the whole stack. The row records the stack's
        // copies as carriable (not the merge's one), and all three are taken.
        let merging = |carry| [kit[0], kit[1], kit[2], KitItem { home_room: Some([carry, 1, 3]), ..potions(3) }];
        let run_copies = |kit: &[KitItem]| {
            let mut inp = input(kit, Vec::new(), &m);
            inp.limits.pack_slots = 0;
            inp.limits.weight = 2;
            let out = step(&StepInput { storing: Some(storing), capability: Some(&m), ..inp });
            (out.dispositions, out.copies)
        };
        let (dispositions, copies) = run_copies(&merging(3));
        assert_eq!(dispositions, [Disposition::Keep, Disposition::Store, Disposition::Keep, Disposition::Take]);
        assert_eq!(copies[3], 3, "the whole stack, through the freed slot");
        assert_eq!(run_copies(&merging(1)).1[3], 1, "the old row: the merge's one copy");
        // An unavailable Home stack (the old weight-capped `available` row) is
        // skipped whatever the plan frees.
        let mut blocked = m.clone();
        blocked.available.push([7, 4, 0]);
        let mut inp = input(&kit, Vec::new(), &blocked);
        inp.limits.pack_slots = 5;
        inp.limits.weight = 2;
        assert_eq!(step(&StepInput { storing: Some(storing), capability: Some(&blocked), ..inp }).dispositions, [Disposition::Keep; 4]);
    }

    #[test]
    fn an_offer_the_weight_cap_cut_can_still_be_made_room_for() {
        // Re-review of 75fc7129 (P1): with `town_shop_overloaded` 2 the live adapter
        // offers only what fits the current weight (here none); the model marks
        // the five copies on sale (`OFFER`). The staff gives way and the potions are
        // bought, as many as the freed weight allows.
        let mut m = curing(6 * U, U);
        m.supplies.retain(|r| r[2] != ACTION as i64);
        m.supplies.extend([[PACK, 0, ACTION as i64, ACTS_NOW], [PACK, 1, ACTION as i64, ACTS_NOW]]);
        m.mark_offer(5, 0, 5);
        assert_eq!(m.offer(5, 0), 5);
        let staff = |slot, kind| KitItem { weight: 50, ..stack(slot, kind) };
        let kit = [staff(0, 1), staff(1, 2), stack(2, 3)];
        let mut inp = input(&kit, vec![Candidate { qty: 0, ..ware(5, 0, 9, 200) }], &m);
        inp.limits.pack_slots = 5;
        inp.limits.weight = 2;
        let out = plan(&inp, &m);
        assert_eq!(out.dispositions, [Disposition::Keep, Disposition::Store, Disposition::Keep]);
        let bought: i32 = out.solution.chosen.iter().enumerate()
            .flat_map(|(g, &o)| out.groups[g].options[o].picks.clone()).filter(|&(i, _)| i == 0).map(|(_, n)| n).sum();
        assert!(bought >= 1, "the potion is bought after the staff goes");
        // Without the marker the offer is invisible: nothing moves.
        let mut unmarked = m.clone();
        unmarked.supplies.retain(|r| r[2] != crate::borg_town_capability::OFFER as i64);
        assert_eq!(plan(&input(&kit, vec![Candidate { qty: 0, ..ware(5, 0, 9, 200) }], &unmarked), &unmarked).dispositions,
            [Disposition::Keep; 3]);
    }

    #[test]
    fn a_blocked_urgent_home_supply_can_have_a_stack_give_way() {
        // Re-review of 75fc7129 (P2): the urgent budget chose a free ration from the
        // Home (shop 7); the full pack has no slot for it.
        let food = GATE + 1;
        let mut m = curing(6 * U, U);
        m.curves[food] = [food as i64, 2000, -U, 0, 0];
        m.supplies.extend([[7, 4, food as i64, U]]);
        let ration = KitItem { place: Place::Home, slot: 4, kind: 20, ..stack(4, 20) };
        let kit = [stack(0, 1), stack(1, 2), stack(2, 3), ration];
        let mut inp = input(&kit, vec![Candidate { price: 0, ..ware(7, 4, 20, 0) }], &m);
        inp.urgent = vec![crate::borg_town_budget::UrgentPurchase { candidate: 0, needs: vec![Need::Food] }];
        inp.limits.pack_slots = -1;
        let storing = Storing { only_overweight: true, make_way: true, ..Storing::default() };
        let inp = StepInput { carry: None, storing: Some(storing), ..inp };
        let out = step(&inp);
        assert_eq!(out.dispositions[1], Disposition::Store, "{:?}", out.dispositions);
        assert!(matches!(out.made_way.as_ref().map(|p| p.source), Some(crate::borg_town_utility::WaySource::Urgent(0))));
    }

    #[test]
    fn each_gate_requirement_has_its_own_row() {
        // Food and the cures are both short. Rations on sale join the carried
        // stack; the Cure Light Wounds potion needs a slot and still gets one.
        let food = GATE + 1;
        let cures = GATE + 4;
        let m = model(&[(food, 2000, -4 * U), (cures, 2000, -U), (BLIND, 400, U), (CONFUSION, 400, U), (HEAL, 1, 60 * U)],
            &[[PACK, 0, BLIND as i64, 6 * U], [PACK, 0, CONFUSION as i64, 6 * U],
              [PACK, 1, BLIND as i64, U], [PACK, 1, CONFUSION as i64, U],
              [1, 0, food as i64, U], [5, 0, HEAL as i64, 20 * U], [5, 0, cures as i64, U]]);
        let kit = [stack(0, 1), stack(1, 2)];
        let ration = Candidate { slots_cost: 0, ..ware(1, 0, 20, 3) };
        let inp = input(&kit, vec![ration, ware(5, 0, 21, 20)], &m);
        assert_eq!(decide(&inp, &m, true).0, [Disposition::Keep, Disposition::Store]);
        // A cure fills only the cures' one missing copy, not the food's four.
        assert_eq!(m.gate_bonus(5, 0, 4), m.gate_bonus(5, 0, 1));
    }

    #[test]
    fn nothing_gives_way_when_the_fundamental_need_is_met_or_has_no_source() {
        let kit = [stack(0, 1), stack(1, 2), stack(2, 3)];
        let mut m = curing(6 * U, U);
        let inp = input(&kit, Vec::new(), &m);
        assert_eq!(decide(&inp, &m, true).0, [Disposition::Keep; 3], "nothing on sale");
        let mut poor = input(&kit, vec![ware(5, 0, 9, 200)], &m);
        poor.limits.gold = 100;
        assert_eq!(decide(&poor, &m, true).0, [Disposition::Keep; 3], "not affordable");
        let mut joins = ware(5, 0, 9, 200);
        joins.slots_cost = 0;
        assert_eq!(decide(&input(&kit, vec![joins], &m), &m, true).0, [Disposition::Keep; 3], "it stacks: no room needed");
        m.curves[PREP_CCW][3] = 2 * U;
        assert_eq!(decide(&input(&kit, vec![ware(5, 0, 9, 200)], &m), &m, true).0, [Disposition::Keep; 3], "met");
        let m = curing(6 * U, U);
        let mut leaving = input(&kit, vec![ware(5, 0, 9, 200)], &m);
        leaving.departure = true;
        assert_eq!(decide(&leaving, &m, true).0, [Disposition::Keep; 3], "not on departure");
        let mut room = input(&kit, vec![ware(5, 0, 9, 200)], &m);
        room.limits.pack_slots = 1;
        assert_eq!(decide(&room, &m, true).0, [Disposition::Keep; 3], "a slot is already free");
    }

    #[test]
    fn a_distinct_capability_or_enough_coverage_keeps_the_second_stack() {
        let kit = [stack(0, 1), stack(1, 2), stack(2, 3)];
        // The rod cures blindness only, the staff confusion too: neither is
        // covered by the other alone... the rod is (by the staff), so it goes.
        let mut m = curing(6 * U, U);
        m.supplies.retain(|s| !(s[0] == PACK && s[1] == 1 && s[2] == CONFUSION as i64));
        m.curves[CONFUSION][3] = 6 * U;
        let (out, _) = decide(&input(&kit, vec![ware(5, 0, 9, 200)], &m), &m, true);
        assert_eq!(out, [Disposition::Keep, Disposition::Store, Disposition::Keep], "the staff has confusion of its own");
        // Each has a capability the other lacks: both stay.
        let mut m = curing(6 * U, U);
        m.supplies.retain(|s| !(s[0] == PACK && s[1] == 0 && s[2] == BLIND as i64)
            && !(s[0] == PACK && s[1] == 1 && s[2] == CONFUSION as i64));
        m.curves[BLIND][3] = U;
        m.curves[CONFUSION][3] = 6 * U;
        assert_eq!(decide(&input(&kit, vec![ware(5, 0, 9, 200)], &m), &m, true).0, [Disposition::Keep; 3]);
        // The second stack adds more than the missing supply would: kept.
        let mut m = curing(6 * U, 6 * U);
        m.curves[PREP_CCW][1] = 1;
        for row in [BLIND, CONFUSION] { m.curves[row][1] = 100_000; }
        assert_eq!(decide(&input(&kit, vec![ware(5, 0, 9, 200)], &m), &m, true).0, [Disposition::Keep; 3]);
    }

    #[test]
    fn a_full_home_sells_or_drops_the_stack_that_gives_way() {
        let kit = [stack(0, 1), stack(1, 2), stack(2, 3)];
        let m = curing(6 * U, U);
        let mut inp = input(&kit, vec![ware(5, 0, 9, 200)], &m);
        inp.home_slots = 0;
        let (out, freed) = decide(&inp, &m, true);
        assert_eq!(out, [Disposition::Keep, Disposition::Sell, Disposition::Keep]);
        assert_eq!((freed.pack_slots, freed.home_slots), (1, 0));
        let kit = [stack(0, 1), KitItem { sell_shop: -1, ..stack(1, 2) }, stack(2, 3)];
        let mut inp = input(&kit, vec![ware(5, 0, 9, 200)], &m);
        inp.home_slots = 0;
        assert_eq!(decide(&inp, &m, true).0[1], Disposition::Drop, "no shop buys it");
        // A weaker Home stack cannot make the Home's room: it leaves the Home
        // only through the pack (`home_disposal_copies`), which has no slot.
        // The stack that gives way is sold.
        let junk = KitItem { place: Place::Home, home_role: Role::Renewable, slot: 0, kind: 77, ..stack(0, 77) };
        let kit = [stack(0, 1), stack(1, 2), stack(2, 3), junk];
        let mut inp = input(&kit, vec![ware(5, 0, 9, 200)], &m);
        inp.home_slots = 0;
        assert_eq!(decide(&inp, &m, true).0, [Disposition::Keep, Disposition::Sell, Disposition::Keep, Disposition::Keep]);
    }

    #[test]
    fn another_pair_gives_way_to_another_fundamental_supply() {
        // A Scroll and a Staff of Teleportation, and no Word of Recall: the
        // General Store sells one.
        let m = model(&[(RECALL_RESERVE, 2000, -U), (RECALL, 500, U), (TELEPORT, 400, U), (PHASE, 300, U)],
            &[[PACK, 0, TELEPORT as i64, 2 * U], [PACK, 1, TELEPORT as i64, 8 * U], [PACK, 2, PHASE as i64, 5 * U],
              [1, 3, RECALL_RESERVE as i64, U], [1, 3, RECALL as i64, U]]);
        let kit = [stack(0, 1), stack(1, 2), stack(2, 3)];
        let inp = input(&kit, vec![ware(1, 3, 9, 150)], &m);
        assert_eq!(decide(&inp, &m, true).0, [Disposition::Store, Disposition::Keep, Disposition::Keep]);
        assert_eq!(decide(&inp, &m, false).0, [Disposition::Keep; 3]);
    }

    #[test]
    fn the_held_slot_is_not_refilled_from_home() {
        // One slot free, Cure Critical Wounds short and on sale: a Home stack
        // that adds something else is not taken into that slot.
        let home = KitItem { place: Place::Home, slot: 4, kind: 50, ..stack(4, 50) };
        let kit = [stack(2, 3), home];
        let mut m = curing(0, 0);
        m.supplies.push([HOME, 4, PHASE as i64, 5 * U]);
        m.curves[PHASE][4] = 5 * U;
        m.curves[PHASE][1] = 100_000;
        let mut inp = input(&kit, vec![ware(5, 0, 9, 200)], &m);
        inp.limits.pack_slots = 1;
        assert_eq!(decide(&inp, &m, false).0, [Disposition::Keep, Disposition::Take], "off: taken");
        assert_eq!(decide(&inp, &m, true).0, [Disposition::Keep, Disposition::Keep], "on: the slot waits for the potion");
        // A Home stack of the short supply itself is taken.
        let mut ccw = m.clone();
        ccw.supplies.push([HOME, 4, PREP_CCW as i64, U]);
        let mut inp = input(&kit, vec![ware(5, 0, 9, 200)], &ccw);
        inp.limits.pack_slots = 1;
        assert_eq!(decide(&inp, &ccw, true).0, [Disposition::Keep, Disposition::Take]);
    }

    #[test]
    fn the_depth_gate_consumables_are_fundamental_and_the_phase_reserve_is_not() {
        // The planned trip's gate lacks two cures (`GATE`, frozen by the model):
        // a Potion of Cure Light Wounds on sale counts, and its own small healing
        // value would not outweigh the curing stack, the gate's worth does.
        let m = model(&[(GATE, 2000, -2 * U), (BLIND, 400, U), (CONFUSION, 400, U), (HEAL, 1, 60 * U), (PHASE, 300, U)],
            &[[PACK, 0, BLIND as i64, 6 * U], [PACK, 0, CONFUSION as i64, 6 * U],
              [PACK, 1, BLIND as i64, U], [PACK, 1, CONFUSION as i64, U], [PACK, 2, PHASE as i64, 5 * U],
              [5, 0, HEAL as i64, 20 * U], [5, 0, GATE as i64, U]]);
        let kit = [stack(0, 1), stack(1, 2), stack(2, 3)];
        let inp = input(&kit, vec![ware(5, 0, 9, 20)], &m);
        assert_eq!(decide(&inp, &m, true).0, [Disposition::Keep, Disposition::Store, Disposition::Keep]);
        let mut no_gate = m.clone();
        no_gate.curves[GATE][1] = 0;
        assert_eq!(decide(&input(&kit, vec![ware(5, 0, 9, 20)], &no_gate), &no_gate, true).0, [Disposition::Keep; 3],
            "without the gate the potion is worth less than the stack");
        // A short Phase Door reserve frees no slot (owner: "Phase Door: No").
        let phase = model(&[(PHASE_RESERVE, 5000, -3 * U), (BLIND, 400, U), (CONFUSION, 400, U)],
            &[[PACK, 0, BLIND as i64, 6 * U], [PACK, 0, CONFUSION as i64, 6 * U],
              [PACK, 1, BLIND as i64, U], [PACK, 1, CONFUSION as i64, U],
              [1, 0, PHASE_RESERVE as i64, U]]);
        let kit = [stack(0, 1), stack(1, 2)];
        assert_eq!(decide(&input(&kit, vec![ware(1, 0, 9, 15)], &phase), &phase, true).0, [Disposition::Keep; 2]);
    }

    #[test]
    fn the_dungeon_drops_the_covered_stack_while_a_fundamental_supply_is_short() {
        let m = curing(6 * U, U);
        let all = [(0, 1), (1, 1), (2, 1)];
        assert_eq!(m.redundant_pack_stack(&all, &[0, 1, 2]), Some(1), "the rod adds least");
        assert_eq!(m.redundant_pack_stack(&[(0, 1), (2, 1)], &[0, 1, 2]), None,
            "the rod protected: the staff stays, a rod does not stand in for it");
        assert_eq!(m.redundant_pack_stack(&[(2, 1)], &[0, 1, 2]), None, "Phase Door is no one else's");
        let mut met = m.clone();
        met.curves[PREP_CCW][3] = 2 * U;
        assert_eq!(met.redundant_pack_stack(&all, &[0, 1, 2]), None, "nothing short: the power scan decides");
    }
}

/// borg-reborn-rs (#1577): the carry cost in the planner: no weight limit,
/// the load priced by the speed it costs, removals rewarded by the speed they
/// regain, once, and stacks shed together when only together they cross a band.
#[cfg(test)]
mod carry_tests {
    use super::*;
    use crate::borg_headers::borg_trait_h::{BI_CLEVEL, BI_MAX, BI_MAXDEPTH, BI_MAXHP};
    use crate::borg_town_carry::Carry;
    use crate::borg_town_record::{step, StepInput, WareFact, PARAMS};
    use crate::borg_town_stock::Candidate;

    /// C = 2000: no point lost up to 1199 tenths, one from 1200, two from 1400.
    const LIMIT: i32 = 2000;

    fn traits(weight: i32) -> Vec<i32> {
        let mut t = vec![0; BI_MAX as usize];
        t[BI_MAXDEPTH as usize] = 9;
        t[BI_CLEVEL as usize] = 20;
        t[BI_MAXHP as usize] = 160;
        t[BI_CARRY as usize] = LIMIT;
        t[BI_WEIGHT as usize] = weight;
        t
    }

    fn state(weight: i32) -> BorgState {
        let mut st = BorgState::default();
        st.core.cfg = crate::borg_init::BORG_SETTINGS.iter().map(|s| s.default_value).collect();
        st.borg.trait_ = traits(weight);
        st
    }

    /// Strength 18/00: C = 2000.
    fn carry(unit: i64) -> Option<Carry> { Some(Carry { unit, growth: 200, pivot: 110, top: 110, strength: 18, strength_add: 0 }) }

    fn input<'a>(kit: &'a [KitItem], traits: &'a [i32], carry: Option<Carry>) -> StepInput<'a> {
        StepInput { carry, departure: false, shop_overloaded: false, storing: None, revision: 7, capability: None, utility: true,
            black_market_reserve: 0, black_market_percentage: -1, candidates: Vec::new(), facts: &[], tryon: &[],
            // Over the old allowance: C / 2 - W is negative in every case below.
            limits: Limits { gold: 1000, pack_slots: 15, weight: -100 }, urgent: Vec::new(),
            params: town_params(), traits, power: 0, carried: &[], cure_spell: false, reads_now: false, kit, home_slots: 20 }
    }

    /// The town settings at their compiled defaults, as a record carries them.
    fn town_params() -> [i64; PARAMS] {
        let first = crate::borg_headers::borg_h::BORG_TOWN_PLAN as usize;
        std::array::from_fn(|i| i64::from(crate::borg_init::BORG_SETTINGS[first + i].default_value))
    }

    fn stack(slot: u8, kind: u32, qty: i32, weight: i32) -> KitItem {
        KitItem { home_role: Default::default(), home_room: None, keep_last_book: false, gate_reserve: None, protect_disposal: false,
            home_unwanted: false, home_limited: false, joins_pack: false, place: Place::Pack, slot, kind, qty, weight,
            need: -1, reduction: 0, serves: 0, power: 50_000, proceeds: 0, sell_shop: 4,
            unknown: false, unknown_flavour: false, just_bought: false, cursed_spare: false, fuel: 0, wear: [0, 0], pinned: false }
    }

    fn storing() -> Storing { Storing { only_overweight: true, ..Storing::default() } }

    fn shed(kit: &[KitItem], weight: i32, unit: i64) -> Vec<Disposition> {
        let st = state(weight);
        let t = traits(weight);
        let inp = input(kit, &t, carry(unit));
        let mut u = Utility::of(&st, kit, false);
        dispositions_by(&inp, &mut u, &st, storing()).0
    }

    /// Past the old allowance a kit that loses no speed keeps everything; the
    /// same kit without the carry cost stores for the allowance.
    #[test]
    fn crossing_the_old_allowance_alone_moves_nothing() {
        let kit = [stack(0, 50, 3, 20)];
        assert_eq!(shed(&kit, 1150, 1_000_000 * UNIT), [Disposition::Keep], "1150 loses no point");
        let st = state(1150);
        let t = traits(1150);
        let mut u = Utility::of(&st, &kit, false);
        let old = dispositions_by(&input(&kit, &t, None), &mut u, &st, storing()).0;
        assert_ne!(old, [Disposition::Keep], "the allowance stores it");
    }

    /// A stack whose removal regains a point goes when the point is worth more
    /// than it, only the copies the band needs; a valuable one stays.
    #[test]
    fn a_removal_that_regains_speed_wins_only_over_a_lesser_loss() {
        // 1210: one point lost; 11 tenths regain it, so one 2 lb copy of three.
        let kit = [stack(0, 50, 3, 20)];
        assert_eq!(shed(&kit, 1210, 1), [Disposition::Keep], "a cheap point keeps the supply");
        let st = state(1210);
        let t = traits(1210);
        let inp = input(&kit, &t, carry(1_000_000 * UNIT));
        let mut u = Utility::of(&st, &kit, false);
        let (out, freed, copies) = dispositions_by(&inp, &mut u, &st, storing());
        assert_ne!(out[0], Disposition::Keep, "a dear point sheds it");
        assert_eq!((freed.weight, copies.first().copied()), (20, Some(1)), "one copy reaches the band");
    }

    /// Neither stack alone crosses the band; together they do and go together.
    #[test]
    fn stacks_that_cross_a_band_only_together_go_together() {
        // 1215: removing one 1 lb stack leaves 1205 (still a point), both 1195.
        let a = stack(0, 50, 1, 10);
        let b = KitItem { kind: 51, ..stack(1, 51, 1, 10) };
        assert_eq!(shed(&[a], 1215, 1_000_000 * UNIT), [Disposition::Keep], "one alone regains nothing");
        let out = shed(&[a, b], 1215, 1_000_000 * UNIT);
        assert!(out.iter().all(|d| *d != Disposition::Keep), "{out:?}");
        assert_eq!(shed(&[a, b], 1215, 1), [Disposition::Keep, Disposition::Keep], "not for a cheap point");
        // Second re-review of #1583 (P2): moved for speed, both carry their
        // planned copies in one command each.
        let st = state(1215);
        let t = traits(1215);
        let kit = [a, b];
        let inp = input(&kit, &t, carry(1_000_000 * UNIT));
        let mut u = Utility::of(&st, &kit, false);
        dispositions_by(&inp, &mut u, &st, storing());
        assert_eq!(u.speed_moves, vec![0, 1]);
        // A stack the live visit cannot move is left out of the kit (the live
        // re-solve): the other alone regains nothing and stays.
        let alone = [a];
        let inp = input(&alone, &t, carry(1_000_000 * UNIT));
        let mut u = Utility::of(&st, &alone, false);
        let (out, freed, _) = dispositions_by(&inp, &mut u, &st, storing());
        assert_eq!((out, freed.weight), (vec![Disposition::Keep], 0));
    }

    /// Review of #1583 (P1): one Home slot, two stacks no shop buys, each with
    /// a copy reserved. Together their spare copies regain a point; with the
    /// Home holding one, the other could only be dropped, and the executor
    /// drops a stack it cannot split whole, past its reserve. No such drop.
    #[test]
    fn a_group_never_drops_past_a_floor() {
        let reserved = |slot: u8, kind: u32| KitItem { gate_reserve: Some(1), sell_shop: -1, ..stack(slot, kind, 2, 10) };
        let kit = [reserved(0, 50), reserved(1, 51)];
        let st = state(1215);
        let t = traits(1215);
        let mut inp = input(&kit, &t, carry(1_000_000 * UNIT));
        inp.home_slots = 1;
        let mut u = Utility::of(&st, &kit, false);
        let (out, _, copies) = dispositions_by(&inp, &mut u, &st, storing());
        assert!(!out.contains(&Disposition::Drop), "{out:?} {copies:?}");
        // With a shop for both, the copies past the reserve are sold together.
        let sold = [KitItem { sell_shop: 4, ..kit[0] }, KitItem { sell_shop: 4, ..kit[1] }];
        let mut inp = input(&sold, &t, carry(1_000_000 * UNIT));
        inp.home_slots = 0;
        let mut u = Utility::of(&st, &sold, false);
        let (out, freed, copies) = dispositions_by(&inp, &mut u, &st, storing());
        assert!(out.iter().all(|d| *d == Disposition::Sell), "{out:?}");
        assert_eq!((freed.weight, copies), (20, vec![1, 1]), "one copy of each, the reserves kept");
        assert_eq!(u.speed_group, vec![0, 1], "shed together: the live adapter keeps both or neither");
    }

    /// Review of #1583 (P2): a Home gear upgrade pays for the speed the kit
    /// wearing it costs, its own speed and Strength included; no short cut.
    #[test]
    fn a_home_upgrade_pays_for_the_speed_it_costs() {
        let gear = KitItem { place: Place::Home, home_role: crate::borg_town_home::Role::Gear, power: 500, ..stack(0, 60, 1, 20) };
        let st = state(1190);
        let gain = Utility::of(&st, &[], false).power(500);
        assert!(gain > 0);
        // 1190 + 20 = 1210: one point, at 109 twice the unit.
        assert_eq!(shed(&[gear], 1190, gain), [Disposition::Keep], "the point is dearer than the gain");
        assert_eq!(shed(&[gear], 1190, gain / 4), [Disposition::Take], "a cheap point");
        // Worn with +3 Strength (18/30, C 2600) the same load costs nothing.
        let strong = KitItem { wear: [0, 3], ..gear };
        assert_eq!(shed(&[strong], 1190, gain), [Disposition::Take], "its Strength carries it");
        // Worn with +2 speed the point is lost at 111, for the unit alone.
        let fast = KitItem { wear: [2, 0], ..gear };
        assert_eq!(shed(&[fast], 1190, gain * 2 / 3), [Disposition::Take], "its speed makes the point cheap");
        assert_eq!(shed(&[gear], 1190, gain * 2 / 3), [Disposition::Keep]);
    }

    /// A Home withdrawal past the old allowance is not refused for weight; one
    /// that would cost a point dearer than its gain is.
    #[test]
    fn a_withdrawal_pays_for_the_speed_it_costs() {
        let home = KitItem { place: Place::Home, ..stack(0, 50, 1, 20) };
        assert_eq!(shed(&[home], 1150, 1), [Disposition::Take], "costs no point");
        assert_eq!(shed(&[home], 1190, 1), [Disposition::Take], "a cheap point");
        assert_eq!(shed(&[home], 1190, 1_000_000 * UNIT), [Disposition::Keep], "a dear point");
    }

    /// A Strength item raises the weight limit: the same 2 lb that costs a
    /// point bare costs none worn with it, and it is bought for less value.
    #[test]
    fn a_strength_item_changes_the_tradeoff() {
        use crate::borg_town_record::TryOn;
        let wear = |strength: i32, value: i64| {
            let candidates = vec![Candidate { shop: 2, slot: 0, kind: 300, tval: 1, sval: 0, price: 20, qty: 1, weight: 20,
                slots_cost: 0, stack_count: 0, class: 0 }];
            let tryon = [TryOn { shop: 2, slot: 0, eq_slot: 7, value, speed: 0, strength }];
            let t = traits(1190);
            let mut inp = input(&[], &t, carry(1_000_000 * UNIT));
            inp.candidates = candidates;
            inp.tryon = &tryon;
            step(&inp).solution.chosen.iter().filter(|&&o| o != 0).count()
        };
        assert_eq!(wear(0, 100_000), 0, "1210 of 2000 costs a dear point");
        // Strength 18/30: C 2600, the first point at 1560.
        assert_eq!(wear(3, 100_000), 1, "worn with +3 Strength it costs none");
    }

    /// Re-review of #1583 at d3a4a936 (P2): the live re-solve pins a row the
    /// visit cannot move instead of leaving it out. Six copies in the pack and
    /// two Home stacks of the kind saturate it (`town_home_stack_limit` 2): no
    /// copy is bought. Left out, the pack's copies no longer count and the
    /// retry bought one. Pinned, the row is never moved.
    #[test]
    fn a_pinned_row_still_counts_and_never_moves() {
        let healing = |slot: u8, place: Place, qty: i32| KitItem { place, slot, kind: 50, qty, home_limited: true,
            need: index(Need::Healing) as i8, reduction: 20 * UNIT, power: 0, joins_pack: true, ..stack(slot, 50, qty, 4) };
        let pack = healing(0, Place::Pack, 6);
        let kit = [pack, healing(0, Place::Home, 5), healing(1, Place::Home, 5)];
        let candidates = vec![Candidate { shop: 5, slot: 0, kind: 50, tval: 1, sval: 0, price: 20, qty: 5, weight: 4,
            slots_cost: 0, stack_count: 1, class: 0 }];
        let facts = [WareFact { home_value: 0, shop: 5, slot: 0, kind: 50, class: 0, slots_cost: 0, weight: 4,
            need: index(Need::Healing) as i8, reduction: 20 * UNIT, serves: 0 }];
        let storing = Storing { only_overweight: true, home_stack_limit: 2, keep_min: 3, ..Storing::default() };
        let t = traits(1000);
        let bought = |kit: &[KitItem]| {
            let mut inp = input(kit, &t, carry(1));
            inp.candidates = candidates.clone();
            inp.facts = &facts;
            inp.revision = 25;
            let out = step(&StepInput { storing: Some(storing), ..inp });
            (out.solution.chosen.iter().enumerate().flat_map(|(g, &o)| out.groups[g].options[o].picks.clone())
                .map(|(_, n)| n).sum::<i32>(), out.dispositions)
        };
        let pinned = [KitItem { pinned: true, ..pack }, kit[1], kit[2]];
        let (copies, out) = bought(&pinned);
        assert_eq!(copies, 0, "the pack's six still count: the kind is saturated");
        assert_eq!(out[0], Disposition::Keep, "the pinned row is not moved");
        assert!(bought(&kit[1..]).0 > 0, "left out, the pack's copies no longer count");
        // A row the plan would move: the shed pair of the band test, one pinned.
        let a = stack(0, 50, 1, 10);
        let b = KitItem { kind: 51, ..stack(1, 51, 1, 10) };
        assert!(shed(&[a, b], 1215, 1_000_000 * UNIT).iter().all(|d| *d != Disposition::Keep));
        assert_eq!(shed(&[KitItem { pinned: true, ..a }, b], 1215, 1_000_000 * UNIT), [Disposition::Keep, Disposition::Keep],
            "pinned, it stays, and the other alone regains nothing");
    }

    fn buy(weight: i32, unit: Option<i64>, reduction: i64) -> usize {
        let candidates = vec![Candidate { shop: 4, slot: 0, kind: 100, tval: 1, sval: 0, price: 20, qty: 1, weight: 20,
            slots_cost: 1, stack_count: 0, class: 0 }];
        let facts = [WareFact { home_value: 0, shop: 4, slot: 0, kind: 100, class: 0, slots_cost: 1, weight: 20,
            need: index(Need::Healing) as i8, reduction, serves: 0 }];
        let t = traits(weight);
        let mut inp = input(&[], &t, unit.and_then(carry));
        inp.candidates = candidates;
        inp.facts = &facts;
        let out = step(&inp);
        out.solution.chosen.iter().filter(|&&o| o != 0).count()
    }

    /// Past the old allowance a purchase stays eligible; one that slows the
    /// Borg is bought when it is worth the point, and a low-value one is not.
    #[test]
    fn a_purchase_pays_for_the_speed_it_costs() {
        assert_eq!(buy(1150, None, 20 * UNIT), 0, "the allowance refuses it");
        assert_eq!(buy(1150, Some(1_000_000 * UNIT), 20 * UNIT), 1, "it costs no point: bought");
        // 1190 + 20 = 1210: one point.
        let st = state(1190);
        let gain = Utility::of(&st, &[], false).gain(Need::Healing, 20 * UNIT);
        assert!(gain > 0);
        // The point lost to 109 costs twice the unit.
        assert_eq!(buy(1190, Some(gain / 4), 20 * UNIT), 1, "a valuable supply still wins");
        assert_eq!(buy(1190, Some(gain), 20 * UNIT), 0, "the point is dearer than it");
        let low = Utility::of(&st, &[], false).gain(Need::Healing, UNIT / 10);
        assert!(low < gain / 2);
        assert_eq!(buy(1190, Some(gain / 4), UNIT / 10), 0, "a low-value ware loses to the lighter kit");
    }
}
