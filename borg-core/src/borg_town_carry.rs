//! borg-reborn-rs (#1577): the cost of carrying weight, as the speed it costs.
//!
//! The owner's policy (2026-11-30): no hard weight limit on what the town
//! planner buys, takes from the Home or keeps. The weight a kit carries is
//! priced by the speed it costs, each point lost dearer than the one before,
//! and the same price decides what to buy, withdraw, keep, store and discard.
//! Unloading earns the same price back: the reward for a removal is the cost
//! it saves, counted once, and set against the capability the removal loses.
//!
//! The engine (`player-calcs.c:2222-2229`, `calc_bonuses`) charges one point
//! of speed for each full tenth of the weight limit carried past half of it:
//! `speed -= (W - C/2) / (C/10)` when `W > C/2`, where `C` is
//! `adj_str_wgt[STR index] * 100` (`weight_limit`, 1741-1750), both in tenths
//! of a pound. So the first point goes at `W >= C/2 + C/10`, not at `C/2`.
//! `borg_trait` charges the same (`BI_CARRY`, `BI_WEIGHT`, `BI_SPEED`).
//!
//! The speed the curve reads is durable: the equipment's (curses included),
//! with the load's penalty, and without what does not last (haste, slowness
//! and terror from timed effects, a gorged stomach, the bat form). Haste must
//! not make a lasting load look cheaper. Each point the load costs is priced
//! at the speed it is lost at: `unit` while the speed stays at or above
//! `pivot`, and `growth` percent of the point above it for each point below
//! `pivot`. A kit with permanent speed loses its points higher up, so it
//! pays less for the same load; a Strength gain raises `C` and moves the
//! penalty's bands out.

use crate::borg_headers::borg_trait_h::{BI_CARRY, BI_CDEPTH, BI_ISGORGED, BI_SPEED, BI_WEIGHT};
use crate::params::Param;
use crate::state::BorgState;

fn param(p: Param) -> i32 { crate::params::value(p) }

/// No cost past this, so that sums of costs cannot overflow.
const COST_CAP: i64 = i64::MAX / 1024;

/// The engine's encumbrance penalty: the speed points `weight` costs with
/// the weight limit `carry` (both in tenths of a pound).
pub(crate) fn slowness(weight: i64, carry: i64) -> i32 {
    let tenth = carry / 10;
    if tenth <= 0 || weight <= carry / 2 { return 0; }
    i32::try_from((weight - carry / 2) / tenth).unwrap_or(i32::MAX)
}

/// The least weight a kit carrying `weight` must shed so that it loses at
/// most `points` speed points to its load; 0 when it already does.
pub(crate) fn weight_to_band(weight: i64, carry: i64, points: i32) -> i64 {
    let tenth = carry / 10;
    if tenth <= 0 || slowness(weight, carry) <= points { return 0; }
    // slowness(w) <= points  <=>  w < C/2 + (points + 1) * (C/10).
    let most = carry / 2 + i64::from(points.max(0) + 1) * tenth - 1;
    (weight - most).max(0)
}

/// The speed `BI_SPEED` carries that does not last: the timed effects as
/// `borg_trait` adds them (`trait_speed_timed`), a gorged stomach and the
/// bat form.
pub(crate) fn temporary_speed(st: &BorgState) -> i32 {
    use crate::headers::list_player_timed_h::{TMD_FAST, TMD_SLOW, TMD_SPRINT, TMD_STONESKIN, TMD_TERROR};
    let timed = |t| crate::engine::player_timed(t) != 0;
    let hasted = timed(TMD_FAST) || timed(TMD_SPRINT);
    let timed_speed = if param(Param::trait_speed_timed) != 0 {
        crate::borg_trait::timed_speed(hasted, timed(TMD_SLOW), timed(TMD_TERROR), timed(TMD_STONESKIN))
    } else if hasted { 10 } else if timed(TMD_TERROR) { 5 } else { 0 };
    let gorged = if st.borg.tr(BI_ISGORGED) != 0 { -10 } else { 0 };
    let bat = if st.borg.bat_form_attempt.is_some() && crate::borg_escape::is_bat() {
        crate::borg_escape::BAT_SPEED_BONUS
    } else { 0 };
    timed_speed + gorged + bat
}

/// The durable speed the kit would have with no load at all: `speed`
/// (`BI_SPEED`) less its `temporary` part, with the load's penalty given back.
pub(crate) fn unloaded_speed(speed: i32, temporary: i32, weight: i64, carry: i64) -> i32 {
    speed - temporary + slowness(weight, carry)
}

/// The carry cost's settings and the kit's unloaded durable speed: what a
/// plan record carries (`carry`), so that a replay prices as the visit did.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct Carry {
    /// The value of a point lost at or above `pivot`, in the planner's units.
    pub(crate) unit: i64,
    /// Percent: each point lost below `pivot` costs this much of the one
    /// above it (200 doubles).
    pub(crate) growth: i64,
    /// The speed below which the points grow dearer (110 is normal speed).
    pub(crate) pivot: i32,
    /// The kit's unloaded durable speed ([`unloaded_speed`]).
    pub(crate) top: i32,
    /// Review of #1583 (P2): the current Strength and its modifiers
    /// (`borg_trait::strength_parts`), so the weight limit of a kit with
    /// several Strength items is the stat's, capped by the table, not the sum
    /// of their gains. 0 when unknown: the limit is then the kit's own.
    pub(crate) strength: i32,
    pub(crate) strength_add: i32,
}

