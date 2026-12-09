//! Port of `borg-init.c`: full initialization of all borg variables.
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

use std::ffi::CStr;

use crate::borg_io::{borg_note, borg_warning};
use crate::cctype::{c_isdigit, c_toupper};
use crate::borg_headers::borg_h::{
    BORG_ALLOW_STRANGE_OPTS, BORG_CHEAT_DEATH, BORG_ENCHANT_LIMIT, BORG_MAX_SETTINGS,
    BORG_RESPAWN_CLASS, BORG_RESPAWN_RACE, BORG_RESPAWN_WINNERS, BORG_RESTORE_IGNORE_SETTINGS,
    BORG_STOP_DLEVEL, BORG_STOP_KING, BORG_USES_DYNAMIC_CALCS,
};
use crate::headers::game_event_h::{
    game_event_data, game_event_type, EVENT_LEAVE_GAME,
};
use crate::headers::list_options_h::{
    OPT_birth_connect_stairs, OPT_birth_force_descend, OPT_birth_no_recall,
    OPT_birth_percent_damage, OPT_cheat_live, OPT_rogue_like_commands,
};
use crate::headers::ui_keymap_h::{KEYMAP_MODE_ORIG, KEYMAP_MODE_ROGUE};
use crate::state::BorgState;
use crate::engine;

#[cfg(feature = "vanilla-angband")]
mod vanilla_settings;

/// `MAX_RACES` (borg-trait.h).
const MAX_RACES: i32 = 11;
/// `MAX_CLASSES` (borg-trait.h).
const MAX_CLASSES: i32 = 9;
/// `PR_MAP` (player-calcs.h).
const PR_MAP: u32 = 0x10000;
/// The size of the line buffer of `borg_init_txt_file()` (`char buf[1024]`).
const TXT_BUF: usize = 1024;

/// borg-init.c's globals.
#[derive(Default)]
pub struct InitState {
    /// `borg_initialized`
    pub initialized: bool,
    /// `game_closed`: has the game been closed since the borg was
    /// initialized
    pub game_closed: bool,
    /// `borg_init_failure`
    pub init_failure: bool,
    /// The retired settings borg.txt named, in file order: the index into
    /// [`RETIRED_SETTINGS`] and the value the line gave (borg-rs#60).
    pub retired_seen: Vec<(usize, i32)>,
}

/// One borg.txt setting (`struct borg_setting`).
pub struct BorgSetting {
    /// `setting_string`
    pub name: &'static CStr,
    /// `setting_type`: `b'b'` (bool) or `b'i'` (int)
    pub kind: u8,
    /// `default_value`
    pub default_value: i32,
}

const fn b(name: &'static CStr, default_value: bool) -> BorgSetting {
    BorgSetting {
        name,
        kind: b'b',
        default_value: default_value as i32,
    }
}

const fn i(name: &'static CStr, default_value: i32) -> BorgSetting {
    BorgSetting {
        name,
        kind: b'i',
        default_value,
    }
}

/// Borg settings information (`borg_settings`, without the `{0, 0, 0}`
/// entry that ends the C table). Must match the `BORG_*` enum of borg.h.
pub const BORG_SETTINGS: [BorgSetting; BORG_MAX_SETTINGS as usize + 5 * cfg!(feature = "vanilla-angband") as usize] = [
    b(c"borg_verbose", false),
    b(c"borg_worships_damage", false),
    b(c"borg_worships_speed", false),
    b(c"borg_worships_hp", false),
    b(c"borg_worships_mana", false),
    b(c"borg_worships_ac", false),
    b(c"borg_worships_gold", false),
    b(c"borg_plays_risky", false),
    b(c"borg_kills_uniques", false),
    b(c"borg_uses_swaps", true),
    b(c"borg_uses_dynamic_calcs", false),
    i(c"borg_stop_dlevel", 128),
    i(c"borg_stop_clevel", 51),
    i(c"borg_no_deeper", 127),
    b(c"borg_stop_king", true),
    b(c"borg_cheat_death", false),
    b(c"borg_respawn_winners", false),
    i(c"borg_respawn_class", -1),
    i(c"borg_respawn_race", -1),
    i(c"borg_chest_fail_tolerance", 7),
    i(c"borg_delay_factor", 0),
    i(c"borg_money_scum_amount", 0),
    b(c"borg_self_scum", false),
    i(c"borg_enchant_limit", 12),
    i(c"borg_dump_level", 1),
    i(c"borg_save_death", 1),
    b(c"borg_stop_on_bell", false),
    b(c"borg_allow_strange_opts", false),
    b(c"borg_autosave", false),
    b(c"borg_restore_ignore_settings", false),
    i(c"borg_buy_strategy_default", 0),
    i(c"borg_buy_strategy_current_classes", 0),
    i(c"borg_buy_strategy_reserve410_classes", 0),
    i(c"borg_buy_identify", 0),
    b(c"borg_town_no_stores", false),
    i(c"borg_town_plan", 1),
    i(c"borg_town_w_light", 100),
    i(c"borg_town_w_food", 100),
    i(c"borg_town_w_bleeding", 100),
    i(c"borg_town_w_poison", 100),
    i(c"borg_town_w_escape", 50),
    i(c"borg_town_w_knowledge", 25),
    i(c"borg_town_w_power", 50),
    i(c"borg_town_w_trip", 50),
    i(c"borg_town_share", 10),
    i(c"borg_town_light_depth", 15),
    i(c"borg_town_food_trip", 10),
    i(c"borg_town_target_depth", 0),
    i(c"borg_town_trip_turns", 0),
    // borg-reborn-rs (#493): 0, not borg-rs's 25. The gold reserve is
    // explicit (town_gold_reserve); no soft price keeps gold unspent.
    i(c"borg_town_w_gold", 0),
    i(c"borg_town_depth_gain", 1),
    i(c"borg_town_explore_turns", 1000),
    i(c"borg_town_stair_turns", 50),
    i(c"borg_town_food_turns", 3000),
    i(c"borg_town_light_turns", 5000),
    i(c"borg_town_risk", 1000),
    i(c"borg_town_home_discount", 500),
    i(c"borg_town_w_space", 25),
    i(c"borg_town_power_scale", 40000),
    i(c"borg_trip_policy", 1),
    i(c"borg_trip_depth_margin", 0),
    i(c"borg_trip_pack_slack", -1),
    i(c"borg_trip_unknown_stacks", 2),
    i(c"borg_trip_return_gold", 0),
    i(c"borg_town_w_attack", 100),
    i(c"borg_town_w_magic", 100),
    i(c"borg_town_w_support", 50),
    i(c"borg_town_w_restore", 100),
    i(c"borg_town_attack_turns", 100),
    i(c"borg_town_support_turns", 1000),
    i(c"borg_town_w_ranger_missiles", 250),
    i(c"borg_town_ranger_missile_turns", 50),
    i(c"borg_sum_excluded_from_black_market", 500),
    i(c"borg_black_market_max_percentage", 60),
    i(c"borg_town_max_non_missile_copies", 35),
    #[cfg(feature = "vanilla-angband")]
    vanilla_settings::MUNCHKIN_START,
    #[cfg(feature = "vanilla-angband")]
    vanilla_settings::MUNCHKIN_LEVEL,
    #[cfg(feature = "vanilla-angband")]
    vanilla_settings::MUNCHKIN_DEPTH,
    #[cfg(feature = "vanilla-angband")]
    vanilla_settings::LUNAL_MODE,
    #[cfg(feature = "vanilla-angband")]
    vanilla_settings::SELF_LUNAL,
];

/// Settings exposed by the active C reference, with their Rust storage indices.
#[cfg(test)]
pub(crate) fn target_settings() -> impl Iterator<Item = (usize, &'static BorgSetting)> {
    let patched_only = BORG_RESTORE_IGNORE_SETTINGS as usize + 1..BORG_MAX_SETTINGS as usize;
    BORG_SETTINGS.iter().enumerate().filter(move |(index, _)| {
        !cfg!(feature = "vanilla-angband") || !patched_only.contains(index)
    })
}

/// What a retired setting may still say in an old borg.txt (borg-rs#60).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RetiredInert {
    /// Only this value is inert: it is what the removed mode read as "off".
    Value(i32),
    /// Any value is inert: a parameter of a removed mode, read by nothing.
    Any,
}

/// One retired setting: the name, its kind (as in [`BorgSetting`]), the
/// value that is still accepted, and what to do instead.
pub struct RetiredSetting {
    pub name: &'static CStr,
    pub kind: u8,
    pub inert: RetiredInert,
    pub advice: &'static str,
}

const fn retired(
    name: &'static CStr,
    kind: u8,
    inert: RetiredInert,
    advice: &'static str,
) -> RetiredSetting {
    RetiredSetting { name, kind, inert, advice }
}

/// The settings of the removed munchkin and lunal modes (borg-rs#60). There
/// is one play mode, and how deep a trip goes and when it returns is the
/// trip policy's (`borg_trip_*`, docs/TRIP-POLICY.md).
///
/// The migration rule: a borg.txt line naming one of these is **accepted
/// with a warning** when it says what the removed mode read as off (or names
/// a parameter only the mode read), and **rejected** - start-up fails, the
/// warning names the setting - when it would have turned a removed mode on.
/// Silently accepting it would let an old config believe the mode still
/// runs. The C oracle keeps these settings (it is the record of the old
/// algorithm); `harness/diff` accepts them on the C side only at these
/// inert values.
pub const RETIRED_SETTINGS: &[RetiredSetting] = &[
    retired(c"borg_munchkin_start", b'b', RetiredInert::Value(0),
        "the munchkin start was removed; delete the line"),
    retired(c"borg_munchkin_level", b'i', RetiredInert::Any,
        "a parameter of the removed munchkin start; delete the line"),
    retired(c"borg_munchkin_depth", b'i', RetiredInert::Any,
        "a parameter of the removed munchkin start; to bound depth use borg_no_deeper"),
    retired(c"borg_lunal_mode", b'b', RetiredInert::Value(0),
        "the lunal mode was removed; delete the line"),
    retired(c"borg_self_lunal", b'b', RetiredInert::Value(0),
        "the self-lunal mode was removed; delete the line"),
    retired(c"borg_munchkin_by_class", b'b', RetiredInert::Value(0),
        "the class-based munchkin start was removed; delete the line"),
    retired(c"borg_munchkin_class_depth", b'i', RetiredInert::Any,
        "a parameter of the removed class-based munchkin start; delete the line"),
    retired(c"borg_buy_strategy_munchkin", b'i', RetiredInert::Value(-1),
        "there is no munchkin mode to select a buying strategy for; use borg_buy_strategy_default"),
    retired(c"borg_buy_strategy_current_munchkin_classes", b'i', RetiredInert::Value(0),
        "there is no munchkin mode; move the class bits to borg_buy_strategy_current_classes"),
    retired(c"borg_buy_strategy_reserve410_munchkin_classes", b'i', RetiredInert::Value(0),
        "there is no munchkin mode; move the class bits to borg_buy_strategy_reserve410_classes"),
];

