//! borg-reborn-rs (#1701): leave a level announced as dangerous.
//!
//! The engine announces the level's danger feeling on arrival
//! (`display_feeling`, cmd-cave.c:1737-1764; called on every new level below
//! the town, game-world.c:978-979; the monster feeling needs no exploration,
//! only the object feeling does). borg-core parses it
//! (`PREFIX_FEELING_DANGER`, borg_messages.rs) into
//! `think_dungeon.feeling_danger`, an index into the engine's
//! `mon_feeling_text`: 0 "You are still uncertain about this place", 1
//! "Omens of death haunt this place", 2 "This place seems murderous", 3
//! "This place seems terribly dangerous", ... 9 "This seems a quiet,
//! peaceful place". Neither the 4.2 C Borg (borg-update.c:1682) nor borg-rs
//! ever read it.
//!
//! The Human Warrior 212818316 (zoo run 46690175195, `9f319641`; borg-cemetery
//! D-0b646648) powerdived to DL5, read "Omens of death haunt this place",
//! explored, opened a Minor-demons pit drawn at depth + 10 and died paralysed.
//!
//! `level_feeling_leave_max`: on a level whose danger feeling is at least 1
//! and at most this value, the Borg flees the level (`goal.fleeing`, the
//! core's own "take the next staircase, up or down" goal) from its first
//! think there, unless its character level is at or above
//! `level_feeling_leave_max_clevel`. Not on DL100 or when ready for Morgoth
//! (as the excessive-danger flight, borg_caution.rs). The feeling is only
//! believed for the level it was announced on (`feeling_danger_time`), so a
//! level that announced none keeps no stale feeling.

use crate::borg::BorgTime;
use crate::borg_headers::borg_trait_h::*;
use crate::borg_io::borg_note;
use crate::params::{value as param, Param};
use crate::state::BorgState;

/// The engine's monster-feeling texts after index 0 (cmd-cave.c, `mon_feeling_text`).
const NAMES: [&str; 10] = [
    "still uncertain",
    "omens of death",
    "murderous",
    "terribly dangerous",
    "anxious",
    "nervous",
    "not too risky",
    "reasonably safe",
    "tame, sheltered",
    "quiet, peaceful",
];

/// Whether a level with danger feeling `feeling` is left: 0 (no feeling yet)
/// never; 1..=`max` when the character level is below `max_clevel`.
pub(crate) fn leaves(feeling: i32, max: i32, clevel: i32, max_clevel: i32) -> bool {
    feeling >= 1 && feeling <= max && clevel < max_clevel
}

/// Whether the stored feeling was announced on the current level: it is
/// parsed in the same update that detects the new level, before
/// `new_level` stamps `time.level` (borg_update.rs).
pub(crate) fn current(announced: Option<BorgTime>, level: BorgTime) -> bool {
    announced.is_some_and(|t| t >= level)
}

/// The dungeon think's hook, before the caution: start fleeing a level
/// announced as dangerous. Never acts itself; the flight's stair choice does.
pub(crate) fn think(st: &mut BorgState) {
    if st.borg.goal.fleeing || st.borg.tr(BI_CDEPTH) == 0 {
        return;
    }
    let feeling = st.think_dungeon.feeling_danger;
    if !current(st.think_dungeon.feeling_danger_time, st.borg.time.level)
        || !leaves(
            feeling,
            param(Param::level_feeling_leave_max),
            st.borg.tr(BI_CLEVEL),
            param(Param::level_feeling_leave_max_clevel),
        )
    {
        return;
    }
    // As the excessive-danger flight: never off Morgoth's level.
    if st.borg.tr(BI_CDEPTH) >= 100 || st.borg.ready_morgoth == 1 {
        return;
    }
    let name = NAMES.get(feeling as usize).copied().unwrap_or("?");
    borg_note(st, &format!("# Fleeing (level feeling {feeling}: {name})"));
    st.borg.goal.fleeing = true;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leaves_only_the_announced_dangerous_levels() {
        // 0 is "still uncertain": no feeling, never left.
        assert!(!leaves(0, 3, 1, 51));
        assert!(leaves(1, 3, 11, 51));
        assert!(leaves(3, 3, 11, 51));
        assert!(!leaves(4, 3, 11, 51));
        // 0 turns the rule off.
        assert!(!leaves(1, 0, 11, 51));
        // At or above the character-level cap the level is kept.
        assert!(!leaves(1, 3, 30, 30));
        assert!(leaves(1, 3, 29, 30));
    }

    #[test]
    fn a_feeling_belongs_to_the_level_it_was_announced_on() {
        assert!(!current(None, 100));
        assert!(current(Some(100), 100));
        assert!(current(Some(120), 100));
        // Announced on an earlier level, before this one was entered.
        assert!(!current(Some(99), 100));
    }
}
