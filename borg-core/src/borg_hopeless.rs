//! borg-reborn-rs (#1678): the hopeless-fight branch.
//!
//! A fight the Borg cannot win and cannot channel (a horde in a big room,
//! where single-target attacks are too slow) ends with an escape: teleport
//! if it can, otherwise Word of Recall at once and staying alive until it
//! fires. Owner decisions, 2026-12-01 (#1678):
//!
//! - the horde verdict: only as many attackers hit in melee at once as the
//!   Borg's grid has open sides, the rest queue and step into each freed
//!   side; attackers are those that reach the Borg within
//!   `hopeless_reach_turns`, plus archers in view; the Borg kills them one at
//!   a time at its pooled sustained rate (each attack kind's limited uses,
//!   then the best unlimited fallback), fastest kills first;
//! - cures count, capped: a turn spent drinking is a turn without a kill, so
//!   a potion is worth its heal minus the incoming damage of that turn, and
//!   `hopeless_ccw_reserve` Cure Critical Wounds stay for the Recall wait;
//! - Recall first, then a reachable staircase while it counts down (not an
//!   owner decision: one constructed scenario, where a staircase first
//!   walked into the crowd, 7 deaths in 41 against 2);
//! - no #759 race trigger (owner, 2026-12-01: removed; it called a
//!   one-kobold fight lost by 1 HP and read Recall in a 2-turn fight);
//! - the last-resort Recall overrides #758's survival forecast, with a cure
//!   to drink while it counts down, and never under birth_no_recall;
//! - Phase Door when surrounded, only inside a hopeless fight (as a general
//!   rule it changed nothing measurable);
//! - mana is kept for the Borg's teleport spell.
//!
//! The status rules (poison, cuts, confusion, blindness, hallucination) act
//! first (review of #1678). Evidence, constructed scenarios only: the
//! borg-cemetery case incidents/2026-12-01-watch-gnome-mage-snaga-2710105,
//! ANALYSIS.md sections 5 to 11. Every value is a hypothesis until borg-zoo
//! measures it (RULES 14).

use crate::borg::BorgTime;
use crate::borg_caution::{fight_incoming, forecast_monster_speed};
use crate::headers::list_options_h::{OPT_birth_force_descend, OPT_birth_no_recall};
use crate::headers::list_terrain_h::{FEAT_LESS, FEAT_MORE};
use crate::borg_cave_util::borg_cave_floor_bold;
use crate::borg_headers::borg_magic_h::{
    borg_spells, DIMENSION_DOOR, PHASE_DOOR, PORTAL, SHADOW_SHIFT, TELEPORT_LEVEL, TELEPORT_SELF,
};
use crate::borg_headers::borg_trait_h::{
    BI_ACCW, BI_ACLW, BI_ACSW, BI_CDEPTH, BI_CURHP, BI_CURSP, BI_ISBLIND, BI_ISCONFUSED, BI_ISCUT,
    BI_ISIMAGE, BI_ISPOISONED, BI_MAXHP,
};
use crate::borg_io::{borg_keypress, borg_note};
use crate::borg_item_use::{borg_activate_item, borg_quaff_crit, borg_quaff_potion, borg_read_scroll, borg_use_staff_fail};
use crate::borg_magic::{borg_get_spell_power, borg_spell_fail, borg_spell_legal};
use crate::engine;
use crate::headers::list_mon_race_flags_h::RF_NEVER_MOVE;
use crate::headers::ui_event_h::keycode_t;
use crate::headers::z_type_h::loc;
use crate::params::{value as p, Param};
use crate::state::BorgState;

/// The latch: the level (depth, arrival time) on which the fight was judged
/// hopeless. It holds until the Borg leaves the level or the fight ends.
#[derive(Default, Debug)]
pub struct HopelessState {
    latched: Option<(i32, BorgTime)>,
}

const TELEPORT_SPELLS: [borg_spells; 4] = [TELEPORT_SELF, PORTAL, SHADOW_SHIFT, DIMENSION_DOOR];

fn enabled() -> bool {
    p(Param::hopeless_fight) != 0
}

fn level_key(st: &BorgState) -> (i32, BorgTime) {
    (st.borg.tr(BI_CDEPTH), st.borg.time.level)
}

fn latched(st: &BorgState) -> bool {
    st.hopeless.latched == Some(level_key(st))
}

/// Awake monsters within `r` grids of `at`.
fn awake_within(st: &BorgState, at: loc, r: i32) -> i32 {
    (1..st.kills.nxt.max(0) as usize)
        .filter(|&i| {
            let k = st.kills.kills[i];
            k.r_idx != 0 && k.awake && engine::distance(at, k.pos) <= r
        })
        .count() as i32
}

/// Open sides of a grid: how many monsters can stand next to it.
fn open_sides(st: &BorgState, at: loc) -> i32 {
    let mut n = 0;
    for dy in -1..=1 {
        for dx in -1..=1 {
            if (dx, dy) != (0, 0) && borg_cave_floor_bold(st, at.y + dy, at.x + dx) {
                n += 1;
            }
        }
    }
    n
}

/// An attack plan: limited uses at a burst rate, then an unlimited fallback
/// rate (HP per Borg turn).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Plan {
    uses: f64,
    rate: f64,
    fallback: f64,
}

