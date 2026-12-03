//! borg-reborn-rs (#1726): disarming a chest by the engine's own chance.
//!
//! The Priest 514583778 (borg-zoo run 47013395228, `track-p` d6a9412c), a
//! CL3 Half-Troll on DL1 at full HP, tried to disarm a Small wooden chest
//! nine times in a row; every try set off its `LOSE_CON` needle and the
//! stat drain killed it. The inherited rule (`step_take`, C's
//! borg-flow.c:787-789) disarms when the *device* skill less the chest's
//! pval is at least `borg_chest_fail_tolerance` (7), and nothing stops it
//! after a trap goes off.
//!
//! The engine (obj-chest.c:659-724, `do_cmd_disarm_chest`):
//! - the skill is `SKILL_DISARM_PHYS` for physical traps,
//!   `SKILL_DISARM_MAGIC` for magic ones (chest_trap.txt `magic:1`), their
//!   average when the chest has both;
//! - blind or without light it is divided by 10, and again confused or
//!   hallucinating;
//! - `diff = skill - pval`, at least 2, is a percent chance: a try disarms
//!   when `randint0(100) < diff`, else a second roll of the same chance
//!   is a harmless "You failed to disarm the chest.", else the trap goes
//!   off. A try sets the trap off with probability (1 - diff/100)².
//!
//! With `chest_disarm_engine_chance` the Borg disarms a known trapped
//! chest only when that probability is at most
//! `chest_trap_fire_max_percent`; a chest it refuses is given up for the
//! level. With `chest_give_up_after_trap` a chest whose trap went off
//! ("You set off a trap!", only printed for a chest: obj-chest.c:720) under
//! the Borg's own `D` is given up for the level. A chest given up is worth
//! nothing as a take (`borg_new_take`) and `step_take` neither opens nor
//! disarms it; a floor-trap `D` that the engine would turn on it is not
//! pressed. A chest is told apart by its grid, kind and traps (`Chest`).
//! The chest judged is the one the engine's `D` selects on the grid; the
//! skills are the engine's effective ones; a trap-safe player risks
//! nothing; a refusal only for blindness, darkness or confusion is not a
//! give-up; confused next to a refused chest, no Alter or open is sent.

use crate::borg::BorgTime;
use crate::borg_flow_take::GOAL_TAKE;
use crate::borg_headers::borg_trait_h::{BI_ISBLIND, BI_ISCONFUSED, BI_ISIMAGE};
use crate::borg_io::{borg_keypress, borg_note, ESCAPE};
use crate::engine;
use crate::headers::player_h::{SKILL_DISARM_MAGIC, SKILL_DISARM_PHYS};
use crate::headers::ui_event_h::keycode_t;
use crate::headers::z_type_h::loc;
use crate::params::{value as param, Param};
use crate::state::BorgState;

/// The message `do_cmd_disarm_chest` prints when a try sets the trap off
/// (obj-chest.c:720). Floor traps print "You set off the %s!"
/// (cmd-cave.c:844).
const SET_OFF: &[u8] = b"You set off a trap!";

/// A chest as the Borg tells chests apart on a level: its grid, its kind
/// and its pval, the set of its traps (review of e26a9917, P3: one chest,
/// not every chest alike). The engine copies an object a monster picks up
/// (mon-move.c:1424-1449), so nothing follows a chest it carries off: that
/// chest is judged afresh where it is dropped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Chest {
    pub grid: loc,
    pub kidx: u32,
    pub pval: i32,
}

#[derive(Default, Debug)]
pub struct ChestState {
    /// `st.borg.time.level` of the level this state is about.
    level: Option<BorgTime>,
    /// The chests given up on this level.
    given_up: Vec<Chest>,
    /// The chest the engine's `D` of the Borg's last command acts on, until
    /// the next dungeon think (`expire`).
    pending: Option<Chest>,
}

/// What `step_take` does with a chest.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Verdict {
    /// The inherited rule decides (`chest_disarm_engine_chance` is off).
    Inherited,
    /// Disarm it (`D`).
    Disarm,
    /// No `D`: the engine's `D` has no known trapped chest here; the
    /// inherited rule may still open a chest without known traps.
    NoDisarm,
    /// Leave it: neither open nor disarm.
    Leave,
}

/// The skill `do_cmd_disarm_chest` uses for a chest with these kinds of
/// trap (obj-chest.c:661-685): physical by default, magic when only magic,
/// their average when both.
pub(crate) fn chest_skill(disp: i32, dism: i32, physical: bool, magic: bool) -> i32 {
    match (physical, magic) {
        (true, true) => (dism + disp) / 2,
        (false, true) => dism,
        _ => disp,
    }
}