impl Carry {
    /// The live settings, or None while `town_carry_speed_cost` is off.
    /// `trip_weight` is the capability model's (`borg_town_w_trip` times the
    /// trip's exposure); the unit is `town_carry_speed_percent` of it.
    pub(crate) fn of(st: &BorgState, trip_weight: i64) -> Option<Carry> {
        if !enabled() { return None; }
        let weight = i64::from(st.borg.tr(BI_WEIGHT));
        let carry = i64::from(st.borg.tr(BI_CARRY));
        let (strength, strength_add) = crate::borg_trait::strength_parts(st);
        Some(Carry {
            strength,
            strength_add,
            unit: trip_weight.max(0).saturating_mul(i64::from(param(Param::town_carry_speed_percent))) / 100,
            growth: i64::from(param(Param::town_carry_speed_growth)),
            pivot: param(Param::town_carry_speed_pivot),
            top: unloaded_speed(st.borg.tr(BI_SPEED), temporary_speed(st), weight, carry),
        })
    }

    /// The cost of losing the point that takes the speed from `speed + 1`
    /// to `speed`.
    pub(crate) fn marginal(&self, speed: i32) -> i64 {
        let mut cost = self.unit.max(0);
        let growth = self.growth.max(100);
        for _ in 0..(self.pivot - speed).max(0) {
            cost = cost.saturating_mul(growth) / 100;
            if cost >= COST_CAP { return COST_CAP; }
        }
        cost
    }

    /// The cost of `lost` points of load from the unloaded speed `top`.
    pub(crate) fn cost(&self, top: i32, lost: i32) -> i64 {
        (1..=lost.max(0)).fold(0i64, |sum, j| sum.saturating_add(self.marginal(top - j)).min(COST_CAP))
    }

    /// The cost of a kit of `weight` with the weight limit `carry`, at this
    /// kit's unloaded speed.
    pub(crate) fn load(&self, weight: i64, carry: i64) -> i64 {
        self.cost(self.top, slowness(weight, carry))
    }

    /// What going from `before` to `after` (tenths of a pound, the weight
    /// limit `carry` unchanged) costs: negative when the load gets lighter
    /// across a band, the reward for the speed regained.
    pub(crate) fn delta(&self, carry: i64, before: i64, after: i64) -> i64 {
        self.load(after, carry) - self.load(before, carry)
    }

    /// The weight limit with `more` Strength modifier points than now, or
    /// `limit` (the kit's own) when the Strength is not known.
    pub(crate) fn limit_with(&self, limit: i64, more: i32) -> i64 {
        if self.strength <= 0 { return limit; }
        if more == 0 { return limit; }
        i64::from(crate::borg_trait::carry_limit(self.strength, self.strength_add.saturating_add(more)))
    }

    pub(crate) fn to_array(self) -> [i64; 6] {
        [self.unit, self.growth, i64::from(self.pivot), i64::from(self.top), i64::from(self.strength), i64::from(self.strength_add)]
    }

    pub(crate) fn from_array(a: [i64; 6]) -> Self {
        Carry { unit: a[0], growth: a[1], pivot: a[2] as i32, top: a[3] as i32, strength: a[4] as i32, strength_add: a[5] as i32 }
    }
}

/// The kit the dispositions price their moves against: its weight before
/// them (equipment, pack and the urgent purchases) and its weight limit.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Kit {
    pub(crate) carry: Carry,
    pub(crate) weight: i64,
    pub(crate) limit: i64,
}

impl Kit {
    /// The weight once the moves so far freed `freed`.
    pub(crate) fn now(&self, freed: i64) -> i64 { self.weight - freed }

    /// The reward for shedding `weight` more after the moves so far: the
    /// carry cost it saves (0 when it crosses no band).
    pub(crate) fn reward(&self, freed: i64, weight: i64) -> i64 {
        -self.carry.delta(self.limit, self.now(freed), self.now(freed) - weight.max(0))
    }

    /// What taking `weight` more on costs after the moves so far.
    pub(crate) fn added(&self, freed: i64, weight: i64) -> i64 {
        self.carry.delta(self.limit, self.now(freed), self.now(freed) + weight.max(0))
    }

    /// borg-reborn-rs (#1667, review of d399c88a): what a dungeon pickup of
    /// `weight` makes the slowed drop free to shed: the load's speed cost
    /// after it, less the cost the drop could already shed before it, which
    /// is none while the load is within the slack (`slack_now`): leaving the
    /// slack frees every point the load costs, not only a band it crosses.
    pub(crate) fn pickup_cost(&self, weight: i64, slack_now: bool) -> i64 {
        let after = self.carry.load(self.now(0) + weight.max(0), self.limit);
        after - if slack_now { 0 } else { self.carry.load(self.now(0), self.limit) }
    }

    /// Review of #1583 (P2): what taking on a piece of `weight` and wearing
    /// it costs, its unloaded speed and Strength change `wear` included
    /// ([`worn_effect`]); negative when wearing it regains speed.
    pub(crate) fn worn_added(&self, freed: i64, weight: i64, wear: [i32; 2]) -> i64 {
        let limit = self.carry.limit_with(self.limit, wear[1]).max(1);
        let after = self.carry.cost(self.carry.top + wear[0], slowness(self.now(freed) + weight.max(0), limit));
        after - self.carry.load(self.now(freed), self.limit)
    }