/// Borg turns for `plan` to deal `h` HP (infinite when it cannot).
fn time_for(plan: Plan, h: f64) -> f64 {
    if plan.rate <= 0.0 {
        return f64::INFINITY;
    }
    let burst = plan.uses * plan.rate;
    if h <= burst {
        h / plan.rate
    } else if plan.fallback > 0.0 {
        plan.uses + (h - burst) / plan.fallback
    } else {
        f64::INFINITY
    }
}

/// Pool the attack kinds (kind -> (uses, rate)) and the fallbacks into one
/// plan: the limited kinds faster than the best unlimited rate first, each
/// for its uses, then that unlimited rate. None when nothing deals damage.
fn pool(kinds: &[(f64, f64)], fallbacks: &[f64]) -> Option<Plan> {
    let unlimited = kinds
        .iter()
        .filter(|k| k.0.is_infinite())
        .map(|k| k.1)
        .chain(fallbacks.iter().copied())
        .fold(0.0, f64::max);
    let (mut uses, mut dealt) = (0.0, 0.0);
    for &(u, r) in kinds.iter().filter(|k| k.0.is_finite() && k.1 > unlimited) {
        uses += u;
        dealt += u * r;
    }
    if uses > 0.0 {
        Some(Plan { uses, rate: dealt / uses, fallback: unlimited })
    } else if unlimited > 0.0 {
        Some(Plan { uses: f64::INFINITY, rate: unlimited, fallback: unlimited })
    } else {
        None
    }
}

/// The damage taken while killing every attacker (damage per Borg turn,
/// HP), weakest first: at most `sides` of them hit at once, the strongest in
/// the sides while the queue lasts, plus `archers`.
fn damage_to_clear(attackers: &[(f64, i32)], sides: usize, archers: f64, plan: Plan) -> f64 {
    let mut order = attackers.to_vec();
    order.sort_by(|a, b| a.1.cmp(&b.1));
    let incoming = |rest: &[(f64, i32)]| {
        let mut d: Vec<f64> = rest.iter().map(|a| a.0).collect();
        d.sort_by(|a, b| b.total_cmp(a));
        d.iter().take(sides).sum::<f64>() + archers
    };
    let (mut taken, mut dealt, mut before) = (0.0, 0.0, 0.0);
    for k in 0..order.len() {
        dealt += f64::from(order[k].1);
        let t = time_for(plan, dealt);
        if !t.is_finite() {
            return f64::INFINITY;
        }
        taken += (t - before) * incoming(&order[k..]);
        before = t;
    }
    taken
}

/// HP plus what the cures add net of a turn's `incoming` damage (a drinking
/// turn kills nothing), `reserve` Cure Critical Wounds kept back.
fn cure_budget(hp: i32, clw: i32, csw: i32, ccw: i32, reserve: i32, incoming: f64) -> f64 {
    // object.txt (574b618c): Cure Light, Serious and Critical Wounds heal
    // 20, 40 and 60 HP.
    let net = |heal: f64| (heal - incoming).max(0.0);
    f64::from(hp) + f64::from(clw) * net(20.0) + f64::from(csw) * net(40.0) + f64::from((ccw - reserve).max(0)) * net(60.0)
}

#[derive(Clone, Copy)]
struct Verdict {
    attackers: usize,
    sides: i32,
    incoming: f64,
    rate: f64,
    taken: f64,
    budget: f64,
    /// Attackers in reach the Borg has no permitted attack on (#869's scary
    /// list forbids its blows, say): the pooled rate kills them only by
    /// borrowing another monster's attack.
    unanswered: usize,
}

impl Verdict {
    fn lost(&self) -> bool {
        self.taken >= self.budget
    }

    /// Won outright: not lost, and every attacker it models has an attack of
    /// the Borg's own (review of #1679 at 1211f13, P2: a channel must not be
    /// won on one monster's melee rate applied to a monster the Borg may not
    /// melee).
    fn won(&self) -> bool {
        !self.lost() && self.unanswered == 0
    }
}

