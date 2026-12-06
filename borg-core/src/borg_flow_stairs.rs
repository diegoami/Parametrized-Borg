//! Port of `borg-flow-stairs.c`: flow (move) toward stairs.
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
//! The known up and down staircases (`track_less`, `track_more`) live in
//! `StairsState`. The flow itself is `borg_flow`.

use crate::borg_headers::borg_magic_h::{
    BERSERK_STRENGTH, BLESS, DEMON_BANE, HASTE_SELF, HEROISM, MANA_CHANNEL, PROTECTION_FROM_EVIL,
    RAPID_REGENERATION, RESISTANCE, SMITE_EVIL, VENOM,
};
use crate::borg_headers::borg_trait_h::{
    BI_CDEPTH, BI_CLEVEL, BI_CURHP, BI_CURSP, BI_FOOD, BI_ISHUNGRY, BI_ISWEAK, BI_LIGHT,
    BI_MAXSP, BI_WB_POIS2, BI_WB_POIS3, BI_WS_EVIL,
};
use crate::headers::list_options_h::OPT_birth_force_descend;
use crate::headers::z_type_h::loc;
use crate::state::BorgState;

/// `GOAL_FLEE` (borg-flow.h): flee the level.
pub(crate) const GOAL_FLEE: i32 = 7;
use crate::{borg_flow, borg_io, borg_magic, engine};

/// A list of known stairs (`struct borg_track` as used for `track_less`
/// and `track_more`). C semantics: `size` entries are allocated (zeroed),
/// the first `num` are in use; `size == 0` and empty `Vec`s = freed.
#[derive(Clone, Default, Debug, PartialEq, Eq)]
pub struct StairTrack {
    /// Number of stairs in use
    pub num: i16,
    /// Number of entries allocated
    pub size: i16,
    /// Their x coordinates (`size` entries)
    pub x: Vec<i32>,
    /// Their y coordinates (`size` entries)
    pub y: Vec<i32>,
}

impl StairTrack {
    /// `borg_init_track(track, size)`: `size` zeroed entries, none in use.
    pub(crate) fn init(&mut self, size: i16) {
        self.num = 0;
        self.size = size;
        self.x = vec![0; size as usize];
        self.y = vec![0; size as usize];
    }

    /// `borg_free_track(track)`.
    pub(crate) fn free(&mut self) {
        self.num = 0;
        self.size = 0;
        self.x = Vec::new();
        self.y = Vec::new();
    }

    /// `(track.y[i], track.x[i])`, for `i < track.num`.
    pub fn at(&self, i: usize) -> (i32, i32) {
        assert!(i < self.num as usize, "stair index past the list");
        (self.y[i], self.x[i])
    }
}

/// borg-flow-stairs.c globals.
#[derive(Default)]
pub struct StairsState {
    /// `track_less`: the "up" stairs
    pub less: StairTrack,
    /// `track_more`: the "down" stairs
    pub more: StairTrack,
    /// Down stair left while exploring for or following a route to an up stair.
    pub(crate) up_search_departure: Option<UpSearchDeparture>,
    pub(crate) off_stair_handoff: OffStairHandoff,
    /// Last stair-flight arrival reported as held, by level and flight think.
    pub(crate) rising_refusal_noted: Option<(i32, i32)>,
    /// #1725 (review of #1731): the walk to a staircase chosen instead of a
    /// stuck Recall, while its flow is the committed one.
    pub(crate) recall_walk: Option<RecallWalk>,
}

/// #1725 (review of #1731): a walk to a staircase taken instead of Recall.
/// It is the Borg's walk while the committed flow is `seq` on the level
/// started at `level_started`; each step is checked clean again
/// (`recall_walk_step_clean`) and the staircase is taken on arrival
/// (`recall_walk_arrived`), a down one as a #1705 bounce (`down`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct RecallWalk {
    target: loc,
    down: bool,
    level_started: i32,
    seq: u32,
}

/// Let the up-stair route take a second step before a fallback can undo
/// its first one. A short window also covers a door or another one-turn action.
const UP_SEARCH_HANDOFF_TURNS: i32 = 3;

#[derive(Clone, Copy)]
pub(crate) struct UpSearchDeparture {
    pub stair: loc,
    pub next: loc,
    pub level_started: i32,
    pub turn: i32,
    pub expected_danger: i32,
    pub known: bool,
}

impl UpSearchDeparture {
    fn still_at_handoff(self, here: loc, level_started: i32, turn: i32) -> bool {
        here == self.next && level_started == self.level_started
            && (1..=UP_SEARCH_HANDOFF_TURNS).contains(&turn.wrapping_sub(self.turn))
    }

    fn permits_deferral(self, danger: i32, hp: i32) -> bool {
        danger <= self.expected_danger || danger.saturating_mul(2) < hp
    }

    pub(crate) fn can_renew(self, st: &BorgState, known: bool) -> bool {
        self.known == known && self.still_at_handoff(st.borg.c, st.borg.time.level, st.borg.time.now)
    }
}

/// A viable up-stair search outranks a down-stair fallback. Including an
/// alternate down stair can send the search one step away before the next
/// think chooses the original down stair again.
pub(crate) fn continuing_up_stair_search(st: &mut BorgState) -> bool {
    let Some(departure) = st.stairs.up_search_departure else { return false; };
    if departure.known { return false; }
    if !departure.can_renew(st, false)
        || !st.borg.stair_less || !(st.borg.goal.leaving || st.borg.goal.fleeing)
        || !borg_flow::up_stair_search_can_continue(st, departure.stair)
    {
        st.stairs.up_search_departure = None;
        return false;
    }
    let loc { x, y } = st.borg.c;
    // The danger calculation uses the Borg's mutable tactical scratch state.
    let danger = crate::borg_danger::borg_danger(st, y, x, 1, true, false);
    if !departure.permits_deferral(danger, st.borg.tr(BI_CURHP)) {
        st.stairs.up_search_departure = None;
        return false;
    }
    true
}

/// Follow a known up stair before trying a nearby down stair again. Replan
/// from the current square so a blocked route does not reserve the flight.
pub(crate) fn resume_known_up_stair_flight(st: &mut BorgState, danger: i32) -> bool {
    let Some(departure) = st.stairs.up_search_departure else { return false; };
    if !departure.known { return false; }
    if departure.can_renew(st, true)
        && st.borg.stair_less && (st.borg.goal.leaving || st.borg.goal.fleeing)
        && departure.permits_deferral(danger, st.borg.tr(BI_CURHP))
        && borg_flow_stair_less(st, GOAL_FLEE, false)
    {
        return true;
    }
    st.stairs.up_search_departure = None;
    false
}

#[derive(Clone, Copy)]
struct StairHandoffStep {
    from: loc,
    to: loc,
    level_started: i32,
    turn: i32,
}

impl StairHandoffStep {
    fn arrived(self, here: loc, level_started: i32, turn: i32) -> bool {
        self.to == here && self.level_started == level_started
            && turn.wrapping_sub(self.turn) == 1
    }
}

#[derive(Clone, Copy)]
pub(crate) struct EmergencyDownHandoff {
    step: StairHandoffStep,
    pub(crate) steps_left: i32,
    expected_danger: i32,
    hp: i32,
}

impl EmergencyDownHandoff {
    pub(crate) fn can_resume(self, here: loc, level_started: i32, turn: i32, danger: i32, hp: i32) -> bool {
        self.step.arrived(here, level_started, turn) && danger <= self.expected_danger && hp >= self.hp
    }
}

#[derive(Default)]
pub(crate) struct OffStairHandoff {
    last_dark_step: Option<StairHandoffStep>,
    pub(crate) down: Option<EmergencyDownHandoff>,
}

impl OffStairHandoff {
    fn record_dark_step(&mut self, step: Option<StairHandoffStep>) {
        self.last_dark_step = step;
        self.down = None;
    }

    fn record_down_step(&mut self, step: StairHandoffStep, steps: i32, hp: i32, danger: impl FnOnce() -> i32) {
        let arrived = |previous: StairHandoffStep| previous.arrived(step.from, step.level_started, step.turn);
        let reversed_dark = self.last_dark_step.take().is_some_and(|previous| arrived(previous) && previous.from == step.to);
        let advanced = self.down.is_some_and(|previous| {
            arrived(previous.step) && previous.step.from != step.to && steps <= previous.steps_left
        });
        self.down = (steps > 0 && (reversed_dark || advanced)).then(|| EmergencyDownHandoff {
            step,
            steps_left: steps - 1,
            expected_danger: danger(),
            hp,
        });
    }
}

/// #1052: if an emergency down-stair walk undoes a dark exploration step,
/// give the escape a chance to finish before exploration starts again.
pub(crate) fn record_off_stair_step(st: &mut BorgState, to: loc, exploring: bool, emergency_down: bool) {
    let step = StairHandoffStep { from: st.borg.c, to, level_started: st.borg.time.level, turn: st.borg.time.now };
    if emergency_down {
        let steps = st.borg.flight_steps;
        let hp = st.borg.tr(BI_CURHP);
        let mut handoff = std::mem::take(&mut st.stairs.off_stair_handoff);
        handoff.record_down_step(step, steps, hp, || {
            let horizon = crate::params::value(crate::params::Param::caution_danger_horizon);
            crate::borg_danger::borg_danger(st, to.y, to.x, horizon, true, false)
        });
        st.stairs.off_stair_handoff = handoff;
    } else {
        use crate::headers::list_terrain_h::{FEAT_LESS, FEAT_MORE};
        let off_stair = exploring && !matches!(u32::from(st.cave.grid(step.from.x, step.from.y).feat), FEAT_LESS | FEAT_MORE);
        st.stairs.off_stair_handoff.record_dark_step(off_stair.then_some(step));
    }
}

/// Which stair list to enqueue.
#[derive(Clone, Copy)]
enum Which {
    Less,
    More,
}

fn track(st: &BorgState, which: Which) -> &StairTrack {
    match which {
        Which::Less => &st.stairs.less,
        Which::More => &st.stairs.more,
    }
}

/// The "Enqueue useful grids" loop: every stair of the list without a
/// monster parked on it, in list order.
fn enqueue_stairs(st: &mut BorgState, which: Which) {
    let (enqueued, parked) = enqueue_free_stairs(st, which);
    enqueue_parked_if_alone(st, enqueued, parked);
}

/// borg-reborn-rs (#597): enqueue the staircases of `which` with no monster
/// on them. Returns how many entered the flow (a grid the flow refuses, icky
/// or too dangerous, does not count) and the parked ones.
fn enqueue_free_stairs(st: &mut BorgState, which: Which) -> (usize, Vec<(i32, i32)>) {
    if matches!(which, Which::More) && continuing_up_stair_search(st) {
        // Even a monster-occupied down stair is unavailable during the search.
        return (0, Vec::new());
    }
    let mut parked = Vec::new();
    let mut enqueued = 0;
    let mut i = 0;
    while i < i32::from(track(st, which).num) {
        let (y, x) = track(st, which).at(i as usize);
        i += 1;
        if matches!(which, Which::More) && crate::borg_caution::rising_holds_stair_target(st, y, x) {
            continue;
        }
        /* Not if a monster is parked on the stair */
        if st.cave.grid(x, y).kill != 0 {
            parked.push((y, x));
            continue;
        }

        /* Enqueue the grid */
        borg_flow::borg_flow_enqueue_grid(st, y, x);
        // An enqueued grid has cost 0; a refused one keeps the cleared cost.
        if st.flow.cost_at(y, x) == 0 {
            enqueued += 1;
        }
    }
    (enqueued, parked)
}

/// borg-reborn-rs (#597): when no staircase entered the flow and a monster
/// is parked on the known ones, flow to those anyway: the walk there fights
/// the monster in the way, or finds the mark stale.
fn enqueue_parked_if_alone(st: &mut BorgState, enqueued: usize, parked: Vec<(i32, i32)>) {
    if crate::borg_caution::stair_parked_fallback(enqueued, parked.len()) {
        for (y, x) in parked {
            borg_flow::borg_flow_enqueue_grid(st, y, x);
        }
    }
}

/// #743: check the path in the spread being used to decide this flight.
fn flight_path_blocker(st: &mut BorgState, why: i32) -> Option<usize> {
    if !flee_check_applies(st, why) {
        return None;
    }
    let percent = crate::params::value(crate::params::Param::caution_stairs_block_danger_percent);
    path_blocker(st, percent)
}

/// #932: the guarded unweighted probe must not call a detour reachable
/// when the flight would reject it. An unguarded probe keeps its old rule.
pub(crate) fn unweighted_flight_reachable(st: &mut BorgState) -> bool {
    let cost = st.flow.cost_at(st.borg.c.y, st.borg.c.x);
    reachable_after_spread(cost, st.flow.has_retreat_exclusions(), || {
        flight_path_blocker(st, GOAL_FLEE)
    })
}

fn reachable_after_spread(cost: u8, guarded: bool, blocker: impl FnOnce() -> Option<usize>) -> bool {
    cost < 250 && (!guarded || blocker().is_none())
}

/// The unweighted stair spread of `stair_less` / `stair_more`: clear the
/// flow, enqueue the staircases of `which` and spread to them. The up flow
/// optimizes without avoidance above CL35 or without light, and otherwise
/// avoids unless desperate; the down flow optimizes.
fn spread_unweighted_stairs(st: &mut BorgState, which: Which, depth: i32, sneak: bool) {
    /* Clear the flow codes */
    borg_flow::borg_flow_clear(st);

    /* Enqueue useful grids */
    enqueue_stairs(st, which);

    /* Spread the flow */
    let (optimize, avoid) = unweighted_spread_mode(which, st.borg.tr(BI_CLEVEL), st.borg.tr(BI_LIGHT), st.borg.status.desperate);
    borg_flow::borg_flow_spread(st, depth, optimize, avoid, false, -1, sneak);
}

/// `(optimize, avoid)` of the unweighted stair spread.
fn unweighted_spread_mode(which: Which, clevel: i32, light: i32, desperate: bool) -> (bool, bool) {
    match which {
        Which::More => (true, false),
        Which::Less if clevel > 35 || light == 0 => (true, false),
        Which::Less => (false, !desperate),
    }
}

/// #932 (review of #964): with a retreat hold active, the unweighted probe
/// spreads exactly as the flee walk it predicts (`borg_flow_stair_less` /
/// `borg_flow_stair_more`, `GOAL_FLEE`, no sneak): the same staircases, the
/// same stair spread and the flight danger rule of `fight_through`. A grid
/// the probe marks icky is then one the walk would refuse too, and a detour
/// the walk takes is one the probe reports. The caller holds the exclusions.
pub(crate) fn guarded_unweighted_stair_reachable(st: &mut BorgState, up: bool) -> bool {
    let which = if up { Which::Less } else { Which::More };
    with_flight_danger_rule(st, GOAL_FLEE, |st| {
        spread_unweighted_stairs(st, which, 250, false);
        unweighted_flight_reachable(st)
    })
}

/// #750: a flight's stair flow may ignore grid danger
/// (`caution_stairs_flight_ignore_danger`), for the walk and its probe alike.
fn with_flight_danger_rule<R>(st: &mut BorgState, why: i32, f: impl FnOnce(&mut BorgState) -> R) -> R {
    let flight = crate::borg_caution::stairs_flight_ignores_danger(why, st.borg.goal.fleeing || st.borg.goal.leaving);
    let was = std::mem::replace(&mut st.flow.flight_no_danger, flight);
    let out = f(st);
    st.flow.flight_no_danger = was;
    out
}

/// Commit the flow and take one step (the common end of the three flows).
fn commit_and_step(st: &mut BorgState, who: &std::ffi::CStr, why: i32) -> bool {
    if let Some(k) = flight_path_blocker(st, why) {
        st.borg.flee_path_refused = true;
        if !st.borg.flee_path_noted {
            st.borg.flee_path_noted = true;
            let name = crate::borg_flow_kill::borg_race_name(i32::from(st.kills.kills[k].r_idx)).to_bytes();
            let to = who.to_string_lossy();
            borg_io::borg_note(st, &format!("# Stairs not reachable: {} in the way (flight to the {to})", String::from_utf8_lossy(&name)));
        }
        return false;
    }
    /* Attempt to Commit the flow */
    if !borg_flow::borg_flow_commit(st, who, why) {
        return false;
    }
    // borg-reborn-rs (#614): a flight to a staircase (rests wait for it).
    st.borg.flight_to_stairs = true;

    /* Take one step */
    if !borg_flow::borg_flow_old(st, why) {
        return false;
    }

    /* Success */
    true
}