/// The engine's percent chance of a chest disarm (obj-chest.c:687-699):
/// the skill, divided by 10 when blind or in the dark and again when
/// confused or hallucinating, less the pval, at least 2.
pub(crate) fn disarm_chance(skill: i32, pval: i32, blind_or_dark: bool, confused: bool) -> i32 {
    let mut skill = skill;
    if blind_or_dark {
        skill /= 10;
    }
    if confused {
        skill /= 10;
    }
    (skill - pval).max(2)
}

/// The chance, in hundredths of a percent, that one try at `diff` sets the
/// trap off: both rolls of obj-chest.c:706-717 fail, (1 - diff/100)²; 0
/// when the player is trap-safe (obj-chest.c:718-724, review of e26a9917).
pub(crate) fn fire_per_10000(diff: i32, trapsafe: bool) -> i32 {
    if trapsafe {
        return 0;
    }
    let miss = (100 - diff).clamp(0, 100);
    miss * miss
}

/// Whether a try that sets the trap off `fire` hundredths of a percent of
/// the time is within `max_percent`.
pub(crate) fn fire_ok(fire: i32, max_percent: i32) -> bool {
    fire <= max_percent * 100
}

impl ChestState {
    fn sync(&mut self, level: BorgTime) {
        if self.level != Some(level) {
            *self = ChestState { level: Some(level), ..ChestState::default() };
        }
    }

    fn give_up(&mut self, chest: Chest) {
        if !self.given_up.contains(&chest) {
            self.given_up.push(chest);
        }
    }

    /// The chests "You set off a trap!" gives up: the one the last command
    /// was noted at (`note_disarm`), else every known trapped chest the
    /// engine's commands could reach (`around`: the Borg's grid and its
    /// neighbours), since a confused `D`, an Alter (`+`, or a walk into a
    /// known door or trap, cmd-cave.c:1079-1083) may turn to any of them
    /// (review of e26a9917, P2).
    fn set_off(&mut self, around: &[Chest]) -> Vec<Chest> {
        let hit = match self.pending.take() {
            Some(c) => vec![c],
            None => around.to_vec(),
        };
        for &c in &hit {
            self.give_up(c);
        }
        hit
    }
}

fn sync_level(st: &mut BorgState) {
    let level = st.borg.time.level;
    st.chest.sync(level);
}

fn any_on() -> bool {
    param(Param::chest_disarm_engine_chance) != 0 || param(Param::chest_give_up_after_trap) != 0
}

/// The chest the engine's `D` at `(x, y)` acts on (`chest_check`).
pub(crate) fn chest_at(x: i32, y: i32) -> Option<Chest> {
    engine::known_trapped_chest(x, y).map(|(kidx, pval)| Chest { grid: loc { x, y }, kidx, pval })
}

/// The known trapped chests on the Borg's grid and its neighbours.
fn chests_around(st: &BorgState) -> Vec<Chest> {
    let c = st.borg.c;
    let mut v = Vec::new();
    for dy in -1..=1 {
        for dx in -1..=1 {
            if let Some(ch) = chest_at(c.x + dx, c.y + dy) {
                v.push(ch);
            }
        }
    }
    v
}

/// Whether `chest` was given up on this level.
pub(crate) fn given_up(st: &mut BorgState, chest: Chest) -> bool {
    if !any_on() {
        return false;
    }
    sync_level(st);
    st.chest.given_up.contains(&chest)
}

/// The given-up chest's own take is worth nothing and a goal to take it
/// ends; another object's take on its grid is kept (review of 21bf2710,
/// P3).
fn drop_take(st: &mut BorgState, chest: Chest, why: &str) {
    let (x, y) = (chest.grid.x, chest.grid.y);
    let t = usize::from(st.cave.grid(x, y).take);
    if t != 0 && st.takes.takes[t].kidx == chest.kidx {
        st.takes.takes[t].value = -10;
        if st.borg.goal.type_0 == GOAL_TAKE {
            st.borg.goal.type_0 = 0;
        }
    }
    borg_note(st, &format!("# Chest: giving up the chest at ({y},{x}): {why}"));
}