/// The horde verdict at grid `at` (None: fewer than hopeless_min_attackers
/// attackers, or no attack established). The Borg's blows against each
/// attacker once it is adjacent count wherever it stands now (review of #1679
/// at 7243f9f: an approaching horde is fought in melee once it arrives); its
/// attacks from where it stands (`focused_attack`, which checks range and
/// view from there) count only at its own grid, not at another one
/// (`point_blank`, a channel; review of #1679 at 6f5ad16: a shot that loses
/// its line of fire after the move must not win a channel). With no attack
/// established the verdict is unknown.
fn horde_verdict(st: &mut BorgState, at: loc, point_blank: bool) -> Option<Verdict> {
    let reach_turns = f64::from(p(Param::hopeless_reach_turns));
    let archer_share = f64::from(p(Param::hopeless_archer_share_percent)) / 100.0;
    let player = f64::from(engine::extract_energy(engine::player_combat_speed().clamp(0, 199) as usize)).max(1.0);
    let mut attackers: Vec<(f64, i32)> = Vec::new();
    let mut archers = 0.0;
    let mut kinds: std::collections::BTreeMap<i32, (f64, f64)> = std::collections::BTreeMap::new();
    let mut fallbacks: Vec<f64> = Vec::new();
    let mut unanswered = 0;
    for i in 1..st.kills.nxt.max(0) as usize {
        let kill = st.kills.kills[i];
        let r = usize::from(kill.r_idx);
        if r == 0 || !kill.awake || r >= engine::r_max().saturating_sub(1) {
            continue;
        }
        let damage = fight_incoming(st, i).hp_per_turn;
        if damage <= 0.0 {
            continue;
        }
        let monster = f64::from(engine::extract_energy(forecast_monster_speed(&kill).clamp(0, 199) as usize)).max(1.0);
        let reach = f64::from((engine::distance(at, kill.pos) - 1).max(0)) * player / monster;
        if !engine::race_flag_has(r, RF_NEVER_MOVE) && reach <= reach_turns {
            let hp = crate::borg_fight_attack::observed_kill_hp(&kill).unwrap_or(i32::from(kill.power).max(1));
            attackers.push((damage, hp));
            // The blows once the attacker stands next to the Borg, wherever
            // it stands now (review of #1679 at 7243f9f), and, where the Borg
            // stands, its attacks from here (`focused_attack` checks range and
            // view from the Borg's grid, so not at another grid).
            let here = if point_blank { None } else { crate::borg_fight_attack::focused_attack(st, i) };
            let blows = crate::borg_fight_attack::focused_point_blank_attack(st, i);
            if here.is_none() && blows.is_none() {
                unanswered += 1;
            }
            for a in [here, blows].into_iter().flatten() {
                let rate = f64::from(a.hp_per_turn_milli) / 1000.0 * f64::from(100 - a.cost.map_or(0, |c| c.fail_pct)) / 100.0;
                let uses = a.cost.and_then(|c| c.uses).map_or(f64::INFINITY, |u| f64::from(u.max(0)));
                let best = kinds.entry(a.kind).or_insert((uses, rate));
                if rate > best.1 {
                    *best = (uses, rate);
                }
                fallbacks.push(f64::from(a.fallback.max(0)) / 1000.0);
            }
        } else if kill.ranged_attack != 0 && crate::borg_projection::borg_los(st, at.y, at.x, kill.pos.y, kill.pos.x) {
            archers += damage * archer_share;
        }
    }
    if attackers.len() < p(Param::hopeless_min_attackers).max(1) as usize {
        return None;
    }
    let plan = pool(&kinds.values().copied().collect::<Vec<_>>(), &fallbacks)?;
    let sides = open_sides(st, at).max(1);
    let total: f64 = attackers.iter().map(|a| f64::from(a.1)).sum();
    let mut strongest: Vec<f64> = attackers.iter().map(|a| a.0).collect();
    strongest.sort_by(|a, b| b.total_cmp(a));
    let incoming = strongest.iter().take(sides as usize).sum::<f64>() + archers;
    let taken = damage_to_clear(&attackers, sides as usize, archers, plan);
    let budget = cure_budget(
        st.borg.tr(BI_CURHP),
        st.borg.tr(BI_ACLW),
        st.borg.tr(BI_ACSW),
        st.borg.tr(BI_ACCW),
        p(Param::hopeless_ccw_reserve),
        incoming,
    );
    let turns = time_for(plan, total);
    let rate = if turns.is_finite() && turns > 0.0 { total / turns } else { 0.0 };
    Some(Verdict { attackers: attackers.len(), sides, incoming, rate, taken, budget, unanswered })
}

/// The Borg's walks: for each grid it can walk to within `radius`, around
/// walls and never through a known monster, the walking distance and the
/// first step of a shortest walk (review of #1679 at 80acb80, P2: the step
/// taken is the one the reachability was established with).
fn borg_walks(st: &BorgState, from: loc, radius: i32) -> std::collections::HashMap<(i32, i32), (i32, (i32, i32))> {
    let mut walk = std::collections::HashMap::new();
    let mut queue = std::collections::VecDeque::new();
    walk.insert((from.x, from.y), (0, (0, 0)));
    queue.push_back(from);
    while let Some(c) = queue.pop_front() {
        let (d, first) = walk[&(c.x, c.y)];
        for dy in -1..=1 {
            for dx in -1..=1 {
                let n = loc { x: c.x + dx, y: c.y + dy };
                if (dx, dy) == (0, 0) || engine::distance(from, n) > radius || walk.contains_key(&(n.x, n.y)) {
                    continue;
                }
                if !borg_cave_floor_bold(st, n.y, n.x) || st.cave.grid(n.x, n.y).kill != 0 {
                    continue;
                }
                walk.insert((n.x, n.y), (d + 1, if d == 0 { (dx, dy) } else { first }));
                queue.push_back(n);
            }
        }
    }
    walk
}

/// Walking distances from `from` over known floor (`borg_cave_floor_bold`)
/// within `radius` grids, around walls; with `blocked`, grids holding a
/// known monster are not entered (the Borg cannot walk through them).
fn walk_distances(st: &BorgState, from: loc, radius: i32, blocked: bool) -> std::collections::HashMap<(i32, i32), i32> {
    let mut dist = std::collections::HashMap::new();
    let mut queue = std::collections::VecDeque::new();
    dist.insert((from.x, from.y), 0);
    queue.push_back(from);
    while let Some(c) = queue.pop_front() {
        let d = dist[&(c.x, c.y)];
        for dy in -1..=1 {
            for dx in -1..=1 {
                let n = loc { x: c.x + dx, y: c.y + dy };
                if (dx, dy) == (0, 0) || engine::distance(from, n) > radius || dist.contains_key(&(n.x, n.y)) {
                    continue;
                }
                if !borg_cave_floor_bold(st, n.y, n.x) || (blocked && st.cave.grid(n.x, n.y).kill != 0) {
                    continue;
                }
                dist.insert((n.x, n.y), d + 1);
                queue.push_back(n);
            }
        }
    }
    dist
}

