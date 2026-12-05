//! Port of `borg-reincarnate.c`: resurrect the borg with new stats and class.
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

use crate::borg_io::{borg_keypress, borg_note};
use crate::borg_headers::borg_h::{BORG_RESPAWN_CLASS, BORG_RESPAWN_RACE};
use crate::headers::ui_event_h::keycode_t;
use crate::state::BorgState;
use crate::engine;

/// `KC_ENTER` (ui-event.h)
const KC_ENTER: keycode_t = 0x9c;
/// `NOSCORE_BORG` (player.h)
const NOSCORE_BORG: u16 = 0x0020;
/// `MAX_RACES` (borg-trait.h)
const MAX_RACES: u32 = 11;
/// `MAX_CLASSES` (borg-trait.h)
const MAX_CLASSES: u32 = 9;

/// The birth menu's letter table skips h/j/k/l.
fn letter_key_nohjkl(i: u32) -> keycode_t {
    engine::all_letters_nohjkl(i as i32) as i8 as i32 as keycode_t
}

/// Kill the borg and force a reincarnation.
pub fn borg_force_reincarnate(st: &mut BorgState) {
    // Kill the borg
    borg_keypress(st, b'Q' as keycode_t);
    borg_keypress(st, b'y' as keycode_t);
    borg_keypress(st, b'@' as keycode_t);

    // Respawn the borg
    borg_reincarnate_start(st);
}

/// Wrap up the reincarnation process
pub fn borg_reincarnate_end(st: &mut BorgState) {
    // C starts with `borg.player = player;` (an MSVC work-around). The
    // Rust `Borg` has no such field: the player is read through `engine`.

    // Notice the new race and class
    crate::borg_init::borg_prepare_race_class_info(st);

    crate::borg_trait::borg_notice_player(st);
    st.think_dungeon.healing_restock = Default::default();
    // borg-reborn-rs (#1664): no carry price from the dead character.
    crate::borg_town_live::forget_carry(st);

    // clear out the old reactions again in case more messages came after
    // the borg died
    crate::borg_messages_react::borg_clear_reactions(st);

    // set the old depth so we know we are on a new level
    st.borg.status.old_depth = 128;

    // Mark savefile as borg cheater
    let noscore = engine::player_noscore();
    if noscore & NOSCORE_BORG == 0 {
        engine::set_player_noscore(noscore | NOSCORE_BORG);
    }

    crate::borg_init::borg_reinit_options(st);

    // We need the borg to keep playing after he dies
    engine::option_set(c"cheat_live", true);

    // Message
    borg_note(st, "# Done respawning");
}

/// Allow the borg to play continuously. Reset all values.
pub fn borg_reincarnate_start(st: &mut BorgState) {
    st.borg.status.respawning = 1;

    // clear out the old reactions
    crate::borg_messages_react::borg_clear_reactions(st);

    borg_note(st, "# Respawning");

    // New character
    borg_keypress(st, b'n' as keycode_t);
    borg_keypress(st, b'y' as keycode_t);

    // Not based on old character
    borg_keypress(st, b'n' as keycode_t);

    // C keeps race and class in `unsigned int`s
    let race: u32 = if st.cfg(BORG_RESPAWN_RACE) != -1 {
        st.cfg(BORG_RESPAWN_RACE) as u32
    } else {
        engine::randint0(MAX_RACES) as u32
    };
    let class: u32 = if st.cfg(BORG_RESPAWN_CLASS) != -1 {
        st.cfg(BORG_RESPAWN_CLASS) as u32
    } else {
        engine::randint0(MAX_CLASSES) as u32
    };

    // pick race
    if race != engine::race_ridx() {
        borg_keypress(st, letter_key_nohjkl(race));
    }
    borg_keypress(st, KC_ENTER);

    // pick class
    if class != engine::class_cidx() {
        borg_keypress(st, letter_key_nohjkl(class));
    }
    borg_keypress(st, KC_ENTER);

    // point based
    borg_keypress(st, KC_ENTER);

    // accept points
    borg_keypress(st, KC_ENTER);

    // Ask the birth menu to generate a random name.
    borg_keypress(st, b'*' as keycode_t);
    borg_keypress(st, KC_ENTER);

    // accept history
    borg_keypress(st, KC_ENTER);

    // continue
    borg_keypress(st, KC_ENTER);
}