/// The engine's chance for `chest` and the trap-off probability: the
/// effective disarm skills (`player->state.skills`: the current level,
/// stats, gear and hunger), trap safety, and with `now` the penalties of
/// blindness or the engine's own `no_light`, confusion or hallucination.
fn odds(st: &BorgState, chest: Chest, now: bool) -> (i32, i32) {
    let (physical, magic) = engine::chest_trap_kinds(chest.pval);
    let disp = engine::player_skill(SKILL_DISARM_PHYS);
    let dism = engine::player_skill(SKILL_DISARM_MAGIC);
    let skill = chest_skill(disp, dism, physical, magic);
    let b = &st.borg;
    let dark = now && (b.tr(BI_ISBLIND) != 0 || engine::no_light());
    let confused = now && (b.tr(BI_ISCONFUSED) != 0 || b.tr(BI_ISIMAGE) != 0);
    let diff = disarm_chance(skill, chest.pval, dark, confused);
    (diff, fire_per_10000(diff, engine::player_is_trapsafe()))
}

fn odds_text(diff: i32, fire: i32) -> String {
    format!("disarm chance {diff}%, the trap goes off {}.{:02}% of tries", fire / 100, fire % 100)
}

/// Judge `chest` for a `D` now. Refused, it is given up for the level only
/// when it would be refused without the passing penalties (blind, dark,
/// confused, hallucinating): those wear off.
fn judge(st: &mut BorgState, chest: Chest) -> bool {
    let max = param(Param::chest_trap_fire_max_percent);
    let (diff, fire) = odds(st, chest, true);
    if fire_ok(fire, max) {
        borg_note(st, &format!("# Chest: {} (at most {max}%)", odds_text(diff, fire)));
        return true;
    }
    let (_, fire_whole) = odds(st, chest, false);
    if fire_ok(fire_whole, max) {
        let (x, y) = (chest.grid.x, chest.grid.y);
        borg_note(st, &format!("# Chest: not now at ({y},{x}): {} (more than {max}%)", odds_text(diff, fire)));
    } else {
        st.chest.give_up(chest);
        drop_take(st, chest, &format!("{} (more than {max}%)", odds_text(diff, fire)));
    }
    false
}

/// `step_take`'s verdict on the chest on top of the pile at `top.grid`.
/// The engine's `D` acts on its own choice of chest there (`chest_at`,
/// review of e26a9917, P2), which is the one judged.
pub(crate) fn verdict(st: &mut BorgState, top: Chest) -> Verdict {
    if !any_on() {
        return Verdict::Inherited;
    }
    let target = chest_at(top.grid.x, top.grid.y);
    if given_up(st, top) || target.is_some_and(|c| given_up(st, c)) {
        return Verdict::Leave;
    }
    // Confused, the engine may turn the D onto another chest around the
    // Borg, one given up or over the limit (cmd-cave.c:902-908; review of
    // 0384ebec, P2): no chest D until the confusion passes.
    if st.borg.tr(BI_ISCONFUSED) != 0 {
        return Verdict::NoDisarm;
    }
    if param(Param::chest_disarm_engine_chance) == 0 {
        return Verdict::Inherited;
    }
    match target {
        Some(c) if judge(st, c) => Verdict::Disarm,
        Some(_) => Verdict::Leave,
        None => Verdict::NoDisarm,
    }
}

/// Whether a floor-trap `D` at `(x, y)` may go ahead: the engine's `D`
/// acts on a known trapped chest of that grid first (cmd-cave.c:890-891),
/// so the chest is judged as `step_take` judges it.
pub(crate) fn floor_disarm_ok(st: &mut BorgState, x: i32, y: i32) -> bool {
    if !any_on() {
        return true;
    }
    match chest_at(x, y) {
        Some(c) if given_up(st, c) => false,
        Some(c) if param(Param::chest_disarm_engine_chance) != 0 => judge(st, c),
        _ => true,
    }
}

/// Whether the Borg is confused next to (or on) a known trapped chest it
/// would not disarm now: one given up (either switch; review of 21bf2710,
/// P2), or, with `chest_disarm_engine_chance`, one over the risk limit. An
/// Alter (`+`) or an open may then be turned onto it unjudged
/// (cmd-cave.c:950-992, player_confuse_dir: three times in four). The
/// callers use a plain step or wait instead (review of e26a9917, P2).
pub(crate) fn confused_near_chest(st: &mut BorgState) -> bool {
    let risky = risky_chest_around(st);
    if risky {
        borg_note(st, "# Chest: confused next to a trapped chest, no Alter or open");
    }
    risky
}

