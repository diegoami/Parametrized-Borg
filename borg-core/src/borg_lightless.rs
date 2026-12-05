//! Lightless dungeon recovery (#811). No ordinary exploration goal runs
//! while this recovery owns the turn.

use std::collections::{HashMap, HashSet, VecDeque};

use crate::borg_caution::{lightless_self_care, unseen_bump_blocked, unseen_bump_step};
use crate::borg_danger::borg_danger;
use crate::borg_escape::borg_recall;
use crate::borg_flow::borg_ddxy_ddd;
use crate::borg_flow_misc::borg_extract_dir;
use crate::borg_headers::borg_trait_h::{BI_CDEPTH, BI_CURHP, BI_ISCONFUSED, BI_LIGHT, BI_RECALL};
use crate::borg_io::{borg_keypress, borg_keypresses, borg_queue_direction, ESCAPE};
use crate::borg_think::borg_oops;
use crate::borg_think_dungeon_util::borg_think_dungeon_light;
use crate::engine;
use crate::headers::list_options_h::OPT_birth_force_descend;
use crate::headers::list_terrain_h::{
    FEAT_BROKEN, FEAT_CLOSED, FEAT_FLOOR, FEAT_LESS, FEAT_MORE, FEAT_NONE, FEAT_OPEN,
    FEAT_PASS_RUBBLE,
};
use crate::params::{value as param, Param};
use crate::state::BorgState;

const BORG_GLOW: u16 = 0x02;
const NO_EXIT: &str = "lightless recovery found no reachable safe exit";
const SEARCH_LIMIT: &str = "lightless recovery search limit reached";