/// #765: choose the cheapest stair route. If the clean-path check refuses
/// it, search the same stair set with the check applied to every entered
/// grid so a costlier clean detour can still be used.
fn weighted_route(
    st: &mut BorgState,
    kinds: &[Which],
    depth: i32,
    avoid: bool,
    sneak: bool,
    weight: i32,
    note: bool,
) -> Result<Option<borg_flow::StairPath>, usize> {
    // borg-reborn-rs (#931, review of #965): with caution_stairs_immobile_reach,
    // the whole route search (the clean-path check included) first keeps out
    // of the reach of the known immobile attackers (the squares next to
    // them); only when that finds no usable route does the ordinary search
    // run. The danger weight charged their reach too little (a white jelly
    // beside the route cost 2.9 steps at full HP, seed 829474344).
    let on = crate::borg_caution::stairs_immobile_reach_on();
    let plain = weighted_route_with(st, kinds, depth, avoid, sneak, weight, false);
    if !on {
        return plain;
    }
    let reach_free = weighted_route_with(st, kinds, depth, avoid, sneak, weight, true);
    let budget = crate::borg_caution::stairs_immobile_reach_extra_steps();
    let plain_grids = match (&plain, note) {
        (Ok(Some(path)), true) => path.grids.clone(),
        _ => Vec::new(),
    };
    let (route, avoided) = prefer_reach_free(reach_free, plain, budget, |r: &borg_flow::StairPath| r.cost, |a, b| a.grids == b.grids);
    if note && avoided {
        // Only a flight step that keeps out of a reach the ordinary route
        // enters is noted (a probe passes note = false).
        let taken = matches!(&route, Ok(Some(path)) if path.grids.len() >= 2);
        let entered = plain_grids.iter().skip(1).find_map(|grid| crate::borg_caution::immobile_reach_of(st, grid.y, grid.x));
        if let (true, Some(k)) = (taken, entered) {
            let name = String::from_utf8_lossy(crate::borg_flow_kill::borg_race_name(i32::from(st.kills.kills[k].r_idx)).to_bytes()).into_owned();
            borg_io::borg_note(st, &format!("# Stair flight keeps out of the reach of the immobile {name} (#931)"));
        }
    }
    route
}

/// borg-reborn-rs (#931, reviews of #965): the reach-free route when it is
/// usable (`Ok(Some)`) and costs at most `budget_steps` more than the
/// ordinary route (0: any cost; a cost is in hundredths of a step); else the
/// ordinary route. The flag says the reach-free route was taken and differs
/// from the ordinary one.
fn prefer_reach_free<T>(
    reach_free: Result<Option<T>, usize>,
    plain: Result<Option<T>, usize>,
    budget_steps: i32,
    cost: impl Fn(&T) -> u64,
    same: impl Fn(&T, &T) -> bool,
) -> (Result<Option<T>, usize>, bool) {
    let Ok(Some(free)) = reach_free else {
        return (plain, false);
    };
    let Ok(Some(ordinary)) = &plain else {
        return (Ok(Some(free)), false);
    };
    if budget_steps > 0 && cost(&free) > cost(ordinary).saturating_add(100 * budget_steps as u64) {
        return (plain, false);
    }
    let differs = !same(&free, ordinary);
    (Ok(Some(free)), differs)
}

/// `weighted_route`'s search; with `keep_out`, every square next to a known
/// immobile attacker is refused, in the first search and the clean one.
#[allow(clippy::too_many_arguments)]
fn weighted_route_with(
    st: &mut BorgState,
    kinds: &[Which],
    depth: i32,
    avoid: bool,
    sneak: bool,
    weight: i32,
    keep_out: bool,
) -> Result<Option<borg_flow::StairPath>, usize> {
    let search = kinds.iter().any(|which| matches!(which, Which::More))
        && continuing_up_stair_search(st);
    let mut stairs = Vec::new();
    for &which in kinds {
        if search && matches!(which, Which::More) {
            continue;
        }
        for i in 0..track(st, which).num.max(0) as usize {
            let (y, x) = track(st, which).at(i);
            if st.cave.grid(x, y).kill == 0
                && (!matches!(which, Which::More) || !crate::borg_caution::rising_holds_stair_target(st, y, x))
            {
                stairs.push(loc { x, y });
            }
        }
    }
    let Some(path) = borg_flow::weighted_stair_path(st, &stairs, depth, avoid, sneak, weight, |st, grid| {
        !(keep_out && crate::borg_caution::in_immobile_reach(st, grid.y, grid.x))
    }) else {
        return Ok(None);
    };
    let Some(percent) = crate::borg_caution::weighted_stairs_blocker_percent(st) else {
        return Ok(Some(path));
    };
    let mode = crate::borg_caution::stairs_clean_path_mode();
    let mut check = WeightedPathCheck {
        mode,
        reach: blocker_reach(mode),
        hp: st.borg.tr(BI_CURHP).max(1),
        percent,
        blocks: [None; 256],
    };
    let target = *path.grids.last().expect("a stair path includes its target");
    let Some(blocker) = path.grids.iter().skip(1).find_map(|&grid| check.blocker_at(st, grid, target)) else {
        return Ok(Some(path));
    };

    // Mode 3's test of whether a nearby monster is ahead depends on the
    // destination. Check each staircase under its own rule.
    let search = |check: &mut WeightedPathCheck, st: &mut BorgState, goals: &[loc], target| {
        borg_flow::weighted_stair_path(st, goals, depth, avoid, sneak, weight, |st, grid| {
            check.blocker_at(st, grid, target).is_none()
                && !(keep_out && crate::borg_caution::in_immobile_reach(st, grid.y, grid.x))
        })
    };
    let clean = if mode == 3 {
        stairs.iter().filter_map(|stair| search(&mut check, st, std::slice::from_ref(stair), *stair))
            .min_by_key(|route| (route.cost, route.grids.len()))
    } else {
        search(&mut check, st, &stairs, target)
    };
    clean.map(Some).ok_or(blocker)
}

struct WeightedPathCheck {
    mode: i32,
    reach: i32,
    hp: i32,
    percent: i32,
    blocks: [Option<bool>; 256],
}

impl WeightedPathCheck {
    fn blocker_at(&mut self, st: &mut BorgState, grid: loc, target: loc) -> Option<usize> {
        let stairs = (target.y, target.x);
        let borg_far = grids_apart((st.borg.c.y, st.borg.c.x), stairs);
        for dy in -self.reach..=self.reach {
            for dx in -self.reach..=self.reach {
                let (y, x) = (grid.y + dy, grid.x + dx);
                if !engine::square_in_bounds(x, y) {
                    continue;
                }
                let k = usize::from(st.cave.grid(x, y).kill);
                if k == 0 || !st.kills.kills[k].awake {
                    continue;
                }
                if (dx != 0 || dy != 0) && !beside_blocks(self.mode, grids_apart((y, x), stairs), borg_far) {
                    continue;
                }
                if *self.blocks[k].get_or_insert_with(|| dangerous_path_blocker(st, k, self.hp, self.percent)) {
                    return Some(k);
                }
            }
        }
        None
    }
}

struct WeightedFlightOptions {
    depth: i32,
    avoid: bool,
    sneak: bool,
    weight: i32,
    ranged_reach: i32,
}

fn weighted_flight(
    st: &mut BorgState,
    why: i32,
    direction: Option<Which>,
    options: WeightedFlightOptions,
    budget: Option<&mut crate::borg_caution::DesperateWalkBudget>,
) -> bool {
    let (who, kinds): (_, &[_]) = match direction {
        Some(Which::Less) => (c"up-stairs", &[Which::Less]),
        Some(Which::More) => (c"down-stairs", &[Which::More]),
        None => (c"stairs", &[Which::Less, Which::More]),
    };
    match weighted_route(st, kinds, options.depth, options.avoid, options.sneak, options.weight, true) {
        Ok(Some(path)) => {
            if options.ranged_reach > 0 {
                let path_grids: Vec<_> = path.grids.iter().skip(1).map(|grid| (grid.y, grid.x)).collect();
                let percent = crate::params::value(crate::params::Param::caution_stairs_block_danger_percent);
                if let Some(k) = stairs_monster_on_path(st, &path_grids, percent, 3, options.ranged_reach) {
                    let name = crate::borg_flow_kill::borg_race_name(i32::from(st.kills.kills[k].r_idx)).to_bytes();
                    let to = who.to_string_lossy();
                    borg_io::borg_note(st, &format!("# Stairs not reachable: {} ahead, fighting at range (flight to the {to})", String::from_utf8_lossy(&name)));
                    return false;
                }
            }
            if budget.is_some_and(|budget| budget.refuses(st, path.grids.len().saturating_sub(1))) {
                return false;
            }
            borg_flow::commit_weighted_stair_path(st, who, why, &path.grids)
        }
        Ok(None) => false,
        Err(k) => {
            st.borg.flee_path_refused = true;
            if st.borg.status.desperate || !st.borg.flee_path_noted {
                if !st.borg.status.desperate {
                    st.borg.flee_path_noted = true;
                }
                let name = crate::borg_flow_kill::borg_race_name(i32::from(st.kills.kills[k].r_idx)).to_bytes();
                let to = who.to_string_lossy();
                borg_io::borg_note(st, &format!("# Stairs not reachable: {} in the way (flight to the {to})", String::from_utf8_lossy(&name)));
            }
            false
        }
    }
}

pub(crate) fn weighted_down_flight(st: &mut BorgState, depth: i32, weight: i32) -> bool {
    borg_flow::with_retreat_avoidance(st, GOAL_FLEE, |st| {
        weighted_flight(st, GOAL_FLEE, Some(Which::More), WeightedFlightOptions {
            depth, avoid: false, sneak: false, weight, ranged_reach: 0,
        }, None)
    })
}

/// Keep the desperate walk within its move limit, including clean detours.
/// Ranged-first still checks the route that would actually be committed.
pub(crate) fn bounded_desperate_flight(
    st: &mut BorgState, up: bool, max_moves: i32, ranged_reach: i32,
    mut budget: Option<&mut crate::borg_caution::DesperateWalkBudget>,
) -> bool {
    fight_through(st, GOAL_FLEE, |st| {
        if up {
            stair_less(st, GOAL_FLEE, false, max_moves, ranged_reach, budget.as_deref_mut())
        } else {
            stair_more(st, GOAL_FLEE, false, false, max_moves, ranged_reach)
        }
    })
}

pub(crate) fn weighted_stair_reachable(st: &mut BorgState, up: bool, avoid: bool, weight: i32) -> bool {
    let which = if up { Which::Less } else { Which::More };
    matches!(weighted_route(st, &[which], 250, avoid, false, weight, false), Ok(Some(_)))
}

/// Do a Stair-Flow. Look at how far away this grid is to my closest stair.
pub fn borg_flow_cost_stair(st: &mut BorgState, y: i32, x: i32, b_stair: i32) -> i32 {
    /* Clear the flow codes */
    borg_flow::borg_flow_clear(st);

    /* Paranoid */
    if b_stair == -1 {
        return 0;
    }

    /* Enqueue the player's grid (C reads any allocated entry) */
    let sy = st.stairs.less.y[b_stair as usize];
    let sx = st.stairs.less.x[b_stair as usize];
    borg_flow::borg_flow_enqueue_grid(st, sy, sx);

    /* Spread, but do NOT optimize */
    borg_flow::borg_flow_spread(st, 250, false, false, false, b_stair, false);

    /* Distance from the grid to the stair */
    let cost = i32::from(st.flow.cost_at(y, x));

    /* if it is impossible to get to the stairs, go off leash */
    if cost == 255 {
        return 0;
    }

    cost
}

/// Prepare to flee the level via stairs.
fn stair_both(st: &mut BorgState, why: i32, sneak: bool) -> bool {
    stair_kinds(st, why, sneak, None)
}

/// `stair_both` for the staircases of `only` (`None`: both kinds). The
/// review of #757: #743's fallback tries each kind on its own under the
/// combined flight's rules, not `stair_less`/`stair_more`'s (whose
/// `more_refused` the combined flow never applied).
fn stair_kinds(st: &mut BorgState, why: i32, sneak: bool, only: Option<Which>) -> bool {
    let up = !matches!(only, Some(Which::More));
    let down = !matches!(only, Some(Which::Less));
    /* None to flow to */
    if (!up || st.stairs.less.num == 0) && (!down || st.stairs.more.num == 0) {
        return false;
    }

    /* don't go down if hungry or low on food, unless fleeing a scary town */
    if !st.borg.goal.fleeing
        && !st.borg.mon.scary
        && st.stairs.less.num == 0
        && i32::from(st.borg.avoidance) <= st.borg.tr(BI_CURHP) * 15 / 10
        && (st.borg.tr(BI_ISWEAK) != 0 || st.borg.tr(BI_ISHUNGRY) != 0 || st.borg.tr(BI_FOOD) < 2)
    {
        return false;
    }

    /* Absolutely no diving if no light */
    if st.borg.tr(BI_LIGHT) == 0 && st.borg.tr(BI_CDEPTH) != 0 {
        return false;
    }

    // borg-reborn-rs (#557): no down staircase for a flight while rising.
    let down = down && !(why == GOAL_FLEE && crate::borg_caution::rising_holds_flee_descent(st));
    let weight = crate::borg_caution::stair_flight_weight(why, false);
    if weight > 0 {
        let direction = match (up, down) {
            (true, true) => None,
            (true, false) => Some(Which::Less),
            (false, true) => Some(Which::More),
            (false, false) => return false,
        };
        return weighted_flight(st, why, direction, WeightedFlightOptions {
            depth: 250, avoid: false, sneak, weight, ranged_reach: 0,
        }, None);
    }

    /* Clear the flow codes */
    borg_flow::borg_flow_clear(st);

    /* Enqueue useful grids */
    // borg-reborn-rs (#597): the parked fallback is decided across both
    // kinds, so a parked up staircase is no goal while a down one is free.
    let (mut enqueued, mut parked) = if up { enqueue_free_stairs(st, Which::Less) } else { (0, Vec::new()) };
    if down {
        let (more, more_parked) = enqueue_free_stairs(st, Which::More);
        enqueued += more;
        parked.extend(more_parked);
    }
    enqueue_parked_if_alone(st, enqueued, parked);

    /* Spread the flow */
    borg_flow::borg_flow_spread(st, 250, false, false, false, -1, sneak);

    commit_and_step(st, c"stairs", why)
}

/// borg-reborn-rs (#736): spread the desperate stair flow (to the up stairs,
/// the down stairs, or both with `up` `None`), as `desperate_flow` would,
/// run `f` on it, and put the flow state back as it was: an observation
/// only, so the rules after it read what they would have read.
fn with_stair_spread<R>(st: &mut BorgState, up: Option<bool>, f: impl FnOnce(&mut BorgState) -> R) -> R {
    let fl = &st.flow;
    let saved = (fl.head, fl.tail, fl.flow_x.clone(), fl.flow_y.clone(), fl.data_cost.clone(),
                 fl.data_know.clone(), fl.data_icky.clone(), fl.hunting);
    // As `desperate_flow` spreads it: desperate (dangerous grids are
    // crossed), no avoidance.
    let was = std::mem::replace(&mut st.borg.status.desperate, true);
    borg_flow::borg_flow_clear(st);
    if up != Some(false) {
        enqueue_stairs(st, Which::Less);
    }
    if up != Some(true) {
        enqueue_stairs(st, Which::More);
    }
    let optimize = st.borg.tr(BI_CLEVEL) > 35 || st.borg.tr(BI_LIGHT) == 0;
    borg_flow::borg_flow_spread(st, 250, optimize, false, false, -1, false);
    let r = f(st);
    st.borg.status.desperate = was;
    let fl = &mut st.flow;
    (fl.head, fl.tail, fl.flow_x, fl.flow_y, fl.data_cost, fl.data_know, fl.data_icky, fl.hunting) = saved;
    r
}

