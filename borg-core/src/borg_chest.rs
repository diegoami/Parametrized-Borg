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
//! pressed. A chest is told apart by its kind and its traps (`Chest`).

use crate::borg::BorgTime;
use crate::borg_flow_take::GOAL_TAKE;
use crate::borg_headers::borg_trait_h::{BI_ISBLIND, BI_ISCONFUSED, BI_ISIMAGE};
use crate::borg_io::borg_note;
use crate::engine;
use crate::headers::player_h::{SKILL_DISARM_MAGIC, SKILL_DISARM_PHYS};
use crate::headers::z_type_h::loc;
use crate::params::{value as param, Param};
use crate::state::BorgState;

/// The message `do_cmd_disarm_chest` prints when a try sets the trap off
/// (obj-chest.c:720). Floor traps print "You set off the %s!"
/// (cmd-cave.c:844).
const SET_OFF: &[u8] = b"You set off a trap!";

/// A chest as the Borg tells chests apart on a level: its kind and its
/// pval, the set of its traps. A chest a monster carries away and drops
/// elsewhere is the same chest; another chest dropped where it lay is not,
/// unless it is of the same kind with the same traps (review of 1c603d18,
/// P3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Chest {
    pub kidx: u32,
    pub pval: i32,
}

#[derive(Default, Debug)]
pub struct ChestState {
    /// `st.borg.time.level` of the level this state is about.
    level: Option<BorgTime>,
    /// The chests given up on this level.
    given_up: Vec<Chest>,
    /// The chest the engine's `D` of the Borg's last command acts on, and
    /// its grid, until the next dungeon think (`expire`).
    pending: Option<(Chest, loc)>,
}

/// What `step_take` does with a chest.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Verdict {
    /// The inherited rule decides (the switches are off, or the chest is
    /// not known to be trapped).
    Inherited,
    /// Disarm it (`D`).
    Disarm,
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
/// trap off: both rolls of obj-chest.c:706-717 fail, (1 - diff/100)².
pub(crate) fn fire_per_10000(diff: i32) -> i32 {
    let miss = (100 - diff).clamp(0, 100);
    miss * miss
}

/// Whether a try at `diff` sets the trap off at most `max_percent` percent
/// of the time.
pub(crate) fn disarm_ok(diff: i32, max_percent: i32) -> bool {
    fire_per_10000(diff) <= max_percent * 100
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

    /// The result of the last command: "You set off a trap!" under it
    /// gives its chest up; `None` when no chest was resolved for it.
    fn set_off(&mut self) -> Option<(Chest, loc)> {
        let p = self.pending.take()?;
        self.give_up(p.0);
        Some(p)
    }
}

fn sync_level(st: &mut BorgState) {
    let level = st.borg.time.level;
    st.chest.sync(level);
}

fn any_on() -> bool {
    param(Param::chest_disarm_engine_chance) != 0 || param(Param::chest_give_up_after_trap) != 0
}

/// Whether `chest` was given up on this level.
pub(crate) fn given_up(st: &mut BorgState, chest: Chest) -> bool {
    if !any_on() {
        return false;
    }
    sync_level(st);
    st.chest.given_up.contains(&chest)
}

/// The take at `(x, y)`, the given-up chest's grid, is worth nothing and a
/// goal to take it ends.
fn drop_take(st: &mut BorgState, x: i32, y: i32, why: &str) {
    let t = usize::from(st.cave.grid(x, y).take);
    if t != 0 && st.takes.takes[t].kidx != 0 {
        st.takes.takes[t].value = -10;
        if st.borg.goal.type_0 == GOAL_TAKE {
            st.borg.goal.type_0 = 0;
        }
    }
    borg_note(st, &format!("# Chest: giving up the chest at ({y},{x}): {why}"));
}

/// The engine's chance and the trap-off probability for `chest` now: the
/// effective disarm skills (`player->state.skills`, which follow the
/// current level, stats, gear and hunger), blindness or the engine's own
/// `no_light`, confusion or hallucination (review of 1c603d18, P2).
fn chance_now(st: &BorgState, chest: Chest) -> (i32, i32) {
    let (physical, magic) = engine::chest_trap_kinds(chest.pval);
    let disp = engine::player_skill(SKILL_DISARM_PHYS);
    let dism = engine::player_skill(SKILL_DISARM_MAGIC);
    let skill = chest_skill(disp, dism, physical, magic);
    let b = &st.borg;
    let dark = b.tr(BI_ISBLIND) != 0 || engine::no_light();
    let confused = b.tr(BI_ISCONFUSED) != 0 || b.tr(BI_ISIMAGE) != 0;
    let diff = disarm_chance(skill, chest.pval, dark, confused);
    (diff, fire_per_10000(diff))
}

/// The verdict on `chest` at `(x, y)`, whose traps are known (`known`).
pub(crate) fn verdict(st: &mut BorgState, x: i32, y: i32, chest: Chest, known: bool) -> Verdict {
    if !any_on() {
        return Verdict::Inherited;
    }
    if given_up(st, chest) {
        return Verdict::Leave;
    }
    if param(Param::chest_disarm_engine_chance) == 0 || chest.pval <= 1 || !known {
        return Verdict::Inherited;
    }
    let (diff, fire) = chance_now(st, chest);
    let max = param(Param::chest_trap_fire_max_percent);
    let odds = format!("disarm chance {diff}%, the trap goes off {}.{:02}% of tries", fire / 100, fire % 100);
    if disarm_ok(diff, max) {
        borg_note(st, &format!("# Chest: {odds} (at most {max}%)"));
        return Verdict::Disarm;
    }
    st.chest.give_up(chest);
    drop_take(st, x, y, &format!("{odds} (more than {max}%)"));
    Verdict::Leave
}

