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

use crate::borg_headers::borg_trait_h::{BI_CARRY, BI_ISGORGED, BI_SPEED, BI_WEIGHT};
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
    use crate::headers::list_player_timed_h::{TMD_FAST, TMD_SLOW, TMD_SPRINT, TMD_TERROR};
    let timed = |t| crate::engine::player_timed(t) != 0;
    let hasted = timed(TMD_FAST) || timed(TMD_SPRINT);
    let timed_speed = if param(Param::trait_speed_timed) != 0 {
        crate::borg_trait::timed_speed(hasted, timed(TMD_SLOW), timed(TMD_TERROR))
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
}

impl Carry {
    /// The live settings, or None while `town_carry_speed_cost` is off.
    /// `trip_weight` is the capability model's (`borg_town_w_trip` times the
    /// trip's exposure); the unit is `town_carry_speed_percent` of it.
    pub(crate) fn of(st: &BorgState, trip_weight: i64) -> Option<Carry> {
        if !enabled() { return None; }
        let weight = i64::from(st.borg.tr(BI_WEIGHT));
        let carry = i64::from(st.borg.tr(BI_CARRY));
        Some(Carry {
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

    pub(crate) fn to_array(self) -> [i64; 4] {
        [self.unit, self.growth, i64::from(self.pivot), i64::from(self.top)]
    }

    pub(crate) fn from_array(a: [i64; 4]) -> Self {
        Carry { unit: a[0], growth: a[1], pivot: a[2] as i32, top: a[3] as i32 }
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

    /// Of the cuts, the one that earns most over what it loses
    /// (`loss(copies)`), if any earns more: (copies, reward, loss).
    pub(crate) fn best_cut(&self, freed: i64, each: i64, most: i32, loss: impl Fn(i32) -> i64) -> Option<(i32, i64, i64)> {
        self.cuts(freed, each, most).into_iter()
            .map(|(copies, reward)| (copies, reward, loss(copies)))
            .filter(|&(_, reward, loss)| reward > loss)
            .max_by_key(|&(copies, reward, loss)| (reward - loss, -copies))
    }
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
        weight: i64::from(st.borg.tr(BI_WEIGHT)),
        limit: i64::from(st.borg.tr(BI_CARRY)),
    })
}

/// The speed points the load costs now (the engine's penalty).
pub(crate) fn slowed(st: &BorgState) -> i32 {
    slowness(i64::from(st.borg.tr(BI_WEIGHT)), i64::from(st.borg.tr(BI_CARRY)))
}

/// The weight a town trim sheds with the carry cost on: what regains the next
/// speed point while the load costs one, else nothing.
pub(crate) fn trim_shortfall(st: &BorgState) -> i64 {
    let (weight, carry) = (i64::from(st.borg.tr(BI_WEIGHT)), i64::from(st.borg.tr(BI_CARRY)));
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

/// Run `f` with [`durable`] set.
pub(crate) fn with_durable<R>(f: impl FnOnce() -> R) -> R {
    let was = DURABLE.with(|d| d.replace(true));
    let out = f();
    DURABLE.with(|d| d.set(was));
    out
}

/// The kit a solve prices the purchases against: the weight the dispositions
/// leave, the weight limit, and what each candidate a try-on measured changes
/// in the unloaded speed and the limit (`TryOn::speed`, `TryOn::carry`).
pub(crate) struct Load<'a> {
    pub(crate) carry: Carry,
    pub(crate) weight: i64,
    pub(crate) limit: i64,
    /// Per candidate index: (unloaded speed change, weight limit change).
    pub(crate) wear: &'a [(i32, i32)],
}

impl Load<'_> {
    /// What the picks (candidate, copies) cost in speed, against the kit
    /// before them: their weight, and the speed and Strength of what they
    /// put on. A Strength item raises the limit and a speed item lifts where
    /// the points are lost.
    pub(crate) fn cost(&self, weight: i64, picks: impl Iterator<Item = (usize, i32)>) -> i64 {
        let (speed, limit) = picks.fold((0i32, 0i32), |(s, c), (i, copies)| {
            let (ds, dc) = self.wear.get(i).copied().unwrap_or((0, 0));
            if copies > 0 { (s.saturating_add(ds), c.saturating_add(dc)) } else { (s, c) }
        });
        let before = self.carry.load(self.weight, self.limit);
        let limit = (self.limit + i64::from(limit)).max(1);
        let after = self.carry.cost(self.carry.top + speed, slowness(self.weight + weight, limit));
        after - before
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn carry() -> Carry { Carry { unit: 100, growth: 200, pivot: 110, top: 112 } }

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
        let wear = [(0, 0), (0, 300), (5, 0)];
        let load = Load { carry: Carry { top: 110, ..carry() }, weight: 700, limit: 1200, wear: &wear };
        // 4 lb more: the first point.
        assert_eq!(load.cost(40, [(0, 1)].into_iter()), carry().marginal(109));
        // The same 4 lb with a Strength item: C = 1500, no point lost.
        assert_eq!(load.cost(40, [(1, 1)].into_iter()), 0);
        // With +5 speed the point is lost at 114: the unit.
        assert_eq!(load.cost(40, [(2, 1)].into_iter()), 100);
        // A pick of no copies puts nothing on.
        assert_eq!(load.cost(40, [(1, 0)].into_iter()), carry().marginal(109));
    }

    #[test]
    fn the_settings_travel_with_a_record() {
        let k = carry();
        assert_eq!(Carry::from_array(k.to_array()), k);
    }
}