/// A channel (review of #1679 at 076338e, P2): grids with at most
/// hopeless_channel_max_sides open sides the Borg can walk to within
/// hopeless_channel_radius steps, in walking order; the first one the Borg
/// reaches before any awake moving monster can stand next to it (walking
/// distance around walls, at the monster's speed against the Borg's) and
/// where the horde verdict is explicitly won with an attack on every attacker.
fn find_channel(st: &mut BorgState) -> Option<(loc, (i32, i32))> {
    let radius = p(Param::hopeless_channel_radius);
    let max_sides = p(Param::hopeless_channel_max_sides);
    let c = st.borg.c;
    let mine = borg_walks(st, c, radius);
    let mut candidates: Vec<(i32, loc, (i32, i32))> = mine
        .iter()
        .map(|(&(x, y), &(d, first))| (d, loc { x, y }, first))
        .filter(|&(d, g, _)| d > 0 && open_sides(st, g) <= max_sides)
        .collect();
    candidates.sort_by_key(|&(d, g, _)| (d, g.y, g.x));
    let player = f64::from(engine::extract_energy(engine::player_combat_speed().clamp(0, 199) as usize)).max(1.0);
    let count = candidates.len();
    let mut too_late = 0;
    for (steps, g, first_step) in candidates {
        let first = first_arrival(st, g, radius, player);
        if f64::from(steps) >= first {
            too_late += 1;
            continue;
        }
        let verdict = horde_verdict(st, g, true);
        borg_note(st, &match &verdict {
            Some(v) => format!(
                "# Hopeless fight: channel ({},{}) {steps} steps, first attacker {first:.1}: {} attackers ({} with no permitted attack), {} open sides, kill rate {:.1}/turn, damage {:.0} vs budget {:.0}: {} (#1678)",
                g.x, g.y, v.attackers, v.unanswered, v.sides, v.rate, v.taken, v.budget,
                if v.won() { "won" } else if v.lost() { "lost" } else { "not won: an attacker has no permitted attack" }),
            None => format!("# Hopeless fight: channel ({},{}) {steps} steps, first attacker {first:.1}: no verdict (no blow established) (#1678)", g.x, g.y),
        });
        if verdict.is_some_and(|v| v.won()) {
            return Some((g, first_step));
        }
    }
    if count > 0 {
        borg_note(st, &format!("# Hopeless fight: no channel: {count} grids with at most {max_sides} open sides within {radius} steps, {too_late} reached first by an attacker (#1678)"));
    }
    None
}

/// The Borg's turns until the first awake moving monster can stand next to
/// grid `g` (walking distance around walls, at its speed against the
/// Borg's `player` energy); infinite when none can within the search.
fn first_arrival(st: &BorgState, g: loc, radius: i32, player: f64) -> f64 {
    let theirs = walk_distances(st, g, radius + p(Param::hopeless_reach_turns).max(1) * 2, false);
    (1..st.kills.nxt.max(0) as usize)
        .filter_map(|i| {
            let k = st.kills.kills[i];
            let r = usize::from(k.r_idx);
            if r == 0 || !k.awake || engine::race_flag_has(r, RF_NEVER_MOVE) {
                return None;
            }
            let monster = f64::from(engine::extract_energy(forecast_monster_speed(&k).clamp(0, 199) as usize)).max(1.0);
            // A monster off the walkable map around the grid is far.
            let walk = theirs.get(&(k.pos.x, k.pos.y)).copied()?;
            Some(f64::from((walk - 1).max(0)) * player / monster)
        })
        .fold(f64::INFINITY, f64::min)
}

/// Owner, 2026-12-01: "accessible stairs is the opposite of hopeless". On a
/// staircase the Borg takes it (up only where birth_force_descend allows);
/// otherwise it walks to the nearest known staircase within
/// hopeless_stairs_radius steps that it reaches before any awake monster can
/// stand next to it (the channel's arrival test). True when it acted.
fn stairs_out(st: &mut BorgState) -> bool {
    let up_ok = !engine::player_opt(OPT_birth_force_descend);
    let c = st.borg.c;
    let feat = u32::from(st.cave.grid(c.x, c.y).feat);
    if (feat == FEAT_LESS && up_ok) || feat == FEAT_MORE {
        let up = feat == FEAT_LESS;
        borg_note(st, &format!("# Hopeless fight: standing on a staircase, taking it {} (#1678)", if up { "up" } else { "down" }));
        borg_keypress(st, keycode_t::from(if up { b'<' } else { b'>' }));
        return true;
    }
    let radius = p(Param::hopeless_stairs_radius);
    if radius <= 0 {
        return false;
    }
    let mut stairs: Vec<loc> = Vec::new();
    if up_ok {
        stairs.extend((0..st.stairs.less.num.max(0) as usize).map(|i| loc { x: st.stairs.less.x[i], y: st.stairs.less.y[i] }));
    }
    stairs.extend((0..st.stairs.more.num.max(0) as usize).map(|i| loc { x: st.stairs.more.x[i], y: st.stairs.more.y[i] }));
    if stairs.is_empty() {
        return false;
    }
    let mine = borg_walks(st, c, radius);
    let mut reachable: Vec<(i32, loc, (i32, i32))> =
        stairs.iter().filter_map(|&g| mine.get(&(g.x, g.y)).map(|&(d, first)| (d, g, first))).filter(|&(d, _, _)| d > 0).collect();
    reachable.sort_by_key(|&(d, g, _)| (d, g.y, g.x));
    let player = f64::from(engine::extract_energy(engine::player_combat_speed().clamp(0, 199) as usize)).max(1.0);
    for (steps, g, first_step) in reachable {
        let first = first_arrival(st, g, radius, player);
        if f64::from(steps) < first {
            if let Some(key) = step_key(first_step) {
                borg_note(st, &format!("# Hopeless fight: staircase at ({},{}) {steps} steps, first attacker {first:.1}: walking to it (#1678)", g.x, g.y));
                borg_keypress(st, keycode_t::from(key));
                return true;
            }
        }
    }
    false
}