/// The verdict on a retired setting's line: `Ok` with the warning to give,
/// or `Err` with the rejection.
pub fn retired_verdict(index: usize, value: i32) -> Result<String, String> {
    let r = &RETIRED_SETTINGS[index];
    let name = r.name.to_str().expect("ASCII setting name");
    let inert = match r.inert {
        RetiredInert::Value(v) => v == value,
        RetiredInert::Any => true,
    };
    if inert {
        Ok(format!("** borg.txt: {name} is retired and ignored (borg-rs#60): {}", r.advice))
    } else {
        Err(format!(
            "**STARTUP FAILURE** borg.txt: {name} = {value} would enable a removed mode (borg-rs#60): {}",
            r.advice
        ))
    }
}

/// `prefix_i(s, t)` (z-util.c): does `s` start with `t`, ignoring case?
/// `s` is a C string without its NUL (past its end C reads the NUL, which
/// matches no byte of `t`).
fn prefix_i(s: &[u8], t: &[u8]) -> bool {
    t.iter()
        .enumerate()
        .all(|(k, &c)| c_toupper(c) == c_toupper(s.get(k).copied().unwrap_or(0)))
}

/// `atoi(s)` (glibc: `(int) strtol(s, NULL, 10)`).
fn atoi(s: &[u8]) -> i32 {
    crate::borg_formulas::c_strtol(s).0 as i32
}

/// Read a line from the config file and parse the setting value, if there
/// is one (`borg_proc_setting`). `line` is the C string without its NUL.
/// Returns whether the line names the setting.
///
/// For an int setting, a byte after the name that is not ` `, `=`, `-` or
/// a digit ends the parse and keeps the default, and a `-` only negates a
/// number that follows it (milestone6 patches 0057/0058; before them the C
/// loop, and this one, spun forever there; c-bugs.md section 38).
fn borg_proc_setting(
    cfg: &mut [i32],
    setting: usize,
    setting_string: &[u8],
    kind: u8,
    line: &[u8],
) -> bool {
    let at = |p: usize| line.get(p).copied().unwrap_or(0);
    let mut negative = false;
    let mut p = 0;

    // skip leading space
    while at(p) == b' ' {
        p += 1;
    }
    if !prefix_i(&line[p..], setting_string) {
        return false;
    }

    p += setting_string.len();

    // accept either
    // value true or
    // value=true or
    // value=1 or
    // value y
    while at(p) != 0 {
        let ch = at(p);
        if ch == b' ' || ch == b'=' {
            p += 1;
            continue;
        }

        if kind == b'b' {
            cfg[setting] = i32::from(matches!(ch, b'T' | b't' | b'1' | b'Y' | b'y'));
            break;
        }
        if kind == b'i' {
            if ch == b'-' {
                negative = true;
                p += 1;
                continue;
            }
            if c_isdigit(ch) {
                cfg[setting] = atoi(&line[p..]);
                if negative {
                    // C `*= -1` (int overflow on INT_MIN; wraps)
                    cfg[setting] = cfg[setting].wrapping_mul(-1);
                }
                break;
            }
        }

        // anything else is not a value: keep the default
        break;
    }

    true
}

/// Release resources allocated by `borg_init_txt_file()`
/// (`borg_free_txt_file`).
fn borg_free_txt_file(st: &mut BorgState) {
    crate::borg_trait::borg_trait_free(st);
    crate::borg_formulas::borg_free_formulas(st);

    st.core.cfg = Vec::new();
}

/// What the borg.txt parser reads from and writes to: the open file, the
/// formula loader and the outputs. The game uses [`ConfigLines`]; the unit
/// tests use a fake.
pub(crate) trait TxtEnv {
    fn st(&mut self) -> &mut BorgState;
    /// `file_getl(fp, buf, sizeof(buf) - 1)` with a `TXT_BUF` buffer.
    fn getl(&mut self, buf: &mut [u8; TXT_BUF]) -> bool;
    /// `borg_load_formulas(fp)`
    fn load_formulas(&mut self);
    /// `borg_warning(what)`
    fn warning(&mut self, what: &str);
    /// `Term_fresh()`
    fn term_fresh(&mut self);
}

/// The PBorg configuration after decoding YAML and before legacy validation.
struct ConfigLines<'a> {
    st: &'a mut BorgState,
    lines: std::str::Lines<'a>,
}

impl ConfigLines<'_> {
    fn next_line(lines: &mut std::str::Lines<'_>, buf: &mut [u8], len: usize) -> bool {
        let Some(line) = lines.next() else { return false };
        let bytes = line.as_bytes();
        let count = bytes.len().min(len - 1);
        buf[..count].copy_from_slice(&bytes[..count]);
        buf[count] = 0;
        true
    }
}

impl TxtEnv for ConfigLines<'_> {
    fn st(&mut self) -> &mut BorgState {
        self.st
    }
    fn getl(&mut self, buf: &mut [u8; TXT_BUF]) -> bool {
        Self::next_line(&mut self.lines, buf, TXT_BUF - 1)
    }
    fn load_formulas(&mut self) {
        crate::borg_formulas::borg_load_formulas_from(self.st, |buf, len| {
            Self::next_line(&mut self.lines, buf, len)
        });
    }
    fn warning(&mut self, what: &str) {
        borg_warning(self.st, what);
    }
    fn term_fresh(&mut self) {
        engine::term_fresh();
    }
}

/// The default borg.txt that `borg_init_txt_file()` writes when there is
/// none (each piece is one `file_putf()`).
#[cfg(test)]
pub(crate) fn default_txt_file() -> Vec<Vec<u8>> {
    let mut out: Vec<Vec<u8>> = vec![
        b"# BORG.txt default settings \n".to_vec(),
        b"# A more descriptive version of this file is delivered. \n".to_vec(),
        b"# Check your original install for borg.txt and \n".to_vec(),
        b"# replace this one with the delivered version. \n\n".to_vec(),
    ];
    for (_, s) in target_settings() {
        let name = s.name.to_str().expect("ASCII setting name");
        if s.kind == b'b' {
            let v = if s.default_value != 0 {
                "TRUE"
            } else {
                "FALSE"
            };
            out.push(format!("{name} = {v}\n").into_bytes());
        }
        if s.kind == b'i' {
            out.push(format!("{name} = {}\n", s.default_value).into_bytes());
        }
    }
    out
}

/// The parse loop of `borg_init_txt_file()`: start `borg_cfg` with the
/// defaults and read the settings. Returns `(formulas_found,
/// old_formulas_found)`.
pub(crate) fn read_txt_settings<E: TxtEnv>(env: &mut E) -> (bool, bool) {
    let mut formulas_found = false;
    let mut old_formulas_found = false;
    let n = BORG_SETTINGS.len();

    // allocate the config data and start it with the default values
    env.st().core.cfg = BORG_SETTINGS.iter().map(|s| s.default_value).collect();
    env.st().core.cfg_class.clear();
    env.st().core.cfg_common.clear();

    let mut buf = [0u8; TXT_BUF];

    // Parse the file
    while env.getl(&mut buf) {
        // Skip comments and blank lines
        if buf[0] == 0 || buf[0] == b'#' {
            continue;
        }

        // Chop the buffer
        buf[TXT_BUF - 1] = 0;
        let len = buf.iter().position(|&c| c == 0).expect("NUL-terminated");
        let line = &buf[..len];

        // borg-reborn-rs (#520): a class line, `borg_<name>@<class> = <value>`,
        // is kept apart and applied for that class only (`apply_class_settings`).
        if let Some(class_line) = class_setting_line(line) {
            match class_line {
                Ok(entry) => env.st().core.cfg_class.push(entry),
                Err(what) => env.warning(&what),
            }
            continue;
        }

        let mut i = 0;
        while i < n {
            let s = &BORG_SETTINGS[i];
            if borg_proc_setting(&mut env.st().core.cfg, i, s.name.to_bytes(), s.kind, line) {
                break;
            }
            i += 1;
        }
        if i != n {
            continue;
        }

        // a retired setting (borg-rs#60): parse its value with its old
        // kind, judge it once the file is read
        let retired = RETIRED_SETTINGS.iter().enumerate().find_map(|(r, rs)| {
            let mut value = [match rs.inert {
                RetiredInert::Value(v) => v,
                RetiredInert::Any => 0,
            }];
            borg_proc_setting(&mut value, 0, rs.name.to_bytes(), rs.kind, line)
                .then_some((r, value[0]))
        });
        if let Some(seen) = retired {
            env.st().init.retired_seen.push(seen);
            continue;
        }

        // other settings
        if prefix_i(line, b"REQ") {
            old_formulas_found = true;
            continue;
        }
        if prefix_i(line, b"FORMULA") {
            old_formulas_found = true;
            continue;
        }
        if prefix_i(line, b"CND") {
            old_formulas_found = true;
            continue;
        }
        if prefix_i(line, b"POWER") {
            old_formulas_found = true;
            continue;
        }

        if prefix_i(line, b"[BEGIN FORMULA SECTION]") {
            formulas_found = true;
            env.load_formulas();
        }
    }

    (formulas_found, old_formulas_found)
}

/// The end of `borg_init_txt_file()`, after the file is closed: the
/// dynamic calculation warnings and the range checks. Returns whether a
/// warning was given.
pub(crate) fn finish_txt_settings<E: TxtEnv>(
    env: &mut E,
    formulas_found: bool,
    old_formulas_found: bool,
) -> bool {
    let mut warning = false;
    let dyn_calcs = BORG_USES_DYNAMIC_CALCS as usize;

    if env.st().core.cfg[dyn_calcs] != 0 {
        warning = true;
        if old_formulas_found {
            env.warning(
                "** Borg's dynamic calculations enabled but old formulas found in borg.txt.",
            );
            env.warning("** formulas disabled ** ");
            env.st().core.cfg[dyn_calcs] = 0;
        } else if !formulas_found {
            env.warning(
                "** Borg's dynamic calculations enabled but no formulas found in borg.txt.",
            );
            env.warning("** formulas disabled ** ");
            env.st().core.cfg[dyn_calcs] = 0;
        } else {
            env.warning(
                "Borg's dynamic calculations enabled.  You may see some performance loss (~20 percent).",
            );
        }

        // Flush it
        env.term_fresh();
    }

    // the retired settings (borg-rs#60): warn about the inert ones, refuse
    // to start with one that would enable a removed mode
    let seen = std::mem::take(&mut env.st().init.retired_seen);
    for &(r, value) in &seen {
        match retired_verdict(r, value) {
            Ok(note) => {
                env.warning(&note);
                warning = true;
            }
            Err(error) => {
                env.warning(&error);
                env.st().init.init_failure = true;
                warning = true;
            }
        }
    }
    env.st().init.retired_seen = seen;

    #[cfg(feature = "vanilla-angband")]
    {
        use crate::borg_headers::borg_h::{BORG_VANILLA_LUNAL_MODE, BORG_VANILLA_MUNCHKIN_START};
        let cfg = &env.st().core.cfg;
        if cfg[BORG_VANILLA_MUNCHKIN_START] != 0
            || cfg[BORG_VANILLA_LUNAL_MODE] != 0
            || cfg[BORG_VANILLA_LUNAL_MODE + 1] != 0
        {
            env.warning("Vanilla parity supports stock play with munchkin and lunal modes off.");
            env.st().init.init_failure = true;
            warning = true;
        }
    }

    // The range checks and the configuration errors (`check_settings`).
    for error in check_settings(&mut env.st().core.cfg) {
        env.warning(error);
        env.st().init.init_failure = true;
    }

    // borg-reborn-rs (#520, review of #598): a class line goes through the
    // same checks, on top of the common values. One the checks would change
    // or reject is refused and the Borg does not start, as with an invalid
    // common line (or a `borg_param_*` class value out of range).
    if check_class_settings(env) {
        warning = true;
    }

    // Success
    warning
}