    /// The fewest copies, at `each` tenths of a pound, of at most `most` whose
    /// removal reaches each lower band: (copies, reward), the lightest first.
    pub(crate) fn cuts(&self, freed: i64, each: i64, most: i32) -> Vec<(i32, i64)> {
        let now = self.now(freed);
        let lost = slowness(now, self.limit);
        let each = each.max(1);
        (0..lost).rev().filter_map(|band| {
            let need = weight_to_band(now, self.limit, band);
            let copies = i32::try_from((need + each - 1) / each).ok()?;
            (copies >= 1 && copies <= most).then(|| (copies, self.reward(freed, i64::from(copies) * each)))
        }).collect()
    }

    /// borg-reborn-rs (#1663): `best_cut` from the kit as it is, with the
    /// reward counted at `percent` (`junk_slow_shed_percent` in the dungeon,
    /// 100 in town): below 100 a cut must regain more than it loses by that
    /// margin, so stock already paid for is kept through a modest slowdown.
    /// `judge(copies)` is the cut's loss, or None when a reserve or guard
    /// forbids it; a forbidden cut does not hide a smaller one that is
    /// allowed (review of #1670, P2-3).
    pub(crate) fn shed_cut(&self, each: i64, most: i32, percent: i64, mut judge: impl FnMut(i32) -> Option<i64>) -> Option<(i32, i64, i64)> {
        let percent = percent.max(1);
        self.cuts(0, each, most).into_iter()
            .filter_map(|(copies, reward)| judge(copies).map(|loss| (copies, reward, loss.saturating_mul(100) / percent)))
            .filter(|&(_, reward, loss)| reward > loss)
            .max_by_key(|&(copies, reward, loss)| (reward - loss, -copies))
    }

    /// borg-reborn-rs (#1681, `junk_shed_group`): when no stack's cut reaches a
    /// lower band alone, the copies of several stacks together. For each lower
    /// band, the copies with the least loss per pound are taken one at a time
    /// (a stack's copies in order, `losses[n]` the loss of its first `n`) until
    /// their weight reaches the band; the group is worth it when the speed it
    /// regains, counted at `percent`, exceeds its loss as `judge` prices it
    /// (the copies together, or None when a reserve forbids the group). Of the
    /// groups that pay, the one that earns most; its stacks in the order they
    /// were first picked, so the first is the cheapest per pound. The town
    /// planner's speed group (`borg_town_utility::speed_group`) does the same
    /// over its kit.
    pub(crate) fn group_cut(&self, stacks: &[GroupStack], percent: i64,
        judge: impl Fn(&[(usize, i32)]) -> Option<i64>) -> Option<Vec<(usize, i32)>>
    {
        let now = self.now(0);
        let lost = slowness(now, self.limit);
        let percent = percent.max(1);
        let mut best: Option<(i64, Vec<(usize, i32)>)> = None;
        for band in (0..lost).rev() {
            let need = weight_to_band(now, self.limit, band);
            let mut taken = vec![0usize; stacks.len()];
            let mut order: Vec<usize> = Vec::new();
            let mut freed = 0i64;
            while freed < need {
                let step = |i: usize| stacks[i].losses[taken[i] + 1] - stacks[i].losses[taken[i]];
                let next = (0..stacks.len()).filter(|&i| taken[i] + 1 < stacks[i].losses.len())
                    .min_by(|&a, &b| (i128::from(step(a)) * i128::from(stacks[b].each.max(1)))
                        .cmp(&(i128::from(step(b)) * i128::from(stacks[a].each.max(1)))).then(a.cmp(&b)));
                let Some(i) = next else { break };
                if taken[i] == 0 { order.push(i); }
                taken[i] += 1;
                freed += stacks[i].each.max(1);
            }
            // No band lower than this one can be reached either.
            if freed < need { break; }
            let group: Vec<(usize, i32)> = order.iter()
                .map(|&i| (stacks[i].id, i32::try_from(taken[i]).unwrap_or(i32::MAX))).collect();
            let Some(loss) = judge(&group) else { continue };
            let (reward, loss) = (self.reward(0, freed), loss.saturating_mul(100) / percent);
            if reward > loss && best.as_ref().is_none_or(|(net, _)| reward - loss > *net) {
                best = Some((reward - loss, group));
            }
        }
        best.map(|(_, group)| group)
    }

    /// Of the cuts, the one that earns most over what it loses
    /// (`loss(copies)`), if any earns more: (copies, reward, loss).
    pub(crate) fn best_cut(&self, freed: i64, each: i64, most: i32, loss: impl Fn(i32) -> i64) -> Option<(i32, i64, i64)> {
        self.cuts(freed, each, most).into_iter()
            .map(|(copies, reward)| (copies, reward, loss(copies)))
            .filter(|&(_, reward, loss)| reward > loss)
            .max_by_key(|&(copies, reward, loss)| (reward - loss, -copies))
    }
}

/// borg-reborn-rs (#1681): one stack a group cut may take copies of: its
/// `id` (a pack slot), the weight of one copy, and `losses[n]`, the loss of its
/// first `n` copies on the supply curves (`losses[0]` is 0; the length is the
/// most copies plus one).
#[derive(Clone, Debug)]
pub(crate) struct GroupStack {
    pub(crate) id: usize,
    pub(crate) each: i64,
    pub(crate) losses: Vec<i64>,
}