/// Confused, with either switch on, next to a known trapped chest it would
/// not disarm now (over the risk limit, or given up).
fn risky_chest_around(st: &mut BorgState) -> bool {
    if !any_on() || st.borg.tr(BI_ISCONFUSED) == 0 {
        return false;
    }
    let max = param(Param::chest_trap_fire_max_percent);
    let chance = param(Param::chest_disarm_engine_chance) != 0;
    chests_around(st)
        .into_iter()
        .any(|c| given_up(st, c) || (chance && !fire_ok(odds(st, c, true).1, max)))
}

/// Whether a command is a walk: its first key past any Escape is `;` or a
/// direction (the original keys; `5` stays put).
pub(crate) fn is_walk(keys: &[keycode_t]) -> bool {
    match keys.iter().find(|&&k| k != ESCAPE) {
        Some(&k) => k == keycode_t::from(b';') || (k >= keycode_t::from(b'1') && k <= keycode_t::from(b'9') && k != keycode_t::from(b'5')),
        None => false,
    }
}

/// A walk this think queued, while confused next to a chest it would not
/// disarm and next to a known door or floor trap, is replaced by a hold
/// (`,`). The engine may turn the walk onto the door or trap
/// (cmd-cave.c:1299-1312), where it becomes an Alter (1066-1083) whose own
/// confusion roll may turn it onto the chest (958-992): a disarm no rule
/// judged, again and again (review of 5e81e36a, P2). Every other command
/// (a cure, an escape, a missile) is kept. `queued` is the queue's length
/// before the think and `direction` the prompt's answer then.
pub(crate) fn hold_confused_walk(st: &mut BorgState, queued: usize, direction: (keycode_t, bool)) {
    let keys = st.io.queued_keys();
    if keys.len() <= queued || !is_walk(&keys[queued..]) || !risky_chest_around(st) {
        return;
    }
    let c = st.borg.c;
    let alters = (-1..=1).any(|dy| (-1..=1).any(|dx| (dx, dy) != (0, 0) && engine::walk_alters(c.x + dx, c.y + dy)));
    if !alters {
        return;
    }
    st.io.unqueue_after(queued, direction);
    borg_note(st, "# Chest: confused next to a trapped chest and a known door or trap, holding instead of a walk");
    borg_keypress(st, keycode_t::from(b','));
}

/// Note the Borg's own `D` at `(x, y)`, from any rule: the chest the
/// engine will act on there, if any, is the one "You set off a trap!"
/// then names. Confused, the engine may turn the command, so nothing is
/// noted and the message falls back on every chest around (`set_off`).
pub(crate) fn note_disarm(st: &mut BorgState, x: i32, y: i32) {
    if param(Param::chest_give_up_after_trap) == 0 {
        return;
    }
    sync_level(st);
    st.chest.pending = if st.borg.tr(BI_ISCONFUSED) != 0 { None } else { chest_at(x, y) };
}

/// The command noted by `note_disarm` is over: its messages were read
/// before this think. Called first in each dungeon think.
pub(crate) fn expire(st: &mut BorgState) {
    st.chest.pending = None;
}