type Grid = (i32, i32);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Tile {
    Blocked,
    Floor,
    Door,
    Up,
    Down,
    RecallLight,
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct Step {
    to: Grid,
    tile: Tile,
}

#[derive(Default)]
pub(crate) struct Recovery {
    depth: i32,
    actions_left: usize,
    search_left: usize,
    climbed: HashSet<Grid>,
    descended: bool,
    stood_on: HashSet<Grid>,
    failed: HashMap<(Grid, Step), usize>,
    door_attempts: usize,
    pending: Option<(Grid, Step)>,
    /// borg-reborn-rs (#1359): with `lightless_fallback`, recovery gave up on
    /// this level and the ordinary think (borg-rs's) plays instead of a stop.
    gave_up: bool,
}

pub(crate) fn update(st: &mut BorgState) -> bool {
    update_with(st, param(Param::lightless_fallback) != 0)
}

/// `update` with `lightless_fallback` given (params are fixed per process, so
/// the unit tests name the switch they exercise).
fn update_with(st: &mut BorgState, fallback: bool) -> bool {
    let depth = st.borg.tr(BI_CDEPTH);
    // borg_trait.rs sets the effective radius for necromancers to one.
    let needs_light = depth > 0 && st.borg.tr(BI_LIGHT) <= 0;
    let recovery = &mut st.think_dungeon.lightless;
    if !needs_light {
        *recovery = Recovery::default();
    } else if recovery.depth != depth {
        *recovery = Recovery {
            depth,
            descended: recovery.descended,
            actions_left: param(Param::lightless_recovery_actions) as usize,
            search_left: param(Param::lightless_search_actions) as usize,
            door_attempts: param(Param::lightless_door_attempts) as usize,
            ..Recovery::default()
        };
    }
    if !needs_light || st.think_dungeon.lightless.gave_up {
        return false;
    }
    // borg-reborn-rs (review of #1360): settle the move recovery queued on its last turn
    // now, on the first think after it, before the turn can go to the ordinary
    // think. Otherwise a step that worked and was undone in combat reads, at the
    // next recover(), as a move that never happened (failed at the start square).
    let at = (st.borg.c.x, st.borg.c.y);
    st.think_dungeon.lightless.observe(at);
    // #1359: a monster in contact is the ordinary think's (caution, attack),
    // as in borg-rs; recovery's routes treat monsters as walls.
    !(fallback && monster_adjacent(st))
}

/// #1359: a living monster seen in the last two game turns next to the Borg.
fn monster_adjacent(st: &BorgState) -> bool {
    let c = st.borg.c;
    let now = st.borg.time.now;
    st.kills.kills[1..st.kills.nxt.max(1) as usize].iter().any(|kill| {
        kill.r_idx != 0
            && now.wrapping_sub(kill.when) <= 2
            && engine::distance(kill.pos, c) <= 1
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Route {
    Climb,
    Return(Step),
    Descend,
    Down(Step),
    Search(Step),
}

impl Recovery {
    fn observe(&mut self, at: Grid) {
        self.stood_on.insert(at);
        if let Some((from, step)) = self.pending.take() {
            if at == from {
                // An opened door will now be a Floor, so it can be entered.
                *self.failed.entry((from, step)).or_default() += 1;
            }
        }
    }

    fn route(&self, start: Grid, mut tile_at: impl FnMut(Grid) -> Tile) -> Option<Route> {
        let start_tile = tile_at(start);
        if start_tile == Tile::Up && !self.climbed.contains(&start) {
            return Some(Route::Climb);
        }

        let mut queue = VecDeque::from([(start, None, 0)]);
        let mut seen = HashSet::from([start]);
        let mut recall_light = None;
        let mut down = (start_tile == Tile::Down).then_some(Route::Descend);
        let mut frontier = None;

        while let Some((from, first, distance)) = queue.pop_front() {
            if distance >= self.actions_left {
                continue;
            }
            for direction in 0..8 {
                let (dx, dy) = borg_ddxy_ddd(direction);
                let to = (from.0 + dx, from.1 + dy);
                if seen.contains(&to) {
                    continue;
                }

                let tile = match tile_at(to) {
                    Tile::Unknown if self.stood_on.contains(&to) => Tile::Floor,
                    tile => tile,
                };
                let step = Step { to, tile };
                let limit = if tile == Tile::Door {
                    self.door_attempts
                } else {
                    1
                };
                if self
                    .failed
                    .get(&(from, step))
                    .is_some_and(|&count| count >= limit)
                {
                    continue;
                }
                seen.insert(to);
                let next = first.unwrap_or(step);

                match tile {
                    Tile::Blocked => continue,
                    Tile::Up if !self.climbed.contains(&to) => return Some(Route::Return(next)),
                    Tile::RecallLight => {
                        recall_light.get_or_insert(Route::Return(next));
                    }
                    Tile::Down => {
                        down.get_or_insert(Route::Down(next));
                    }
                    Tile::Unknown => {
                        // Probe only the edge of the known map. Never plan
                        // a route through multiple unobserved grids.
                        if distance < self.search_left {
                            frontier.get_or_insert(Route::Search(next));
                        }
                        continue;
                    }
                    _ => {}
                }
                queue.push_back((to, Some(next), distance + 1));
            }
        }
        recall_light.or(down).or(frontier)
    }
}

fn terrain(st: &mut BorgState, at: Grid, up_allowed: bool, down_allowed: bool, seek_recall_light: bool) -> Tile {
    let (x, y) = at;
    if !engine::square_in_bounds_fully(x, y) {
        return Tile::Blocked;
    }
    let grid = *st.cave.grid(x, y);
    if grid.kill != 0 || grid.trap || unseen_bump_blocked(st, x, y) {
        return Tile::Blocked;
    }

    let tile = match u32::from(grid.feat) {
        FEAT_LESS if up_allowed => Tile::Up,
        FEAT_MORE if down_allowed && !(seek_recall_light && grid.info & BORG_GLOW != 0) => Tile::Down,
        FEAT_CLOSED => Tile::Door,
        FEAT_BROKEN | FEAT_FLOOR | FEAT_LESS | FEAT_MORE | FEAT_OPEN | FEAT_PASS_RUBBLE => {
            if seek_recall_light && grid.info & BORG_GLOW != 0 {
                Tile::RecallLight
            } else {
                Tile::Floor
            }
        }
        FEAT_NONE => Tile::Unknown,
        _ => return Tile::Blocked,
    };
    // Use actual HP so temporary flight bravery cannot relax this gate.
    let danger_limit = st.borg.tr(BI_CURHP) / param(Param::recover_danger_divisor);
    if at != (st.borg.c.x, st.borg.c.y) && borg_danger(st, y, x, 1, true, false) > danger_limit {
        return Tile::Blocked;
    }
    tile
}

/// Ends recovery. Returns whether the turn was spent: `false` when, with
/// `lightless_fallback`, the level is given back to the ordinary think and no
/// key is queued, so the caller must go on thinking (an empty queue would end
/// the turn in `borg_oops("normal abort")`).
fn handoff(st: &mut BorgState, reason: &str) -> bool {
    // borg-reborn-rs (#1359): with `lightless_fallback`, give the level back
    // to the ordinary think instead of stopping the Borg.
    if param(Param::lightless_fallback) != 0 {
        crate::borg_io::borg_note(st, &format!("# Lightless recovery gives up ({reason}); ordinary play"));
        st.think_dungeon.lightless.gave_up = true;
        return false;
    }
    st.think_dungeon.lightless = Recovery::default();
    borg_oops(st, reason);
    // Return a key to the caller so its empty-queue abort does not replace
    // the reason. The inactive Borg removes its hook on the next read.
    borg_keypress(st, ESCAPE);
    true
}

#[derive(Debug, PartialEq, Eq)]
enum Decision {
    Recall,
    Climb,
    Descend,
    Move {
        step: Step,
        searching: bool,
        direction: u32,
    },
    Stop(&'static str),
}

fn decide(
    route: Option<Route>,
    at: Grid,
    search_left: usize,
    recall: impl FnOnce() -> bool,
) -> Decision {
    if matches!(route, None | Some(Route::Search(_) | Route::Descend | Route::Down(_))) && recall() {
        return Decision::Recall;
    }
    match route {
        Some(Route::Climb) => Decision::Climb,
        Some(Route::Descend) => Decision::Descend,
        Some(Route::Return(step) | Route::Down(step) | Route::Search(step)) => Decision::Move {
            step,
            searching: matches!(route, Some(Route::Search(_))),
            direction: u32::from(b'0') + borg_extract_dir(at.1, at.0, step.to.1, step.to.0) as u32,
        },
        None if search_left == 0 => Decision::Stop(SEARCH_LIMIT),
        None => Decision::Stop(NO_EXIT),
    }
}

fn prepare_for_return(st: &mut BorgState) -> bool {
    if st.borg.goal.recalling == 0 {
        if crate::borg_light::borg_restore_light(st) {
            return true;
        }
        let danger = borg_danger(st, st.borg.c.y, st.borg.c.x, 1, true, false);
        if lightless_self_care(st, danger) {
            return true;
        }
    }
    borg_think_dungeon_light(st, true)
}

/// One recovery turn. Returns `false` when recovery gave the level back to
/// the ordinary think (`lightless_fallback`) and queued nothing.
pub(crate) fn recover(st: &mut BorgState) -> bool {
    st.borg.goal.type_0 = 0;
    let at = (st.borg.c.x, st.borg.c.y);
    st.think_dungeon.lightless.observe(at);
    if st.think_dungeon.lightless.actions_left == 0 {
        return handoff(st, "lightless recovery action limit reached");
    }
    if prepare_for_return(st) {
        st.think_dungeon.lightless.actions_left -= 1;
        return true;
    }
    if st.borg.tr(BI_ISCONFUSED) != 0 {
        if borg_recall(st) {
            st.think_dungeon.lightless.actions_left -= 1;
        } else {
            return handoff(st, "lightless recovery cannot navigate while confused");
        }
        return true;
    }

    let up_allowed = !engine::player_opt(OPT_birth_force_descend);
    // At most one fallback descent in a continuous dark episode, so a
    // subsequent ascent cannot restart a down/up loop between two levels.
    let down_allowed = param(Param::lightless_safe_descent) != 0
        && !st.think_dungeon.lightless.descended && st.borg.tr(BI_CDEPTH) < 99;
    let seek_recall_light = st.borg.tr(BI_RECALL) != 0 && engine::no_light();
    let recovery = std::mem::take(&mut st.think_dungeon.lightless);
    let route = recovery.route(at, |grid| terrain(st, grid, up_allowed, down_allowed, seek_recall_light));
    st.think_dungeon.lightless = recovery;
    st.think_dungeon.lightless.actions_left -= 1;

    let search_left = st.think_dungeon.lightless.search_left;
    match decide(route, at, search_left, || borg_recall(st)) {
        Decision::Recall => {}
        Decision::Climb => {
            st.think_dungeon.lightless.climbed.insert(at);
            borg_keypress(st, u32::from(b'<'));
        }
        Decision::Descend => {
            st.think_dungeon.lightless.descended = true;
            crate::borg_io::borg_note(st, "# No reachable up stairs or Recall in the dark; taking down stairs.");
            borg_keypress(st, u32::from(b'>'));
        }
        Decision::Move {
            step,
            searching,
            direction,
        } => {
            let recovery = &mut st.think_dungeon.lightless;
            if searching {
                recovery.search_left -= 1;
            }
            recovery.pending = Some((at, step));

            let (x, y) = step.to;
            if step.tile == Tile::Door {
                // ui-input.c:1817 accepts a count prefixed by '0'.
                // A count of one avoids CMD_OPEN's default 99 repeats
                // (cmd-core.c:82,342,391) so we reassess after each try.
                borg_keypresses(st, b"01o");
                borg_queue_direction(st, direction);
            } else {
                unseen_bump_step(st, x, y);
                borg_keypress(st, direction);
            }
        }
        Decision::Stop(reason) => return handoff(st, reason),
    }
    true
}

#[cfg(feature = "test-stair-handoff")]
pub(crate) fn run_low_light_regression(st: &mut BorgState) -> ! {
    use crate::borg_headers::borg_trait_h::{BI_CLEVEL, BI_FOOD, BI_GOLD, BI_MAXCLEVEL};
    use crate::headers::list_object_flags_h::OF_LIGHT_2;
    use crate::headers::list_terrain_h::FEAT_GRANITE;
    use crate::headers::list_tvals_h::TV_LIGHT;
    use crate::headers::z_type_h::loc;

    assert!(engine::option_set(c"birth_force_descend", false));
    crate::borg_cave::borg_init_cave(st);
    st.borg.c = loc { x: 40, y: 20 };
    for y in 18..=22 {
        for x in 37..=43 {
            st.cave.grid_mut(x, y).feat = FEAT_GRANITE as u8;
        }
    }
    st.cave.grid_mut(40, 20).feat = FEAT_LESS as u8;
    st.stairs.less.x[0] = 40;
    st.stairs.less.y[0] = 20;
    st.stairs.less.num = 1;
    st.borg.trait_[BI_CDEPTH as usize] = 1;
    st.borg.trait_[BI_CLEVEL as usize] = 20;
    st.borg.trait_[BI_MAXCLEVEL as usize] = 20;
    st.borg.trait_[BI_GOLD as usize] = 0;
    st.borg.trait_[BI_FOOD as usize] = 2;
    st.borg.trait_[BI_RECALL as usize] = 0;
    st.borg.trait_[BI_LIGHT as usize] = 2;

    let light_slot = crate::borg_light::inven_light() as usize;
    st.items.items[..crate::borg_item::inven_wield() as usize].fill(crate::borg_item::blank_item());
    let mut torch = crate::borg_item::blank_item();
    torch.iqty = 1;
    torch.tval = TV_LIGHT as u8;
    torch.sval = st.item_val.sv_light_torch as u8;
    let bit = (OF_LIGHT_2 as i32 - engine::FLAG_START) as usize;
    torch.flags[bit / 8] |= 1 << (bit % 8);
    torch.timeout = 251;
    st.items.items[light_slot] = torch;
    assert!(crate::borg_prepared::low_light_return(st).is_none());
    st.items.items[light_slot].timeout = 250;
    st.items.items[0] = torch;
    assert!(crate::borg_prepared::low_light_return(st).is_none(), "a spare covers the reserve");
    st.items.items[0] = crate::borg_item::blank_item();
    assert!(engine::option_set(c"birth_force_descend", true));
    assert!(crate::borg_prepared::low_light_return(st).is_none(), "forced descent forbids the climb");
    assert!(engine::option_set(c"birth_force_descend", false));
    assert!(crate::borg_prepared::low_light_return(st).is_some(), "CL20 and no gold do not prevent a return");
    assert!(crate::borg_think_dungeon_util::borg_leave_level(st, false));
    assert_eq!(st.io.queued_keys(), [u32::from(b'<')]);
    crate::borg_io::borg_inkey(st, true);

    // The light went out before the return. The remembered up stair is
    // across a wall and there is no Recall, but a down stair is reachable.
    st.borg.trait_[BI_LIGHT as usize] = 0;
    st.borg.trait_[BI_FOOD as usize] = 0;
    st.items.items[light_slot] = crate::borg_item::blank_item();
    st.cave.grid_mut(40, 20).feat = FEAT_FLOOR as u8;
    st.cave.grid_mut(38, 20).feat = FEAT_LESS as u8;
    st.stairs.less.x[0] = 38;
    st.cave.grid_mut(41, 20).feat = FEAT_MORE as u8;
    assert!(update(st));
    assert!(recover(st));
    assert_eq!(st.io.queued_keys(), [u32::from(b'6')]);
    crate::borg_io::borg_inkey(st, true);
    st.borg.c.x = 41;
    assert!(update(st));
    assert!(recover(st));
    assert_eq!(st.io.queued_keys(), [u32::from(b'>')]);
    crate::borg_io::borg_inkey(st, true);
    st.borg.trait_[BI_CDEPTH as usize] = 2;
    assert!(update(st));
    assert!(st.think_dungeon.lightless.descended, "keep the one-descent limit across depth changes");

    println!("low-light return and recovery passed (#1758)");
    std::process::exit(0);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::borg_flow_kill::BorgKill;
    use crate::headers::z_type_h::loc;

    fn recovery() -> Recovery {
        Recovery {
            actions_left: 250,
            search_left: 32,
            door_attempts: 3,
            ..Recovery::default()
        }
    }

    fn state_without_light(recovery: Recovery) -> BorgState {
        let mut st = BorgState::default();
        st.borg.trait_ = vec![0; crate::borg_headers::borg_trait_h::BI_MAX as usize];
        st.borg.trait_[BI_CDEPTH as usize] = 1;
        st.borg.trait_[BI_LIGHT as usize] = 0;
        st.think_dungeon.lightless = recovery;
        st.kills.kills = vec![BorgKill::BLANK; 2];
        st
    }

    /// Review of #1360: a step that worked, then undone while the ordinary
    /// think fought, is not a failure of that step (one false failure can
    /// close the only route up in a corridor). This takes the combat handoff:
    /// with `lightless_fallback` and a monster next to the Borg, `update`
    /// yields the turn, and the pending step is already settled by then.
    #[test]
    fn update_settles_the_pending_move_before_it_yields_to_combat() {
        let (start, forward, beyond) = ((5, 5), (6, 5), (7, 5));
        let step = Step { to: forward, tile: Tile::Floor };
        let mut st = state_without_light(Recovery {
            depth: 1,
            pending: Some((start, step)),
            ..recovery()
        });
        // The step worked: the next think starts on the forward grid, with a
        // monster seen this turn on the grid beyond.
        st.borg.c = loc { x: forward.0, y: forward.1 };
        st.kills.nxt = 2;
        st.kills.kills[1] = BorgKill {
            r_idx: 1,
            pos: loc { x: beyond.0, y: beyond.1 },
            when: st.borg.time.now,
            ..BorgKill::default()
        };
        assert!(!update_with(&mut st, true), "a monster in contact yields the turn to the ordinary think");
        assert!(st.think_dungeon.lightless.pending.is_none(), "settled before yielding");

        // Combat retreats to the start square; the monster is gone; recovery runs.
        st.borg.c = loc { x: start.0, y: start.1 };
        st.kills.kills[1].r_idx = 0;
        assert!(update_with(&mut st, true), "no monster: recovery has the turn again");
        let recovery = std::mem::take(&mut st.think_dungeon.lightless);
        let route = recovery.route(start, |g| if g == forward { Tile::Floor } else if g == beyond { Tile::Up } else { Tile::Blocked });
        assert_eq!(route, Some(Route::Return(step)), "the step that worked is still usable");
    }

    /// With the switch off a monster in contact does not yield, and the move
    /// is still settled by `update` (the dungeon thinker can return before
    /// `recover` on a turn: walk_away_step, paralyser_step_away,
    /// fight_before_flight).
    #[test]
    fn update_settles_the_pending_move_with_the_switch_off() {
        let (start, forward) = ((5, 5), (6, 5));
        let step = Step { to: forward, tile: Tile::Floor };
        let mut st = state_without_light(Recovery {
            depth: 1,
            pending: Some((start, step)),
            ..recovery()
        });
        st.borg.c = loc { x: forward.0, y: forward.1 };
        st.kills.nxt = 2;
        st.kills.kills[1] = BorgKill {
            r_idx: 1,
            pos: loc { x: 7, y: 5 },
            when: st.borg.time.now,
            ..BorgKill::default()
        };
        assert!(update_with(&mut st, false), "with the switch off, recovery keeps the turn");
        assert!(st.think_dungeon.lightless.pending.is_none());
        st.borg.c = loc { x: start.0, y: start.1 };
        update_with(&mut st, false);
        assert!(st.think_dungeon.lightless.failed.is_empty());
    }

    #[test]
    fn takes_known_upstairs_before_a_nearer_frontier_or_downstairs() {
        let start = (85, 12);
        let door = Step {
            to: (86, 12),
            tile: Tile::Door,
        };
        let stairs = (87, 12);
        let map = |grid| match grid {
            (85, 11) => Tile::Unknown,
            (85, 13) => Tile::Down,
            (86, 12) => Tile::Door,
            (87, 12) => Tile::Up,
            _ => Tile::Blocked,
        };
        let mut recovery = recovery();
        assert_eq!(recovery.route(start, map), Some(Route::Return(door)));
        recovery.pending = Some((start, door));
        recovery.observe(start);
        // Opening a door changes the action even when our position is unchanged.
        assert_eq!(
            recovery.route(start, |g| if g == door.to { Tile::Floor } else { map(g) }),
            Some(Route::Return(Step {
                tile: Tile::Floor,
                ..door
            })),
        );
        assert_eq!(recovery.route(stairs, map), Some(Route::Climb));
    }

    #[test]
    fn incident_811_does_not_reverse_toward_the_vein() {
        // FBorg's east and west grids from #811. The vein would send
        // it east from the west grid. Ordinary exploration would send
        // it west again from the east grid.
        let west = (85, 12);
        let east = (86, 12);
        let probe = Step {
            to: (84, 12),
            tile: Tile::Unknown,
        };
        let map = |g| match g {
            (85, 12) | (86, 12) => Tile::Floor,
            (84, 12) => Tile::Unknown,
            _ => Tile::Blocked,
        };
        let mut recovery = recovery();
        assert_eq!(
            recovery.route(east, map),
            Some(Route::Search(Step {
                to: west,
                tile: Tile::Floor
            })),
        );
        assert_eq!(recovery.route(west, map), Some(Route::Search(probe)));
        // The probe hits a wall with no visible terrain update. Walking
        // east again would only put us back in the old loop.
        recovery.pending = Some((west, probe));
        recovery.observe(west);
        assert_eq!(recovery.route(west, map), None);
        assert_eq!(recovery.route(east, map), None);
    }

    #[test]
    fn retries_an_unopened_door_only_within_the_budget() {
        let at = (85, 12);
        let door = Step {
            to: (86, 12),
            tile: Tile::Door,
        };
        let map = |grid| match grid {
            (85, 12) => Tile::Floor,
            (86, 12) => Tile::Door,
            (87, 12) => Tile::Up,
            _ => Tile::Blocked,
        };
        let mut recovery = recovery();
        for _ in 0..recovery.door_attempts {
            let route = recovery.route(at, map);
            assert_eq!(
                decide(route, at, recovery.search_left, || panic!(
                    "known exit takes priority"
                )),
                Decision::Move {
                    step: door,
                    searching: false,
                    direction: u32::from(b'6')
                },
            );
            recovery.pending = Some((at, door));
            recovery.observe(at);
        }
        assert_eq!(recovery.route(at, map), None);
    }

    #[test]
    fn recalls_before_descending_probing_or_handing_back_control() {
        let at = (85, 12);
        let probe = Route::Search(Step {
            to: (86, 12),
            tile: Tile::Unknown,
        });
        assert_eq!(decide(Some(probe), at, 1, || true), Decision::Recall);
        assert_eq!(decide(Some(Route::Descend), at, 1, || true), Decision::Recall);
        let toward_down = Route::Down(Step { to: (86, 12), tile: Tile::Down });
        assert_eq!(decide(Some(toward_down), at, 1, || true), Decision::Recall);
        assert_eq!(decide(Some(Route::Descend), at, 1, || false), Decision::Descend);
        assert_eq!(decide(None, at, 1, || true), Decision::Recall);
        assert_eq!(decide(None, at, 1, || false), Decision::Stop(NO_EXIT));
        assert_eq!(decide(None, at, 0, || false), Decision::Stop(SEARCH_LIMIT));
        assert_eq!(
            decide(Some(Route::Climb), at, 1, || panic!(
                "already on known upstairs"
            )),
            Decision::Climb,
        );
    }

    #[test]
    fn search_is_bounded_and_does_not_enter_blocked_ground() {
        let mut recovery = recovery();
        let start = (85, 12);
        let map = |grid| match grid {
            (85, 12) => Tile::Floor,
            (86, 12) => Tile::Unknown,
            (88, 12) => Tile::Up,
            _ => Tile::Blocked,
        };
        assert!(matches!(recovery.route(start, map), Some(Route::Search(_))));
        recovery.search_left = 0;
        assert_eq!(recovery.route(start, map), None);
    }
}