/// The range checks of `borg_init_txt_file()` (clamps that put a value in
/// range) and the configuration errors (`borg_buy_strategy` and `borg_trip`'s
/// `config_error`, `borg_town_plan` 0 or 1), on `cfg`. Returns the errors,
/// in the order they are reported.
pub(crate) fn check_settings(cfg: &mut [i32]) -> Vec<&'static str> {
    // (the munchkin level/depth range checks went with the mode, borg-rs#60)

    let enchant = BORG_ENCHANT_LIMIT as usize;
    cfg[enchant] = cfg[enchant].clamp(8, 15);

    let race = BORG_RESPAWN_RACE as usize;
    if cfg[race] >= MAX_RACES || cfg[race] < -1 {
        cfg[race] = 0;
    }

    let class = BORG_RESPAWN_CLASS as usize;
    if cfg[class] >= MAX_CLASSES || cfg[class] < -1 {
        cfg[class] = 0;
    }

    // make sure it continues to run if reset
    if cfg[BORG_RESPAWN_WINNERS as usize] != 0 {
        cfg[BORG_STOP_KING as usize] = 0;
    }

    let mut errors = Vec::new();
    // Post-M10 family settings are Rust-only behaviour. The C parser carries
    // the same fields so the default `current` control keeps identical input.
    if let Some(error) = crate::borg_buy_strategy::config_error(cfg) {
        errors.push(error);
    }
    if !matches!(cfg[crate::borg_headers::borg_h::BORG_TOWN_PLAN as usize], 0 | 1) {
        errors.push("borg_town_plan must be 0 (control) or 1 (live planner)");
    }
    if let Some(error) = crate::borg_trip::config_error(cfg) {
        errors.push(error);
    }
    errors
}

/// borg-reborn-rs (#520, review of #598): check every class line on top of
/// the common values (already checked). A line whose value the checks would
/// change (a clamp) or reject is refused with a warning, and the Borg does
/// not start (`init_failure`). Then each class's accepted lines are checked
/// together (two lines can conflict, as the buying strategies' class masks);
/// if they fail, that class's lines are all dropped, so it falls back to the
/// common values. Returns whether a warning was given.
///
/// A class value is judged on its own (re-review of #598): the common values
/// with the class line's settings put back to their compiled defaults are the
/// base, so an error the common values have elsewhere is not blamed on the
/// line, and an error of the same setting's common value does not hide the
/// line's own (`judged`).
fn check_class_settings<E: TxtEnv>(env: &mut E) -> bool {
    let lines = std::mem::take(&mut env.st().core.cfg_class);
    let common = env.st().core.cfg.clone();
    let mut kept = Vec::with_capacity(lines.len());
    let mut warning = false;
    for &(i, c, v) in &lines {
        let (changed, errors) = judged(&common, &[(i, v)]);
        if errors.is_empty() && !changed {
            kept.push((i, c, v));
            continue;
        }
        let name = BORG_SETTINGS[i].name.to_string_lossy();
        let class = crate::params::CLASSES[c];
        let why = errors.first().copied().unwrap_or("out of range");
        env.warning(&format!("borg.txt: {name}@{class} = {v}: refused ({why})"));
        env.st().init.init_failure = true;
        warning = true;
    }
    let mut dropped = Vec::new();
    for c in 0..crate::params::CLASSES.len() {
        let mine: Vec<(usize, i32)> = kept.iter().filter(|&&(_, k, _)| k == c).map(|&(i, _, v)| (i, v)).collect();
        if mine.is_empty() {
            continue;
        }
        let (_, errors) = judged(&common, &mine);
        let class = crate::params::CLASSES[c];
        for error in &errors {
            env.warning(&format!("borg.txt: the {class} class lines together: {error}; all refused"));
            env.st().init.init_failure = true;
            warning = true;
        }
        if !errors.is_empty() {
            dropped.push(c);
        }
    }
    kept.retain(|&(_, c, _)| !dropped.contains(&c));
    env.st().core.cfg_class = kept;
    warning
}

/// `check_settings` on `common` with the class `values` in place, judged
/// against the base of `check_class_settings`: the same common values with
/// those settings at their compiled defaults. Returns whether the checks
/// changed a value (a clamp) and the errors the base does not have.
fn judged(common: &[i32], values: &[(usize, i32)]) -> (bool, Vec<&'static str>) {
    let mut base = common.to_vec();
    for &(i, _) in values {
        base[i] = BORG_SETTINGS[i].default_value;
    }
    let base_errors = check_settings(&mut base.clone());
    let mut cfg = base;
    for &(i, v) in values {
        cfg[i] = v;
    }
    let before = cfg.clone();
    let mut errors = check_settings(&mut cfg);
    errors.retain(|e| !base_errors.contains(e));
    (cfg != before, errors)
}

/// Initialize PBorg from pborg.yaml. Returns whether a warning was given.
pub fn borg_init_txt_file(st: &mut BorgState) -> bool {
    borg_free_txt_file(st);
    crate::borg_trait::borg_trait_init(st);

    // a couple of spot checks on settings definitions
    if BORG_SETTINGS[BORG_STOP_DLEVEL as usize].name != c"borg_stop_dlevel"
        || BORG_SETTINGS[BORG_RESPAWN_RACE as usize].name != c"borg_respawn_race"
    {
        engine::msg(st, b"borg settings structures not correct.  aborting. ");
        st.init.init_failure = true;
    }

    let text = crate::config_file::borg_txt_contents()
        .unwrap_or_else(|error| crate::config_file::config_file_error(error));
    let mut file = ConfigLines { st, lines: text.lines() };
    let (formulas_found, old_formulas_found) = read_txt_settings(&mut file);
    let warning = finish_txt_settings(&mut file, formulas_found, old_formulas_found);
    // borg-reborn-rs (#520): the common values of the settings with class
    // lines, then the current character's class lines (a reload with `$`
    // keeps the class; birth and reincarnation apply them again).
    record_class_commons(&mut st.core);
    apply_class_settings(&mut st.core, engine::class_cidx() as i32);
    warning
}

/// borg-reborn-rs (#520): a borg.txt line `borg_<name>@<class> = <value>`:
/// `None` when the line is no class line of a `borg_*` setting (a
/// `borg_param_*` class line is params.rs's), else the (setting, class
/// `cidx`, value) or why it is refused: an unknown class or setting, a
/// retired setting or a `borg_respawn_*` one (they have no class value), or a
/// value that is not exactly an integer (int settings) or one of
/// TRUE/FALSE/YES/NO/T/F/Y/N/1/0 (bool settings), optionally followed by a
/// `#` comment (review of #598: a class line is strict, so a typo is
/// refused, not read as 5 or FALSE). Names and classes are matched without
/// regard to case, as `borg_proc_setting` matches names.
pub(crate) fn class_setting_line(line: &[u8]) -> Option<Result<(usize, usize, i32), String>> {
    let text = String::from_utf8_lossy(line);
    let text = text.trim_start();
    let key_end = text.find(|c: char| c == ' ' || c == '=').unwrap_or(text.len());
    // #696: `name__class` is `name@class` in the characters a zoo profile can
    // write; only a known class makes it a class line.
    let key = &text[..key_end];
    let (name, class) = key.split_once('@').or_else(|| {
        key.rsplit_once("__")
            .filter(|(_, class)| crate::params::CLASSES.iter().any(|k| k.eq_ignore_ascii_case(class)))
    })?;
    let lower = name.to_ascii_lowercase();
    // `borg_param_*` class lines are params.rs's (#520's first half).
    if !lower.starts_with("borg_") || lower.starts_with("borg_param_") {
        return None;
    }
    let refuse = |why: String| Some(Err(format!("borg.txt: {name}@{class}: {why}")));
    let Some(c) = crate::params::CLASSES.iter().position(|k| k.eq_ignore_ascii_case(class)) else {
        return refuse(format!("unknown class {class}"));
    };
    if let Some(r) = RETIRED_SETTINGS.iter().find(|r| r.name.to_bytes().eq_ignore_ascii_case(name.as_bytes())) {
        return refuse(format!("a retired setting has no class value ({})", r.advice));
    }
    if lower.starts_with("borg_respawn_") {
        return refuse("a respawn setting picks the next character and has no class value".into());
    }
    let Some(i) = BORG_SETTINGS.iter().position(|s| s.name.to_bytes().eq_ignore_ascii_case(name.as_bytes())) else {
        return refuse(format!("unknown setting {name}"));
    };
    let rest = text[key_end..].split('#').next().unwrap_or("");
    let value = rest.trim_start_matches(|c: char| c == ' ' || c == '=').trim_end();
    let parsed = if BORG_SETTINGS[i].kind == b'b' {
        match value.to_ascii_uppercase().as_str() {
            "TRUE" | "YES" | "T" | "Y" | "1" => Some(1),
            "FALSE" | "NO" | "F" | "N" | "0" => Some(0),
            _ => None,
        }
    } else {
        value.parse::<i32>().ok().filter(|_| !value.starts_with('+'))
    };
    match parsed {
        Some(v) => Some(Ok((i, c, v))),
        None if value.is_empty() => refuse("no value".into()),
        None => refuse(format!("not a value of this setting: {value:?}")),
    }
}

/// borg-reborn-rs (#520): remember the common value of every setting that
/// has a class line (after the range checks of `finish_txt_settings`).
pub(crate) fn record_class_commons(core: &mut crate::borg::CoreState) {
    core.cfg_common.clear();
    for &(i, _, _) in &core.cfg_class {
        if !core.cfg_common.iter().any(|&(j, _)| j == i) && i < core.cfg.len() {
            core.cfg_common.push((i, core.cfg[i]));
        }
    }
}

/// borg-reborn-rs (#520): give every setting that has class lines the value
/// of `class` (`cidx`; -1 or none: the common value). The last line for a
/// class wins, as in the file. Settings without class lines are untouched,
/// so runtime values (the money-scum amount) survive a reincarnation.
pub(crate) fn apply_class_settings(core: &mut crate::borg::CoreState, class: i32) {
    for &(i, common) in &core.cfg_common {
        core.cfg[i] = common;
    }
    for &(i, c, v) in &core.cfg_class {
        if usize::try_from(class).is_ok_and(|k| k == c) && i < core.cfg.len() {
            core.cfg[i] = v;
        }
    }
}