/// The live kit: the carry cost at the trip weight the planner uses
/// (`borg_town_w_trip` times the trip's exposure), the weight carried now and
/// the weight limit; None while the policy is off.
pub(crate) fn live(st: &BorgState) -> Option<Kit> {
    use crate::borg_town_utility::UNIT;
    let trip_weight = i64::from(st.cfg(crate::borg_headers::borg_h::BORG_TOWN_W_TRIP)).clamp(0, 1_000_000)
        * crate::borg_town_utility::Journey::of(st).exposure().max(UNIT);
    Carry::of(st, trip_weight).map(|carry| Kit {
        carry,
        weight: priced_weight(st),
        limit: i64::from(st.borg.tr(BI_CARRY)),
    })
}

/// borg-reborn-rs (#1667): the weight the carry cost prices, in tenths of a
/// pound: in town the load plus `town_carry_loot_room` percent of a speed
/// band (a tenth of the weight limit), so the town buys, takes from the Home
/// and keeps with room left below the next band for what the trip picks up;
/// elsewhere the load as it is. The Priest of #1663 left town with 107.9 lb
/// against a band edge at 108.0: any pickup crossed it, and two flasks of
/// oil went for a fifth torch.
pub(crate) fn priced_weight(st: &BorgState) -> i64 {
    room_weight(i64::from(st.borg.tr(BI_WEIGHT)), i64::from(st.borg.tr(BI_CARRY)),
        st.borg.tr(BI_CDEPTH) == 0, param(Param::town_carry_loot_room))
}

/// `priced_weight` for a `weight` and weight limit `carry`: in town plus
/// `room` percent of a band.
pub(crate) fn room_weight(weight: i64, carry: i64, town: bool, room: i32) -> i64 {
    if town { weight + carry.max(0) / 10 * i64::from(room.max(0)) / 100 } else { weight }
}

/// borg-reborn-rs (#1667, owner: "if I leave the town carrying 100 lb I would
/// be allowed to shed weight in the dungeon when I reach 140 lb"): the
/// dungeon's priced shed and pickups let the load grow `junk_slow_shed_slack`
/// percent past the load it left town with (`borg_town_live::trip_weight`)
/// before a speed point it costs is priced: true while the load plus `extra`
/// stays within that. Always false in town, with no departure saved, the
/// slack at 0, or the priced shed off.
pub(crate) fn within_slack(st: &BorgState, extra: i64) -> bool {
    if st.borg.tr(BI_CDEPTH) == 0 || param(Param::junk_slow_shed_percent) <= 0 { return false; }
    let weight = i64::from(st.borg.tr(BI_WEIGHT)) + extra.max(0);
    let left = crate::borg_town_live::trip_weight(st);
    // Owner, 2026-12-01 (the Gnome Mage of #1677 at Slow (-3) with 129 lb
    // under a 150 lb limit): the slack in speed points, not in a percent of
    // the load, when junk_slow_shed_slack_points is 0 or more.
    let points = crate::borg_junk::shed_slack_points();
    if points >= 0 {
        return tolerated_points(weight, i64::from(st.borg.tr(BI_CARRY)), crate::borg_town_live::trip_penalty(st), points);
    }
    tolerated(weight, left, crate::borg_junk::shed_slack())
}

/// `within_slack` in speed points: the live load `weight` under the live
/// weight limit `carry` costs at most `points` more speed points
/// (`slowness`) than the load cost at departure (`departed`, saved with the
/// limit of that moment: review of #1682 at `f4d171b`, a later Strength
/// change does not rewrite it).
pub(crate) fn tolerated_points(weight: i64, carry: i64, departed: Option<i32>, points: i32) -> bool {
    let Some(departed) = departed else { return false };
    slowness(weight, carry) <= departed.saturating_add(points.max(0))
}

/// `within_slack` for a load `weight`, the departure's load `left` and the
/// slack in percent of it.
pub(crate) fn tolerated(weight: i64, left: Option<i64>, slack: i32) -> bool {
    let Some(left) = left else { return false };
    slack > 0 && weight <= left + left.max(0) * i64::from(slack) / 100
}

/// borg-reborn-rs (#1664): the live weight and weight limit, priced at the
/// carry cost of the last departure from town (`borg_town_live::trip_carry`:
/// its unit, growth and pivot, and the unloaded speed and Strength it was
/// priced with). So the dungeon, and the next town's arrival cleanup, shed
/// weight at the price the purchases paid: not at one recomputed from the
/// journey as it looks after it (depth, forecast, character level), nor
/// with a speed item found since moving where the points are lost, and
/// `town_carry_speed_percent` cannot move the dungeon's price apart from the
/// town's. A Strength drain still counts, through the live weight limit.
/// With no departure saved (a game loaded in the dungeon), `live`. #1663
/// reads it in the dungeon (`borg_junk::supply_surplus`).
pub(crate) fn trip_kit(st: &BorgState) -> Option<Kit> {
    live(st).map(|kit| priced(kit, crate::borg_town_live::trip_carry(st)))
}

/// `kit` priced at the departure's `carry`, when one was saved.
fn priced(kit: Kit, carry: Option<Carry>) -> Kit {
    Kit { carry: carry.unwrap_or(kit.carry), ..kit }
}

/// The speed points the load costs now (the engine's penalty).
/// borg-reborn-rs (#1667): at the priced weight (`priced_weight`), and 0
/// in the dungeon while the load is within the slack (`within_slack`).
pub(crate) fn slowed(st: &BorgState) -> i32 {
    if within_slack(st, 0) { return 0; }
    slowness(priced_weight(st), i64::from(st.borg.tr(BI_CARRY)))
}