/// Whether a floor-trap `D` at `(x, y)` may go ahead: the engine's `D`
/// acts on a known trapped chest of that grid first (cmd-cave.c:890-891),
/// so the chest is judged as `step_take` judges it (review of 1c603d18,
/// P2).
pub(crate) fn floor_disarm_ok(st: &mut BorgState, x: i32, y: i32) -> bool {
    if !any_on() {
        return true;
    }
    match engine::known_trapped_chest(x, y) {
        Some((kidx, pval)) => verdict(st, x, y, Chest { kidx, pval }, true) != Verdict::Leave,
        None => true,
    }
}

/// Note the Borg's own `D` at `(x, y)`, from any rule: the chest the
/// engine will act on there, if any, is the one "You set off a trap!"
/// then names. Confused, the engine may turn the command to another grid
/// (`player_confuse_dir`, cmd-cave.c:902-908), so nothing is noted.
pub(crate) fn note_disarm(st: &mut BorgState, x: i32, y: i32) {
    if param(Param::chest_give_up_after_trap) == 0 {
        return;
    }
    sync_level(st);
    st.chest.pending = if st.borg.tr(BI_ISCONFUSED) != 0 {
        None
    } else {
        engine::known_trapped_chest(x, y).map(|(kidx, pval)| (Chest { kidx, pval }, loc { x, y }))
    };
}

/// The command noted by `note_disarm` is over: its messages were read
/// before this think (review of 1c603d18, P2). Called first in each
/// dungeon think.
pub(crate) fn expire(st: &mut BorgState) {
    st.chest.pending = None;
}

/// A message: "You set off a trap!" under the Borg's own `D` gives that
/// chest up (`chest_give_up_after_trap`).
pub(crate) fn note_message(st: &mut BorgState, msg: &[u8]) {
    if param(Param::chest_give_up_after_trap) == 0 || msg != SET_OFF {
        return;
    }
    sync_level(st);
    if let Some((_, g)) = st.chest.set_off() {
        drop_take(st, g.x, g.y, "its trap went off");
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
        assert_eq!(fire_per_10000(2), 9604);
        assert_eq!(fire_per_10000(20), 6400);
        assert_eq!(fire_per_10000(50), 2500);
        assert_eq!(fire_per_10000(100), 0);
        assert_eq!(fire_per_10000(150), 0);
    }

    #[test]
    fn the_priest_of_1726_does_not_try() {
        // A CL3 Half-Troll Priest: disarm 25 + 12*3/10 - 5 = 23 before
        // DEX, a LOSE_CON needle (pval 8): diff 15, the needle goes off
        // 72% of tries. The inherited rule read the device skill:
        // 30 + 10*3/10 - 8 = 25 before INT, less the pval, 17 >= 7.
        let diff = disarm_chance(chest_skill(23, 23, true, false), 8, false, false);
        assert_eq!(diff, 15);
        assert!(!disarm_ok(diff, 25));
        // At the shipped 25% the chance must be at least 50.
        assert!(disarm_ok(50, 25));
        assert!(!disarm_ok(49, 25));
        // 100 allows every try; 0 only a certain disarm.
        assert!(disarm_ok(2, 100));
        assert!(!disarm_ok(99, 0));
        assert!(disarm_ok(100, 0));
    }

    #[test]
    fn a_trap_set_off_gives_up_the_chest_of_that_command_only() {
        let needle = Chest { kidx: 7, pval: 8 };
        let mut c = ChestState::default();
        c.sync(100);
        // No D resolved to a chest (a floor trap, or confused): nothing.
        assert_eq!(c.set_off(), None);
        assert!(c.given_up.is_empty());
        // The D at the chest: its trap went off.
        c.pending = Some((needle, loc { x: 82, y: 29 }));
        assert_eq!(c.set_off(), Some((needle, loc { x: 82, y: 29 })));
        assert_eq!(c.given_up, vec![needle]);
        // Consumed: a second message names no chest.
        assert_eq!(c.set_off(), None);
        // A D that disarmed or harmlessly failed leaves nothing behind once
        // the next think expires it (`expire`).
        c.pending = Some((Chest { kidx: 7, pval: 2 }, loc { x: 1, y: 1 }));
        c.pending = None;
        assert_eq!(c.set_off(), None);
        assert_eq!(c.given_up, vec![needle]);
    }

    #[test]
    fn a_chest_is_its_kind_and_traps_and_a_new_level_forgets_it() {
        let needle = Chest { kidx: 7, pval: 8 };
        let mut c = ChestState::default();
        c.sync(100);
        c.give_up(needle);
        c.give_up(needle);
        assert_eq!(c.given_up.len(), 1);
        // Carried away and dropped elsewhere: still given up, wherever it lies.
        assert!(c.given_up.contains(&Chest { kidx: 7, pval: 8 }));
        // Another chest where it lay: other traps, or another kind.
        assert!(!c.given_up.contains(&Chest { kidx: 7, pval: 2 }));
        assert!(!c.given_up.contains(&Chest { kidx: 9, pval: 8 }));
        // The same level keeps it; a new one starts afresh.
        c.sync(100);
        assert_eq!(c.given_up.len(), 1);
        c.pending = Some((needle, loc { x: 1, y: 1 }));
        c.sync(250);
        assert!(c.given_up.is_empty());
        assert_eq!(c.pending, None);
    }
}