/// Restore the player's ignore settings saved by `borg_reinit_options()`
/// (if `borg_restore_ignore_settings` is on) and drop the saved copy
/// (`borg_reset_ignore`).
pub fn borg_reset_ignore(st: &mut BorgState) {
    let e_max = usize::from(engine::z_info().e_max);

    if st.cfg(BORG_RESTORE_IGNORE_SETTINGS) != 0 {
        let save = &st.borg.init_save;
        if !save.kinfo_ignore.is_empty() {
            // Reset ignore bits
            for (k, &v) in save.kinfo_ignore.iter().enumerate() {
                engine::set_kind_ignore(k, v);
            }
        }

        // Clear the ignore bytes
        engine::set_ignore_level(&save.ignore_level);

        // Clear ego ignore
        if !save.ego_ignore_types.is_empty() {
            for (e, types) in save.ego_ignore_types.iter().enumerate() {
                engine::set_ego_ignore_types(e, types);
            }
        }
    }

    // C frees `ego_ignore_types[i]` for every ego, reading through the
    // array pointer even when it is NULL
    assert!(
        !st.borg.init_save.ego_ignore_types.is_empty() || e_max == 0,
        "borg_reset_ignore() without saved ignore settings (C reads through NULL)"
    );
    st.borg.init_save.ego_ignore_types = Vec::new();
    st.borg.init_save.kinfo_ignore = Vec::new();
}

/// Save the player's ignore settings and reset them (`borg_init_ignore`).
fn borg_init_ignore(st: &mut BorgState) {
    let save = &mut st.borg.init_save;

    // (C allocates new arrays here; a previous copy is leaked)
    // Reset ignore bits
    save.kinfo_ignore = (0..engine::k_max()).map(|k| engine::kind(k).ignore).collect();

    // Clear the ignore bytes
    save.ignore_level = engine::ignore_level();

    // Clear ego ignore
    let e_max = usize::from(engine::z_info().e_max);
    save.ego_ignore_types = (0..e_max).map(engine::ego_ignore_types).collect();

    // clear the saved flags
    engine::ignore_birth_init();
}

/// Reset the required options when returning from user control
/// (`borg_reinit_options`).
pub fn borg_reinit_options(st: &mut BorgState) {
    // Save current key mode
    st.borg.init_save.key_mode = if engine::player_opt(OPT_rogue_like_commands) {
        KEYMAP_MODE_ROGUE as i32
    } else {
        KEYMAP_MODE_ORIG as i32
    };

    borg_init_ignore(st);

    // The Borg uses the original keypress codes
    engine::option_set(c"rogue_like_commands", false);

    // No auto_more
    engine::option_set(c"auto_more", false);

    // We pick up items when we step on them
    engine::option_set(c"pickup_always", true);

    // We do not want verbose messages
    engine::option_set(c"pickup_detail", false);

    // We specify targets by hand
    engine::option_set(c"use_old_target", false);

    // We must pick items up without verification
    engine::option_set(c"pickup_inven", true);

    // Pile symbol '&' confuse the borg
    engine::option_set(c"show_piles", false);

    // We need space
    engine::option_set(c"show_labels", false);

    // flavors are confusing
    engine::option_set(c"show_flavors", false);

    // The "easy" options confuse the Borg
    engine::option_set(c"easy_open", false);
    engine::option_set(c"easy_alter", false);

    // Efficiency
    engine::set_player_hitpoint_warn(0);
}

/// Restore the user's settings (`borg_reset_settings`).
pub fn borg_reset_settings(st: &mut BorgState) {
    // Restore user key mode
    if st.borg.init_save.key_mode == KEYMAP_MODE_ROGUE as i32 {
        engine::option_set(c"rogue_like_commands", true);
    } else if st.borg.init_save.key_mode == KEYMAP_MODE_ORIG as i32 {
        engine::option_set(c"rogue_like_commands", false);
    }

    borg_reset_ignore(st);
    crate::borg_update::borg_free_detection(st);
}

/// Tell the borg that the game was closed (`borg_leave_game`, the
/// `EVENT_LEAVE_GAME` handler).
extern "C" fn borg_leave_game(
    ev_type: game_event_type,
    ev_data: *mut game_event_data,
    user: *mut core::ffi::c_void,
) {
    // (a C assert; the C build has NDEBUG)
    debug_assert!(ev_type == EVENT_LEAVE_GAME && ev_data.is_null() && user.is_null());
    crate::engine::enter(|st| st.init.game_closed = true);
}

/// Prepare some stuff based on the player race and class
/// (`borg_prepare_race_class_info`).
pub fn borg_prepare_race_class_info(st: &mut BorgState) {
    // borg-reborn-rs (#520): the class whose parameter values apply.
    crate::params::set_class(engine::class_cidx() as i32);
    // borg-reborn-rs (#1061): and the race whose values apply.
    crate::params::set_race(engine::race_ridx() as i32);
    // ... and the class lines of the `borg_*` settings.
    apply_class_settings(&mut st.core, engine::class_cidx() as i32);
    crate::params::write_settings_receipt();

    st.think.phase_observation = crate::borg_town_dump::PhaseObservation::default();

    // Initialize the various spell arrays by book
    crate::borg_magic::borg_prepare_book_info(st);

    // Notice if the game is closed so a reinitialization can be done if the
    // game is restarted without exiting.
    // this needs to be done here because the game clears all events when
    // the dungeon is recreated
    st.init.game_closed = false;
    engine::event_add_handler(EVENT_LEAVE_GAME, borg_leave_game);
}

/// Initialize the Borg (`borg_init`).
pub fn borg_init(st: &mut BorgState) {
    // borg-reborn-rs (#219): validate once before RNG or decisions.
    // borg-reborn-rs (#704, #1339): a world nothing loaded stops the game.
    crate::config_file::check_world();
    crate::params::initialize();
    // borg-reborn-rs (#518): a scary list is read and checked before play.
    let _ = crate::scary_list::selected();
    // Verify system
    // Redraw everything
    engine::do_cmd_redraw(st);

    // Message
    borg_note(st, "Initializing the Borg... (memory)");
    st.init.init_failure = false;

    // Flush it
    engine::term_fresh();

    // Mega-Hack -- verify memory (C allocates and frees 400k zero bytes)

    // Prapare a local random number seed (randint1)
    if st.core.rand_local == 0 {
        st.core.rand_local = (engine::randint0(0x1000_0000) + 1) as u32;
    }

    // C: `borg.player = player;` (an MSVC work-around). The Rust `Borg`
    // has no such field: the player is read through `engine`.

    // old depth starts at deepest level
    st.borg.status.old_depth = 128;

    // Initialize borg.ini options

    // Message
    borg_note(st, "Initializing PBorg... (pborg.yaml)");
    let warning_given = borg_init_txt_file(st);

    // Initialize game options

    // Message
    borg_note(st, "Initializing the Borg... (options)");

    // Flush it
    engine::term_fresh();

    // Make sure it rolls up a new guy at death
    if engine::screensaver() || st.cfg(BORG_CHEAT_DEATH) != 0 {
        // We need the borg to keep playing after he dies
        engine::option_set(c"cheat_live", true);
    }

    // Redraw map
    engine::player_redraw_add(PR_MAP);

    // Various

    // Message
    borg_note(st, "Initializing the Borg... (various)");

    // Flush it
    engine::term_fresh();

    // Cheat / Panic

    // more cheating
    st.borg.status.cheat_death = false;

    // set the continuous play mode if the game cheat death is on
    if engine::player_opt(OPT_cheat_live) {
        st.borg.status.cheat_death = true;
    }

    // Initialize

    crate::borg_messages::borg_init_messages(st);

    // Initialize
    crate::borg_io::borg_init_io(st);
    crate::borg_item_val::borg_init_item_val(st);
    crate::borg_item_activation::borg_init_item_activation(st);

    // Grids
    crate::borg_cave::borg_init_cave(st);
    crate::borg_flow::borg_init_flow(st);

    crate::borg_item_wear::borg_init_item_wear(st);
    crate::borg_flow_take::borg_init_flow_take(st);
    crate::borg_flow_kill::borg_init_flow_kill(st);

    crate::borg_item::borg_init_item(st);
    crate::borg_store::borg_init_store(st);
    // Object/Monster tracking
    crate::borg_update::borg_init_update(st);

    // React to race and class

    // Notice the new race and class
    borg_prepare_race_class_info(st);

    // All done

    // Done initialization
    borg_note(st, "Initializing the Borg... done.");

    // Reset the clock
    st.borg.time.now = 10;

    // note: I would check if player_id2class returns null but it
    // never does, even on a bad class
    const CLASSES: [&[u8]; 9] = [
        b"Warrior",
        b"Mage",
        b"Druid",
        b"Priest",
        b"Necromancer",
        b"Paladin",
        b"Rogue",
        b"Ranger",
        b"Blackguard",
    ];
    // (CLASS_WARRIOR .. CLASS_BLACKGUARD are 0 .. 8; `||` stops at the
    // first mismatch)
    if CLASSES
        .iter()
        .enumerate()
        .any(|(c, &name)| engine::class_name_by_id(c as u32) != name)
    {
        borg_note(st, "**STARTUP FAILURE** classes do not match");
        st.init.init_failure = true;
    }

    // Don't allow the user to do stupid things unless they ask to
    if st.cfg(BORG_ALLOW_STRANGE_OPTS) == 0 {
        let (tile_width, tile_height) = engine::tile_size();
        if tile_width > 1 || tile_height > 1 {
            borg_note(st, "**STARTUP FAILURE** Scaled tiles not allowed");
            borg_note(st, "** can be bypassed with borg_allow_strange_opts **");
            st.init.init_failure = true;
        }

        if engine::player_opt(OPT_birth_force_descend) && !engine::synthetic_start() {
            birth_option_failure(st, "**STARTUP FAILURE** must allow up stairs");
        }

        if !engine::player_opt(OPT_birth_connect_stairs) {
            birth_option_failure(st, "**STARTUP FAILURE** must connect stairs");
        }

        if engine::player_opt(OPT_birth_no_recall) && !engine::synthetic_start() {
            birth_option_failure(st, "**STARTUP FAILURE** must allow recall");
        }

        if engine::player_opt(OPT_birth_percent_damage) {
            birth_option_failure(st, "**STARTUP FAILURE** strange damage calculation");
        }
    }

    // Official message
    if !st.init.init_failure && !warning_given {
        borg_note(st, "# Ready...");
    }

    // Now it is ready
    st.init.initialized = true;
}

/// The three notes of a birth option start-up failure, and the flag.
fn birth_option_failure(st: &mut BorgState, what: &str) {
    borg_note(st, what);
    borg_note(st, "** birth option failure **");
    borg_note(st, "** can be bypassed with borg_allow_strange_opts **");
    st.init.init_failure = true;
}