/// The weight a town trim sheds with the carry cost on: what regains the next
/// speed point while the load costs one, else nothing.
pub(crate) fn trim_shortfall(st: &BorgState) -> i64 {
    let (weight, carry) = (priced_weight(st), i64::from(st.borg.tr(BI_CARRY)));
    let lost = slowness(weight, carry);
    if lost <= 0 { 0 } else { weight_to_band(weight, carry, lost - 1) }
}

/// `town_carry_speed_cost`: the policy is on.
pub(crate) fn enabled() -> bool { param(Param::town_carry_speed_cost) != 0 }

thread_local! {
    static DURABLE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// While the planner's try-on notices a kit (`with_durable`): `borg_trait`
/// leaves out the load's penalty and the speed that does not last, and
/// `borg_power` and `borg_formulas` the encumbrance they charge, so that the
/// power a ware adds does not count the load the carry cost already prices.
pub(crate) fn durable() -> bool { DURABLE.with(std::cell::Cell::get) }

/// Review of #1583 (P2): what wearing `item` in the equipment `slot` does on
/// the durable kit: the equipment power it adds (`borg_power_equipment`),
/// and its change in the unloaded speed and the Strength modifier. The
/// state is put back by assignment, as a try-on's.
pub(crate) fn worn_effect(st: &mut BorgState, item: &crate::borg_headers::borg_item_h::borg_item, slot: usize) -> (i64, [i32; 2]) {
    use crate::borg_headers::borg_trait_h::BI_ASTR;
    let (borg, traits, swap, items) = (st.borg.clone(), st.traits.clone(), st.trait_swap.clone(), st.items.items.clone());
    let (buffer, readiness, do_spell) = (st.prepared.buffer.clone(), st.prepared.readiness(), st.think.do_spell);
    let measure = |st: &mut BorgState| with_durable(|| {
        crate::borg_trait::borg_notice(st, true);
        (i64::from(crate::borg_power::borg_power_equipment(st)), st.borg.tr(BI_SPEED), st.borg.tr(BI_ASTR))
    });
    let (p0, s0, a0) = measure(st);
    if let Some(worn) = st.items.items.get_mut(slot) { *worn = crate::borg_headers::borg_item_h::borg_item { iqty: 1, ..*item }; }
    let (p1, s1, a1) = measure(st);
    st.borg = borg;
    st.traits = traits;
    st.trait_swap = swap;
    st.items.items = items;
    st.prepared.buffer = buffer;
    st.prepared.set_readiness(readiness);
    st.think.do_spell = do_spell;
    (p1 - p0, [s1 - s0, a1 - a0])
}

/// Review of #1583 (P2): [`durable`] set while the guard lives, when `on`.
pub(crate) struct DurableScope(bool);

pub(crate) fn durable_scope(on: bool) -> DurableScope {
    DurableScope(DURABLE.with(|d| d.replace(on || d.get())))
}

impl Drop for DurableScope {
    fn drop(&mut self) { DURABLE.with(|d| d.set(self.0)); }
}

/// Run `f` with [`durable`] set.
pub(crate) fn with_durable<R>(f: impl FnOnce() -> R) -> R {
    let was = DURABLE.with(|d| d.replace(true));
    let out = f();
    DURABLE.with(|d| d.set(was));
    out
}

/// The kit a solve prices the purchases against: the weight the dispositions
/// leave, the weight limit, and what each candidate a try-on measured changes
/// in the unloaded speed and the Strength modifier (`TryOn::speed`,
/// `TryOn::strength`).
pub(crate) struct Load<'a> {
    pub(crate) carry: Carry,
    pub(crate) weight: i64,
    pub(crate) limit: i64,
    /// Per candidate index: (unloaded speed change, Strength modifier change).
    pub(crate) wear: &'a [(i32, i32)],
}