/// borg-reborn-rs (#736, owner: "the acolyte is going to be in the way. The
/// path to the stairs is not clean, so the 'desperate for stairs' should see
/// that the stairs are not reachable"): walk the desperate flow's path from
/// the Borg to the up (`up`) or down stairs. The first awake monster on a
/// grid of the path, or next to one, whose danger to the Borg is at least
/// `percent` of its HP, is returned (its index in `st.kills`). `None`: a
/// clean path, or no stairs to flow to.
pub fn stair_path_blocker(st: &mut BorgState, up: bool, percent: i32) -> Option<usize> {
    let track = if up { &st.stairs.less } else { &st.stairs.more };
    if track.num == 0 {
        return None;
    }
    with_stair_spread(st, Some(up), |st| path_blocker(st, percent))
}

/// borg-reborn-rs (#751, owner on 247597266: the Mage walked at a cutpurse
/// and an apprentice between it and the stairs, with 22 Flasks of oil): the
/// first awake monster within `reach` grids of the desperate walk's path to
/// the up (`up`) or down stairs and nearer them than the Borg, whose danger
/// is at least `percent` of the HP. `None`: none, or no stairs.
pub fn stair_path_ahead(st: &mut BorgState, up: bool, percent: i32, reach: i32) -> Option<usize> {
    let track = if up { &st.stairs.less } else { &st.stairs.more };
    if track.num == 0 {
        return None;
    }
    with_stair_spread(st, Some(up), |st| path_blocker_with(st, percent, 3, reach))
}

/// borg-reborn-rs (#736, owner: "it stepped away in the wrong direction,
/// instead of W he should have stepped SE towards the exit"): the steps from
/// each of the eight grids around the Borg (in `ddd` order) to the nearest
/// staircase, up or down, by the desperate flow. 255: none known, or not
/// reachable from that grid.
pub fn stair_steps_around(st: &mut BorgState) -> [i32; 8] {
    if st.stairs.less.num == 0 && st.stairs.more.num == 0 {
        return [255; 8];
    }
    with_stair_spread(st, None, |st| {
        let (cy, cx) = (st.borg.c.y, st.borg.c.x);
        std::array::from_fn(|i| {
            let x = cx + i32::from(engine::ddx_ddd(i));
            let y = cy + i32::from(engine::ddy_ddd(i));
            if engine::square_in_bounds(x, y) { i32::from(st.flow.cost_at(y, x)) } else { 255 }
        })
    })
}

/// The walk of `stair_path_blocker` over the spread flow costs.
fn path_blocker(st: &mut BorgState, percent: i32) -> Option<usize> {
    // borg-reborn-rs (#751, owner: "stop flight when other monsters are IN
    // BETWEEN the stairs, not close"): with caution_stairs_clean_path at 2,
    // only a monster on the path blocks it, for the desperate walk and for
    // every other caller of this walk (#743's flights). At 3 (owner,
    // 93034700: "he has to actually walk past his opponent"), a monster
    // next to the path blocks it only when it is ahead: nearer the
    // staircase at the path's end than the Borg.
    let mode = crate::borg_caution::stairs_clean_path_mode();
    path_blocker_with(st, percent, mode, blocker_reach(mode))
}

/// `path_blocker` for a given mode and reach (grids from the path).
fn path_blocker_with(st: &mut BorgState, percent: i32, mode: i32, reach: i32) -> Option<usize> {
    let borg = (st.borg.c.y, st.borg.c.x);
    let path = walk_path(
        borg,
        |y, x| engine::square_in_bounds(x, y).then(|| i32::from(st.flow.cost_at(y, x))),
        |i| (i32::from(engine::ddy_ddd(i)), i32::from(engine::ddx_ddd(i))),
    );
    stairs_monster_on_path(st, &path, percent, mode, reach)
}

fn stairs_monster_on_path(st: &mut BorgState, path: &[(i32, i32)], percent: i32, mode: i32, reach: i32) -> Option<usize> {
    let hp = st.borg.tr(BI_CURHP).max(1);
    first_blocker(
        st,
        path,
        (st.borg.c.y, st.borg.c.x),
        mode,
        reach,
        |st, y, x| if engine::square_in_bounds(x, y) { usize::from(st.cave.grid(x, y).kill) } else { 0 },
        |st, k| st.kills.kills[k].awake && dangerous_path_blocker(st, k, hp, percent),
    )
}

/// The flow's path from `start` (y, x): each step the neighbour with the
/// lowest cost below the current grid's, in `step(i)`'s order (the engine's
/// `ddy_ddd`/`ddx_ddd`), until a grid of cost 0 (the staircase) or none
/// lower. `cost` is `None` out of bounds. The review of #757 asked for
/// tests on constructed paths, hence no engine here.
fn walk_path(start: (i32, i32), cost: impl Fn(i32, i32) -> Option<i32>, step: impl Fn(usize) -> (i32, i32)) -> Vec<(i32, i32)> {
    let (mut y, mut x) = start;
    let mut path = Vec::new();
    for _ in 0..250 {
        let here = cost(y, x).unwrap_or(255);
        if here == 0 || here >= 250 {
            break;
        }
        let mut next = None;
        for i in 0..8 {
            let (dy, dx) = step(i);
            let (ny, nx) = (y + dy, x + dx);
            let Some(c) = cost(ny, nx) else { continue };
            if c < here && next.is_none_or(|(_, _, b)| c < b) {
                next = Some((ny, nx, c));
            }
        }
        let Some((ny, nx, _)) = next else { break };
        (y, x) = (ny, nx);
        path.push((y, x));
    }
    path
}

/// The first monster in the way of `path` (#736, #751): on a grid of the
/// path, or within `reach` grids of one (`blocker_reach`: 1 in modes 1 and
/// 3, 0 in mode 2), where mode 3 keeps only a monster
/// nearer the staircase (the path's last grid) than the Borg at `borg`.
/// `kill_at` gives the monster index on a grid (0: none, or out of bounds);
/// `blocks` says whether that monster stops the walk (awake and dangerous).
/// Each monster is judged once, at the first grid of the path it touches.
fn first_blocker<C>(
    ctx: &mut C,
    path: &[(i32, i32)],
    borg: (i32, i32),
    mode: i32,
    reach: i32,
    kill_at: impl Fn(&C, i32, i32) -> usize,
    mut blocks: impl FnMut(&mut C, usize) -> bool,
) -> Option<usize> {
    let stairs = path.last().copied().unwrap_or(borg);
    let borg_far = grids_apart(borg, stairs);
    let mut seen = [false; 1024];
    for &(y, x) in path {
        for dy in -reach..=reach {
            for dx in -reach..=reach {
                let (my, mx) = (y + dy, x + dx);
                let k = kill_at(ctx, my, mx);
                if k == 0 || k >= seen.len() || seen[k] {
                    continue;
                }
                let beside = dy != 0 || dx != 0;
                // The review of #757: a monster beside the path but not
                // ahead is not marked seen, so the grid it stands on, if the
                // walk reaches it, still judges it as on the path.
                if beside && !beside_blocks(mode, grids_apart((my, mx), stairs), borg_far) {
                    continue;
                }
                seen[k] = true;
                if blocks(ctx, k) {
                    return Some(k);
                }
            }
        }
    }
    None
}

fn dangerous_path_blocker(st: &mut BorgState, k: usize, hp: i32, percent: i32) -> bool {
    let (cy, cx) = (st.borg.c.y, st.borg.c.x);
    // borg-reborn-rs (#1740): a breeder during the breeder rate leave or
    // flight, on its damage alone.
    let danger = if crate::borg_caution::breeder_walk_damage_only(st, k) {
        crate::params::damage_only(|| crate::borg_danger::borg_danger_one_kill(st, cy, cx, 1, k as i32, true, false))
    } else {
        crate::borg_danger::borg_danger_one_kill(st, cy, cx, 1, k as i32, true, false)
    };
    danger * 100 >= hp * percent
}

/// Grid steps between two grids (king moves, Chebyshev), for #751's mode 3;
/// not `engine::distance`, the game's `max + min / 2`.
fn grids_apart(a: (i32, i32), b: (i32, i32)) -> i32 {
    (a.0 - b.0).abs().max((a.1 - b.1).abs())
}

/// borg-reborn-rs (#751): how far from a grid of the path a monster blocks
/// it: 0 = only on it (mode 2), 1 = on or next to it (#736's mode 1, and
/// mode 3, which then asks `beside_blocks`).
fn blocker_reach(mode: i32) -> i32 {
    if mode == 2 { 0 } else { 1 }
}

/// borg-reborn-rs (#751, mode 3): a monster next to the path, `monster_far`
/// steps from the staircase at its end, blocks it only when it is nearer
/// that staircase than the Borg (`borg_far`): one the walk has to pass.
/// (The flow cost cannot tell: the flow skips the grids of monsters and
/// dangerous grids.) In the other modes every monster next to the path
/// counts (mode 2 sees none).
fn beside_blocks(mode: i32, monster_far: i32, borg_far: i32) -> bool {
    mode != 3 || monster_far < borg_far
}

/// Prepare to flow towards "up" stairs.
fn stair_less(
    st: &mut BorgState, why: i32, sneak: bool, depth: i32, ranged_reach: i32,
    budget: Option<&mut crate::borg_caution::DesperateWalkBudget>,
) -> bool {
    /* forced to go up */
    if engine::player_opt(OPT_birth_force_descend) {
        return false;
    }

    /* None to flow to */
    if st.stairs.less.num == 0 {
        return false;
    }

    let weight = crate::borg_caution::stair_flight_weight(why, st.borg.goal.fleeing || st.borg.goal.leaving);
    if weight > 0 {
        let avoid = st.borg.tr(BI_CLEVEL) <= 35 && st.borg.tr(BI_LIGHT) != 0 && !st.borg.status.desperate;
        return weighted_flight(st, why, Some(Which::Less), WeightedFlightOptions {
            depth, avoid, sneak, weight, ranged_reach,
        }, budget);
    }

    spread_unweighted_stairs(st, Which::Less, 250, sneak);
    let steps = st.flow.cost_at(st.borg.c.y, st.borg.c.x);
    if steps < 250 && budget.is_some_and(|budget| budget.refuses(st, usize::from(steps))) {
        return false;
    }

    commit_and_step(st, c"up-stairs", why)
}

/// borg-reborn-rs (#1705, owner 2026-12-02: "when he cannot find an up
/// stair but he knows a down stair, he should go down the stairs and up"):
/// `stairs_bounce_without_upstair` is on, stairs are connected (going down
/// puts an up staircase under the player, `gen-util.c:429-436`), descent is
/// not forced, the Borg is in the dungeon, and it knows a down staircase.
/// C's "No up stairs found. do down then back up" ran because C skips
/// `more_refused`'s gates when no up staircase is known; #1177's
/// `stairs_descent_gates_without_upstair` applies them, so a Borg not
/// prepared for the next depth never bounced (Druid 1954553879: 15,290 game
/// turns on one DL1 level, 10 times on a down staircase).
pub(crate) fn stair_bounce_allowed(st: &BorgState) -> bool {
    stair_bounce_rule(
        crate::params::value(crate::params::Param::stairs_bounce_without_upstair) != 0,
        engine::player_opt(crate::headers::list_options_h::OPT_birth_connect_stairs),
        engine::player_opt(crate::headers::list_options_h::OPT_birth_force_descend),
        st.borg.tr(crate::borg_headers::borg_trait_h::BI_CDEPTH),
        i32::from(st.stairs.more.num),
    )
}

/// #1705: run `f` (a descent flow or check) as a stair bounce: `more_refused`
/// skips its preparation gate and keeps the others.
pub(crate) fn as_stair_bounce<T>(st: &mut BorgState, f: impl FnOnce(&mut BorgState) -> T) -> T {
    let was = std::mem::replace(&mut st.borg.mon.stair_bounce_gate, true);
    let out = f(st);
    st.borg.mon.stair_bounce_gate = was;
    out
}

/// `stair_bounce_allowed` with its inputs given.
fn stair_bounce_rule(on: bool, connected: bool, forced: bool, depth: i32, down_known: i32) -> bool {
    on && connected && !forced && depth > 0 && down_known > 0
}

/// borg-reborn-rs (#1732): may the bored leave-level code press `<` on the
/// staircase underfoot in the think that decided to go up
/// (`stairs_take_up_underfoot`)? `on_less`: the Borg stands on an up
/// staircase; `recall_hold`: `borg_caution::recall_holds_up_stair` there.
/// A staircase stair scum (#1061) takes itself (`borg_stair_scum::leave`,
/// later in the same think, with its hold on a second same-turn return to
/// town) is left to it; when stair scum cannot take it (stranded, no route)
/// the take applies (review of #1735). The Recall hold (a danger estimate)
/// and the stair-scum probe (its map, with a live preparedness check that
/// the decision trace records) are evaluated only once the switch and the
/// cheap gates pass, so the switch at 0 reads nothing (re-review of #1735).
pub(crate) fn up_underfoot_allowed(
    st: &mut BorgState, on_less: bool, recall_hold: impl FnOnce(&mut BorgState) -> bool,
) -> bool {
    let on = crate::params::value(crate::params::Param::stairs_take_up_underfoot) != 0;
    let forced = engine::player_opt(crate::headers::list_options_h::OPT_birth_force_descend);
    if !up_underfoot_rule(on, st.borg.stair_less, on_less, forced, false, false) {
        return false;
    }
    if recall_hold(st) {
        return false;
    }
    !crate::borg_stair_scum::takes_up_underfoot(st)
}

/// `up_underfoot_allowed` with its inputs given: the switch, the decision
/// to go up (`stair_less`), the staircase underfoot, the two gates of
/// caution's "Take stairs up" (forced descent, the DL1 Recall hold), and
/// stair scum taking this staircase itself.
fn up_underfoot_rule(on: bool, stair_less: bool, on_less: bool, forced: bool, recall_hold: bool, scum: bool) -> bool {
    on && stair_less && on_less && !forced && !recall_hold && !scum
}

/// borg-reborn-rs (#1725, owner 2026-12-03: "every time he ends up in the
/// WoR decision, he first check if a stair is reachable and take it? A stair
/// in either way? If it goes down then the decision to go up immediately
/// should also kick."): with `recall_stairs_first`, before a Word of Recall
/// that is a way off a level the Borg is stuck on (the twitch fallback, the
/// bored "Recalling to town (no stairs)", the breeder-level Recall), use a
/// staircase if one can be used:
///
/// 1. on an up staircase, take it; on a down staircase, with connected
///    stairs, take it as a #1705 stair bounce (the first think one level
///    below goes back up), unless `more_refused` refuses the bounce (food, a
///    held sale, light, Recall);
/// 2. else walk to the nearest staircase of either kind on the Borg's map
///    (the jumpstart's wiped lists do not matter) that is reachable: within
///    `recall_stairs_first_max_steps` steps, every grid of the route known,
///    with no known monster on it or next to it and no danger
///    (owner, 2026-12-03: "within 30 steps, clean path only"); on arrival
///    the next stuck think takes it under 1.;
/// 3. else nothing: the caller reads Recall as before.
///
/// Only when the caller would try Recall (in the dungeon, none counting
/// down, a Recall carried) and descent is not forced. True: a key was
/// queued (a staircase, a preparation spell or the walk's first step).
/// The walk keeps the gates of `stair_kinds`: no walk without light, and no
/// down staircase while hungry or weak.
pub(crate) fn recall_stairs_first(st: &mut BorgState) -> bool {
    use crate::borg_headers::borg_trait_h::BI_RECALL;
    use crate::headers::list_options_h::OPT_birth_connect_stairs;
    use crate::params::{value as p, Param};

    if !recall_stairs_gate(
        p(Param::recall_stairs_first) != 0,
        st.borg.tr(BI_CDEPTH),
        st.borg.goal.recalling,
        st.borg.tr(BI_RECALL),
        engine::player_opt(OPT_birth_force_descend),
    ) {
        return false;
    }
    // The #1705 bounce: down puts the Borg on the connected up staircase.
    let down = engine::player_opt(OPT_birth_connect_stairs)
        && st.borg.tr(BI_ISWEAK) == 0
        && st.borg.tr(BI_ISHUNGRY) == 0
        && st.borg.tr(BI_FOOD) >= 2
        && !as_stair_bounce(st, |st| more_refused(st, false));

    let here = st.borg.c;
    st.stairs.recall_walk = None;
    if let Some(key) = underfoot_stair_key(u32::from(st.cave.grid(here.x, here.y).feat), down) {
        let _ = take_stair_instead_of_recall(st, key == b'>');
        return true;
    }

    /* No walk without light */
    if st.borg.tr(BI_LIGHT) == 0 {
        return false;
    }
    let stairs = walk_stair_targets(|x, y| u32::from(st.cave.grid(x, y).feat), here, down);
    let max_steps = p(Param::recall_stairs_first_max_steps);
    let Some(path) = clean_stair_walk(st, &stairs, max_steps) else {
        return false;
    };
    let steps = path.grids.len().saturating_sub(1);
    let target = *path.grids.last().expect("a stair path includes its target");
    let to_down = u32::from(st.cave.grid(target.x, target.y).feat) == crate::headers::list_terrain_h::FEAT_MORE;
    borg_io::borg_note(st, &format!("# Walking {steps} steps to a staircase instead of Recall (#1725)"));
    if !borg_flow::commit_planned_stair_path(st, c"stairs", crate::borg_think_dungeon::GOAL_BORE, &path.grids) {
        return false;
    }
    st.stairs.recall_walk = Some(RecallWalk {
        target,
        down: to_down,
        level_started: st.borg.time.level,
        seq: st.flow.commit_seq,
    });
    true
}