/// A message: "You set off a trap!" gives up the chest it came from
/// (`chest_give_up_after_trap`), whichever command reached it.
pub(crate) fn note_message(st: &mut BorgState, msg: &[u8]) {
    if param(Param::chest_give_up_after_trap) == 0 || msg != SET_OFF {
        return;
    }
    sync_level(st);
    let around = chests_around(st);
    for c in st.chest.set_off(&around) {
        drop_take(st, c, "its trap went off");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_skill_is_the_engines() {
        // obj-chest.c:661-685.
        assert_eq!(chest_skill(30, 40, true, false), 30);
        assert_eq!(chest_skill(30, 40, false, true), 40);
        assert_eq!(chest_skill(30, 41, true, true), 35);
        // No trap bit known: the engine's default, physical.
        assert_eq!(chest_skill(30, 40, false, false), 30);
    }

    #[test]
    fn the_chance_is_the_engines() {
        // obj-chest.c:687-699: penalties, then the pval, at least 2.
        assert_eq!(disarm_chance(28, 8, false, false), 20);
        assert_eq!(disarm_chance(28, 8, true, false), 2);
        assert_eq!(disarm_chance(60, 8, true, false), 2);
        assert_eq!(disarm_chance(100, 8, true, false), 2);
        assert_eq!(disarm_chance(200, 8, true, true), 2);
        assert_eq!(disarm_chance(5, 8, false, false), 2);
        assert_eq!(disarm_chance(120, 8, false, false), 112);
    }

    #[test]
    fn a_try_sets_the_trap_off_when_both_rolls_fail() {
        assert_eq!(fire_per_10000(2, false), 9604);
        assert_eq!(fire_per_10000(20, false), 6400);
        assert_eq!(fire_per_10000(50, false), 2500);
        assert_eq!(fire_per_10000(100, false), 0);
        assert_eq!(fire_per_10000(150, false), 0);
    }

    #[test]
    fn a_trap_safe_player_risks_nothing() {
        // obj-chest.c:718-724: trap-safe, a failed try sets nothing off.
        assert_eq!(fire_per_10000(2, true), 0);
        assert!(fire_ok(fire_per_10000(2, true), 0));
    }

    #[test]
    fn the_priest_of_1726_does_not_try() {
        // A CL3 Half-Troll Priest: disarm 25 + 12*3/10 - 5 = 23 before
        // DEX, a LOSE_CON needle (pval 8): diff 15, the needle goes off
        // 72% of tries. The inherited rule read the device skill:
        // 30 + 10*3/10 - 8 = 25 before INT, less the pval, 17 >= 7.
        let diff = disarm_chance(chest_skill(23, 23, true, false), 8, false, false);
        assert_eq!(diff, 15);
        assert!(!fire_ok(fire_per_10000(diff, false), 25));
        // At the shipped 25% the chance must be at least 50.
        assert!(fire_ok(fire_per_10000(50, false), 25));
        assert!(!fire_ok(fire_per_10000(49, false), 25));
        // 100 allows every try; 0 only a certain disarm.
        assert!(fire_ok(fire_per_10000(2, false), 100));
        assert!(!fire_ok(fire_per_10000(99, false), 0));
        assert!(fire_ok(fire_per_10000(100, false), 0));
    }

    fn chest(x: i32, y: i32, pval: i32) -> Chest {
        Chest { grid: loc { x, y }, kidx: 7, pval }
    }

    #[test]
    fn a_trap_set_off_gives_up_the_chest_of_that_command_only() {
        let needle = chest(82, 29, 8);
        let twin = chest(84, 29, 8);
        let mut c = ChestState::default();
        c.sync(100);
        // The D at the chest: its trap went off; a twin next to it is not
        // given up (review of e26a9917, P3).
        c.pending = Some(needle);
        assert_eq!(c.set_off(&[needle, twin]), vec![needle]);
        assert_eq!(c.given_up, vec![needle]);
        assert!(!c.given_up.contains(&twin));
        // Consumed: with no command noted (confused D, Alter), every
        // chest around is a candidate.
        assert_eq!(c.set_off(&[twin]), vec![twin]);
        assert_eq!(c.given_up, vec![needle, twin]);
        // Nothing around and nothing noted: nothing.
        assert_eq!(c.set_off(&[]), vec![]);
    }

    #[test]
    fn a_chest_is_its_grid_kind_and_traps_and_a_new_level_forgets_it() {
        let needle = chest(82, 29, 8);
        let mut c = ChestState::default();
        c.sync(100);
        c.give_up(needle);
        c.give_up(needle);
        assert_eq!(c.given_up.len(), 1);
        // Two identical chests: only the one given up.
        assert!(!c.given_up.contains(&chest(84, 29, 8)));
        // The same chest carried off and dropped elsewhere is judged
        // afresh (the engine copies it, mon-move.c:1424-1449).
        assert!(!c.given_up.contains(&chest(10, 10, 8)));
        // Another chest where it lay: other traps, or another kind.
        assert!(!c.given_up.contains(&chest(82, 29, 2)));
        assert!(!c.given_up.contains(&Chest { kidx: 9, ..needle }));
        // The same level keeps it; a new one starts afresh.
        c.sync(100);
        assert_eq!(c.given_up.len(), 1);
        c.pending = Some(needle);
        c.sync(250);
        assert!(c.given_up.is_empty());
        assert_eq!(c.pending, None);
    }

    #[test]
    fn a_walk_is_a_semicolon_or_a_direction() {
        let k = |b: u8| keycode_t::from(b);
        assert!(is_walk(&[k(b';'), k(b'4')]), "the walk command");
        assert!(is_walk(&[ESCAPE, k(b'6')]), "a direction past an Escape");
        assert!(!is_walk(&[k(b'5')]), "5 stays put");
        assert!(!is_walk(&[k(b',')]), "a hold");
        assert!(!is_walk(&[k(b'q'), k(b'a')]), "a potion");
        assert!(!is_walk(&[k(b'D'), k(b'4')]), "a disarm, guarded elsewhere");
        assert!(!is_walk(&[ESCAPE]), "nothing");
    }
}