impl Load<'_> {
    /// What the picks (candidate, copies) cost in speed, against the kit
    /// before them: their weight, and the speed and Strength of what they
    /// put on. A Strength item raises the limit and a speed item lifts where
    /// the points are lost.
    pub(crate) fn cost(&self, weight: i64, picks: impl Iterator<Item = (usize, i32)>) -> i64 {
        let (speed, strength) = picks.fold((0i32, 0i32), |(s, c), (i, copies)| {
            let (ds, dc) = self.wear.get(i).copied().unwrap_or((0, 0));
            if copies > 0 { (s.saturating_add(ds), c.saturating_add(dc)) } else { (s, c) }
        });
        let before = self.carry.load(self.weight, self.limit);
        // Review of #1583 (P2): the modifiers combine through the stat.
        let limit = self.carry.limit_with(self.limit, strength).max(1);
        let after = self.carry.cost(self.carry.top + speed, slowness(self.weight + weight, limit));
        after - before
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn carry() -> Carry { Carry { unit: 100, growth: 200, pivot: 110, top: 112, strength: 0, strength_add: 0 } }

    /// #1667: the Priest of #1663 left town at 107.9 lb against a band edge
    /// at 108.0 (C = 180.0 lb): at 50 the town prices it 9 lb heavier, past
    /// the edge. At a slack of 40 the dungeon tolerates up to 151.0 lb
    /// (107.9 x 1.4) before it sheds: two bands past the departure's.
    #[test]
    fn the_town_keeps_room_and_the_dungeon_slack() {
        let (w, c) = (1079, 1800);
        assert_eq!(slowness(w, c), 0);
        assert_eq!(slowness(room_weight(w, c, true, 50), c), 1);
        assert_eq!(room_weight(w, c, false, 50), w, "no room in the dungeon");
        assert!(tolerated(1510, Some(w), 40));
        assert!(!tolerated(1511, Some(w), 40));
        assert!(!tolerated(w, Some(w), 0), "0: off");
        assert!(!tolerated(w, None, 40), "no departure saved");
    }

    /// Review of d399c88a (P2): 100 lb at departure, 40 percent slack, a
    /// 180 lb limit: 139.9 to 140.1 lb crosses no band (126 to 144) but
    /// leaves the slack, and the next cleanup may shed both points the load
    /// costs; within the slack and past it, the band crossed as before.
    #[test]
    fn a_pickup_that_leaves_the_slack_pays_for_the_whole_load() {
        let kit = Kit { carry: carry(), weight: 1399, limit: 1800 };
        assert!(tolerated(1399, Some(1000), 40) && !tolerated(1401, Some(1000), 40));
        // Owner, 2026-12-01: in speed points. A 150 lb limit (1500): bands
        // from 750, each 150 wide. Leaving at 860 (0 points), one point is
        // tolerated up to 1049, the second band (1050) is not.
        let left = |w| Some(slowness(w, 1500));
        assert!(tolerated_points(1049, 1500, left(860), 1));
        assert!(!tolerated_points(1050, 1500, left(860), 1));
        assert!(tolerated_points(899, 1500, left(860), 0) && !tolerated_points(900, 1500, left(860), 0));
        assert!(!tolerated_points(860, 1500, None, 1), "no departure saved");
        // The #1677 Mage's 1290 is three points: tolerated only from a
        // departure at two points or more with one point of slack.
        assert!(!tolerated_points(1290, 1500, left(1040), 1) && tolerated_points(1290, 1500, left(1050), 1));
        // Review of #1682 at f4d171b: Strength drain mid-trip. Leaving at
        // 1050 under 1500 costs two points. The limit falls to 1200: the same
        // 1050 is now three points (one past the departure: tolerated), and
        // 1200 is five, not the four a departure re-read at 1200 would allow.
        assert_eq!(left(1050), Some(2));
        assert_eq!(slowness(1050, 1200), 3);
        assert!(tolerated_points(1050, 1200, left(1050), 1));
        assert_eq!(slowness(1140, 1200), 4);
        assert!(!tolerated_points(1140, 1200, left(1050), 1), "four points: past the departure's two plus one");
        assert_eq!(kit.added(0, 2), 0, "the same band");
        assert_eq!(kit.pickup_cost(2, true), kit.carry.load(1401, 1800));
        assert!(kit.pickup_cost(2, true) > 0);
        assert_eq!(kit.pickup_cost(2, false), 0, "past the slack: only a band crossed costs");
        assert_eq!(kit.pickup_cost(50, false), kit.added(0, 50));
    }

    /// player-calcs.c:2222-2229: nothing up to C/2 + C/10 - 1, one point from
    /// C/2 + C/10, one more each further tenth.
    #[test]
    fn slowness_is_the_engines() {
        let c = 1200;
        assert_eq!(slowness(600, c), 0, "at half the limit");
        assert_eq!(slowness(719, c), 0, "one short of the first band");
        assert_eq!(slowness(720, c), 1, "the first point");
        assert_eq!(slowness(839, c), 1);
        assert_eq!(slowness(840, c), 2);
        assert_eq!(slowness(0, 0), 0, "no limit, no division");
        // The weight to shed to a band.
        assert_eq!(weight_to_band(724, c, 0), 5, "719 keeps every point");
        assert_eq!(weight_to_band(840, c, 0), 121);
        assert_eq!(weight_to_band(840, c, 1), 1);
        assert_eq!(weight_to_band(700, c, 0), 0);
    }

    /// Temporary speed is taken out, the load's penalty given back.
    #[test]
    fn the_unloaded_speed_leaves_out_haste() {
        // Colannon (+2), 12.4 lb past C/2 at C = 1200: one point lost, Fast (+1).
        assert_eq!(unloaded_speed(111, 0, 724, 1200), 112);
        // The same kit hasted reads 121; the durable kit is the same.
        assert_eq!(unloaded_speed(121, 10, 724, 1200), 112);
    }

    /// Each point lost below the pivot doubles; above it, the unit.
    #[test]
    fn the_marginal_cost_rises_below_the_pivot() {
        let k = carry();
        assert_eq!(k.marginal(111), 100);
        assert_eq!(k.marginal(110), 100);
        assert_eq!(k.marginal(109), 200);
        assert_eq!(k.marginal(108), 400);
        assert_eq!(k.cost(112, 1), 100, "112 -> 111");
        assert_eq!(k.cost(112, 3), 100 + 100 + 200, "to 109");
        assert_eq!(k.cost(112, 4), 100 + 100 + 200 + 400);
        // Successive points cost more.
        let steps: Vec<i64> = (1..6).map(|n| k.cost(110, n) - k.cost(110, n - 1)).collect();
        assert!(steps.windows(2).all(|w| w[1] > w[0]), "{steps:?}");
        // No overflow, however slow.
        assert!(k.cost(110, 200) > 0);
    }

    /// Permanent speed makes the same load cheaper; a higher limit moves the
    /// bands out.
    #[test]
    fn speed_and_strength_change_the_price() {
        let slow = Carry { top: 110, ..carry() };
        let fast = Carry { top: 120, ..carry() };
        assert!(fast.load(960, 1200) < slow.load(960, 1200));
        assert!(slow.load(960, 1500) < slow.load(960, 1200));
        // A load past the old allowance that costs no speed costs nothing.
        assert_eq!(slow.load(700, 1200), 0);
        assert_eq!(slow.delta(1200, 600, 719), 0);
        // Shedding a band earns back the point's price.
        assert_eq!(slow.delta(1200, 840, 719), -(slow.marginal(109) + slow.marginal(108)));
    }

    /// A worn Strength or speed item changes the load's price.
    #[test]
    fn a_load_prices_what_the_picks_put_on() {
        let wear = [(0, 0), (0, 3), (5, 0)];
        // Strength 10: C = 1200.
        let load = Load { carry: Carry { top: 110, strength: 10, ..carry() }, weight: 700, limit: 1200, wear: &wear };
        // 4 lb more: the first point.
        assert_eq!(load.cost(40, [(0, 1)].into_iter()), carry().marginal(109));
        // The same 4 lb with a +3 Strength item: Strength 13, C = 1500, no point lost.
        assert_eq!(load.cost(40, [(1, 1)].into_iter()), 0);
        // With +5 speed the point is lost at 114: the unit.
        assert_eq!(load.cost(40, [(2, 1)].into_iter()), 100);
        // A pick of no copies puts nothing on.
        assert_eq!(load.cost(40, [(1, 0)].into_iter()), carry().marginal(109));
    }

    /// Review of #1583 (P2): at Strength 18/40 (C 2800) each of two +1 items
    /// alone gains 200, but together they reach 18/60, where the table gives
    /// 3000, not 3200: 1850 tenths then cost a point.
    #[test]
    fn strength_items_combine_through_the_stat() {
        assert_eq!(crate::borg_trait::carry_limit(58, 0), 2800);
        assert_eq!(crate::borg_trait::carry_limit(58, 1), 3000);
        assert_eq!(crate::borg_trait::carry_limit(58, 2), 3000);
        let wear = [(0, 1), (0, 1)];
        // 1610 loses nothing at C 2800 (the first point at 1680).
        let load = Load { carry: Carry { top: 110, strength: 58, ..carry() }, weight: 1610, limit: 2800, wear: &wear };
        assert_eq!((slowness(1850, 3000), slowness(1850, 3200)), (1, 0), "the table's 3000, not the summed 3200");
        assert_eq!(load.cost(240, [(0, 1), (1, 1)].into_iter()), carry().marginal(109));
        // One of them alone: 18/50, also 3000.
        assert_eq!(load.cost(240, [(0, 1)].into_iter()), carry().marginal(109));
        // With the Strength unknown the kit's own limit stands.
        let unknown = Load { carry: Carry { top: 110, ..carry() }, ..load };
        assert_eq!(unknown.cost(240, [(0, 1), (1, 1)].into_iter()), unknown.carry.load(1850, 2800));
    }

    /// #1664: the departure's carry cost replaces the live one whole: a
    /// changed journey or unloaded speed below ground leaves the reward for
    /// the same shed as it was; the weight and the limit stay live.
    #[test]
    fn the_trip_price_is_the_departures() {
        let kit = |carry| Kit { carry, weight: 840, limit: 1200 };
        let town = kit(Carry { top: 110, ..carry() });
        // Deeper the unit doubles; a speed item found lifts the unloaded
        // speed to 111, which alone would halve the first point's price
        // (pivot 110, growth 200).
        let below = Kit { weight: 850, ..kit(Carry { unit: 200, top: 111, ..carry() }) };
        let faster = Kit { carry: Carry { top: 111, ..town.carry }, ..town };
        assert_eq!(faster.reward(0, 1), town.reward(0, 1) / 2, "the live speed would halve it");
        let trip = priced(below, Some(town.carry));
        assert_eq!(trip.carry, town.carry);
        assert_eq!((trip.weight, trip.limit), (below.weight, below.limit), "weight and limit stay live");
        assert_eq!(priced(faster, Some(town.carry)).reward(0, 1), town.reward(0, 1));
        // Nothing saved: the live kit as it is.
        assert_eq!(priced(below, None).carry, below.carry);
    }

    /// #1663: an oil curve like the Priest's (150 x the trip, half its value
    /// at 10 flasks; each flask 1 lb) at a speed point worth 500.
    fn oil(n: i32) -> i64 { 15_000 * i64::from(n.max(0)) / i64::from(n.max(0) + 10) }

    /// #1663: the guarantee the dungeon's shedding rests on. A count the
    /// town would choose (the most value less carry cost, any band) is not
    /// shed at 100: removing any copies loses at least what they regain.
    #[test]
    fn what_the_town_buys_the_dungeon_keeps() {
        let carry = Carry { unit: 500, top: 111, ..carry() };
        let (base, limit) = (650, 1200);
        for top in [109, 110, 111, 115] {
            let carry = Carry { top, ..carry };
            let objective = |n: i32| oil(n) - carry.load(base + 10 * i64::from(n), limit);
            let chosen = (0..=80).max_by_key(|&n| (objective(n), n)).unwrap();
            let kit = Kit { carry, weight: base + 10 * i64::from(chosen), limit };
            assert!(slowness(kit.weight, limit) > 0, "top {top}: the town bought into a slow band ({chosen} flasks)");
            assert_eq!(kit.shed_cut(10, chosen, 100, |r| Some(oil(chosen) - oil(chosen - r))), None,
                "top {top}: {chosen} flasks bought, none shed");
        }
    }

    /// #1663: at a fixed carry curve, the percent alone moves the shedding,
    /// and in one direction: a cut taken at a percent is taken at any higher.
    #[test]
    fn the_shed_percent_moves_shedding_one_way() {
        // 16 flasks, 11 tenths into the first band: two flasks regain it.
        let kit = Kit { carry: Carry { unit: 500, top: 111, ..carry() }, weight: 730, limit: 1200 };
        let loss = |r: i32| oil(16) - oil(16 - r);
        assert_eq!(kit.cuts(0, 10, 8), vec![(2, 500)]);
        assert!(loss(2) < 500, "two flasks are worth {} against the point's 500", loss(2));
        let shed = |percent| kit.shed_cut(10, 8, percent, |r| Some(loss(r))).map(|(copies, _, _)| copies);
        assert_eq!(shed(100), Some(2), "at 100 the point is worth more than the flasks");
        assert_eq!(shed(50), None, "at 50 they stay");
        let taken: Vec<bool> = [1, 25, 50, 75, 90, 95, 100, 150, 400].iter().map(|&p| shed(p).is_some()).collect();
        assert!(taken.windows(2).all(|w| w[0] <= w[1]), "{taken:?}");
        // A heavy overload is still relieved at 50: two points below the
        // pivot regain more than the copies past them lose.
        let heavy = Kit { carry: Carry { unit: 500, top: 110, ..carry() }, weight: 900, limit: 1200 };
        let heavy_loss = |r: i32| oil(30) - oil(30 - r);
        assert!(heavy.shed_cut(10, 30, 50, |r| Some(heavy_loss(r))).is_some());
    }

    /// Review of #1670 (P2-3): a cut a reserve forbids does not hide a
    /// smaller one it allows.
    #[test]
    fn a_forbidden_cut_leaves_the_smaller_one() {
        // 970 tenths at 1200: three points lost; 2, 14 and 26 flasks regain
        // one, two and three of them.
        let kit = Kit { carry: Carry { unit: 500, top: 110, ..carry() }, weight: 970, limit: 1200 };
        assert_eq!(kit.cuts(0, 10, 40).into_iter().map(|c| c.0).collect::<Vec<_>>(), vec![2, 14, 26]);
        let loss = |r: i32| oil(40) - oil(40 - r);
        let free = kit.shed_cut(10, 40, 100, |r| Some(loss(r)));
        assert_eq!(free.map(|(copies, _, _)| copies), Some(14), "{free:?}");
        // A reserve that lets at most ten go: the two-flask cut, not nothing.
        let capped = kit.shed_cut(10, 40, 100, |r| (r <= 10).then(|| loss(r)));
        assert_eq!(capped.map(|(copies, _, _)| copies), Some(2), "{capped:?}");
    }

    /// #1681: three light stacks, none of which reaches the band alone (40,
    /// 50 and 90 tenths against 101), together regain the point. The cheapest
    /// per pound are taken first, and the first picked stack goes first.
    #[test]
    fn light_stacks_reach_a_band_together() {
        // 1000 tenths at 1500: one point lost; 101 tenths regain it.
        let kit = Kit { carry: Carry { unit: 100, top: 110, ..carry() }, weight: 1000, limit: 1500 };
        assert_eq!(weight_to_band(1000, 1500, 0), 101);
        let stack = |id, each, n: i64, per: i64| GroupStack { id, each, losses: (0..=n).map(|k| k * per).collect() };
        let stacks = [stack(3, 30, 3, 10), stack(1, 5, 8, 1), stack(2, 10, 5, 2)];
        for s in &stacks {
            let most = i32::try_from(s.losses.len() - 1).unwrap();
            assert!(kit.cuts(0, s.each, most).is_empty(), "stack {} alone reaches no band", s.id);
        }
        let joint = |g: &[(usize, i32)]| Some(g.iter().map(|&(id, n)| {
            let s = stacks.iter().find(|s| s.id == id).unwrap();
            s.losses[usize::try_from(n).unwrap()]
        }).sum::<i64>());
        // 8 x 5 and 5 x 10 (0.2 a tenth) first, then one of the heavy stack:
        // 120 tenths for a loss of 28, against a point worth 100.
        assert_eq!(kit.group_cut(&stacks, 100, joint), Some(vec![(1, 8), (2, 5), (3, 1)]));
        // At 10 percent the loss counts ten times: 280 > 100, nothing.
        assert_eq!(kit.group_cut(&stacks, 10, joint), None);
        // A reserve that forbids the group: nothing.
        assert_eq!(kit.group_cut(&stacks, 100, |_| None), None);
        // Not enough weight in all of them: nothing.
        assert_eq!(kit.group_cut(&stacks[1..], 100, joint), None);
        // Unloaded: nothing to regain.
        let light = Kit { weight: 800, ..kit };
        assert_eq!(light.group_cut(&stacks, 100, joint), None);
    }

    #[test]
    fn the_settings_travel_with_a_record() {
        let k = carry();
        assert_eq!(Carry::from_array(k.to_array()), k);
    }
}