/// #1725: take the staircase underfoot instead of Recall: `<`, or `>` as a
/// #1705 bounce (the leave-level spells first, as #1174's underfoot dive).
/// False: a leave-level spell was cast instead, and the staircase waits.
fn take_stair_instead_of_recall(st: &mut BorgState, down: bool) -> bool {
    if !down {
        borg_io::borg_note(st, "# Taking the up staircase underfoot instead of Recall (#1725)");
        borg_io::borg_keypress(st, crate::headers::ui_event_h::keycode_t::from(b'<'));
        return true;
    }
    borg_io::borg_note(st, "# Stair bounce instead of Recall: down, to come straight back up (#1725)");
    if borg_prep_leave_level_spells(st) {
        return false;
    }
    st.borg.mon.stair_bounce_from = Some(st.borg.tr(BI_CDEPTH));
    borg_io::borg_keypress(st, crate::headers::ui_event_h::keycode_t::from(b'>'));
    true
}

/// #1725: the walk is still the Borg's: its flow is the committed one, on
/// the level it was planned on, and its goal (`GOAL_BORE`) is still the
/// active one. A goal cancelled since (re-review of #1731: poison on the last
/// step, `borg_update`) changes neither the flow nor the level.
fn own_recall_walk(st: &BorgState) -> Option<RecallWalk> {
    st.stairs.recall_walk.filter(|walk| {
        walk.seq == st.flow.commit_seq
            && walk.level_started == st.borg.time.level
            && i32::from(st.borg.goal.type_0) == crate::borg_think_dungeon::GOAL_BORE
    })
}

/// #1725 (review of #1731, finding 1): a step of the walk taken instead of
/// Recall goes only onto a grid that is still clean on the current map
/// (`clean_grid`): a monster that moved onto or beside it since the walk was
/// planned ends the walk, and the next stuck think decides again. Any other
/// flow's step is not checked here.
pub(crate) fn recall_walk_step_clean(st: &mut BorgState, why: i32, next: loc) -> bool {
    if why != crate::borg_think_dungeon::GOAL_BORE || own_recall_walk(st).is_none() {
        return true;
    }
    if clean_grid(st, next) {
        return true;
    }
    st.stairs.recall_walk = None;
    borg_io::borg_note(st, "# Stair walk instead of Recall stopped: its next step is not clean (#1725)");
    false
}

/// #1725 (review of #1731, finding 2): on the staircase the walk went to,
/// take it at once, before caution's own stair takes, which know nothing
/// of the bounce: a down staircase is a #1705 bounce, refused as at the
/// start (hunger, `more_refused`), and the next stuck think decides again.
/// True: a key was queued.
pub(crate) fn recall_walk_arrived(st: &mut BorgState) -> bool {
    use crate::headers::list_options_h::OPT_birth_connect_stairs;
    let Some(walk) = own_recall_walk(st) else {
        st.stairs.recall_walk = None;
        return false;
    };
    if st.borg.c != walk.target {
        return false;
    }
    st.stairs.recall_walk = None;
    if engine::player_opt(OPT_birth_force_descend) {
        return false;
    }
    let down = walk.down
        && engine::player_opt(OPT_birth_connect_stairs)
        && st.borg.tr(BI_ISWEAK) == 0
        && st.borg.tr(BI_ISHUNGRY) == 0
        && st.borg.tr(BI_FOOD) >= 2
        && !as_stair_bounce(st, |st| more_refused(st, false));
    if walk.down && !down {
        return false;
    }
    if !take_stair_instead_of_recall(st, down) {
        // A leave-level spell first: the arrival waits for the next think.
        st.stairs.recall_walk = Some(walk);
    }
    true
}

/// #1725: the gate applies only where the caller would try Recall: the
/// switch on, in the dungeon, no Recall counting down, a Recall carried
/// (`BI_RECALL`), and descent not forced (which forbids every up staircase).
fn recall_stairs_gate(on: bool, depth: i32, recalling: i32, recall_carried: i32, forced: bool) -> bool {
    on && depth > 0 && recalling == 0 && recall_carried > 0 && !forced
}

/// #1725: the key for the staircase underfoot (`feat`): `<` on an up
/// staircase, `>` on a down staircase when a bounce is allowed (`down`).
fn underfoot_stair_key(feat: u32, down: bool) -> Option<u8> {
    use crate::headers::list_terrain_h::{FEAT_LESS, FEAT_MORE};
    match feat {
        FEAT_LESS => Some(b'<'),
        FEAT_MORE if down => Some(b'>'),
        _ => None,
    }
}

/// #1725: the staircases on the Borg's map to walk to, in map order: every
/// up staircase, the down staircases when a bounce is allowed (`down`), not
/// the one underfoot. Read from the map, not the stair lists, which the
/// jumpstart wipes.
fn walk_stair_targets(feat_at: impl Fn(i32, i32) -> u32, here: loc, down: bool) -> Vec<loc> {
    use crate::headers::list_terrain_h::{FEAT_LESS, FEAT_MORE};
    let mut stairs = Vec::new();
    for y in 1..crate::borg_cave::AUTO_MAX_Y - 1 {
        for x in 1..crate::borg_cave::AUTO_MAX_X - 1 {
            let feat = feat_at(x, y);
            if (feat == FEAT_LESS || (down && feat == FEAT_MORE)) && (loc { x, y }) != here {
                stairs.push(loc { x, y });
            }
        }
    }
    stairs
}

/// #1725: the shortest route to one of `stairs` within `max_steps` steps
/// on known grids, entering no grid with a known monster on it or next to it
/// and no grid with danger. No fight-through, no flight danger rule.
fn clean_stair_walk(st: &mut BorgState, stairs: &[loc], max_steps: i32) -> Option<borg_flow::StairPath> {
    if stairs.is_empty() || max_steps <= 0 {
        return None;
    }
    let was = std::mem::replace(&mut st.flow.flight_no_danger, false);
    let path = borg_flow::weighted_stair_path(st, stairs, max_steps, true, false, 0, clean_grid);
    st.flow.flight_no_danger = was;
    path
}

/// #1725: a grid of a clean walk: known, no known monster on it or on the
/// eight around it, and no danger there.
fn clean_grid(st: &mut BorgState, grid: loc) -> bool {
    use crate::headers::list_terrain_h::FEAT_NONE;
    if u32::from(st.cave.grid(grid.x, grid.y).feat) == FEAT_NONE {
        return false;
    }
    for dy in -1..=1 {
        for dx in -1..=1 {
            let (x, y) = (grid.x + dx, grid.y + dy);
            if engine::square_in_bounds(x, y) && st.cave.grid(x, y).kill != 0 {
                return false;
            }
        }
    }
    crate::borg_danger::borg_danger(st, grid.y, grid.x, 1, true, false) == 0
}

/// borg-reborn-rs (#548, review of #566): the refusals of
/// `borg_flow_stair_more` before its flow (with an up staircase known: not
/// prepared for the next depth unless `brave`, hungry, a sale held, no
/// light; and recalling), shared with #544's flight down a known staircase
/// so the two agree. True: no descent.
pub(crate) fn more_refused(st: &mut BorgState, brave: bool) -> bool {
    use crate::params::{value as p, Param};

    /* if there are no down stairs, don't filter use of up stairs */
    // borg-reborn-rs (#1177, from the #1173 investigation; C's defect,
    // borg-flow-stairs.c:193, tracked upstream as better-borg-c #540 and
    // neo-angband-tracker #629): the four gates below guard the descent
    // itself, but C applies them only when an up staircase has been seen.
    // stairs_descent_gates_without_upstair applies them always; 0 keeps C.
    if st.stairs.less.num != 0 || p(Param::stairs_descent_gates_without_upstair) != 0 {
        /* not unless safe or brave */
        // borg-reborn-rs (#1705): nor on a stair bounce, which comes straight
        // back up; the food, sale and light gates below still refuse it.
        if !brave && !st.borg.mon.stair_bounce_gate {
            let depth = st.borg.tr(BI_CDEPTH) + 1;
            if crate::borg_prepared::prepared_c_for_decision(st, depth).is_some() {
                return true;
            }
        }

        /* dont go down if hungry or low on food, unless fleeing a scary town */
        if !brave
            && st.borg.tr(BI_CDEPTH) != 0
            && !st.borg.mon.scary
            && (st.borg.tr(BI_ISWEAK) != 0
                || st.borg.tr(BI_ISHUNGRY) != 0
                || st.borg.tr(BI_FOOD) < 2)
        {
            return true;
        }

        /* If I need to sell crap, then don't go down */
        if crate::borg_trip::legacy_sale_hold(st) {
            return true;
        }

        /* No diving if no light */
        if st.borg.tr(BI_LIGHT) == 0 {
            return true;
        }
    }

    /* don't head for the stairs if you are recalling,  */
    /* even if you are fleeing. */
    // borg-reborn-rs (#603): unless caution_recall_wait_as_usual.
    if crate::borg_caution::recall_restricts(st) {
        return true;
    }

    false
}

/// borg-reborn-rs (#548): enqueue the down staircases without a monster on
/// them (`enqueue_stairs`), for #544's capped flight.
pub(crate) fn enqueue_down_stairs(st: &mut BorgState) {
    enqueue_stairs(st, Which::More);
}

/// Prepare to flow towards "down" stairs.
fn stair_more(st: &mut BorgState, why: i32, sneak: bool, brave: bool, depth: i32, ranged_reach: i32) -> bool {
    /* None to flow to */
    if st.stairs.more.num == 0 {
        return false;
    }

    // borg-reborn-rs (#557): no flight down a staircase while rising.
    if why == GOAL_FLEE && crate::borg_caution::rising_holds_flee_descent(st) {
        return false;
    }

    if more_refused(st, brave) {
        return false;
    }

    let weight = crate::borg_caution::stair_flight_weight(why, false);
    if weight > 0 {
        return weighted_flight(st, why, Some(Which::More), WeightedFlightOptions {
            depth, avoid: false, sneak, weight, ranged_reach,
        }, None);
    }

    spread_unweighted_stairs(st, Which::More, depth, sneak);

    commit_and_step(st, c"down-stairs", why)
}

/// Note a spell cast before leaving the level and keep from resting.
fn prep_cast(st: &mut BorgState, what: &str, no_rest: i32) -> bool {
    borg_io::borg_note(st, what);
    st.borg.no_rest_prep = no_rest;
    true
}

/// Cast spells before leaving the level.
pub fn borg_prep_leave_level_spells(st: &mut BorgState) -> bool {
    /* if we are running away, just run. */
    if st.borg.goal.fleeing {
        return false;
    }

    /* if we are low on mana, don't prep. */
    if st.borg.tr(BI_CURSP) < (st.borg.tr(BI_MAXSP) * 6) / 10 {
        return false;
    }

    /* Cast haste */
    if !st.borg.temp.fast && borg_magic::borg_spell_fail(st, HASTE_SELF, 15) {
        return prep_cast(st, "# Casting speed spell before leaving level.", 5000);
    }

    /* Cast resistance */
    let t = &st.borg.temp;
    let resists = i32::from(t.res_fire)
        + i32::from(t.res_acid)
        + i32::from(t.res_elec)
        + i32::from(t.res_cold);
    if resists < 3 && borg_magic::borg_spell_fail(st, RESISTANCE, 15) {
        return prep_cast(st, "# Casting Resistance spell before leaving level.", 21000);
    }

    /* Cast fastcast */
    if !st.borg.temp.fastcast && borg_magic::borg_spell_fail(st, MANA_CHANNEL, 15) {
        return prep_cast(st, "# Casting Mana Channel spell before leaving level.", 6000);
    }

    /* Cast Berserk Strength */
    if !st.borg.temp.berserk && borg_magic::borg_spell_fail(st, BERSERK_STRENGTH, 15) {
        return prep_cast(st, "# Casting Berserk Strength spell before leaving level.", 10000);
    }

    /* Cast heroism if above level it gives temp attribute */
    // borg-reborn-rs (#1581, #883): the level first. `borg_spell_fail`
    // casts, so read second it spent 2 SP on a heal-only prayer below the
    // level, then the test failed and the prep went on (Priest
    // Borg261130012454's replay: 15 casts at CL16). The level is inclusive
    // (review of #1584): at it the spell already grants 1+1d1 turns of HERO,
    // but only while that outlasts the ticks to the next action; slowed, the
    // prep would cast it again every think instead of descending.
    if !st.borg.temp.hero
        && crate::borg_caution::heroism_spell_boosts_now(st)
        && borg_magic::borg_spell_fail(st, HEROISM, 15)
    {
        return prep_cast(st, "# Casting Heroism spell before leaving level.", 3000);
    }

    /* Cast regen just before returning to dungeon */
    if !st.borg.temp.regen && borg_magic::borg_spell_fail(st, RAPID_REGENERATION, 15) {
        return prep_cast(st, "# Casting Regen before leaving level.", 6000);
    }

    /* Cast Smite Evil just before returning to dungeon */
    if !st.borg.temp.smite_evil
        && st.borg.tr(BI_WS_EVIL) == 0
        && borg_magic::borg_spell_fail(st, SMITE_EVIL, 15)
    {
        return prep_cast(st, "# Casting Smite Evil before leaving level.", 21000);
    }

    /* Cast Venom just before returning to dungeon */
    if !st.borg.temp.venom
        && st.borg.tr(BI_WB_POIS2) == 0
        && st.borg.tr(BI_WB_POIS3) == 0
        && borg_magic::borg_spell_fail(st, VENOM, 15)
    {
        return prep_cast(st, "# Casting Venom before leaving level.", 18000);
    }

    /* Cast PFE just before returning to dungeon */
    if !st.borg.temp.prot_from_evil && borg_magic::borg_spell_fail(st, PROTECTION_FROM_EVIL, 15) {
        /* C bug 27: wraps past clevel 32 */
        let no_rest = st.borg.tr(BI_CLEVEL) * 1000;
        return prep_cast(st, "# Casting PFE before leaving level.", no_rest);
    }

    /* Cast bless prep things */
    if !st.borg.temp.bless
        && (borg_magic::borg_spell_fail(st, BLESS, 15)
            || borg_magic::borg_spell_fail(st, DEMON_BANE, 15))
    {
        return prep_cast(st, "# Casting blessing before leaving level.", 11000);
    }
    false
}

/// `borg_init_flow_stairs()`: 16 entries for each list.
pub fn borg_init_flow_stairs(st: &mut BorgState) {
    /* Track "up" stairs */
    st.stairs.less.init(16);

    /* Track "down" stairs */
    st.stairs.more.init(16);
}