/// The key for a step (`dx`, `dy`).
fn step_key(step: (i32, i32)) -> Option<u8> {
    Some(match step {
        (-1, 1) => b'1',
        (0, 1) => b'2',
        (1, 1) => b'3',
        (-1, 0) => b'4',
        (1, 0) => b'6',
        (-1, -1) => b'7',
        (0, -1) => b'8',
        (1, -1) => b'9',
        _ => return None,
    })
}

fn teleport(st: &mut BorgState) -> bool {
    let fail = p(Param::hopeless_teleport_fail);
    borg_read_scroll(st, st.item_val.sv_scroll_teleport)
        || borg_use_staff_fail(st, st.item_val.sv_staff_teleportation)
        || borg_activate_item(st, st.act.tele_long)
        || TELEPORT_SPELLS.iter().any(|&s| borg_spell_fail(st, s, fail))
        || borg_read_scroll(st, st.item_val.sv_scroll_teleport_level)
        || borg_spell_fail(st, TELEPORT_LEVEL, fail)
}

/// Adjacent awake monsters and free adjacent floor grids.
fn surroundings(st: &BorgState) -> (i32, i32) {
    let c = st.borg.c;
    let (mut adjacent, mut free) = (0, 0);
    for dy in -1..=1 {
        for dx in -1..=1 {
            if (dx, dy) == (0, 0) {
                continue;
            }
            let k = usize::from(st.cave.grid(c.x + dx, c.y + dy).kill);
            if k != 0 && st.kills.kills[k].r_idx != 0 && st.kills.kills[k].awake {
                adjacent += 1;
            } else if borg_cave_floor_bold(st, c.y + dy, c.x + dx) {
                free += 1;
            }
        }
    }
    (adjacent, free)
}