/// Clean up resources allocated for the borg (`borg_free`).
pub fn borg_free(st: &mut BorgState) {
    // Undo the allocations in reverse order from what borg_init() does.
    engine::event_remove_handler(EVENT_LEAVE_GAME, borg_leave_game);
    crate::borg_update::borg_free_update(st);
    crate::borg_item::borg_free_item(st);
    crate::borg_store::borg_free_store(st);

    crate::borg_flow_kill::borg_free_flow_kill(st);
    crate::borg_flow_take::borg_free_flow_take(st);
    crate::borg_item_wear::borg_free_item_wear(st);

    crate::borg_flow::borg_free_flow(st);
    crate::borg_cave::borg_free_cave(st);
    crate::borg_io::borg_free_io(st);

    crate::borg_messages::borg_free_messages(st);
    borg_free_txt_file(st);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A borg.txt in memory: `file_getl()` semantics (z-file.c), a stub
    /// formula loader that skips to the `[END` line, recorded outputs.
    struct FakeTxt {
        st: BorgState,
        data: Vec<u8>,
        pos: usize,
        out: Vec<String>,
    }

    impl FakeTxt {
        fn new(data: &[u8]) -> Self {
            FakeTxt { st: BorgState::default(), data: data.to_vec(), pos: 0, out: Vec::new() }
        }

        /// `file_getl(f, buf, len)` (z-file.c), on `data`.
        fn file_getl(&mut self, buf: &mut [u8], len: usize) -> bool {
            let mut seen_cr = false;
            let mut i = 0;
            let max_len = len - 1;
            while i < max_len {
                let Some(&c) = self.data.get(self.pos) else {
                    buf[i] = 0;
                    return i != 0;
                };
                self.pos += 1;
                if c == b'\r' {
                    seen_cr = true;
                    continue;
                }
                if seen_cr && c != b'\n' {
                    self.pos -= 1;
                    buf[i] = 0;
                    return true;
                }
                if c == b'\n' {
                    buf[i] = 0;
                    return true;
                }
                if c == b'\t' {
                    let tabstop = (i + 4) / 4 * 4;
                    if tabstop >= len {
                        break;
                    }
                    while i < tabstop {
                        buf[i] = b' ';
                        i += 1;
                    }
                    continue;
                }
                buf[i] = c;
                i += 1;
            }
            buf[i] = 0;
            true
        }

        /// What the C driver prints for the same file.
        fn run(data: &[u8]) -> Vec<String> {
            let mut env = FakeTxt::new(data);
            let (found, old) = read_txt_settings(&mut env);
            let w = finish_txt_settings(&mut env, found, old);
            let mut out = env.out;
            out.push(format!("RET {}", i32::from(w)));
            for (i, v) in env.st.core.cfg.iter().enumerate() {
                out.push(format!("CFG {i} {v}"));
            }
            out
        }
    }

    impl TxtEnv for FakeTxt {
        fn st(&mut self) -> &mut BorgState {
            &mut self.st
        }
        fn getl(&mut self, buf: &mut [u8; TXT_BUF]) -> bool {
            self.file_getl(buf, TXT_BUF - 1)
        }
        fn load_formulas(&mut self) {
            self.out.push("FORMULAS".into());
            let mut b = [0u8; 1024];
            while self.file_getl(&mut b, 1023) {
                if b.starts_with(b"[END") {
                    break;
                }
            }
        }
        fn warning(&mut self, what: &str) {
            self.out.push(format!("WARN {what}"));
        }
        fn term_fresh(&mut self) {
            self.out.push("FRESH".into());
        }
    }

    fn cfg_of(data: &[u8]) -> (Vec<i32>, Vec<String>) {
        let out = FakeTxt::run(data);
        let cfg = out
            .iter()
            .filter_map(|l| l.strip_prefix("CFG "))
            .map(|l| l.split(' ').nth(1).unwrap().parse().unwrap())
            .collect();
        (cfg, out.into_iter().filter(|l| !l.starts_with("CFG ")).collect())
    }

    #[test]
    fn table_matches_enum() {
        use crate::borg_headers::borg_h::*;
        assert_eq!(BORG_SETTINGS[BORG_VERBOSE as usize].name, c"borg_verbose");
        assert_eq!(BORG_SETTINGS[BORG_STOP_DLEVEL as usize].name, c"borg_stop_dlevel");
        assert_eq!(BORG_SETTINGS[BORG_RESPAWN_RACE as usize].name, c"borg_respawn_race");
        assert_eq!(
            BORG_SETTINGS[BORG_RESTORE_IGNORE_SETTINGS as usize].name,
            c"borg_restore_ignore_settings"
        );
        assert_eq!(BORG_SETTINGS[BORG_TOWN_PLAN as usize].name, c"borg_town_plan");
        assert_eq!(BORG_SETTINGS[BORG_TOWN_W_LIGHT as usize].name, c"borg_town_w_light");
        assert_eq!(BORG_SETTINGS[BORG_TOWN_W_TRIP as usize].name, c"borg_town_w_trip");
        assert_eq!(BORG_SETTINGS[BORG_TOWN_SHARE as usize].name, c"borg_town_share");
        assert_eq!(BORG_SETTINGS[BORG_TOWN_FOOD_TRIP as usize].name, c"borg_town_food_trip");
        assert_eq!(BORG_SETTINGS[BORG_TRIP_POLICY as usize].name, c"borg_trip_policy");
        assert_eq!(BORG_SETTINGS[BORG_TRIP_RETURN_GOLD as usize].name, c"borg_trip_return_gold");
        // ours: three settings after the ranger's (borg-rs ends at 71)
        assert_eq!(BORG_MAX_SETTINGS as usize, BORG_TOWN_MAX_NON_MISSILE_COPIES as usize + 1);
        assert_eq!(BORG_TOWN_MAX_NON_MISSILE_COPIES as usize, BORG_TOWN_RANGER_MISSILE_TURNS as usize + 3);
        assert_eq!(BORG_SETTINGS[BORG_TOWN_TARGET_DEPTH as usize].name, c"borg_town_target_depth");
        assert_eq!(BORG_SETTINGS[BORG_TOWN_TRIP_TURNS as usize].name, c"borg_town_trip_turns");
        assert_eq!(BORG_SETTINGS[BORG_TOWN_W_GOLD as usize].name, c"borg_town_w_gold");
        assert_eq!(BORG_SETTINGS[BORG_TOWN_DEPTH_GAIN as usize].name, c"borg_town_depth_gain");
        assert_eq!(BORG_SETTINGS[BORG_TOWN_EXPLORE_TURNS as usize].name, c"borg_town_explore_turns");
        assert_eq!(BORG_SETTINGS[BORG_TOWN_STAIR_TURNS as usize].name, c"borg_town_stair_turns");
        assert_eq!(BORG_SETTINGS[BORG_TOWN_FOOD_TURNS as usize].name, c"borg_town_food_turns");
        assert_eq!(BORG_SETTINGS[BORG_TOWN_LIGHT_TURNS as usize].name, c"borg_town_light_turns");
        assert_eq!(BORG_SETTINGS[BORG_TOWN_RISK as usize].name, c"borg_town_risk");
        assert_eq!(BORG_SETTINGS[BORG_TOWN_HOME_DISCOUNT as usize].name, c"borg_town_home_discount");
        assert_eq!(BORG_SETTINGS[BORG_TOWN_W_SPACE as usize].name, c"borg_town_w_space");
        assert_eq!(BORG_SETTINGS[BORG_TOWN_POWER_SCALE as usize].name, c"borg_town_power_scale");
    }

    /// Expected values from the C parser (borg-init.c with stubs).
    #[test]
    fn parses_like_c() {
        use crate::borg_headers::borg_h::*;
        let (cfg, out) = cfg_of(b"");
        let defaults: Vec<i32> = BORG_SETTINGS.iter().map(|s| s.default_value).collect();
        assert_eq!(cfg, defaults);
        assert_eq!(out, ["RET 0"]);

        let (cfg, _) = cfg_of(
            b"  BORG_VERBOSE=yes\r\nborg_stop_dlevel==-12x\n\
              borg_uses_swaps Nope\nborg_respawn_race 11\nborg_respawn_class -2\n\
              borg_enchant_limit 99999999999\nborg_no_deeper -\nborg_respawn_winners\tTRUE\n\
              # borg_kills_uniques = TRUE\n",
        );
        assert_eq!(cfg[BORG_VERBOSE as usize], 1);
        assert_eq!(cfg[BORG_STOP_DLEVEL as usize], -12);
        assert_eq!(cfg[BORG_USES_SWAPS as usize], 0);
        assert_eq!(cfg[BORG_RESPAWN_RACE as usize], 0);
        assert_eq!(cfg[BORG_RESPAWN_CLASS as usize], 0);
        // (int) 99999999999L = 1215752191
        assert_eq!(cfg[BORG_ENCHANT_LIMIT as usize], 15);
        // a "-" with no number keeps the default (better-borg-c milestone6
        // patch 0058; the original negated the default to -127)
        assert_eq!(cfg[BORG_NO_DEEPER as usize], 127);
        assert_eq!(cfg[BORG_STOP_KING as usize], 0);
        assert_eq!(cfg[BORG_KILLS_UNIQUES as usize], 0);

        // an integer setting followed by a non-number keeps its default and
        // the parser moves on (milestone6 patch 0057; the original looped
        // forever on such a line)
        let (cfg, _) = cfg_of(b"borg_respawn_race = x\nborg_respawn_class = 3\n");
        assert_eq!(cfg[BORG_RESPAWN_RACE as usize], defaults[BORG_RESPAWN_RACE as usize]);
        assert_eq!(cfg[BORG_RESPAWN_CLASS as usize], 3);

        let (cfg, out) = cfg_of(b"borg_uses_dynamic_calcs = TRUE\nCND foo\n");
        assert_eq!(cfg[BORG_USES_DYNAMIC_CALCS as usize], 0);
        assert_eq!(
            out,
            [
                "WARN ** Borg's dynamic calculations enabled but old formulas found in borg.txt.",
                "WARN ** formulas disabled ** ",
                "FRESH",
                "RET 1"
            ]
        );
    }

    /// The retired settings (borg-rs#60): an inert line is accepted with a
    /// warning and changes nothing; a line that would enable a removed mode
    /// fails start-up and names the setting; no line re-enables a mode.
    #[test]
    #[cfg(not(feature = "vanilla-angband"))]
    fn retired_settings_migrate_or_reject() {
        let run = |data: &[u8]| {
            let mut env = FakeTxt::new(data);
            let (found, old) = read_txt_settings(&mut env);
            let warned = finish_txt_settings(&mut env, found, old);
            (env.st.init.init_failure, warned, env.out, env.st.core.cfg)
        };
        let defaults: Vec<i32> = BORG_SETTINGS.iter().map(|s| s.default_value).collect();

        // a config with no retired line: no warning, no failure
        let (failed, warned, out, cfg) = run(b"borg_verbose = FALSE\n");
        assert!(!failed && !warned && out.is_empty());
        assert_eq!(cfg, defaults);

        // the old shipped config's values: all inert, one warning each,
        // and the effective settings are the defaults
        let old = b"borg_lunal_mode = FALSE\nborg_self_lunal = FALSE\n\
            borg_munchkin_start = FALSE\nborg_munchkin_level = 12\nborg_munchkin_depth = 16\n\
            borg_munchkin_by_class = FALSE\nborg_munchkin_class_depth = 6\n\
            borg_buy_strategy_munchkin = -1\nborg_buy_strategy_current_munchkin_classes = 0\n\
            borg_buy_strategy_reserve410_munchkin_classes = 0\n";
        let (failed, warned, out, cfg) = run(old);
        assert!(!failed);
        assert!(warned);
        assert_eq!(out.len(), RETIRED_SETTINGS.len());
        assert!(out
            .iter()
            .all(|l| l.starts_with("WARN ** borg.txt: ") && l.contains("retired and ignored")));
        assert_eq!(cfg, defaults);

        // a parameter of a removed mode is inert whatever it says
        let (failed, _, out, _) = run(b"borg_munchkin_depth = 4\nborg_munchkin_level = 5\n");
        assert!(!failed);
        assert_eq!(out.len(), 2);

        // every switch that enabled a mode is rejected, by name
        for line in [
            &b"borg_munchkin_start = TRUE\n"[..],
            b"borg_lunal_mode 1\n",
            b"borg_self_lunal = yes\n",
            b"borg_munchkin_by_class = TRUE\n",
            b"borg_buy_strategy_munchkin = 1\n",
            b"borg_buy_strategy_munchkin = 0\n",
            b"borg_buy_strategy_current_munchkin_classes = 4\n",
            b"borg_buy_strategy_reserve410_munchkin_classes = 1\n",
        ] {
            let (failed, warned, out, cfg) = run(line);
            let text = String::from_utf8_lossy(line);
            assert!(failed, "{text}");
            assert!(warned, "{text}");
            let name = text.split([' ', '=']).next().unwrap();
            assert_eq!(out.len(), 1, "{text}");
            assert!(out[0].contains("STARTUP FAILURE") && out[0].contains(name), "{text}: {out:?}");
            assert_eq!(cfg, defaults, "{text}");
        }

        // each line is judged: a rejected line is not undone by a later one
        let (failed, _, out, _) = run(b"borg_munchkin_start = TRUE\nborg_munchkin_start = FALSE\n");
        assert!(failed);
        assert_eq!(out.len(), 2);

        // a retired name is not a prefix of a live setting, nor the reverse
        for r in RETIRED_SETTINGS {
            let r = r.name.to_bytes();
            for s in BORG_SETTINGS.iter() {
                let s = s.name.to_bytes();
                assert!(!r.starts_with(s) && !s.starts_with(r));
            }
        }
    }

    #[test]
    #[cfg(feature = "vanilla-angband")]
    fn upstream_modes_are_parsed_and_rejected_when_enabled() {
        for line in [
            &b"borg_munchkin_start = TRUE\n"[..],
            b"borg_lunal_mode = TRUE\n",
            b"borg_self_lunal = TRUE\n",
        ] {
            let mut env = FakeTxt::new(line);
            let (found, old) = read_txt_settings(&mut env);
            assert!(finish_txt_settings(&mut env, found, old));
            assert!(env.st.init.init_failure);
        }
    }

    #[test]
    fn buying_strategy_settings_parse_and_validate() {
        use crate::borg_headers::borg_h::*;
        let (cfg, _) = cfg_of(
            b"borg_buy_strategy_default = 1\n\
              borg_buy_strategy_current_classes = 1\nborg_buy_strategy_reserve410_classes = 2\n\
              borg_buy_identify = 1\n",
        );
        assert_eq!(cfg[BORG_BUY_STRATEGY_DEFAULT as usize], 1);
        assert_eq!(cfg[BORG_BUY_STRATEGY_CURRENT_CLASSES as usize], 1);
        assert_eq!(cfg[BORG_BUY_STRATEGY_RESERVE410_CLASSES as usize], 2);
        assert_eq!(cfg[BORG_BUY_IDENTIFY as usize], 1);

        let mut env = FakeTxt::new(
            b"borg_buy_strategy_current_classes = 1\nborg_buy_strategy_reserve410_classes = 1\n",
        );
        let (found, old) = read_txt_settings(&mut env);
        finish_txt_settings(&mut env, found, old);
        assert!(env.st.init.init_failure);
        assert!(env.out.iter().any(|line| line.contains("masks conflict")));
    }

    #[test]
    fn default_file_writes_the_compiled_settings() {
        let text: Vec<u8> = default_txt_file().concat();
        let text = String::from_utf8(text).unwrap();
        assert!(text.starts_with("# BORG.txt default settings \n"));
        assert!(text.contains("\n\nborg_verbose = FALSE\nborg_worships_damage = FALSE\n"));
        assert!(text.contains("\nborg_respawn_class = -1\n"));
        if cfg!(feature = "vanilla-angband") {
            let expected = UPSTREAM_SETTINGS.iter().map(|(name, kind, value)| {
                let value = match (*kind, *value) {
                    (b'b', 0) => "FALSE".to_string(),
                    (b'b', _) => "TRUE".to_string(),
                    (_, value) => value.to_string(),
                };
                (name.to_string(), value)
            });
            let generated = borg_txt_settings(&text);
            assert_eq!(generated.len(), UPSTREAM_SETTINGS.len());
            assert!(expected.into_iter().all(|setting| generated.contains(&setting)));
            return;
        }
        assert!(text.ends_with(
            "borg_buy_strategy_default = 0\n\
             borg_buy_strategy_current_classes = 0\nborg_buy_strategy_reserve410_classes = 0\n\
             borg_buy_identify = 0\nborg_town_no_stores = FALSE\n\
             borg_town_plan = 1\nborg_town_w_light = 100\nborg_town_w_food = 100\n\
             borg_town_w_bleeding = 100\nborg_town_w_poison = 100\nborg_town_w_escape = 50\n\
             borg_town_w_knowledge = 25\nborg_town_w_power = 50\nborg_town_w_trip = 50\n\
             borg_town_share = 10\nborg_town_light_depth = 15\nborg_town_food_trip = 10\n\
             borg_town_target_depth = 0\nborg_town_trip_turns = 0\nborg_town_w_gold = 0\n\
             borg_town_depth_gain = 1\nborg_town_explore_turns = 1000\nborg_town_stair_turns = 50\nborg_town_food_turns = 3000\nborg_town_light_turns = 5000\nborg_town_risk = 1000\nborg_town_home_discount = 500\nborg_town_w_space = 25\nborg_town_power_scale = 40000\n\
             borg_trip_policy = 1\nborg_trip_depth_margin = 0\nborg_trip_pack_slack = -1\n\
             borg_trip_unknown_stacks = 2\nborg_trip_return_gold = 0\n\
             borg_town_w_attack = 100\nborg_town_w_magic = 100\nborg_town_w_support = 50\n\
             borg_town_w_restore = 100\nborg_town_attack_turns = 100\nborg_town_support_turns = 1000\nborg_town_w_ranger_missiles = 250\nborg_town_ranger_missile_turns = 50\nborg_sum_excluded_from_black_market = 500\nborg_black_market_max_percentage = 60\nborg_town_max_non_missile_copies = 35\n"
        ));
        assert!(!text.contains("munchkin") && !text.contains("lunal"));
    }

    /// The town inventory redesign's parameter vector (borg-rs#36): the
    /// twelve settings parse like any other int setting.
    #[test]
    fn town_settings_parse() {
        use crate::borg_headers::borg_h::*;
        let (cfg, _) = cfg_of(
            b"borg_town_plan = 1\nborg_town_w_light = 90\nborg_town_w_food = 80\n\
              borg_town_w_bleeding = 70\nborg_town_w_poison = 60\nborg_town_w_escape = 55\n\
              borg_town_w_knowledge = 45\nborg_town_w_power = 35\nborg_town_w_trip = 25\n\
              borg_town_share = 4\nborg_town_light_depth = 20\nborg_town_food_trip = 12\n",
        );
        assert_eq!(cfg[BORG_TOWN_PLAN as usize], 1);
        assert_eq!(cfg[BORG_TOWN_W_LIGHT as usize], 90);
        assert_eq!(cfg[BORG_TOWN_W_FOOD as usize], 80);
        assert_eq!(cfg[BORG_TOWN_W_BLEEDING as usize], 70);
        assert_eq!(cfg[BORG_TOWN_W_POISON as usize], 60);
        assert_eq!(cfg[BORG_TOWN_W_ESCAPE as usize], 55);
        assert_eq!(cfg[BORG_TOWN_W_KNOWLEDGE as usize], 45);
        assert_eq!(cfg[BORG_TOWN_W_POWER as usize], 35);
        assert_eq!(cfg[BORG_TOWN_W_TRIP as usize], 25);
        assert_eq!(cfg[BORG_TOWN_SHARE as usize], 4);
        assert_eq!(cfg[BORG_TOWN_LIGHT_DEPTH as usize], 20);
        assert_eq!(cfg[BORG_TOWN_FOOD_TRIP as usize], 12);
    }

    /// Differential check against the C parser: for every file in
    /// `$BORG_TXT_DIFF_DIR` (not `*.out`), write what the C driver prints
    /// to `<file>.rust.out`. Run with `--ignored`.
    #[test]
    #[ignore]
    fn dump_txt_dir() {
        let Ok(dir) = std::env::var("BORG_TXT_DIFF_DIR") else { return };
        for e in std::fs::read_dir(&dir).unwrap() {
            let p = e.unwrap().path();
            if p.extension().is_some_and(|x| x == "out") {
                continue;
            }
            let data = std::fs::read(&p).unwrap();
            let mut text = FakeTxt::run(&data).join("\n");
            text.push('\n');
            std::fs::write(format!("{}.rust.out", p.display()), text).unwrap();
        }
        let text: Vec<u8> = default_txt_file().concat();
        std::fs::write(format!("{dir}/default.rust.out"), text).unwrap();
    }

    /// The original C Borg's settings, with the defaults Angband's own C Borg
    /// had at the upstream pin `e473720ed88a0f0c7ca66815cef3000eb4a38bc3`
    /// (the tree vendored under `angband/`). Every one of them keeps that
    /// default in borg-rs; a setting the upstream did not have is declared in
    /// `NEW_SETTINGS` instead.
    const UPSTREAM_SETTINGS: &[(&str, u8, i32)] = &[
        ("borg_verbose", b'b', 0),
        ("borg_munchkin_start", b'b', 0),
        ("borg_munchkin_level", b'i', 12),
        ("borg_munchkin_depth", b'i', 16),
        ("borg_worships_damage", b'b', 0),
        ("borg_worships_speed", b'b', 0),
        ("borg_worships_hp", b'b', 0),
        ("borg_worships_mana", b'b', 0),
        ("borg_worships_ac", b'b', 0),
        ("borg_worships_gold", b'b', 0),
        ("borg_plays_risky", b'b', 0),
        ("borg_kills_uniques", b'b', 0),
        ("borg_uses_swaps", b'b', 1),
        ("borg_uses_dynamic_calcs", b'b', 0),
        ("borg_stop_dlevel", b'i', 128),
        ("borg_stop_clevel", b'i', 51),
        ("borg_no_deeper", b'i', 127),
        ("borg_stop_king", b'b', 1),
        ("borg_cheat_death", b'b', 0),
        ("borg_respawn_winners", b'b', 0),
        ("borg_respawn_class", b'i', -1),
        ("borg_respawn_race", b'i', -1),
        ("borg_chest_fail_tolerance", b'i', 7),
        ("borg_delay_factor", b'i', 0),
        ("borg_money_scum_amount", b'i', 0),
        ("borg_self_scum", b'b', 1),
        ("borg_lunal_mode", b'b', 0),
        ("borg_self_lunal", b'b', 0),
        ("borg_enchant_limit", b'i', 12),
        ("borg_dump_level", b'i', 1),
        ("borg_save_death", b'i', 1),
        ("borg_stop_on_bell", b'b', 0),
        ("borg_allow_strange_opts", b'b', 0),
        ("borg_autosave", b'b', 0),
        ("borg_restore_ignore_settings", b'b', 0),
    ];

    /// The settings the upstream C Borg did not have: name, kind, the built-in
    /// default, and the value the two borg.txt files give them. A setting
    /// whose two values differ is a product choice, named here; every other
    /// new setting reproduces the behaviour the original C Borg had.
    ///
    /// `borg_munchkin_by_class` was enabled in the delivered configs for M8;
    /// owner direction on 2026-11-14 disabled it by default, and borg-rs#60
    /// retired it with the other mode settings (`RETIRED_FAMILY_SETTINGS`).
    /// The five `borg_trip_*` settings are the trip policy's (borg-rs#60,
    /// docs/TRIP-POLICY.md); `borg_trip_policy = 0` keeps today's behaviour.
    const NEW_SETTINGS: &[(&str, u8, i32, &str)] = &[
        ("borg_buy_strategy_default", b'i', 0, "0"),
        ("borg_buy_strategy_current_classes", b'i', 0, "0"),
        ("borg_buy_strategy_reserve410_classes", b'i', 0, "0"),
        ("borg_buy_identify", b'i', 0, "0"),
        ("borg_town_no_stores", b'b', 0, "FALSE"),
        ("borg_town_plan", b'i', 1, "0"),
        ("borg_town_w_light", b'i', 100, "100"),
        ("borg_town_w_food", b'i', 100, "100"),
        ("borg_town_w_bleeding", b'i', 100, "100"),
        ("borg_town_w_poison", b'i', 100, "100"),
        ("borg_town_w_escape", b'i', 50, "50"),
        ("borg_town_w_knowledge", b'i', 25, "25"),
        ("borg_town_w_power", b'i', 50, "50"),
        ("borg_town_w_trip", b'i', 50, "50"),
        ("borg_town_share", b'i', 10, "10"),
        ("borg_town_light_depth", b'i', 15, "15"),
        ("borg_town_food_trip", b'i', 10, "10"),
        ("borg_town_target_depth", b'i', 0, "0"),
        ("borg_town_trip_turns", b'i', 0, "0"),
        ("borg_town_w_gold", b'i', 0, "25"), // #493: compiled 0; borg-rs's pristine borg.txt keeps 25
        ("borg_town_depth_gain", b'i', 1, "1"),
        ("borg_town_explore_turns", b'i', 1000, "1000"),
        ("borg_town_stair_turns", b'i', 50, "50"),
        ("borg_town_food_turns", b'i', 3000, "3000"),
        ("borg_town_light_turns", b'i', 5000, "5000"),
        ("borg_town_risk", b'i', 1000, "1000"),
        ("borg_town_home_discount", b'i', 500, "500"),
        ("borg_town_w_space", b'i', 25, "25"),
        ("borg_town_power_scale", b'i', 40000, "40000"),
        ("borg_trip_policy", b'i', 1, "0"),
        ("borg_trip_depth_margin", b'i', 0, "0"),
        ("borg_trip_pack_slack", b'i', -1, "2"),
        ("borg_trip_unknown_stacks", b'i', 2, "4"),
        ("borg_trip_return_gold", b'i', 0, "0"),
        ("borg_town_w_attack", b'i', 100, "100"),
        ("borg_town_w_magic", b'i', 100, "100"),
        ("borg_town_w_support", b'i', 50, "50"),
        ("borg_town_w_restore", b'i', 100, "100"),
        ("borg_town_attack_turns", b'i', 100, "100"),
        ("borg_town_support_turns", b'i', 1000, "1000"),
        ("borg_town_w_ranger_missiles", b'i', 250, "250"),
        ("borg_town_ranger_missile_turns", b'i', 50, "50"),
        ("borg_sum_excluded_from_black_market", b'i', 500, "0"),
        ("borg_black_market_max_percentage", b'i', 60, "-1"),
        ("borg_town_max_non_missile_copies", b'i', 35, "0"),

    ];

    /// The family settings borg-rs#60 retired (they were declared new
    /// settings until then): name and kind.
    const RETIRED_FAMILY_SETTINGS: &[(&str, u8)] = &[
        ("borg_munchkin_by_class", b'b'),
        ("borg_munchkin_class_depth", b'i'),
        ("borg_buy_strategy_munchkin", b'i'),
        ("borg_buy_strategy_current_munchkin_classes", b'i'),
        ("borg_buy_strategy_reserve410_munchkin_classes", b'i'),
    ];

    /// The setting lines of a borg.txt: the name and the value, in order.
    /// Comment lines and the formula section carry no setting lines.
    fn borg_txt_settings(text: &str) -> Vec<(String, String)> {
        text.lines()
            .filter(|l| !l.trim_start().starts_with('#'))
            .filter_map(|l| {
                let (name, value) = l.split_once('=')?;
                let name = name.trim();
                if !name.starts_with("borg_") {
                    return None;
                }
                Some((name.to_string(), value.trim().to_string()))
            })
            .collect()
    }

    /// The table entry for a setting name.
    fn setting(name: &str) -> Option<&'static BorgSetting> {
        BORG_SETTINGS.iter().find(|s| s.name.to_str().ok() == Some(name))
    }

    /// The retired entry for a setting name.
    fn retired_setting(name: &str) -> Option<&'static RetiredSetting> {
        RETIRED_SETTINGS.iter().find(|s| s.name.to_str().ok() == Some(name))
    }

    /// A setting is live or retired, never both; every retired setting was
    /// an upstream or a declared family setting, with the same kind.
    #[test]
    fn retired_settings_left_the_table() {
        for r in RETIRED_SETTINGS {
            let name = r.name.to_str().unwrap();
            let upstream = UPSTREAM_SETTINGS.iter().find(|(n, ..)| *n == name).map(|(_, k, _)| *k);
            let family = RETIRED_FAMILY_SETTINGS.iter().find(|(n, _)| *n == name).map(|(_, k)| *k);
            assert_eq!(setting(name).is_some(), cfg!(feature = "vanilla-angband") && upstream.is_some(), "{name}");
            assert_eq!(upstream.or(family), Some(r.kind), "{name}");
        }
    }

    #[test]
    fn upstream_settings_keep_their_types_and_documented_defaults() {
        for (name, kind, default) in UPSTREAM_SETTINGS {
            if !cfg!(feature = "vanilla-angband") && retired_setting(name).is_some() {
                continue;
            }
            let s = setting(name).unwrap_or_else(|| panic!("{name} is missing from the table"));
            assert_eq!(s.kind, *kind, "{name}");
            let expected = OUR_DEFAULTS.iter().find(|(n, _)| n == name).map_or(*default, |(_, v)| *v);
            assert_eq!(s.default_value, expected, "{name}");
        }
    }

    #[test]
    fn compiled_settings_match_the_shipped_profile() {
        let text = crate::config_file::yaml_settings(include_str!("../../harness/pborg.yaml")).unwrap();
        let mut shipped = FakeTxt::new(text.as_bytes());
        read_txt_settings(&mut shipped);
        assert!(shipped.st.core.cfg_class.is_empty(), "compile any new class-scoped Borg setting");
        for (setting, value) in BORG_SETTINGS.iter().zip(shipped.st.core.cfg) {
            assert_eq!(setting.default_value, value, "{:?}", setting.name);
        }
    }

    /// Every setting is either an upstream setting or a declared new one, and
    /// a declared one says what it is: adding a setting is a deliberate act.
    #[test]
    fn every_setting_is_declared() {
        for s in BORG_SETTINGS.iter() {
            let name = s.name.to_str().unwrap();
            let upstream = UPSTREAM_SETTINGS.iter().any(|(n, ..)| *n == name);
            let new = NEW_SETTINGS.iter().find(|(n, ..)| *n == name);
            assert!(
                upstream || new.is_some(),
                "{name} is neither an upstream setting nor a declared new one"
            );
            if let Some((_, kind, default, _)) = new {
                assert_eq!(s.kind, *kind, "{name}");
                assert_eq!(s.default_value, *default, "{name}");
            }
        }
        for (name, ..) in NEW_SETTINGS {
            assert!(setting(name).is_some(), "{name} is declared but not in the table");
        }
    }

    /// The C parser table carries the Rust table's settings, in the same
    /// order, with the same kinds and recorded default differences, plus the retired mode
    /// settings (borg-rs#60) that the C oracle keeps: the C Borg reads the
    /// Rust-only ones (and ignores them), so a drift between the two would
    /// make the two backends read different configurations. The retired
    /// entries are the C oracle's only extra, each at the inert default
    /// `harness/diff` accepts.
    /// borg-reborn-rs (#493): settings whose compiled default is ours, not
    /// borg-rs's C table's (the C reference keeps its own value).
    const OUR_DEFAULTS: &[(&str, i32)] = &[
        ("borg_town_w_gold", 0),
        ("borg_self_scum", 0),
        ("borg_town_plan", 1),
        ("borg_trip_policy", 1),
        ("borg_trip_pack_slack", -1),
        ("borg_trip_unknown_stacks", 2),
    ];

    #[test]
    fn the_c_table_matches_the_rust_table() {
        let c = include_str!("../c-reference/borg-init.c");
        let mut entries: Vec<(&str, u8, i32)> = Vec::new();
        for line in c.lines() {
            let line = line.trim();
            let Some(rest) = line.strip_prefix("{ \"") else {
                continue;
            };
            let Some((name, rest)) = rest.split_once("\", '") else {
                continue;
            };
            let Some((kind, rest)) = rest.split_once('\'') else {
                continue;
            };
            let default = rest
                .trim()
                .trim_start_matches(',')
                .trim()
                .trim_end_matches(',')
                .trim()
                .trim_end_matches('}')
                .trim();
            let value = match default {
                "true" => 1,
                "false" => 0,
                v => v.parse().unwrap(),
            };
            entries.push((name, kind.as_bytes()[0], value));
        }
        let (retired, live): (Vec<_>, Vec<_>) =
            entries.iter().partition(|(name, ..)| retired_setting(name).is_some());
        assert_eq!(live.len(), crate::borg_headers::borg_h::BORG_SUM_EXCLUDED_FROM_BLACK_MARKET as usize);
        for (i, (name, kind, value)) in live.iter().enumerate() {
            let s = &BORG_SETTINGS[i];
            assert_eq!(s.name.to_str().unwrap(), *name);
            assert_eq!(s.kind, *kind);
            // borg-reborn-rs (#493): the declared default deviations from
            // borg-rs's C reference table.
            let value = OUR_DEFAULTS.iter().find(|(n, _)| n == name).map_or(*value, |(_, v)| *v);
            assert_eq!(s.default_value, value, "{name}");
        }
        assert_eq!(retired.len(), RETIRED_SETTINGS.len(), "every retired setting is in the C table");
        for (name, kind, value) in retired {
            let r = retired_setting(name).unwrap();
            assert_eq!(r.kind, kind, "{name}");
            if let RetiredInert::Value(v) = r.inert {
                assert_eq!(v, value, "{name}: the C default is the inert value");
            }
        }
    }

    /// The parity YAML carries the same settings as the donor's C reference.
    #[test]
    fn donor_yaml_matches_the_c_reference_and_names_every_setting() {
        let yaml = crate::config_file::yaml_settings(include_str!("../pborg.yaml")).unwrap();
        let harness = borg_txt_settings(&yaml);
        let mut shipped = borg_txt_settings(include_str!("../c-reference/borg.txt"));
        for (_, value) in &mut shipped {
            if value.eq_ignore_ascii_case("false") || value.eq_ignore_ascii_case("true") {
                value.make_ascii_uppercase();
            }
        }
        assert_eq!(harness, shipped, "donor YAML and C settings disagree");
        for s in BORG_SETTINGS.iter().take(crate::borg_headers::borg_h::BORG_SUM_EXCLUDED_FROM_BLACK_MARKET as usize) {
            let name = s.name.to_str().unwrap();
            assert!(
                harness.iter().any(|(n, _)| n == name),
                "{name} is missing from the donor settings"
            );
        }
        for (name, _) in &harness {
            assert!(retired_setting(name).is_none(), "{name} is retired (borg-rs#60)");
        }
    }

    /// The configured values follow the declaration: an upstream setting keeps
    /// its upstream default in the config, and a new setting carries the value
    /// `NEW_SETTINGS` names. A configured value that differs from the built-in
    /// default is a product choice, and it is listed.
    #[test]
    fn the_borg_txt_values_follow_the_declaration() {
        let yaml = crate::config_file::yaml_settings(include_str!("../pborg.yaml")).unwrap();
        let harness = borg_txt_settings(&yaml);
        // the configured values are compared case-insensitively: one of the
        // borg.txt lines says "false" in lower case
        let value_of = |name: &str| -> String {
            harness
                .iter()
                .find(|(n, _)| n == name)
                .unwrap_or_else(|| panic!("{name} is missing from borg.txt"))
                .1
                .to_ascii_uppercase()
        };
        for (name, _, default) in UPSTREAM_SETTINGS {
            if retired_setting(name).is_some() {
                continue;
            }
            let want = if setting(name).unwrap().kind == b'b' {
                if *default != 0 { "TRUE" } else { "FALSE" }.to_string()
            } else {
                default.to_string()
            };
            assert_eq!(value_of(name), want, "{name}");
        }
        for (name, _, _, configured) in NEW_SETTINGS {
            if matches!(*name, "borg_sum_excluded_from_black_market" | "borg_black_market_max_percentage" | "borg_town_max_non_missile_copies") { continue; }
            assert_eq!(value_of(name), configured.to_ascii_uppercase(), "{name}");
        }
    }

    #[test]
    fn reborn_profile_sets_the_black_market_limits() {
        use crate::borg_headers::borg_h::{BORG_BLACK_MARKET_MAX_PERCENTAGE, BORG_SUM_EXCLUDED_FROM_BLACK_MARKET, BORG_TOWN_MAX_NON_MISSILE_COPIES};
        let (cfg, _) = cfg_of(crate::config_file::yaml_settings(include_str!("../../harness/pborg.yaml")).unwrap().as_bytes());
        assert_eq!(cfg[BORG_BLACK_MARKET_MAX_PERCENTAGE as usize], 60);
        assert_eq!(cfg[BORG_SUM_EXCLUDED_FROM_BLACK_MARKET as usize], 500);
        assert_eq!(cfg[BORG_TOWN_MAX_NON_MISSILE_COPIES as usize], 35);
    }


    /// #520: `borg_<name>@<class>` lines override a `borg_*` setting for one
    /// class only; the common value comes back for any other class.
    #[test]
    fn class_lines_override_one_class_and_restore_the_common_value() {
        let light = BORG_SETTINGS.iter().position(|s| s.name == c"borg_town_w_light").unwrap();
        let damage = BORG_SETTINGS.iter().position(|s| s.name == c"borg_worships_damage").unwrap();
        let mut env = FakeTxt::new(
            b"borg_town_w_light = 150\n\
borg_town_w_light@priest = 300\n\
borg_town_w_light@mage = 50\n\
borg_town_w_light@priest = 320\n\
borg_worships_damage@warrior = TRUE\n\
borg_param_town_heal_reserve_hp_percent@priest = 250\n\
borg_town_w_light@wizard = 1\n\
borg_no_such_setting@mage = 1\n",
        );
        read_txt_settings(&mut env);
        let core = &mut env.st.core;
        // The class lines do not touch the common value.
        assert_eq!(core.cfg[light], 150);
        assert_eq!(core.cfg[damage], 0);
        // The borg_param_ line is params.rs's; the bad ones are refused.
        assert_eq!(core.cfg_class.len(), 4);
        record_class_commons(core);
        apply_class_settings(core, 3); // priest: the last line wins
        assert_eq!((core.cfg[light], core.cfg[damage]), (320, 0));
        apply_class_settings(core, 1); // mage
        assert_eq!((core.cfg[light], core.cfg[damage]), (50, 0));
        apply_class_settings(core, 0); // warrior
        assert_eq!((core.cfg[light], core.cfg[damage]), (150, 1));
        apply_class_settings(core, -1); // no class yet
        assert_eq!((core.cfg[light], core.cfg[damage]), (150, 0));
    }

    /// #520: what is and is not a class line.
    #[test]
    fn class_setting_lines() {
        let light = BORG_SETTINGS.iter().position(|s| s.name == c"borg_town_w_light").unwrap();
        assert_eq!(class_setting_line(b"borg_town_w_light@ranger = 7"), Some(Ok((light, 7, 7))));
        assert_eq!(class_setting_line(b"  borg_town_w_light@Ranger=7"), Some(Ok((light, 7, 7))));
        // #696: the form a zoo profile can write.
        assert_eq!(class_setting_line(b"borg_town_w_light__ranger = 7"), Some(Ok((light, 7, 7))));
        assert_eq!(class_setting_line(b"borg_town_w_light__elf = 7"), None, "not a class: a common name");
        assert_eq!(class_setting_line(b"borg_town_w_light = 7"), None);
        assert_eq!(class_setting_line(b"borg_param_town_gold_reserve@mage = 1"), None);
        assert_eq!(class_setting_line(b"borg_reborn_errand = /trips 1*/1,2,1*@3/"), None);
        assert!(matches!(class_setting_line(b"borg_town_w_light@elf = 7"), Some(Err(_))));
        assert!(matches!(class_setting_line(b"borg_town_w_light@mage ="), Some(Err(_))));
        assert!(matches!(class_setting_line(b"borg_town_w_ligh@mage = 7"), Some(Err(_))));
    }

    fn setting_index(name: &CStr) -> usize {
        BORG_SETTINGS.iter().position(|s| s.name == name).unwrap()
    }

    /// Review of #598, finding 1: a class line goes through the range checks
    /// and the configuration errors on top of the common values. One they
    /// would change or reject is refused, with `init_failure` as for an
    /// invalid common line; good lines are kept.
    #[test]
    fn class_lines_are_checked_like_common_lines() {
        let run = |text: &[u8]| {
            let mut env = FakeTxt::new(text);
            let (found, old) = read_txt_settings(&mut env);
            finish_txt_settings(&mut env, found, old);
            env
        };
        // Good: kept, the Borg starts.
        let env = run(b"borg_town_w_light@mage = 50\nborg_enchant_limit@mage = 10\n");
        assert_eq!(env.st.core.cfg_class.len(), 2);
        assert!(!env.st.init.init_failure);
        // A clamp (enchant 8..15) and an invalid value (town plan 0/1) refuse
        // the line and stop the Borg.
        for bad in [&b"borg_enchant_limit@mage = 999\n"[..], b"borg_town_plan@mage = 7\n",
                    b"borg_buy_strategy_current_classes@mage = 9999\n"] {
            let env = run(bad);
            assert!(env.st.core.cfg_class.is_empty(), "{}", String::from_utf8_lossy(bad));
            assert!(env.st.init.init_failure, "{}", String::from_utf8_lossy(bad));
            assert!(env.out.iter().any(|o| o.contains("refused")), "{:?}", env.out);
        }
        // Each line alone is fine; together the two class masks conflict.
        let env = run(b"borg_buy_strategy_current_classes@mage = 2\nborg_buy_strategy_reserve410_classes@mage = 2\n");
        assert!(env.st.init.init_failure);
        assert!(env.out.iter().any(|o| o.contains("the mage class lines together")), "{:?}", env.out);
        assert!(env.st.core.cfg_class.is_empty(), "the conflicting class's lines are dropped");
        // Re-review of #598: an invalid class value is refused even when the
        // same setting's common value has the same error.
        let env = run(b"borg_town_plan = 7\nborg_town_plan@mage = 9\n");
        assert!(env.st.core.cfg_class.is_empty(), "{:?}", env.out);
        assert!(env.st.init.init_failure);
        let env = run(b"borg_trip_policy = 5\nborg_trip_policy@mage = 5\n");
        assert!(env.st.core.cfg_class.is_empty(), "{:?}", env.out);
        let env = run(b"borg_buy_strategy_current_classes = 4\nborg_buy_strategy_reserve410_classes = 4\n\
borg_buy_strategy_current_classes@mage = 4\nborg_buy_strategy_reserve410_classes@mage = 4\n");
        assert!(env.st.core.cfg_class.is_empty(), "{:?}", env.out);
        // ... and a good class value of that setting is still kept.
        let env = run(b"borg_town_plan = 7\nborg_town_plan@mage = 1\n");
        assert_eq!(env.st.core.cfg_class.len(), 1, "{:?}", env.out);
        // A common line's own error is not blamed on a good class line.
        let env = run(b"borg_town_plan = 7\nborg_town_w_light@mage = 50\n");
        assert_eq!(env.st.core.cfg_class.len(), 1);
        assert!(env.st.init.init_failure, "the common line still stops the Borg");
    }

    /// Review of #598, findings 2, 3 and 5: strict values, names in any
    /// case, retired and respawn settings refused with their reason.
    #[test]
    fn class_line_values_and_names_are_strict() {
        let light = setting_index(c"borg_town_w_light");
        let damage = setting_index(c"borg_worships_damage");
        let ok = |l: &[u8]| class_setting_line(l).unwrap().unwrap();
        let refused = |l: &[u8]| matches!(class_setting_line(l), Some(Err(_)));
        // Ints: exactly an integer, negatives, a trailing comment.
        assert_eq!(ok(b"borg_town_w_light@mage = -3"), (light, 1, -3));
        assert_eq!(ok(b"borg_town_w_light@mage = 5 # five"), (light, 1, 5));
        assert!(refused(b"borg_town_w_light@mage = 5x"));
        assert!(refused(b"borg_town_w_light@mage = 150%"));
        assert!(refused(b"borg_town_w_light@mage = TRUE"));
        assert!(refused(b"borg_town_w_light@mage = +5"));
        // Bools: the documented forms only.
        assert_eq!(ok(b"borg_worships_damage@mage = yes"), (damage, 1, 1));
        assert_eq!(ok(b"borg_worships_damage@mage = FALSE"), (damage, 1, 0));
        assert!(refused(b"borg_worships_damage@mage = xyz"));
        assert!(refused(b"borg_worships_damage@mage = 2"));
        // Upper case is a class line too.
        assert_eq!(ok(b"BORG_TOWN_W_LIGHT@MAGE = 5"), (light, 1, 5));
        assert!(refused(b"BORG_TOWN_W_LIGTH@MAGE = 5"));
        assert_eq!(class_setting_line(b"BORG_PARAM_TOWN_GOLD_RESERVE@MAGE = 1"), None);
        // Retired and respawn settings name their reason.
        let why = |l: &[u8]| class_setting_line(l).unwrap().unwrap_err();
        assert!(why(b"borg_munchkin_start@mage = TRUE").contains("retired"));
        assert!(why(b"borg_respawn_class@mage = 1").contains("respawn"));
    }
}