/// `borg_free_flow_stairs()`.
pub fn borg_free_flow_stairs(st: &mut BorgState) {
    st.stairs.more.free();
    st.stairs.less.free();
}

#[cfg(test)]
mod blocker_reach_tests {
    use super::{beside_blocks, blocker_reach, first_blocker, walk_path};

    /// #751: mode 2 looks only at the path's grids, modes 1 and 3 also next
    /// to them.
    #[test]
    fn on_the_path_or_next_to_it() {
        assert_eq!(blocker_reach(2), 0);
        assert_eq!(blocker_reach(1), 1);
        assert_eq!(blocker_reach(3), 1);
    }

    /// #751 mode 3 (93034700): the apprentice beside the path 7 steps from
    /// the stairs, the Borg 8, blocks; one behind the Borg (9) or level with
    /// it does not. Mode 1 counts both.
    /// The review of #757 (#751's "Done when"): constructed paths. A
    /// corridor along row 5 from the Borg at (5,10) to the staircase at
    /// (5,2), its cost x - 2; the rows beside it are floor the flow did not
    /// reach (255: the flow skips monster grids). The cases the issue names:
    /// on the path, on the staircase, beside the path ahead, next to the Borg
    /// level with it, and a monster asleep.
    const DIRS: [(i32, i32); 8] = [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)];

    fn corridor() -> Vec<(i32, i32)> {
        let cost = |y: i32, x: i32| {
            if !(0..20).contains(&y) || !(0..20).contains(&x) {
                None
            } else if y == 5 && (2..=10).contains(&x) {
                Some(x - 2)
            } else {
                Some(255)
            }
        };
        walk_path((5, 10), cost, |i| DIRS[i])
    }

    /// `first_blocker` over the corridor with one monster (index 1) at
    /// `at`, awake or not, every awake monster dangerous.
    fn blocked(mode: i32, at: (i32, i32), awake: bool) -> bool {
        let mut ctx = at;
        first_blocker(&mut ctx, &corridor(), (5, 10), mode, blocker_reach(mode), |m, y, x| usize::from(*m == (y, x)), |_, _| awake).is_some()
    }

    /// The review of #757, finding 1: a path that winds away from the
    /// staircase. The monster on its second grid (10,22) is first met beside
    /// the first grid, where it is not nearer the stairs than the Borg (8
    /// steps each); it still blocks when the walk reaches it, in every mode.
    #[test]
    fn a_monster_on_a_winding_walk_blocks() {
        let path = [(10, 20), (10, 21), (10, 22), (9, 23), (8, 24), (7, 25), (6, 26), (5, 26), (4, 26), (3, 26), (2, 26)];
        let cost = |y: i32, x: i32| {
            if !(0..30).contains(&y) || !(0..30).contains(&x) {
                return None;
            }
            Some(path.iter().position(|&g| g == (y, x)).map_or(255, |i| (path.len() - 1 - i) as i32))
        };
        let walk = walk_path((10, 20), cost, |i| DIRS[i]);
        assert_eq!(walk, path[1..].to_vec());
        for mode in [1, 2, 3] {
            let mut ctx = (10, 22);
            let hit = first_blocker(&mut ctx, &walk, (10, 20), mode, blocker_reach(mode), |m, y, x| usize::from(*m == (y, x)), |_, _| true);
            assert!(hit.is_some(), "on the walk, mode {mode}");
        }
    }

    /// The ranged-first test (`stair_path_ahead`): mode 3 with a wider
    /// reach. 247597266's shape: two grids beside the walk, ahead.
    #[test]
    fn a_monster_ahead_within_reach() {
        let at = |at: (i32, i32), reach: i32| {
            let mut ctx = at;
            first_blocker(&mut ctx, &corridor(), (5, 10), 3, reach, |m, y, x| usize::from(*m == (y, x)), |_, _| true).is_some()
        };
        assert!(!at((3, 7), 1), "two grids off the path: not next to it");
        assert!(at((3, 7), 2), "within two grids, nearer the stairs");
        assert!(!at((3, 11), 3), "behind the Borg");
    }

    #[test]
    fn the_corridor_path_ends_on_the_staircase() {
        assert_eq!(corridor(), (2..=9).rev().map(|x| (5, x)).collect::<Vec<_>>());
    }

    #[test]
    fn a_monster_on_the_path_or_the_staircase_blocks_in_every_mode() {
        for mode in [1, 2, 3] {
            assert!(blocked(mode, (5, 6), true), "on the path, mode {mode}");
            assert!(blocked(mode, (5, 2), true), "on the staircase, mode {mode}");
            assert!(!blocked(mode, (5, 6), false), "asleep, mode {mode}");
        }
    }

    #[test]
    fn a_monster_beside_the_path_ahead() {
        // 93034700's shape: beside the walk, nearer the stairs (6) than the
        // Borg (8).
        assert!(blocked(1, (4, 8), true));
        assert!(!blocked(2, (4, 8), true));
        assert!(blocked(3, (4, 8), true));
    }

    #[test]
    fn a_monster_next_to_the_borg_level_with_it() {
        // 2095979189's shape: next to the Borg and to the path's first step,
        // as far from the stairs as the Borg (8): only mode 1 counts it.
        assert!(blocked(1, (6, 10), true));
        assert!(!blocked(2, (6, 10), true));
        assert!(!blocked(3, (6, 10), true));
        // Behind the Borg, next to no grid of the path: nothing counts it.
        for mode in [1, 2, 3] {
            assert!(!blocked(mode, (5, 12), true), "behind, mode {mode}");
        }
    }

    #[test]
    fn mode_three_counts_only_a_monster_ahead() {
        assert!(beside_blocks(3, 7, 8));
        assert!(!beside_blocks(3, 8, 8));
        assert!(!beside_blocks(3, 9, 8));
        assert!(beside_blocks(1, 9, 8));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn init_and_free_keep_c_sizes() {
        let mut t = StairTrack::default();
        t.init(16);
        assert_eq!((t.num, t.size, t.x.len(), t.y.len()), (0, 16, 16, 16));
        assert!(t.x.iter().chain(&t.y).all(|&v| v == 0));
        t.num = 1;
        t.x[0] = 5;
        t.y[0] = 7;
        assert_eq!(t.at(0), (7, 5));
        t.free();
        assert_eq!(t, StairTrack::default());
    }

    #[test]
    #[should_panic]
    fn at_past_num_panics() {
        let mut t = StairTrack::default();
        t.init(16);
        t.at(0);
    }
}

/// Prepare to flee the level via stairs (`stair_both`, with #556's
/// fight-through fallback, `fight_through`).
pub fn borg_flow_stair_both(st: &mut BorgState, why: i32, sneak: bool) -> bool {
    st.borg.flee_path_refused = false;
    if fight_through(st, why, |st| stair_both(st, why, sneak)) {
        return true;
    }
    // borg-reborn-rs (#743): the nearest stairs' path was not clean; the
    // other kind may be.
    if st.borg.flee_path_refused {
        return fight_through(st, why, |st| stair_kinds(st, why, sneak, Some(Which::Less)))
            || fight_through(st, why, |st| stair_kinds(st, why, sneak, Some(Which::More)));
    }
    false
}

/// Prepare to flow towards "up" stairs (`stair_less`, with #556's
/// fight-through fallback).
pub fn borg_flow_stair_less(st: &mut BorgState, why: i32, sneak: bool) -> bool {
    fight_through(st, why, |st| stair_less(st, why, sneak, 250, 0, None))
}

/// Prepare to flow towards "down" stairs (`stair_more`, with #556's
/// fight-through fallback).
pub fn borg_flow_stair_more(st: &mut BorgState, why: i32, sneak: bool, brave: bool) -> bool {
    fight_through(st, why, |st| stair_more(st, why, sneak, brave, 250, 0))
}

/// borg-reborn-rs (#556, owner 2026-11-19: "fallback to fight our way
/// out"): a flight (`GOAL_FLEE`) whose stair flow found no route around the
/// remembered breeders (`caution_breeder_avoid`) takes the plain route
/// through them, with `caution_breeder_avoid_fight_through`; the fight-through
/// is noted in `breeder_through` so back-away and retreat do not undo it
/// (`crate::borg_caution::breeder_fighting_through`).
/// borg-reborn-rs (#750, owner case 807683971: a black naga two grids
/// beside a clear corridor made the corridor's first grid "too dangerous",
/// so the flight never reached the up staircase 8 grids away). With
/// `caution_stairs_flight_ignore_danger`, a flight's stair flow (`GOAL_FLEE`,
/// or any `GOAL_BORE` stair flow, up or down, while fleeing or leaving) refuses no grid for its
/// danger; whether a monster stands in between is #751's path test.
fn fight_through(st: &mut BorgState, why: i32, flow: impl FnMut(&mut BorgState) -> bool) -> bool {
    with_flight_danger_rule(st, why, |st| {
        borg_flow::with_retreat_avoidance(st, why, |st| fight_through_plain(st, why, flow))
    })
}

fn fight_through_plain(st: &mut BorgState, why: i32, mut flow: impl FnMut(&mut BorgState) -> bool) -> bool {
    if flow(st) {
        return true;
    }
    if why != GOAL_FLEE
        || st.borg.breeder_block.is_empty()
        || !crate::borg_caution::breeder_fight_through_on()
    {
        return false;
    }
    let was = std::mem::replace(&mut st.flow.hunting, true);
    let ok = flow(st);
    st.flow.hunting = was;
    if ok {
        st.borg.breeder_through = Some(st.borg.time.now);
        borg_io::borg_note(st, "# Fighting through the breeders to the stairs");
    }
    ok
}

/// borg-reborn-rs (#743): whether a flight's path is checked: the switch on,
/// a flight (`GOAL_FLEE`), and not the desperate walk (`desperate_flow`
/// checks its own path first, #736).
fn flee_check_applies(st: &BorgState, why: i32) -> bool {
    flee_check_applies_with(crate::borg_caution::stairs_clean_path_flee_on(), why, st.borg.status.desperate)
}

/// `flee_check_applies` with the switch and the desperate flag given.
fn flee_check_applies_with(on: bool, why: i32, desperate: bool) -> bool {
    on && why == GOAL_FLEE && !desperate
}

#[cfg(test)]
mod flee_clean_tests {
    use super::{flee_check_applies_with, GOAL_FLEE};

    /// #932 (review of #964): the guarded probe and the walk share one
    /// spread; its modes are the C flows' (up: optimize above CL35 or without
    /// light, else avoid unless desperate; down: optimize).
    #[test]
    fn the_unweighted_spread_modes_match_the_stair_flows() {
        use super::{unweighted_spread_mode, Which};
        assert_eq!(unweighted_spread_mode(Which::Less, 10, 1, false), (false, true));
        assert_eq!(unweighted_spread_mode(Which::Less, 10, 1, true), (false, false));
        assert_eq!(unweighted_spread_mode(Which::Less, 36, 1, false), (true, false));
        assert_eq!(unweighted_spread_mode(Which::Less, 10, 0, false), (true, false));
        assert_eq!(unweighted_spread_mode(Which::More, 10, 1, false), (true, false));
    }

    #[test]
    fn a_guarded_detour_with_a_blocker_does_not_suppress_fallbacks() {
        use super::{blocker_reach, first_blocker, reachable_after_spread};

        let origin = (4, 4);
        let shortcut = [(4, 5), (4, 6), (4, 7), (4, 8)];
        let detour = [(5, 4), (6, 5), (6, 6), (5, 7), (4, 8)];
        // The hold at (4,5) rules out the clean shortcut. An awake monster
        // on the longer path now blocks the only routed approach.
        let blocker = |path: &[(i32, i32)], awake| {
            first_blocker(&mut (6, 6), path, origin, 2, blocker_reach(2),
                |monster, y, x| usize::from(*monster == (y, x)), |_, _| awake)
        };
        assert!(reachable_after_spread(4, true, || blocker(&shortcut, true)));
        assert!(!reachable_after_spread(5, true, || blocker(&detour, true)));
        assert!(reachable_after_spread(5, true, || blocker(&detour, false)));
        assert!(reachable_after_spread(5, false, || panic!("unguarded probe")));
        assert!(!reachable_after_spread(255, true, || panic!("no path")));
    }

    /// #743: only a flight is checked, with the switch on, and not the
    /// desperate walk (which checks its own path, #736).
    #[test]
    fn only_a_flight_is_checked() {
        assert!(flee_check_applies_with(true, GOAL_FLEE, false));
        assert!(!flee_check_applies_with(false, GOAL_FLEE, false), "off");
        assert!(!flee_check_applies_with(true, GOAL_FLEE, true), "the desperate walk");
        assert!(!flee_check_applies_with(true, GOAL_FLEE - 1, false), "not a flight");
    }
}

#[cfg(test)]
mod up_search_handoff_tests {
    use super::*;

    #[test]
    fn an_unrenewed_step_expires_and_a_danger_increase_restores_fallback() {
        let stair = loc { x: 59, y: 42 };
        let next = loc { x: 58, y: 42 };
        let departure = UpSearchDeparture {
            stair, next, level_started: 10, turn: 100, expected_danger: 10, known: false,
        };
        assert!(departure.still_at_handoff(next, 10, 101));
        assert!(!departure.still_at_handoff(stair, 10, 101), "allow use of the stair from its square");
        assert!(!departure.still_at_handoff(loc { x: 57, y: 42 }, 10, 102));
        assert!(!departure.still_at_handoff(next, 11, 101));
        assert!(!departure.still_at_handoff(next, 10, 104));
        assert!(departure.permits_deferral(10, 40));
        assert!(departure.permits_deferral(12, 40));
        assert!(!departure.permits_deferral(21, 40));
    }
}

#[cfg(test)]
mod reach_preference_tests {
    use super::prefer_reach_free;

    fn pick(free: Result<Option<u64>, usize>, plain: Result<Option<u64>, usize>, budget: i32) -> (Result<Option<u64>, usize>, bool) {
        // A route is its cost here, in hundredths of a step.
        prefer_reach_free(free, plain, budget, |c: &u64| *c, |a, b| a == b)
    }

    #[test]
    fn a_usable_reach_free_route_wins() {
        assert_eq!(pick(Ok(Some(4000)), Ok(Some(3600)), 0), (Ok(Some(4000)), true));
        assert_eq!(pick(Ok(Some(3600)), Ok(Some(3600)), 0), (Ok(Some(3600)), false), "the same route: nothing avoided");
    }

    #[test]
    fn a_blocked_reach_free_route_falls_back_to_the_clean_plain_one() {
        // First review of #965: the only reach-free route is refused by the
        // clean-path check; the ordinary clean route is used.
        assert_eq!(pick(Err(7), Ok(Some(3600)), 0), (Ok(Some(3600)), false));
        assert_eq!(pick(Ok(None), Ok(Some(3600)), 0), (Ok(Some(3600)), false));
        assert_eq!(pick(Err(7), Err(9), 0), (Err(9), false), "the ordinary result, blocker and all");
    }

    #[test]
    fn a_detour_past_the_budget_is_not_taken() {
        // Second review of #965: a 180-step detour against a 2-step route.
        assert_eq!(pick(Ok(Some(18_000)), Ok(Some(200)), 20), (Ok(Some(200)), false));
        assert_eq!(pick(Ok(Some(2_200)), Ok(Some(200)), 20), (Ok(Some(2_200)), true), "exactly 20 extra steps");
        assert_eq!(pick(Ok(Some(18_000)), Ok(Some(200)), 0), (Ok(Some(18_000)), true), "0: no budget");
        assert_eq!(pick(Ok(Some(18_000)), Err(3), 20), (Ok(Some(18_000)), false), "no ordinary route to compare");
    }
}

#[cfg(test)]
mod off_stair_handoff_tests {
    use super::*;
    const LEVEL_STARTED: i32 = 10;
    const HP: i32 = 89;
    const FLOOR: loc = loc { x: 78, y: 40 };
    const DANGEROUS_FLOOR: loc = loc { x: 77, y: 41 };

    fn step(from: loc, to: loc, turn: i32) -> StairHandoffStep {
        StairHandoffStep { from, to, level_started: LEVEL_STARTED, turn }
    }