/// The branch, asked by `borg_caution` before its escapes and cures; true
/// when it took the turn.
pub(crate) fn think(st: &mut BorgState, pos_danger: i32) -> bool {
    if !enabled() || st.borg.tr(BI_CDEPTH) == 0 {
        return false;
    }
    // Review of #1678 (P1): the status rules act first.
    if [BI_ISCONFUSED, BI_ISBLIND, BI_ISIMAGE, BI_ISCUT, BI_ISPOISONED].iter().any(|&t| st.borg.tr(t) != 0) {
        return false;
    }
    let hp = st.borg.tr(BI_CURHP);
    let max = st.borg.tr(BI_MAXHP).max(1);
    let threatened = pos_danger >= hp || awake_within(st, st.borg.c, 1) > 0;
    if !latched(st) {
        let c = st.borg.c;
        let verdict = horde_verdict(st, c, false);
        if let Some(v) = &verdict {
            borg_note(st, &format!(
                "# Horde verdict: {} attackers, {} open sides, incoming {:.1}/turn, kill rate {:.1}/turn, damage to clear {:.0} vs budget {:.0}: {} (#1678)",
                v.attackers, v.sides, v.incoming, v.rate, v.taken, v.budget, if v.lost() { "lost" } else { "won" }
            ));
        }
        // The horde verdict alone (owner, 2026-12-01: the #759 race trigger
        // is removed; it called a one-kobold fight lost by 1 HP).
        if !verdict.as_ref().is_some_and(Verdict::lost) {
            return false;
        }
        // Stairs before anything else: a staircase the Borg can take or reach
        // first is a way out, not a hopeless fight.
        if stairs_out(st) {
            st.hopeless.latched = Some(level_key(st));
            return true;
        }
        if p(Param::hopeless_channel_radius) > 0 {
            if let Some((g, step)) = find_channel(st) {
                if let Some(key) = step_key(step) {
                    borg_note(st, &format!("# Hopeless fight: a channel at ({},{}) is reached first and won there: moving (#1678)", g.x, g.y));
                    borg_keypress(st, keycode_t::from(key));
                    return true;
                }
            }
        }
        st.hopeless.latched = Some(level_key(st));
        borg_note(st, &format!("# Hopeless fight (horde verdict lost; danger {pos_danger}, HP {hp}): escape, else Recall and stay alive (#1678)"));
    } else if awake_within(st, st.borg.c, p(Param::hopeless_unlatch_distance)) == 0 && pos_danger < hp / 2 {
        st.hopeless.latched = None;
        borg_note(st, "# Hopeless fight over: no awake monster near (#1678)");
        return false;
    }

    if stairs_out(st) {
        return true;
    }
    if st.borg.goal.recalling != 0 {
        // A reachable staircase while Recall counts down (#539's check).
        if crate::borg_caution::stairs_before_recall(st)
            && (crate::borg_flow_stairs::borg_flow_stair_less(st, crate::borg_flow_stairs::GOAL_FLEE, false)
                || crate::borg_flow_stairs::borg_flow_stair_both(st, crate::borg_flow_stairs::GOAL_FLEE, false))
        {
            borg_note(st, "# Hopeless fight, Recall pending: walking to a reachable staircase (#1678)");
            return true;
        }
        // Review of #1678 (P2): a Borg not under immediate threat waits; it
        // holds the turn (review of #1679 at 076338e, P1: returning false
        // handed it to ordinary caution and combat, which could attack or
        // walk back into the crowd). The ordinary rest for Recall, when it
        // can rest here, still comes from borg_caution.
        if !threatened {
            if crate::borg_flow_misc::borg_check_rest(st, st.borg.c.y, st.borg.c.x) {
                return false;
            }
            borg_note(st, "# Hopeless fight, Recall pending: safe, holding a turn (#1678)");
            borg_keypress(st, keycode_t::from(b','));
            st.borg.in_shop = false;
            return true;
        }
        if teleport(st) {
            borg_note(st, "# Hopeless fight, Recall pending: threatened, teleporting; reassessed next turn (#1678)");
            return true;
        }
        let (adjacent, free) = surroundings(st);
        if p(Param::hopeless_phase_surrounded) != 0
            && (adjacent >= p(Param::hopeless_surrounded_adjacent) || (adjacent >= 1 && free == 0))
            && (borg_read_scroll(st, st.item_val.sv_scroll_phase_door) || borg_spell_fail(st, PHASE_DOOR, p(Param::hopeless_teleport_fail)))
        {
            borg_note(st, &format!("# Hopeless fight, Recall pending: surrounded ({adjacent} adjacent, {free} free), Phase Door (#1678)"));
            return true;
        }
        if (max - hp) * 100 / max >= p(Param::hopeless_cure_loss_percent)
            && (borg_quaff_crit(st, true)
                || borg_quaff_potion(st, st.item_val.sv_potion_cure_serious)
                || borg_quaff_potion(st, st.item_val.sv_potion_cure_light))
        {
            borg_note(st, &format!("# Hopeless fight, Recall pending: cure at {hp}/{max} (#1678)"));
            return true;
        }
        return false;
    }
    if threatened && teleport(st) {
        borg_note(st, "# Hopeless fight: teleporting out (#1678)");
        return true;
    }
    // Recall does nothing under birth_no_recall: the turn would be lost.
    if engine::player_opt(OPT_birth_no_recall) {
        return false;
    }
    // #758's forecast is overridden only with cures to drink while Recall
    // counts down (the owner's "stay alive with heal potions"); without any,
    // the Borg fights on.
    let forecast = crate::borg_caution::flight_recall_survivable(st);
    let cures = st.borg.tr(BI_ACLW) + st.borg.tr(BI_ACSW) + st.borg.tr(BI_ACCW) > 0;
    if !forecast && (p(Param::hopeless_recall_overrides_forecast) == 0 || !cures) {
        return false;
    }
    if crate::borg_escape::borg_recall(st) {
        borg_note(st, &format!(
            "# Hopeless fight: no escape, reading Recall (#758 forecast {}) (#1678)",
            if forecast { "allows" } else { "refuses: overridden" }
        ));
        return true;
    }
    false
}

/// Whether casting `spell` as an attack would leave too little mana for the
/// Borg's teleport spell in a hopeless fight (`score_attack_spell`).
pub(crate) fn mana_reserved(st: &BorgState, spell: borg_spells) -> bool {
    if !enabled() || p(Param::hopeless_mana_reserve) == 0 || !latched(st) || TELEPORT_SPELLS.contains(&spell) {
        return false;
    }
    let Some(cost) = TELEPORT_SPELLS.iter().filter(|&&s| borg_spell_legal(st, s)).map(|&s| borg_get_spell_power(st, s)).min() else {
        return false;
    };
    st.borg.tr(BI_CURSP) - borg_get_spell_power(st, spell) < cost
}

/// Native fixture (feature `test-hopeless`, engine/tests/test_hopeless.py;
/// review of #1679 at 7243f9f): a room with a one-grid corridor south of it,
/// real snagas in the room, the Borg four grids from the corridor's mouth.
/// The horde is lost where the Borg stands and won in the corridor (the HP is
/// set between the two verdicts), so the branch must step towards it; with
/// two snagas inside the corridor, nearer its channel grid than the Borg, it
/// must not; nor when one attacker is a monster the Borg may not melee.
#[cfg(feature = "test-hopeless")]
pub(crate) mod fixture {
    use super::*;
    use crate::borg_flow_kill::BorgKill;
    use crate::headers::list_mon_spells_h::RSF_MAX;
    use crate::headers::list_terrain_h::{FEAT_FLOOR, FEAT_GRANITE};
    use crate::headers::list_tvals_h::TV_FLASK;