    #[test]
    fn a_fresh_threat_or_failed_move_releases_the_handoff() {
        let mut handoff = OffStairHandoff::default();
        handoff.record_dark_step(Some(step(FLOOR, DANGEROUS_FLOOR, 100)));
        handoff.record_down_step(step(DANGEROUS_FLOOR, FLOOR, 101), 2, HP, || 4);
        let flight = handoff.down.expect("the emergency move reversed exploration");
        assert!(flight.can_resume(FLOOR, LEVEL_STARTED, 102, 4, HP));
        assert!(!flight.can_resume(FLOOR, LEVEL_STARTED, 102, 5, HP));
        assert!(!flight.can_resume(FLOOR, LEVEL_STARTED, 102, 4, HP - 1));
        assert!(!flight.can_resume(DANGEROUS_FLOOR, LEVEL_STARTED, 102, 4, HP));
        assert!(!flight.can_resume(FLOOR, LEVEL_STARTED + 1, 102, 4, HP));
        assert!(!flight.can_resume(FLOOR, LEVEL_STARTED, 103, 4, HP));
    }
}

/// #1725 (`recall-stairs-first`): the gate before a stuck Recall, on
/// fabricated caves in an initialized engine at DL2, at the shipped settings
/// (`recall_stairs_first` 1, 30 steps): an up staircase underfoot is taken;
/// a down one is a stair bounce; a hungry Borg on a down staircase walks to
/// an up staircase instead, and the next think's `borg_flow_old` continues
/// the walk; a staircase 31 steps away, or one reached only along a corridor
/// beside a known monster, is no reason to stay, and the caller reads Recall.
/// After the review of #1731: a walk stops when a monster comes onto or
/// beside its next step; and a walk to a down staircase, with a stale
/// `stair_more` set, ends in the full dungeon think with `>` as a bounce
/// (before caution's own descent), whose return is `<`; after the re-review,
/// a walk whose goal was cancelled before arrival takes no staircase.
#[cfg(feature = "test-stair-handoff")]
fn run_recall_stairs_first_regression(st: &mut BorgState) -> ! {
    use crate::borg_flow_kill::BorgKill;
    use crate::borg_headers::borg_trait_h::BI_RECALL;
    use crate::headers::list_terrain_h::{FEAT_FLOOR, FEAT_GRANITE, FEAT_LESS, FEAT_MORE};
    use crate::borg_think_dungeon::GOAL_BORE;

    let start = loc { x: 40, y: 20 };
    let fill = |st: &mut BorgState, feat: u32| {
        let wid = i32::from(engine::z_info().dungeon_wid);
        let hgt = i32::from(engine::z_info().dungeon_hgt);
        crate::borg_cave::borg_init_cave(st);
        for y in 0..hgt {
            for x in 0..wid {
                st.cave.grid_mut(x, y).feat = feat as u8;
            }
        }
        st.kills.kills.iter_mut().for_each(|k| *k = BorgKill::BLANK);
        st.kills.cnt = 0;
        st.kills.nxt = 1;
        st.danger = Default::default();
        st.stairs.less.num = 0;
        st.stairs.more.num = 0;
        st.borg.c = start;
        st.borg.goal.type_0 = 0;
        st.borg.goal.fleeing = false;
        st.borg.goal.leaving = false;
        st.borg.goal.recalling = 0;
        st.borg.mon.stair_bounce_from = None;
        st.borg.stair_more = false;
        st.borg.stair_less = false;
        st.stairs.recall_walk = None;
        for (t, v) in [(BI_CDEPTH, 2), (BI_RECALL, 1), (BI_LIGHT, 1), (BI_FOOD, 5), (BI_ISHUNGRY, 0), (BI_ISWEAK, 0)] {
            st.borg.trait_[t as usize] = v;
        }
        borg_io::borg_flush_keys(st);
    };
    let keys = |st: &BorgState| st.io.queued_keys();
    let eye = (1..engine::r_max()).find(|&i| engine::race_name(i) == b"floating eye").expect("floating eye race");
    let place_eye = |st: &mut BorgState, at: loc| {
        st.kills.kills[1] = BorgKill { r_idx: eye as u16, known: true, seen: true, pos: at, ..BorgKill::BLANK };
        st.kills.cnt = 1;
        st.kills.nxt = 2;
        st.cave.grid_mut(at.x, at.y).kill = 1;
        st.danger = Default::default();
    };
    assert!(engine::option_set(c"birth_force_descend", false), "the birth option exists");
    assert!(engine::option_set(c"birth_connect_stairs", true), "the birth option exists");
    let east = u32::from(b'6');

    // 1. On an up staircase: take it.
    fill(st, FEAT_FLOOR);
    st.cave.grid_mut(start.x, start.y).feat = FEAT_LESS as u8;
    assert!(recall_stairs_first(st), "an up staircase underfoot");
    assert_eq!(keys(st), [u32::from(b'<')]);

    // 2. On a down staircase: the #1705 bounce.
    fill(st, FEAT_FLOOR);
    st.cave.grid_mut(start.x, start.y).feat = FEAT_MORE as u8;
    assert!(recall_stairs_first(st), "a down staircase underfoot");
    assert_eq!(keys(st), [u32::from(b'>')]);
    assert_eq!(st.borg.mon.stair_bounce_from, Some(2), "the bounce comes straight back");

    // 3. Hungry on a down staircase: no bounce; walk to the up staircase
    // 30 steps east, and the next think continues the walk.
    fill(st, FEAT_FLOOR);
    st.cave.grid_mut(start.x, start.y).feat = FEAT_MORE as u8;
    st.cave.grid_mut(start.x + 30, start.y).feat = FEAT_LESS as u8;
    st.borg.trait_[BI_ISHUNGRY as usize] = 1;
    assert!(recall_stairs_first(st), "a clean walk of 30 steps");
    assert_eq!(st.borg.mon.stair_bounce_from, None, "no bounce while hungry");
    assert_eq!(i32::from(st.borg.goal.type_0), GOAL_BORE);
    assert_eq!(keys(st).last(), Some(&east), "the first step east");
    borg_io::borg_flush_keys(st);
    st.borg.c.x += 1;
    st.borg.time.now += 1;
    assert!(borg_flow::borg_flow_old(st, GOAL_BORE), "the walk continues on the next think");
    assert_eq!(keys(st).last(), Some(&east), "the second step east");
    // 3a. A floating eye comes beside the next step: the walk stops.
    borg_io::borg_flush_keys(st);
    st.borg.c.x += 1;
    st.borg.time.now += 1;
    place_eye(st, loc { x: st.borg.c.x + 1, y: start.y + 1 });
    assert!(!borg_flow::borg_flow_old(st, GOAL_BORE), "no step beside a monster");
    assert!(keys(st).is_empty());
    assert_eq!(st.borg.goal.type_0, 0, "the walk is dropped");
    assert_eq!(st.stairs.recall_walk, None);

    // 3b. A monster comes onto the next step: the walk stops (no attack).
    fill(st, FEAT_FLOOR);
    st.cave.grid_mut(start.x + 5, start.y).feat = FEAT_LESS as u8;
    assert!(recall_stairs_first(st), "a clean walk of 5 steps");
    borg_io::borg_flush_keys(st);
    st.borg.c.x += 1;
    st.borg.time.now += 1;
    place_eye(st, loc { x: st.borg.c.x + 1, y: start.y });
    assert!(!borg_flow::borg_flow_old(st, GOAL_BORE), "no step onto a monster");
    assert!(keys(st).is_empty());
    assert_eq!(st.stairs.recall_walk, None);

    // 4. 31 steps away: not reachable; the caller reads Recall.
    fill(st, FEAT_FLOOR);
    st.cave.grid_mut(start.x + 31, start.y).feat = FEAT_LESS as u8;
    assert!(!recall_stairs_first(st), "past the 30-step cap");
    assert!(keys(st).is_empty());

    // 5. The only route passes beside a floating eye in an alcove.
    fill(st, FEAT_GRANITE);
    for x in start.x..=start.x + 6 {
        st.cave.grid_mut(x, start.y).feat = FEAT_FLOOR as u8;
    }
    st.cave.grid_mut(start.x + 6, start.y).feat = FEAT_LESS as u8;
    st.cave.grid_mut(start.x + 3, start.y + 1).feat = FEAT_FLOOR as u8;
    place_eye(st, loc { x: start.x + 3, y: start.y + 1 });
    assert!(!recall_stairs_first(st), "a route beside a known monster is not clean");
    assert!(keys(st).is_empty());

    // 6. In the open, the same eye two grids from the straight line: the
    // route keeps clear of it.
    fill(st, FEAT_FLOOR);
    st.cave.grid_mut(start.x + 6, start.y).feat = FEAT_LESS as u8;
    place_eye(st, loc { x: start.x + 3, y: start.y + 1 });
    assert!(recall_stairs_first(st), "a clean detour around the eye");
    assert_eq!(i32::from(st.borg.goal.type_0), GOAL_BORE);

    // 7. The full dungeon think on arrival: a walk to a down staircase 3
    // steps east, with a stale stair_more from a failed dive; on the
    // staircase the think takes `>` as a bounce before caution's own
    // descent, and the bounce's first think one level below takes `<`.
    fill(st, FEAT_FLOOR);
    let down = loc { x: start.x + 3, y: start.y };
    st.cave.grid_mut(down.x, down.y).feat = FEAT_MORE as u8;
    assert!(recall_stairs_first(st), "a clean walk to a down staircase");
    for _ in 0..2 {
        assert_eq!(keys(st).last(), Some(&east));
        borg_io::borg_flush_keys(st);
        st.borg.c.x += 1;
        st.borg.time.now += 1;
        assert!(borg_flow::borg_flow_old(st, GOAL_BORE), "the walk goes on");
    }
    borg_io::borg_flush_keys(st);
    st.borg.c.x += 1;
    st.borg.time.now += 1;
    assert_eq!(st.borg.c, down);
    st.borg.stair_more = true;
    let _ = crate::borg_think_dungeon::borg_think_dungeon(st);
    let depth = st.borg.tr(BI_CDEPTH);
    assert_eq!(keys(st), [u32::from(b'>')], "the down staircase, taken as a bounce");
    assert_eq!(st.borg.mon.stair_bounce_from, Some(depth), "the return is pending");
    // One level below, on the connected up staircase. The engine's level
    // cannot change inside this process; the bounce is recorded one level up.
    borg_io::borg_flush_keys(st);
    st.cave.grid_mut(down.x, down.y).feat = FEAT_LESS as u8;
    st.borg.mon.stair_bounce_from = Some(depth - 1);
    st.borg.stair_more = false;
    let _ = crate::borg_think_dungeon::borg_think_dungeon(st);
    assert_eq!(keys(st), [u32::from(b'<')], "straight back up");

    // 7b (re-review of #1731). The same walk, with its goal cancelled between
    // the last step and the arrival think (as `borg_update` does on poison):
    // the arrival is no longer the walk's, and its record is dropped.
    fill(st, FEAT_FLOOR);
    st.cave.grid_mut(down.x, down.y).feat = FEAT_MORE as u8;
    assert!(recall_stairs_first(st), "a clean walk to a down staircase");
    for _ in 0..2 {
        borg_io::borg_flush_keys(st);
        st.borg.c.x += 1;
        st.borg.time.now += 1;
        assert!(borg_flow::borg_flow_old(st, GOAL_BORE), "the walk goes on");
    }
    borg_io::borg_flush_keys(st);
    st.borg.c.x += 1;
    st.borg.time.now += 1;
    assert_eq!(st.borg.c, down);
    st.borg.goal.type_0 = 0;
    assert!(!recall_walk_arrived(st), "a cancelled walk takes no staircase");
    assert!(keys(st).is_empty());
    assert_eq!(st.stairs.recall_walk, None, "the record is dropped");
    assert_eq!(st.borg.mon.stair_bounce_from, None);

    println!("recall-stairs-first passed (#1725)");
    // This test-only process owns a fabricated Borg observation. End before
    // its queued keys can be applied to the live engine's unrelated cave.
    std::process::exit(0);
}

/// #1741: a kill of the placeholder race `r_max - 1` (the core's "player
/// ghost") blocks the only route to the stairs. The notes of
/// `weighted_flight` name it through `borg_race_name`; they once asked the
/// engine for the race's name, which the placeholder does not have, and the
/// core aborted (`race 624 has no name`, seed 1019921749). In an initialized
/// engine, on fabricated caves at the shipped settings: the flight returns
/// false and writes both notes with the label, and `borg_race_name` itself
/// answers for the dead record, the placeholder and a real race.
#[cfg(feature = "test-stair-handoff")]
fn run_placeholder_race_stair_note_regression(st: &mut BorgState) -> ! {
    use crate::borg_flow_kill::{borg_race_name, BorgKill};
    use crate::borg_headers::borg_trait_h::BI_MAXHP;
    use crate::headers::list_terrain_h::{FEAT_FLOOR, FEAT_GRANITE, FEAT_LESS};

    let r_max = engine::r_max();
    let placeholder = (r_max - 1) as u16;
    assert!(race_has_no_name(r_max - 1), "the placeholder race has no name: the engine would abort");

    // The helper: the dead record, the placeholder, an ordinary race.
    assert_eq!(borg_race_name(0), c"dead monster");
    assert_eq!(borg_race_name(i32::from(placeholder)), c"player ghost");
    assert_eq!(borg_race_name(i32::from(placeholder) + 1), c"player ghost");
    let eye = (1..r_max - 1).find(|&i| engine::race_name(i) == b"floating eye").expect("floating eye race");
    assert_eq!(borg_race_name(eye as i32), c"floating eye");

    let start = loc { x: 40, y: 20 };
    let stairs = loc { x: 46, y: 20 };
    let notes = || -> Vec<String> {
        (0..engine::messages_num().min(20)).map(|age| String::from_utf8_lossy(&engine::message_str(age)).into_owned()).collect()
    };
    let has = |note: &str| notes().iter().any(|n| n == note);
    let options = |ranged_reach| WeightedFlightOptions { depth: 250, avoid: false, sneak: false, weight: 0, ranged_reach };
    let setup = |st: &mut BorgState, corridor: bool, kill_at: loc| {
        crate::borg_cave::borg_init_cave(st);
        let wid = i32::from(engine::z_info().dungeon_wid);
        let hgt = i32::from(engine::z_info().dungeon_hgt);
        for y in 0..hgt {
            for x in 0..wid {
                let floor = !corridor || (y == start.y && (start.x..=stairs.x).contains(&x)) || (y, x) == (kill_at.y, kill_at.x);
                st.cave.grid_mut(x, y).feat = if floor { FEAT_FLOOR } else { FEAT_GRANITE } as u8;
            }
        }
        st.cave.grid_mut(stairs.x, stairs.y).feat = FEAT_LESS as u8;
        st.kills.kills.iter_mut().for_each(|k| *k = BorgKill::BLANK);
        st.kills.kills[1] = BorgKill { r_idx: placeholder, known: true, seen: true, awake: true, pos: kill_at, ..BorgKill::BLANK };
        st.kills.cnt = 1;
        st.kills.nxt = 2;
        st.cave.grid_mut(kill_at.x, kill_at.y).kill = 1;
        st.danger = Default::default();
        st.stairs.less.x[0] = stairs.x;
        st.stairs.less.y[0] = stairs.y;
        st.stairs.less.num = 1;
        st.stairs.more.num = 0;
        st.borg.c = start;
        st.borg.status.desperate = false;
        st.borg.flee_path_refused = false;
        st.borg.flee_path_noted = false;
        for (t, v) in [(BI_CDEPTH, 2), (BI_CURHP, 58), (BI_MAXHP, 58), (BI_LIGHT, 1)] {
            st.borg.trait_[t as usize] = v;
        }
        borg_io::borg_flush_keys(st);
    };
    let danger = |st: &mut BorgState| crate::borg_danger::borg_danger_one_kill(st, start.y, start.x, 1, 1, true, false);

    // 1. The only route runs beside the kill, in an alcove of the corridor:
    // "in the way".
    setup(st, true, loc { x: 43, y: 21 });
    assert!(danger(st) * 100 >= 58 * crate::params::value(crate::params::Param::caution_stairs_block_danger_percent),
        "the placeholder is a dangerous blocker (danger_ghost_monster)");
    assert!(!weighted_flight(st, GOAL_FLEE, Some(Which::Less), options(0), None), "the route is refused");
    assert!(st.borg.flee_path_refused);
    assert!(has("# Stairs not reachable: player ghost in the way (flight to the up-stairs)"), "{:?}", notes());

    // 2. In the open, two grids off the straight line and ahead of the Borg:
    // the route is clean, the kill is in range of it: "ahead, fighting at range".
    setup(st, false, loc { x: 43, y: 22 });
    assert!(!weighted_flight(st, GOAL_FLEE, Some(Which::Less), options(3), None), "no flight past it");
    assert!(has("# Stairs not reachable: player ghost ahead, fighting at range (flight to the up-stairs)"), "{:?}", notes());

    // 3. The unweighted flight (`commit_and_step`) names the blocker the same
    // way: one more note of the case-1 text.
    let note = "# Stairs not reachable: player ghost in the way (flight to the up-stairs)";
    let count = || notes().iter().filter(|n| *n == note).count();
    let before = count();
    setup(st, true, loc { x: 43, y: 21 });
    let acted = with_flight_danger_rule(st, GOAL_FLEE, |st| {
        spread_unweighted_stairs(st, Which::Less, 250, false);
        assert_eq!(flight_path_blocker(st, GOAL_FLEE), Some(1), "the unweighted probe sees the same blocker");
        commit_and_step(st, c"up-stairs", GOAL_FLEE)
    });
    assert!(!acted, "the unweighted flight is refused too");
    assert_eq!(count(), before + 1, "{:?}", notes());

    println!("placeholder-race-stair-note passed (#1741)");
    // This test-only process owns a fabricated Borg observation. End before
    // its queued keys can be applied to the live engine's unrelated cave.
    std::process::exit(0);
}