    fn add_monster(st: &mut BorgState, name: &[u8], at: loc) {
        let index = (1..engine::r_max())
            .find(|&i| engine::race_name(i) == name)
            .expect("fixture race is in the engine");
        let race = engine::race(index);
        let hp = 36;
        let mut kill = BorgKill {
            r_idx: index as u16,
            known: true,
            awake: true,
            seen: true,
            pos: at,
            speed: race.speed as u8,
            power: hp,
            observed_health: Some((hp, hp)),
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

    pub(crate) fn run(st: &mut BorgState, case: &str) -> ! {
        assert!(enabled(), "run with BORG_PARAM_HOPELESS_FIGHT=1");
        crate::borg_cave::borg_init_cave(st);
        let start = loc { x: 40, y: 20 };
        st.borg.c = start;
        // Floor for y 7..=23; below it granite but the corridor x = 40.
        for y in 7..=33 {
            for x in 27..=53 {
                let grid = st.cave.grid_mut(x, y);
                grid.feat = if y >= 24 && x != 40 { FEAT_GRANITE } else { FEAT_FLOOR } as u8;
                grid.info = crate::borg_cave_view::BORG_VIEW | 0x08 /* BORG_OKAY */;
            }
        }
        st.kills.nxt = 1;
        st.kills.cnt = 0;
        st.danger = Default::default();
        st.stairs.less.num = 0;
        st.stairs.more.num = 0;
        st.borg.goal = Default::default();
        st.borg.time.now += 10;
        st.borg.time.level = st.borg.time.now;
        st.hopeless = HopelessState::default();
        let n = usize::from(engine::z_info().pack_size);
        st.items.items[..n].fill(crate::borg_item::blank_item());
        st.borg.has.fill(0);
        // Two flasks of oil: an attack from where the Borg stands that runs
        // out, so the room's verdict cannot clear the horde.
        let kind = (1..engine::k_max()).find(|&i| engine::kind(i).tval as u32 == TV_FLASK).expect("a flask kind");
        let item = &mut st.items.items[0];
        item.aware = true;
        item.ident = true;
        item.kind = kind as u32;
        item.tval = TV_FLASK as u8;
        item.sval = engine::kind(kind).sval as u8;
        item.iqty = 2;
        item.value = engine::kind_cost_of(kind);
        st.borg.has[kind] = 2;
        for (t, v) in [(BI_CDEPTH, 5), (BI_ACLW, 0), (BI_ACSW, 0), (BI_ACCW, 0), (BI_CURSP, 0)] {
            st.borg.trait_[t as usize] = v;
        }
        // Seven snagas (hopeless_min_attackers) five grids north, ten to eleven
        // from the corridor's channel grid (within hopeless_reach_turns of both).
        for x in 37..=43 {
            // In "channel-forbidden" the middle one, in reach of the corridor,
            // is a cave orc the test's scary list forbids the Borg to melee
            // (throws only): the snagas' melee rate must not win the corridor
            // for it (review of #1679 at 1211f13, P2).
            let name: &[u8] = if case == "channel-forbidden" && x == 40 { b"cave orc" } else { b"snaga" };
            add_monster(st, name, loc { x, y: 15 });
        }
        if case == "channel-late" {
            // Two snagas inside the corridor reach its channel grid first.
            for y in [28, 29] {
                add_monster(st, b"snaga", loc { x: 40, y });
            }
        }
        let channel = loc { x: 40, y: 25 };
        assert_eq!(open_sides(st, channel), 2);
        // Owner, 2026-12-01: "accessible stairs is the opposite of hopeless".
        // "stairs": a down staircase three steps south, reached long before
        // the snagas; "stairs-on": the Borg stands on one.
        let stair = match case {
            "stairs" => Some(loc { x: 40, y: 23 }),
            "stairs-on" => Some(start),
            _ => None,
        };
        if let Some(g) = stair {
            st.cave.grid_mut(g.x, g.y).feat = FEAT_MORE as u8;
            if st.stairs.more.x.is_empty() {
                st.stairs.more.init(16);
            }
            st.stairs.more.x[0] = g.x;
            st.stairs.more.y[0] = g.y;
            st.stairs.more.num = 1;
        }

        let here = horde_verdict(st, start, false).expect("a verdict where the Borg stands");
        let there = horde_verdict(st, channel, true).expect("a melee verdict in the corridor");
        println!(
            "#1678 fixture {case}: here {:.0} at {} sides, corridor {:.0} at {} sides, {} unanswered there",
            here.taken, here.sides, there.taken, there.sides, there.unanswered
        );
        let forbidden = usize::from(case == "channel-forbidden");
        assert_eq!(there.unanswered, forbidden, "attackers with no permitted attack in the corridor");
        assert!(there.taken < here.taken, "the corridor takes less: {} vs {}", there.taken, here.taken);
        // HP between the two: lost in the room, won in the corridor.
        let hp = ((there.taken + here.taken.min(there.taken * 4.0)) / 2.0).ceil() as i32;
        st.borg.trait_[BI_CURHP as usize] = hp;
        st.borg.trait_[BI_MAXHP as usize] = hp;
        st.borg.avoidance = hp.min(i32::from(i16::MAX)) as i16;
        let acted = think(st, 2000);
        let keys = st.io.queued_keys();
        let stepped = acted && keys.len() == 1 && [b'1', b'2', b'3'].iter().any(|&k| keys[0] == u32::from(k));
        match case {
            "channel" => assert!(stepped, "a step south towards the corridor: {keys:?}"),
            "channel-late" => assert!(!stepped, "no step: the corridor's attackers are nearer: {keys:?}"),
            "channel-forbidden" => assert!(!stepped, "no step: the corridor is not won on a borrowed melee rate: {keys:?}"),
            "stairs" => assert!(stepped, "a step towards the staircase: {keys:?}"),
            "stairs-on" => assert!(acted && keys == [u32::from(b'>')], "the staircase taken: {keys:?}"),
            _ => panic!("unknown #1678 fixture: {case}"),
        }
        println!("#1678 channel passed: {case}");
        std::process::exit(0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_step_has_a_key_and_standing_still_has_none() {
        assert_eq!(step_key((1, -1)), Some(b'9'));
        assert_eq!(step_key((-1, 1)), Some(b'1'));
        assert_eq!(step_key((0, 0)), None);
    }

    #[test]
    fn a_verdict_with_an_unanswered_attacker_is_not_won() {
        // Review of #1679 at 1211f13, P2.
        let v = Verdict { attackers: 5, sides: 2, incoming: 6.0, rate: 10.0, taken: 20.0, budget: 40.0, unanswered: 0 };
        assert!(v.won() && !v.lost());
        let borrowed = Verdict { unanswered: 1, ..v };
        assert!(!borrowed.won() && !borrowed.lost());
        assert!(!Verdict { taken: 40.0, ..v }.won());
    }

    #[test]
    fn time_for_spends_the_uses_then_the_fallback() {
        let plan = Plan { uses: 2.0, rate: 10.0, fallback: 5.0 };
        assert_eq!(time_for(plan, 15.0), 1.5);
        assert_eq!(time_for(plan, 30.0), 4.0);
        assert!(time_for(Plan { uses: 1.0, rate: 10.0, fallback: 0.0 }, 30.0).is_infinite());
    }

    #[test]
    fn pooled_kinds_never_rate_a_horde_at_zero() {
        // #1678: one Magic Missile cast (uses 1) or 8 sling shots alone gave
        // the old prototype a rate of 0 against a horde; pooled with the
        // unlimited fallback they don't.
        let plan = pool(&[(1.0, 36.0), (8.0, 21.5)], &[7.5]).unwrap();
        assert_eq!(plan.uses, 9.0);
        assert!((plan.rate - (36.0 + 8.0 * 21.5) / 9.0).abs() < 1e-9);
        assert_eq!(plan.fallback, 7.5);
        assert!(time_for(plan, 1000.0).is_finite());
        assert_eq!(pool(&[], &[0.0]), None);
        assert_eq!(pool(&[(f64::INFINITY, 4.0)], &[]), Some(Plan { uses: f64::INFINITY, rate: 4.0, fallback: 4.0 }));
    }

    #[test]
    fn a_drink_is_worth_its_heal_minus_the_turns_damage() {
        // The owner's point: a turn spent drinking is a turn without a kill.
        assert_eq!(cure_budget(67, 3, 5, 11, 2, 42.0), 67.0 + 9.0 * 18.0);
        assert_eq!(cure_budget(67, 3, 5, 11, 2, 28.0), 67.0 + 5.0 * 12.0 + 9.0 * 32.0);
        assert_eq!(cure_budget(67, 0, 0, 1, 2, 0.0), 67.0);
    }

    #[test]
    fn a_room_holds_more_attackers_than_a_corridor() {
        // 26 snaga-like attackers (3 HP a turn, 35 HP) against 10 HP a turn:
        // eight open sides take far more than two.
        let horde = vec![(3.0, 35); 26];
        let plan = Plan { uses: f64::INFINITY, rate: 10.0, fallback: 10.0 };
        let room = damage_to_clear(&horde, 8, 0.0, plan);
        let corridor = damage_to_clear(&horde, 2, 0.0, plan);
        assert!(room > 3.5 * corridor, "{room} vs {corridor}");
        // The queue keeps the sides full: in the room the first 18 kills each
        // take a full 8-side turn rate.
        assert!(room > 18.0 * 3.5 * 24.0);
    }

    #[test]
    fn seven_orcs_are_won_and_the_recorded_horde_is_lost() {
        // The Gnome Mage of #1677 (67 HP, 3 CLW, 5 CSW, 11 CCW) at about 11
        // HP a turn: about 7 attackers are won, 26 lost.
        let plan = Plan { uses: f64::INFINITY, rate: 11.0, fallback: 11.0 };
        let few = vec![(4.0, 35); 7];
        let horde = vec![(5.3, 40); 26];
        let budget = |a: &[(f64, i32)]| {
            let mut d: Vec<f64> = a.iter().map(|x| x.0).collect();
            d.sort_by(|x, y| y.total_cmp(x));
            cure_budget(67, 3, 5, 11, 2, d.iter().take(8).sum())
        };
        assert!(damage_to_clear(&few, 8, 0.0, plan) < budget(&few));
        assert!(damage_to_clear(&horde, 8, 0.0, plan) > budget(&horde));
    }
}