/// Whether `r_info[r_idx]` has no name (the placeholder past the last race).
#[cfg(feature = "test-stair-handoff")]
fn race_has_no_name(r_idx: usize) -> bool {
    engine::race(r_idx).name.is_null()
}

/// Run real Borg decisions against a small, fabricated cave in an initialized
/// engine. Feed the queued movement keys back as the next Borg observations.
#[cfg(feature = "test-stair-handoff")]
pub(crate) fn run_handoff_regression(st: &mut BorgState, case: &str) -> ! {
    if case == "recall-stairs-first" {
        run_recall_stairs_first_regression(st);
    }
    if case == "placeholder-race-stair-note" {
        run_placeholder_race_stair_note_regression(st);
    }
    if case == "stair-scum-loot-routes" {
        crate::borg_stair_scum::run_loot_route_regression(st);
    }
    if case == "low-light-return" {
        crate::borg_lightless::run_low_light_regression(st);
    }
    if let Some(case) = case.strip_prefix("town-recall-") {
        crate::borg_think_dungeon_util::check_town_recall(st, case);
    }
    if let Some(case) = case.strip_prefix("ccw-row-") {
        crate::borg_think_dungeon_util::check_ccw_row(st, &format!("row-{case}"));
    }
    if let Some(case) = case.strip_prefix("ccw-shortage-") {
        crate::borg_think_dungeon_util::check_ccw_shortage(st, case);
    }
    if let Some(case) = case.strip_prefix("usable-escapes-") {
        crate::borg_think_dungeon_util::check_usable_escapes(st, case);
    }
    if case.starts_with("pursuit-budget") {
        crate::borg_caution::run_desperate_walk_budget_regression(st, case);
    }
    if case == "leave-level-upstairs" {
        crate::borg_think_dungeon_util::run_leave_level_regression(st);
    }
    if case == "dark-vein-loop-on" || case == "dark-vein-loop-off" {
        crate::borg_think_dungeon_util::run_dark_vein_loop_regression(st, case.ends_with("-on"));
    }
    if matches!(case, "legacy-vein-loop-on" | "legacy-vein-loop-off" | "legacy-vein-loop-exit") {
        crate::borg_flow_dark::run_legacy_vein_loop_regression(st, case != "legacy-vein-loop-off", case.ends_with("-exit"));
    }
    if case == "recovery-mana-loop-on" || case == "recovery-mana-loop-off" {
        crate::borg_think_dungeon_util::run_recovery_mana_loop_regression(st, case.ends_with("-on"));
    }
    if case == "stale-stair-more" {
        crate::borg_think_dungeon_util::run_stale_stair_more_regression(st);
    }
    if case == "more-refused-gates" {
        crate::borg_think_dungeon_util::run_more_refused_regression(st);
    }
    if case == "note-standing-flags" {
        crate::borg_think_dungeon_util::run_note_standing_regression(st);
    }
    if case == "breeder-door-loop" {
        crate::borg_think_dungeon_util::run_breeder_door_regression(st);
    }
    if case.starts_with("wand-probe-") {
        crate::borg_fight_attack::run_wand_probe_regression(st, case);
    }
    if let Some(on) = case.strip_prefix("stale-kobold-granite-") {
        crate::borg_update::futile_dig_fixture::stale_kobold_granite(st, on == "on");
    }
    if let Some(on) = case.strip_prefix("vault-dig-budget-") {
        crate::borg_update::futile_dig_fixture::vault_dig_budget(st, on == "on");
    }
    if case == "stale-kobold-door" {
        crate::borg_update::stale_kobold_door_fixture::run(st);
    }
    use crate::borg_caution::borg_caution;
    use crate::borg_flow::GOAL_DARK;
    use crate::borg_headers::borg_trait_h::BI_MAXHP;
    use crate::headers::list_terrain_h::{FEAT_FLOOR, FEAT_GRANITE, FEAT_LESS, FEAT_MORE, FEAT_NONE};

    fn observe_move(st: &mut BorgState, direction: u8, expected: loc) {
        assert_eq!(st.io.queued_keys(), [u32::from(direction)], "movement from ({}, {})", st.borg.c.x, st.borg.c.y);
        let dir = (borg_io::borg_inkey(st, true) - u32::from(b'0')) as usize;
        st.borg.c.x += i32::from(engine::ddx(dir));
        st.borg.c.y += i32::from(engine::ddy(dir));
        st.borg.time.now += 1;
        assert_eq!(st.borg.c, expected);
    }

    if case == "breeder-recovery" {
        use crate::borg_flow_misc::borg_flow_recover;
        use crate::borg_think_dungeon::borg_think_dungeon;
        use crate::borg_headers::borg_trait_h::{BI_CURSP, BI_FOOD, BI_MAXSP};

        let start = loc { x: 40, y: 20 };
        let halfway = loc { x: 41, y: 20 };
        let second_step = loc { x: 42, y: 20 };
        crate::borg_cave::borg_init_cave(st);
        for y in 19..=21 {
            for x in 39..=48 {
                st.cave.grid_mut(x, y).feat = if y == 20 && (40..=47).contains(&x) {
                    FEAT_FLOOR as u8
                } else { FEAT_GRANITE as u8 };
            }
        }
        st.cave.grid_mut(47, 20).feat = FEAT_LESS as u8;
        st.borg.c = start;
        st.borg.avoidance = 47;
        for (index, value) in [(BI_CLEVEL, 11), (BI_CURHP, 47), (BI_MAXHP, 47),
            (BI_CURSP, 2), (BI_MAXSP, 20), (BI_LIGHT, 2), (BI_FOOD, 3)] {
            st.borg.trait_[index as usize] = value;
        }
        st.kills.cnt = 0;
        st.kills.nxt = 1;
        st.danger = Default::default();
        st.borg.mon.breeders = 0;
        st.borg.time.now = 20;
        st.borg.time.level = 20;
        st.borg.time.call_light = 20;
        // Recovery is still eligible at this count. Equipment removal is not.
        st.borg.antibounce_count = 151;
        // Leave food in the pack and preserve equipped gear. Study and
        // equipment swaps must not intercept the recovery decision.
        let pack_size = usize::from(engine::z_info().pack_size);
        for item in &mut st.items.items[..pack_size] {
            if u32::from(item.tval) != crate::headers::list_tvals_h::TV_FOOD {
                *item = crate::borg_item::blank_item();
            }
        }

        assert!(borg_flow_recover(st, 50), "a low-mana Mage can seek a safe rest with no breeders");
        let recovery_goal = st.borg.goal.type_0;
        observe_move(st, b'6', halfway);

        assert!(borg_think_dungeon(st), "the dungeon thinker can continue a recovery route");
        assert_eq!(st.borg.goal.type_0, recovery_goal);
        observe_move(st, b'6', second_step);

        st.borg.mon.breeders = 1;
        st.cave.grid_mut(start.x, start.y).feat = FEAT_LESS as u8;
        st.stairs.less.x[0] = start.x;
        st.stairs.less.y[0] = start.y;
        st.stairs.less.num = 1;
        assert!(borg_think_dungeon(st), "the dungeon thinker acts after the veto");
        assert_ne!(st.borg.goal.type_0, recovery_goal, "the veto must release the active recovery route");
        assert!(st.borg.goal.leaving);
        assert_ne!(st.io.queued_keys(), [u32::from(b'6')], "the former recovery step goes east");
        while !st.io.queued_keys().is_empty() {
            borg_io::borg_inkey(st, true);
        }

        st.cave.grid_mut(start.x, start.y).feat = FEAT_FLOOR as u8;
        st.stairs.less.num = 0;
        st.borg.c = start;
        st.borg.goal.fleeing = false;
        st.borg.trait_[BI_CLEVEL as usize] = 11;
        st.borg.trait_[BI_CURSP as usize] = 2;
        st.borg.trait_[BI_MAXSP as usize] = 20;
        st.borg.trait_[BI_LIGHT as usize] = 2;
        st.borg.trait_[BI_FOOD as usize] = 3;
        assert!(!borg_flow_recover(st, 50), "the veto also prevents a new recovery route");
        assert!(st.io.queued_keys().is_empty());
        st.borg.mon.breeders = 0;
        assert!(borg_flow_recover(st, 50), "the ordinary route remains usable when resting is permitted");
        observe_move(st, b'6', halfway);

        println!("emergency stair handoff passed: {case}");
        std::process::exit(0);
    }

    if matches!(case, "rising-hold" | "known-up-handoff" | "ordinary-up-search-handoff") {
        use crate::borg_caution::desperate_for_stairs;
        use crate::params::{value, Param};

        let up = loc { x: 35, y: 20 };
        let start = loc { x: 40, y: 20 };
        let approach = loc { x: 41, y: 20 };
        let down = loc { x: 42, y: 20 };
        crate::borg_cave::borg_init_cave(st);
        for y in 19..=21 {
            for x in 34..=43 {
                st.cave.grid_mut(x, y).feat = if y == 20 && (35..=42).contains(&x) {
                    FEAT_FLOOR as u8
                } else {
                    FEAT_GRANITE as u8
                };
            }
        }
        st.cave.grid_mut(down.x, down.y).feat = FEAT_MORE as u8;
        st.borg.c = start;
        st.borg.avoidance = 77;
        for (index, amount) in [(BI_CLEVEL, 6), (BI_CURHP, 77), (BI_MAXHP, 77), (BI_LIGHT, 1)] {
            st.borg.trait_[index as usize] = amount;
        }
        st.kills.cnt = 0;
        st.kills.nxt = 1;
        st.danger = Default::default();
        st.borg.time.level = st.borg.time.now;
        st.borg.goal.fleeing = true;
        st.stairs.less.num = 0;
        st.stairs.more.num = 1;
        st.stairs.more.x[0] = down.x;
        st.stairs.more.y[0] = down.y;

        if case == "ordinary-up-search-handoff" {
            st.borg.c = down;
            st.borg.stair_less = true;
            borg_flow::borg_flow_clear(st);
            borg_flow::borg_flow_enqueue_grid(st, up.y, up.x);
            borg_flow::borg_flow_spread(st, 7, true, true, false, -1, false);
            assert!(borg_flow::borg_flow_commit(st, c"dark-3", GOAL_DARK));
            assert!(borg_flow::borg_flow_old(st, GOAL_DARK));
            observe_move(st, b'4', approach);

            for x in (up.x..=start.x).rev() {
                assert!(!borg_flow_stair_more(st, GOAL_FLEE, false, true),
                    "the ordinary fallback must leave a viable up-stair search in control");
                assert!(st.io.queued_keys().is_empty());
                assert!(borg_flow::borg_flow_old(st, GOAL_DARK));
                observe_move(st, b'4', loc { x, y: up.y });
            }
            assert!(borg_flow_stair_more(st, GOAL_FLEE, false, true),
                "a down-stair fallback is available after the search ends");
            observe_move(st, b'6', loc { x: up.x + 1, y: up.y });
            println!("emergency stair handoff passed: {case}");
            std::process::exit(0);
        }

        if case == "known-up-handoff" {
            // The synthetic start is one-way. The native test operates on a
            // fabricated Borg cave and exits before the engine sees its keys.
            assert!(engine::option_set(c"birth_force_descend", false));
            st.cave.grid_mut(up.x, up.y).feat = FEAT_LESS as u8;
            st.stairs.less.num = 1;
            st.stairs.less.x[0] = up.x;
            st.stairs.less.y[0] = up.y;
            st.borg.c = down;
            st.borg.stair_less = true;
            assert!(borg_flow_stair_less(st, GOAL_FLEE, false));
            observe_move(st, b'4', approach);
            assert!(st.stairs.up_search_departure.is_some_and(|departure| departure.known));
            assert!(desperate_for_stairs(st, 0), "the known up route gets the handoff");
            observe_move(st, b'4', start);
            assert!(desperate_for_stairs(st, 0), "the handoff continues within down-stair range");
            observe_move(st, b'4', loc { x: start.x - 1, y: up.y });
            for x in (up.x..start.x - 1).rev() {
                assert!(borg_flow_stair_less(st, GOAL_FLEE, false));
                observe_move(st, b'4', loc { x, y: up.y });
            }
            assert!(borg_caution(st), "caution takes the up stairs");
            assert_eq!(st.io.queued_keys(), [u32::from(b'<')]);
            println!("emergency stair handoff passed: {case}");
            std::process::exit(0);
        }

        assert_eq!(value(Param::loop_breaker), 1);
        assert_eq!(value(Param::caution_rising_explore_ticks), 500);
        assert_eq!(value(Param::caution_rising_skip_held_stairs), 1);

        // Seed a walk before the hold, then change policy before its next step.
        assert!(borg_flow_stair_more(st, GOAL_FLEE, false, false));
        observe_move(st, b'6', approach);
        st.borg.goal.rising = true;
        assert!(!borg_flow::borg_flow_old(st, GOAL_FLEE));
        assert_eq!(st.borg.goal.type_0, 0);
        assert!(st.io.queued_keys().is_empty());

        // Danger where we stand does not make the quiet destination usable.
        st.borg.c = start;
        st.borg.mon.scary = true;
        st.danger.fear_monsters[start.y as usize][start.x as usize] = 115;
        assert!(!desperate_for_stairs(st, 115), "caution must skip the held stair");
        assert!(!borg_flow_stair_both(st, GOAL_FLEE, false));
        assert!(st.io.queued_keys().is_empty());
        st.danger = Default::default();

        // The same destination becomes usable once the level timer expires.
        let hold_start = st.borg.time.level;
        st.borg.time.now = hold_start + value(Param::caution_rising_explore_ticks);
        assert!(desperate_for_stairs(st, 0), "the hold has expired");
        observe_move(st, b'6', approach);
        assert!(desperate_for_stairs(st, 0));
        observe_move(st, b'6', down);

        // Model a hold that applies on arrival after the last flight step.
        st.borg.time.level = st.borg.time.now - 2;
        let arrival = (st.borg.time.level, st.borg.flight_time);
        borg_caution(st);
        assert_eq!(st.stairs.rising_refusal_noted, Some(arrival));
        assert!(!st.io.queued_keys().contains(&u32::from(b'>')));
        while !st.io.queued_keys().is_empty() {
            borg_io::borg_inkey(st, true);
        }

        st.borg.time.level = hold_start;
        assert!(borg_caution(st), "caution now takes the down stairs");
        assert_eq!(st.io.queued_keys(), [u32::from(b'>')]);
        borg_io::borg_inkey(st, true);

        // The synthetic start is one-way. This fixture needs an exit up and
        // terminates before its queued keys can reach the engine.
        assert!(engine::option_set(c"birth_force_descend", false));
        st.cave.grid_mut(up.x, up.y).feat = FEAT_LESS as u8;
        st.stairs.less.num = 1;
        st.stairs.less.x[0] = up.x;
        st.stairs.less.y[0] = up.y;
        st.borg.mon.scary = false;
        st.borg.time.level = st.borg.time.now;
        st.borg.c = approach;
        crate::borg_loop::observe(st);
        // Fill the configured window and finish on the stair approach.
        let moves = value(Param::loop_moves);
        for i in 0..moves + moves % 2 {
            st.borg.c = if i % 2 == 0 { start } else { approach };
            st.borg.time.now += 1;
            crate::borg_loop::observe(st);
        }
        assert!(crate::borg_loop::break_loop(st), "the quiet loop should start an up-stair walk");
        observe_move(st, b'4', start);
        assert!(!desperate_for_stairs(st, 0), "caution must leave the up walk in control");
        for x in (up.x..start.x).rev() {
            assert!(crate::borg_loop::break_loop(st));
            observe_move(st, b'4', loc { x, y: up.y });
        }
        assert!(crate::borg_loop::break_loop(st));
        assert_eq!(st.io.queued_keys(), [u32::from(b'<')]);
        println!("emergency stair handoff passed: {case}");
        std::process::exit(0);
    }

    if case == "interrupted-search" {
        use crate::borg_flow_misc::borg_flow_spastic;
        use crate::borg_update::record_step;

        let stair = loc { x: 51, y: 19 };
        let floor = loc { x: 51, y: 20 };
        let wall = loc { x: 51, y: 21 };
        crate::borg_cave::borg_init_cave(st);
        for y in 17..=22 {
            for x in 49..=53 {
                st.cave.grid_mut(x, y).feat = FEAT_GRANITE as u8;
            }
        }
        st.cave.grid_mut(stair.x, stair.y).feat = FEAT_LESS as u8;
        st.cave.grid_mut(floor.x, floor.y).feat = FEAT_FLOOR as u8;
        // Leave fewer search prospects at the floor square than at the stair.
        st.cave.grid_mut(50, 21).feat = FEAT_NONE as u8;
        st.cave.grid_mut(52, 21).feat = FEAT_NONE as u8;
        st.borg.c = floor;
        st.borg.avoidance = 332;
        for (index, value) in [(BI_CLEVEL, 25), (BI_CURHP, 332), (BI_MAXHP, 332), (BI_LIGHT, 2)] {
            st.borg.trait_[index as usize] = value;
        }
        st.kills.cnt = 0;
        st.kills.nxt = 1;
        st.danger = Default::default();
        st.stairs.less.num = 0;
        st.flow.track_step.num = 0;
        // The first search arrival is observation 75, at the history limit.
        for _ in 0..37 {
            record_step(&mut st.flow.track_step, stair);
            record_step(&mut st.flow.track_step, floor);
        }

        // A cost-one search returns to the stair, then dark exploration
        // wins the next move. The observed stair-floor-stair trail lets
        // the reversing dark step count the search before leaving again.
        for searches in 1..=5 {
            assert!(borg_flow_spastic(st, true));
            observe_move(st, b'8', stair);
            record_step(&mut st.flow.track_step, st.borg.c);
            let trail = &st.flow.track_step;
            assert_eq!(trail.num, 75);
            assert_eq!([trail.at(72), trail.at(73), trail.at(74)],
                [(stair.y, stair.x), (floor.y, floor.x), (stair.y, stair.x)]);
            assert_eq!(st.cave.grid(stair.x, stair.y).xtra, 5 * (searches - 1));

            borg_flow::borg_flow_clear(st);
            borg_flow::borg_flow_enqueue_grid(st, wall.y, wall.x);
            borg_flow::borg_flow_spread(st, 2, true, true, false, -1, false);
            assert!(borg_flow::borg_flow_commit(st, c"dark-3", GOAL_DARK));
            assert!(borg_flow::borg_flow_old(st, GOAL_DARK));
            assert_eq!(st.cave.grid(stair.x, stair.y).xtra, 5 * searches);
            observe_move(st, b'2', floor);
            record_step(&mut st.flow.track_step, st.borg.c);
            assert!(!borg_flow::borg_flow_old(st, GOAL_DARK));
        }
        assert!(!borg_flow_spastic(st, true), "the same staircase search is exhausted");
        assert!(st.io.queued_keys().is_empty());
        println!("emergency stair handoff passed: {case}");
        std::process::exit(0);
    }

    if case == "interrupted-floor-search" {
        use crate::borg_flow_misc::borg_flow_spastic;

        let west = loc { x: 171, y: 26 };
        let middle = loc { x: 172, y: 26 };
        let east = loc { x: 173, y: 26 };
        let wall = loc { x: 174, y: 26 };
        crate::borg_cave::borg_init_cave(st);
        for y in 25..=27 {
            for x in 170..=174 {
                st.cave.grid_mut(x, y).feat = FEAT_GRANITE as u8;
            }
        }
        for grid in [west, middle, east] {
            st.cave.grid_mut(grid.x, grid.y).feat = FEAT_FLOOR as u8;
        }
        // Give the east square fewer than two diagonal walls, so it
        // cannot become another secret-door search destination.
        for x in [middle.x, wall.x] {
            for y in [25, 27] {
                st.cave.grid_mut(x, y).feat = FEAT_NONE as u8;
            }
        }
        st.borg.c = west;
        st.borg.avoidance = 163;
        for (index, value) in [(BI_CLEVEL, 17), (BI_CURHP, 163), (BI_MAXHP, 163), (BI_LIGHT, 2)] {
            st.borg.trait_[index as usize] = value;
        }
        st.kills.cnt = 0;
        st.kills.nxt = 1;
        st.danger = Default::default();
        st.stairs.less.num = 0;

        let explore_east = |st: &mut BorgState| {
            borg_flow::borg_flow_clear(st);
            borg_flow::borg_flow_enqueue_grid(st, wall.y, wall.x);
            borg_flow::borg_flow_spread(st, 3, true, true, false, -1, false);
            assert!(borg_flow::borg_flow_commit(st, c"dark-3", GOAL_DARK));
            assert!(borg_flow::borg_flow_old(st, GOAL_DARK));
            observe_move(st, b'6', middle);
            assert!(borg_flow::borg_flow_old(st, GOAL_DARK));
            observe_move(st, b'6', east);
            assert!(!borg_flow::borg_flow_old(st, GOAL_DARK));
        };

        // A cost-zero choice queues no search movement.
        assert!(!borg_flow_spastic(st, true));
        explore_east(st);
        assert_eq!(st.cave.grid(west.x, west.y).xtra, 0);

        // Construct the recorded alternation with a dark target that costs
        // three steps but refuses the last step. Search returns west over
        // two ordinary floor squares. Exploration wins again on arrival.
        for _ in 0..4 {
            let search_count = st.cave.grid(west.x, west.y).xtra;
            assert!(borg_flow_spastic(st, true));
            let search_goal = i32::from(st.borg.goal.type_0);
            observe_move(st, b'4', middle);
            assert!(borg_flow::borg_flow_old(st, search_goal));
            observe_move(st, b'4', west);
            assert!(!borg_flow::borg_flow_old(st, search_goal));
            assert_eq!(st.cave.grid(west.x, west.y).xtra, search_count);

            explore_east(st);
        }
        assert!(!borg_flow_spastic(st, true), "the repeated floor search must end");
        assert!(st.io.queued_keys().is_empty());
        assert_eq!(st.cave.grid(west.x, west.y).xtra, 20);
        println!("emergency stair handoff passed: {case}");
        std::process::exit(0);
    }

    let start = loc { x: 40, y: 20 };
    let dangerous = loc { x: 39, y: 21 };
    let approach = loc { x: 41, y: 21 };
    let stair = match case {
        "one-step" | "blocked" => approach,
        "two-steps" => loc { x: 42, y: 21 },
        _ => panic!("unknown stair-handoff fixture: {case}"),
    };
    assert_eq!(st.borg.tr(BI_CDEPTH), 5);
    crate::borg_cave::borg_init_cave(st);
    st.borg.c = start;
    st.borg.avoidance = 89;
    for (index, value) in [(BI_CLEVEL, 12), (BI_CURHP, 89), (BI_MAXHP, 89), (BI_LIGHT, 1)] {
        st.borg.trait_[index as usize] = value;
    }
    st.kills.cnt = 0;
    st.kills.nxt = 1;
    st.danger = Default::default();
    st.stairs.less.num = 0;
    st.stairs.more.num = 1;
    st.stairs.more.x[0] = stair.x;
    st.stairs.more.y[0] = stair.y;
    for grid in [start, dangerous, approach] {
        st.cave.grid_mut(grid.x, grid.y).feat = FEAT_FLOOR as u8;
    }
    st.cave.grid_mut(stair.x, stair.y).feat = FEAT_MORE as u8;

    assert!(!borg_caution(st), "exploration gets the first move");
    borg_flow::borg_flow_clear(st);
    borg_flow::borg_flow_enqueue_grid(st, dangerous.y, dangerous.x);
    borg_flow::borg_flow_spread(st, 1, true, false, false, -1, false);
    assert!(borg_flow::borg_flow_commit(st, c"dark-3", GOAL_DARK));
    assert!(borg_flow::borg_flow_old(st, GOAL_DARK));
    observe_move(st, b'1', dangerous);

    st.danger.fear_monsters[dangerous.y as usize][dangerous.x as usize] = 115;
    assert!(borg_caution(st), "emergency flight reverses exploration");
    observe_move(st, b'9', start);

    if case == "blocked" {
        let alternate = loc { x: 43, y: 21 };
        st.cave.grid_mut(stair.x, stair.y).feat = FEAT_GRANITE as u8;
        st.cave.grid_mut(41, 20).feat = FEAT_FLOOR as u8;
        st.cave.grid_mut(42, 21).feat = FEAT_FLOOR as u8;
        st.cave.grid_mut(alternate.x, alternate.y).feat = FEAT_MORE as u8;
        st.stairs.more.x[0] = alternate.x;
        st.stairs.more.y[0] = alternate.y;
        assert!(!borg_caution(st), "the alternate stair exceeds the remaining move limit");
        assert!(st.io.queued_keys().is_empty(), "no over-budget move was queued");
        assert!(borg_flow_stair_more(st, GOAL_FLEE, false, false), "the alternate is viable with an ordinary route budget");
        observe_move(st, b'6', loc { x: 41, y: 20 });
    } else {
        assert!(borg_caution(st), "the handoff moves past the two floor squares");
        observe_move(st, b'3', approach);
        if approach != stair {
            assert!(borg_caution(st), "the handoff lasts for the last step");
            observe_move(st, b'6', stair);
        }
        assert!(borg_caution(st), "the escape takes the down stairs");
        assert_eq!(st.io.queued_keys(), [u32::from(b'>')]);
    }

    println!("emergency stair handoff passed: {case}");
    // This test-only process owns a fabricated Borg observation. End before
    // its queued keys can be applied to the live engine's unrelated cave.
    std::process::exit(0);
}

#[cfg(test)]
mod stair_bounce_tests {
    use super::stair_bounce_rule;

    /// #1705: the bounce needs the switch, connected stairs, no forced
    /// descent, the dungeon and a known down staircase.
    #[test]
    fn the_bounce_rule() {
        assert!(stair_bounce_rule(true, true, false, 1, 1), "Druid 1954553879 on DL1");
        assert!(!stair_bounce_rule(false, true, false, 1, 1), "switch off: the play before #1705");
        assert!(!stair_bounce_rule(true, false, false, 1, 1), "no connected stairs: no up staircase below");
        assert!(!stair_bounce_rule(true, true, true, 1, 1), "forced descent: no up staircase below");
        assert!(!stair_bounce_rule(true, true, false, 0, 1), "town");
        assert!(!stair_bounce_rule(true, true, false, 1, 0), "no down staircase known");
    }

    #[test]
    fn shipped_off_in_the_test_defaults() {
        assert_eq!(crate::params::value(crate::params::Param::stairs_bounce_without_upstair), 0);
    }
}

#[cfg(test)]
mod up_underfoot_tests {
    use super::up_underfoot_rule;

    /// #1732: the take needs the switch, the decision to go up and an up
    /// staircase underfoot, and keeps caution's two gates.
    #[test]
    fn the_up_underfoot_rule() {
        assert!(up_underfoot_rule(true, true, true, false, false, false), "Rogue 997402916 at turn 11,471");
        assert!(!up_underfoot_rule(false, true, true, false, false, false), "switch off: the play before #1732");
        assert!(!up_underfoot_rule(true, false, true, false, false, false), "no decision to go up");
        assert!(!up_underfoot_rule(true, true, false, false, false, false), "not on an up staircase: the walk");
        assert!(!up_underfoot_rule(true, true, true, true, false, false), "forced descent");
        assert!(!up_underfoot_rule(true, true, true, false, true, false), "the DL1 Recall hold");
        assert!(!up_underfoot_rule(true, true, true, false, false, true), "stair scum takes its own staircase");
    }

    #[test]
    fn shipped_off_in_the_test_defaults() {
        assert_eq!(crate::params::value(crate::params::Param::stairs_take_up_underfoot), 0);
    }
}

#[cfg(test)]
mod recall_stairs_first_tests {
    use super::{recall_stairs_gate, underfoot_stair_key, walk_stair_targets};
    use crate::headers::list_terrain_h::{FEAT_FLOOR, FEAT_LESS, FEAT_MORE};
    use crate::headers::z_type_h::loc;

    /// #1725: the gate stands only before a Recall the caller would read.
    #[test]
    fn the_gate_applies_only_where_recall_would_be_read() {
        assert!(recall_stairs_gate(true, 1, 0, 1, false), "Rogue 997402916 on DL1");
        assert!(!recall_stairs_gate(false, 1, 0, 1, false), "switch off: the play before #1725");
        assert!(!recall_stairs_gate(true, 0, 0, 1, false), "town");
        assert!(!recall_stairs_gate(true, 1, 5, 1, false), "a Recall already counting down");
        assert!(!recall_stairs_gate(true, 1, 0, 0, false), "no Recall carried: the caller reads none");
        assert!(!recall_stairs_gate(true, 1, 0, 1, true), "forced descent");
    }

    /// #1725: an up staircase underfoot is always taken, a down one only as
    /// an allowed bounce.
    #[test]
    fn the_staircase_underfoot() {
        assert_eq!(underfoot_stair_key(FEAT_LESS, false), Some(b'<'));
        assert_eq!(underfoot_stair_key(FEAT_LESS, true), Some(b'<'));
        assert_eq!(underfoot_stair_key(FEAT_MORE, true), Some(b'>'));
        assert_eq!(underfoot_stair_key(FEAT_MORE, false), None);
        assert_eq!(underfoot_stair_key(FEAT_FLOOR, true), None);
    }

    /// #1725: the walk's targets come from the map, in map order; down
    /// staircases only when a bounce is allowed; never the grid underfoot.
    #[test]
    fn the_walk_targets_come_from_the_map() {
        let up = loc { x: 10, y: 5 };
        let down = loc { x: 3, y: 7 };
        let under = loc { x: 20, y: 8 };
        let feat = |x, y| {
            let at = loc { x, y };
            if at == up || at == under { FEAT_LESS } else if at == down { FEAT_MORE } else { FEAT_FLOOR }
        };
        assert_eq!(walk_stair_targets(feat, under, true), vec![up, down]);
        assert_eq!(walk_stair_targets(feat, under, false), vec![up]);
        assert_eq!(walk_stair_targets(feat, loc { x: 1, y: 1 }, false), vec![up, under]);
    }

    #[test]
    fn shipped_off_in_the_test_defaults() {
        assert_eq!(crate::params::value(crate::params::Param::recall_stairs_first), 0);
        assert_eq!(crate::params::value(crate::params::Param::recall_stairs_first_max_steps), 30);
    }
}
