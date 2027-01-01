//! Port of `borg.c`: the Borg's entry point and its core state.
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

use crate::borg_io::{borg_flush, borg_inkey, borg_keypress, borg_note, ESCAPE};
use crate::borg_headers::borg_h::{
    BORG_DUMP_LEVEL, BORG_MONEY_SCUM_AMOUNT, BORG_RESPAWN_WINNERS, BORG_SELF_SCUM,
    BORG_STOP_CLEVEL, BORG_STOP_DLEVEL, BORG_STOP_KING,
};
use crate::borg_headers::borg_trait_h::{BI_CDEPTH, BI_CLEVEL, BI_GOLD, BI_KING};
use crate::headers::ui_event_h::{keypress, EVT_DISCONNECT, EVT_KBRD, EVT_NONE};
use crate::headers::z_type_h::loc;
use crate::state::BorgState;
use crate::engine;

/// A Borg game-turn counter (`borg_time`).
pub type BorgTime = i32;

/// `KTRL(X)`
pub const fn ktrl(c: u8) -> u32 {
    (c & 0x1f) as u32
}

/// All the information the Borg knows about itself (`struct borg_struct`).
#[derive(Clone, Default)]
pub struct Borg {
    /// borg-reborn-rs (#781): observed bumps, never hidden engine monsters.
    pub unseen_bumps: crate::borg_caution::UnseenBumps,
    /// borg-reborn-rs (#829): a teleport curse the engine's messages showed.
    pub teleport_block: Option<crate::borg_escape::TeleportBlock>,
    /// Indexed by `BI_*` (`borg.trait`, allocated by borg-trait.c).
    pub trait_: Vec<i32>,
    /// Indexed by object kind (`borg.has`).
    pub has: Vec<i32>,
    /// Indexed by activation (`borg.activation`).
    pub activation: Vec<i32>,
    pub power: i32,
    pub c: loc,
    pub panels: loc,
    pub avoidance: i16,
    pub oldchp: i16,
    pub stair_less: bool,
    pub stair_more: bool,
    pub in_shop: bool,
    pub ready_morgoth: i32,
    pub temp: BorgTemp,
    pub fake: BorgFake,
    pub status: BorgStatus,
    pub time: BorgTimes,
    pub need_see_invis: BorgTime,
    pub hallway_beams: crate::borg_light::HallwayBeams,
    pub see_inv: i16,
    pub need_shift_panel: bool,
    pub when_shift_panel: BorgTime,
    pub antibounce_count: i16,
    pub no_retreat: i16,
    pub resistance: i16,
    /// `no_rest_prep`: C `int`; time left before resting after a prep spell.
    pub no_rest_prep: i32,
    pub times_twitch: i16,
    pub escapes: i16,
    /// `borg.dont_react`: the reaction gate (set while knocked out or
    /// paralyzed, cleared on every message pump).
    pub dont_react: bool,
    /// borg-reborn-rs (#551): the Borg queued its own change back from a
    /// temporary shape (to fight, or the end of a flight): the game's "Change back
    /// and ...?" prompt is answered `r`, not `y`. It lives as long as the
    /// queued `v`: consumed by the prompt, cleared by `borg_flush` and when
    /// the player is no longer shapechanged.
    pub shape_revert: bool,
    /// #1526: grid, think and HP before the most recent Bat Form attempt.
    pub(crate) bat_form_attempt: Option<(loc, BorgTime, i32)>,
    /// borg-reborn-rs (#644): the think that last noted a rest held for
    /// breeders (one note a think).
    pub breeder_rest_noted: Option<BorgTime>,
    /// #644: `goal.leaving` was set by the breeder rest rule (so the hunt
    /// may still clear it). Only read while `goal.leaving` is set.
    pub breeder_leaving: bool,
    /// borg-reborn-rs (#697): the last attack by a monster the Borg cannot
    /// see ("Something/Someone ... you"): its game turn (0: none on this level)
    /// and the Borg's grid then; `unseen_followed`: a later one struck at
    /// least `recover_unseen_attack_distance` grids from the one before.
    pub unseen_turn: i32,
    pub unseen_x: i32,
    pub unseen_y: i32,
    /// borg-reborn-rs (#1713): the last unseen monster's blow (not a
    /// projection's hit): its game turn (0: none on this level) and the
    /// Borg's grid (x, y) then (`borg_blind::unseen_adjacent`).
    pub unseen_blow_turn: i32,
    pub unseen_blow_at: (i32, i32),
    /// borg-reborn-rs (#1714): the HP lost between thinks (`borg_blind`).
    pub damage_watch: crate::borg_blind::DamageWatch,
    pub unseen_followed: bool,
    /// #697: the think that last noted a rest held for an unseen attacker.
    pub unseen_rest_noted: Option<BorgTime>,
    /// borg-reborn-rs (#831): the "invisible attacker near" mode's state, for
    /// the episode that began with the first unseen blow after the window
    /// had lapsed: the mode was noted (`unseen_mode`), the detections read
    /// (`unseen_detects`) and the blind attacks made (`unseen_probes`) in it,
    /// the grid a blind attack was just sent at (`unseen_probe`, until its
    /// message), the grids those found empty since the last blow
    /// (`unseen_empty`) and the grid where one struck something
    /// (`unseen_found`).
    pub unseen_mode: bool,
    pub unseen_detects: i32,
    pub unseen_probes: i32,
    pub unseen_probe: Option<loc>,
    pub unseen_empty: Vec<loc>,
    pub unseen_found: Option<loc>,
    /// borg-reborn-rs (#981, review of #998): every unseen attack of the
    /// episode so far was a projection's hit ("You are hit by ...!",
    /// `SHOT_BY:`), not a blow. Set when the episode starts, cleared by a blow
    /// and when the episode ends.
    pub unseen_shot_only: bool,
    /// borg-reborn-rs (#567): the game turn and depth at which an awake
    /// monster was last known within `caution_recall_rest_monster_distance`
    /// (recorded each dungeon think while the switch is on). A monster out of
    /// view is soon forgotten; this outlives that.
    pub recall_watch_turn: i32,
    pub recall_watch_depth: i32,
    /// The kill index of the monster that last set `recall_watch_turn`; its
    /// death clears the clock (review of #645). 0 = none.
    pub recall_watch_kill: i32,
    /// borg-reborn-rs (#615 rule a): the same for every rest
    /// (`recover_rest_monster_distance`), and the think that last noted a
    /// held rest.
    pub rest_watch_turn: i32,
    pub rest_watch_depth: i32,
    pub rest_watch_kill: i32,
    pub rest_watch_noted: Option<BorgTime>,
    /// borg-reborn-rs (#614): the last flight step (`GOAL_FLEE`): the flow
    /// steps it had to go, and when. A new monster wipes the flow goal for a
    /// think; the commitment to the staircase outlives that.
    pub flight_steps: i32,
    pub flight_time: BorgTime,
    /// The depth of that flight step (review of #616: a new level forgets it).
    pub flight_depth: i32,
    /// Whether the current `GOAL_FLEE` flow goes to a staircase (review of
    /// #616, N4): the breeder exit and the flow to light are flights too.
    /// Cleared by every flow commit, set by the stair flows.
    pub flight_to_stairs: bool,
    /// The think (`time.now`) that last noted a held rest (one note a think).
    pub rest_hold_noted: Option<BorgTime>,
    /// borg-reborn-rs (#584): the Phase Door rule's decision this think,
    /// as (the think's `time.now`, the verdict, whether its attack or boost
    /// was tried): decided once at the first site that asks, used by every
    /// later site, acted on once by `borg_caution` after `borg_escape`.
    pub phase_rule: Option<(BorgTime, crate::borg_escape::PhaseVerdict, bool)>,
    /// borg-reborn-rs (#1066, re-review of #1075): the never-seen count of
    /// the last Phase Door landing check under the policy, as (the think's
    /// `time.now`, the Borg's grid, the count, that site's tolerance). The
    /// gate of the sites without a landing check reuses it in the same think
    /// and grid instead of drawing again, judged by the stricter of the two
    /// tolerances (#1094).
    pub phase_unknown_seen: Option<(BorgTime, crate::headers::z_type_h::loc, i32, i32)>,
    /// borg-reborn-rs (#1498, review of #1499): the think's `time.now` when
    /// the blind-cure chain of `borg_heal` ran (its `caution_blind_cure_chance`
    /// roll passed, no extreme-danger Teleportation staff, no ESP Warrior) and
    /// none of its cures was used; `None` otherwise. `borg_caution` reads it
    /// after the stair logic to ask for a Potion of True Seeing as the chain's
    /// last item (`caution_blind_true_seeing`).
    pub blind_cures_dry: Option<BorgTime>,
    /// borg-reborn-rs (#1094, review of #1096): the think's `time.now` when
    /// the last `phase_door` call was refused by the never-seen gate (`None`
    /// when it was not). The twitchy think then still tries its longer-range
    /// teleports, which the gate does not judge.
    pub phase_gate_refused: Option<BorgTime>,
    /// borg-reborn-rs (`escape_phase_stuck_twitches`): the length of the run
    /// of consecutive twitchy thinks that ended at `twitchy_last` (a think
    /// with another action in between, more than `TWITCHY_GAP` Borg turns
    /// before, starts a new run).
    pub twitchy_run: i32,
    /// The `time.now` of the last twitchy think.
    pub twitchy_last: BorgTime,
    /// The depth the run is on: a run belongs to one level, and a change of
    /// depth (stairs, teleport level, Recall) always starts a new one. (The
    /// level update's `old_depth` is also a map-refresh flag, set in town
    /// after 800 Borg turns, so it cannot say that.)
    pub twitchy_depth: i32,
    /// Set by `phase_door` when the stuck bypass lifted a veto that the rule
    /// would otherwise have kept, so the twitchy move casts only Phase Door
    /// actions; unset when the rule already allowed the escape.
    pub phase_bypass_used: bool,
    /// Set by `phase_door` for a stuck twitchy retry whose only Phase Door is
    /// the spell above the trait's 3% failure ceiling (`has_phase`).
    pub phase_stuck_spell_only: bool,
    /// Set by `borg_twitchy` around its Phase Door try when the run is long
    /// enough: the Phase rule's "no enemy on an adjacent square" does not
    /// veto this one (`phase_door`).
    pub phase_stuck_bypass: bool,
    /// borg-reborn-rs (#1130): a stair walk started under boosted bravery
    /// (`boost_bravery`, "Goal_less, brave"), committed so that the next
    /// thinks continue it with the same avoidance instead of undoing its step
    /// (`borg_flow::brave_walk_avoidance`).
    pub brave_walk: Option<crate::borg_flow::BraveWalk>,
    /// borg-reborn-rs (#1098, review of #1117): the think (`time.now`) whose
    /// stair-anchored exploration (breadth-first or mixed) found nothing it
    /// may reach left: the area it may cover is done, so `borg_leave_level`
    /// takes the stairs then, before the secret-door search and the other
    /// fallbacks (owner, 2026-11-23: "once there is nothing to explore, take
    /// the stairs").
    pub stair_explore_exhausted: Option<BorgTime>,
    /// borg-reborn-rs (#1098): the level (`time.level`) on which leaving
    /// after that failed in every allowed direction (no usable staircase
    /// known, say while rising with no up staircase): both stair-anchored
    /// modes stand down there and C explores, so the Borg can find one.
    pub stair_explore_released: Option<BorgTime>,
    /// borg-reborn-rs (#556): the grids where a breeder was last known on
    /// this level, with when (the kill's `when`); cleared on a new level.
    pub breeder_marks: Vec<(crate::headers::z_type_h::loc, BorgTime)>,
    /// borg-reborn-rs (#1727, review of #1734): the search for a firing grid
    /// (the level, `time.level`, the blocker's kill index and grid) and the
    /// dead-end grids with a line of fire from which the attack found no
    /// shot in it: the walk tries the others. Cleared when the search ends.
    pub dead_end_no_shot: (Option<(BorgTime, usize, crate::headers::z_type_h::loc)>, Vec<crate::headers::z_type_h::loc>),
    /// borg-reborn-rs (#556): per grid (`y * AUTO_MAX_X + x`), within
    /// `caution_breeder_avoid_radius` of a fresh mark; rebuilt each think,
    /// empty with `caution_breeder_avoid` 0.
    pub breeder_block: Vec<bool>,
    /// borg-reborn-rs (#556): when (`time.now`) a flight last took the plain
    /// route through remembered breeders (`fight_through`); cleared on a new
    /// level.
    pub breeder_through: Option<BorgTime>,
    /// borg-reborn-rs (#556): when (`time.now`) the Borg, stuck, suspended
    /// the breeder marks (`suspend_breeder_marks_when_stuck`); cleared on a
    /// new level.
    pub breeder_stuck: Option<BorgTime>,
    /// borg-reborn-rs (#1770): the Borg turns held in a corridor waiting for
    /// breeders to come (`breeder_choke`); 0 when none is held.
    pub breeder_choke_held: i32,
    /// The corridor stand is under way (a walk step or a hold), so it goes on
    /// when the first step leaves fewer breeders than began it (review of #1771).
    pub breeder_choke_on: bool,
    /// The `commit_seq` of the flow the corridor walk committed as a flight;
    /// `choke_off` drops that route while it is still the committed one.
    pub breeder_choke_route: Option<u32>,
    /// borg-reborn-rs (#1770): when (`time.now`) a corridor stand gave up
    /// (nothing came); `breeder_choke` does nothing for
    /// `caution_breeder_choke_pause_turns` after; cleared on a new level.
    pub breeder_choke_gave_up: Option<BorgTime>,
    /// borg-reborn-rs (owner, 2026-12-06; `caution_breeder_trail`): where
    /// (the grid) and when (`time.now`) the last breeder was killed on this
    /// level; the Borg searches on from there until the trail goes cold.
    /// Cleared on a new level.
    pub breeder_trail: Option<(crate::headers::z_type_h::loc, BorgTime)>,
    /// PR 1776 review: the route count (`flow.commits`) right after the trail
    /// committed its own route; while the count is unchanged the route in
    /// force is the trail's, and is cancelled when the trail ends.
    pub breeder_trail_route: Option<u32>,
    /// borg-reborn-rs (#1770): `unarmed_leave` set `goal.fleeing`
    /// for a dangerous monster it has no ranged attack against. While set,
    /// no object is taken or scummed for; cleared on a new level.
    pub unarmed_fled: bool,
    /// borg-reborn-rs (#556): the known breeders could not be stopped on this
    /// level (`note_breeders_stoppable`); cleared on a new level.
    pub breeders_lost: bool,
    /// borg-reborn-rs (#722): the game turn the level was lost to breeders.
    pub breeders_lost_turn: i32,
    /// borg-reborn-rs (#556): the judged thinks in a row on which the breeding
    /// outpaced the kills (`caution_breeder_stoppable_confirm` lose the level).
    pub breeders_behind: i32,
    /// borg-reborn-rs (#1740): with caution_breeder_rate_leave, the judged
    /// thinks in a row on which the breeding reached the leave threshold.
    pub breeders_leave_behind: i32,
    /// borg-reborn-rs (#1740): the level's `goal.leaving` was set by the
    /// breeder rate leave (withdrawn when no breeder is known); cleared on a
    /// new level.
    pub breeder_rate_leaving: bool,
    /// borg-reborn-rs (#743): a flight to the stairs was refused for a
    /// blocked path on this level (the note is once per level); cleared on a
    /// new level.
    pub flee_path_noted: bool,
    /// borg-reborn-rs (#743): the last flight was refused for its path (so
    /// `borg_flow_stair_both` tries each kind on its own).
    pub flee_path_refused: bool,
    /// borg-reborn-rs (#556): this think, the danger where the Borg stands is
    /// at or above its HP, so it does not stand against the breeders now.
    pub breeders_in_danger: bool,
    pub targeting: bool,
    pub goal: BorgGoal,
    pub init_save: BorgInitSave,
    pub mon: BorgMonInfo,
    pub id: BorgIdInfo,
    pub near: BorgNear,
    pub morgoth_position: bool,
    pub amt_book: [i16; 9],
    pub book_idx: [i16; 9],
    pub need_statgain: [bool; 5],
    pub amt_statgain: [i16; 5],
    /// The shop a human asked for in the Borg's command menu (`1` .. `8`,
    /// `+`, `-`), overriding the strategy's own choice. `None` = the
    /// strategy decides. The Borg walks to that shop and the override is
    /// dropped once it has been there. Rust-only: the C borg has no such
    /// field and its command menu has no such command.
    pub shop_override: Option<i16>,
}

#[derive(Copy, Clone, Default)]
pub struct BorgBest {
    pub home: bool,
    pub tval: u8,
    pub sval: u8,
    pub pval: i16,
    /// borg-reborn-rs (#1235): keep the chosen brightness when finding the torch again.
    pub torch_radius: Option<i32>,
}

#[derive(Copy, Clone, Default)]
pub struct BorgTemp {
    // C fields that no C code reads either (kept as in `borg_temp`).
    #[allow(dead_code)]
    pub need_see_invis: i16,
    #[allow(dead_code)]
    pub see_inv: i16,
    pub res_fire: bool,
    pub res_cold: bool,
    pub res_acid: bool,
    pub res_elec: bool,
    pub res_pois: bool,
    pub prot_from_evil: bool,
    pub fast: bool,
    /// Sprinting, terror, stone skin and slow: tracked so the speed trait
    /// can be read from the Borg's own flags (patched carry 0154).
    pub sprint: bool,
    pub terror: bool,
    pub stone_skin: bool,
    pub slow: bool,
    pub bless: bool,
    pub hero: bool,
    pub berserk: bool,
    pub fastcast: bool,
    pub regen: bool,
    pub smite_evil: bool,
    pub venom: bool,
    pub shield: bool,
}

/// What the Borg only pretends while it weighs a danger (`borg.fake`).
#[derive(Copy, Clone, Default)]
pub struct BorgFake {
    pub fast: bool,
}

#[derive(Copy, Clone, Default)]
pub struct BorgStatus {
    pub active: bool,
    pub cancel: bool,
    pub save: bool,
    pub old_depth: i16,
    pub respawning: i16,
    pub cheat_death: bool,
    pub anti_summon: bool,
    pub digging: bool,
    pub need_alter: bool,
    pub no_alter: bool,
    pub redraw: bool,
    pub vault: bool,
    pub desperate: bool,
}

#[derive(Copy, Clone, Default)]
pub struct BorgTimes {
    pub now: BorgTime,
    pub level: BorgTime,
    pub town: BorgTime,
    pub morgoth: BorgTime,
    pub antisummon: BorgTime,
    pub call_light: BorgTime,
    pub wizard_light: BorgTime,
    pub detect_traps: BorgTime,
    pub detect_doors: BorgTime,
    pub detect_walls: BorgTime,
    pub detect_evil: BorgTime,
    pub detect_obj: BorgTime,
    pub last_kill_mult: BorgTime,
    pub flee_less: BorgTime,
    pub flee_more: BorgTime,
}

#[derive(Clone, Default)]
pub struct BorgGoal {
    pub type_0: i16,
    pub g: loc,
    pub rising: bool,
    pub leaving: bool,
    pub fleeing: bool,
    pub fleeing_to_town: bool,
    pub ignoring: bool,
    pub less: bool,
    pub waiting: bool,
    pub recalling: i32,
    pub descending: i32,
    pub shop: i16,
    pub ware: i16,
    pub item: i16,
    pub do_best: bool,
    /// `z_info->equip_slots_max` entries while a "best" list is pending
    /// (borg-item-wear.c); empty = NULL.
    pub best_item: Vec<BorgBest>,
}

/// The player's settings saved while the Borg runs (borg-init.c).
#[derive(Clone, Default)]
pub struct BorgInitSave {
    /// The user's keymap mode (`KEYMAP_MODE_*`).
    pub key_mode: i32,
    /// `k_info[i].ignore` for every object kind; empty = NULL.
    pub kinfo_ignore: Vec<u8>,
    pub ignore_level: [u8; engine::ITYPE_MAX],
    /// `ego_ignore_types[i]` for every ego item; empty = NULL.
    pub ego_ignore_types: Vec<[bool; engine::ITYPE_MAX]>,
}

#[derive(Copy, Clone, Default)]
pub struct BorgMonInfo {
    pub breeders: u16,
    pub scary: bool,
    /// borg-reborn-rs (#530, review of #531): the scary check itself set
    /// `goal.leaving`, `goal.fleeing` and `goal.fleeing_to_town` (each was
    /// false before it); standing withdraws only these.
    pub scary_leaving: bool,
    pub scary_fleeing: bool,
    pub scary_town: bool,
    /// borg-reborn-rs (#530, review of #531): a door scare (an unseen
    /// monster opened or burst a door) made the level scary; the stand
    /// decision reads it.
    pub scary_door: bool,
    /// borg-reborn-rs (#530): standing against a scary monster it cannot
    /// escape (for the note on the change).
    pub scary_stand: bool,
    /// borg-reborn-rs (#590): the races that made the level scary (a bit
    /// per race index; the engine has 624 races), and whether one of them
    /// was killed since a scan last found a scary monster known.
    pub scary_races: [u64; 16],
    pub scary_killed: bool,
    /// borg-reborn-rs (#593): this scan knows a monster of one of those
    /// races hurt or afraid.
    pub scary_calmed: bool,
    /// borg-reborn-rs (#1147, `caution_walk_away_immobile`): the think
    /// (`time.now`) in which the Borg stood next to a walk-away monster with
    /// no grid out of its reach to step to; in that think a blow at it is
    /// allowed again (the last resort).
    pub walk_away_cornered: Option<BorgTime>,
    /// borg-reborn-rs (#1762, `caution_walk_away_slow_hit`): the slow
    /// walk-away monsters within three grids at the last look, nearest
    /// first, as (kill index, race, x, y), and the game turn of that look.
    /// The same record of the same race, on another grid now and next to the
    /// Borg, came in on its own turn since. Emptied when a record is
    /// forgotten (its slot can be reused, review of #1764, finding 4).
    pub slow_seen: [(u16, u16, i32, i32); 16],
    pub slow_seen_len: u8,
    pub slow_seen_turn: Option<i32>,
    /// #1762: the kill indices of the slow walk-away monsters that stepped
    /// since the Borg's previous action, by the look of the game turn
    /// `slow_arrived_turn` (`slow_walk_away_look`).
    pub slow_arrived: [u16; 16],
    pub slow_arrived_len: u8,
    pub slow_arrived_turn: Option<i32>,
    /// #1762 (review of #1764, finding 3): set only while a check about the
    /// Borg's very next action asks `borg_danger` (`with_slow_timing`). Only
    /// then does `caution_walk_away_slow_timing` price a slow monster that
    /// has just stepped in at 0; forecasts of later turns, the flows and
    /// their caches, the escapes and the combat-heal reply never see it.
    pub slow_timing_now: bool,
    /// borg-reborn-rs (#1727, `caution_walk_away_dead_end`): the level and
    /// the grid of the walk-away monster the Borg
    /// melees as the last resort, while the conditions hold.
    pub dead_end_melee: Option<(BorgTime, loc)>,
    /// #1727: the level on which the dead end was last noted (once a level).
    pub dead_end_noted: Option<BorgTime>,
    /// borg-reborn-rs (#1705, `stairs_bounce_without_upstair`): the depth a
    /// stair bounce went down from; one level below it, on the connected up
    /// staircase, the Borg goes straight back up.
    pub stair_bounce_from: Option<i32>,
    /// borg-reborn-rs (#1705): set while a stair bounce asks `more_refused`;
    /// the preparation gate alone is then skipped.
    pub stair_bounce_gate: bool,
    /// borg-reborn-rs (#932): the last strategic retreat: the think it was
    /// taken (`time.now`), the level's arrival time, the grid it left, and
    /// how many retreats in a row left that place (each within
    /// `caution_retreat_oscillation_thinks` of the last, from a grid next
    /// to or on the last one left).
    pub retreat_last: BorgTime,
    pub retreat_level: BorgTime,
    pub retreat_from: loc,
    /// borg-reborn-rs (#1023, review of #966): the grid that move stepped
    /// to, whether a later think found the Borg on it (the landing
    /// confirmed), and the think of the last veto note (one per think).
    pub retreat_to: loc,
    pub retreat_landed: bool,
    pub retreat_noted: BorgTime,
    pub retreat_run: u16,
    pub morgoth_panel: loc,
    pub unique: u32,
}

#[derive(Copy, Clone, Default)]
pub struct BorgIdInfo {
    pub morgoth: u32,
    pub sauron: u32,
    pub tarrasque: u32,
    pub maggot: u32,
    pub bullroarer: u32,
    pub beorn: u32,
    pub grip: u32,
    pub fang: u32,
    pub osse: u32,
    pub squint_eyed_rogue: u32,
    pub small_kobold: u32,
    pub soldier: u32,
    pub cutpurse: u32,
    pub acolyte: u32,
    pub apprentice: u32,
    pub kobold: u32,
    pub shrieker_mushroom_patch: u32,
    pub filthy_street_urchin: u32,
    pub battle_scarred_veteran: u32,
    pub mean_looking_mercenary: u32,
    pub giant_white_mouse: u32,
    pub white_worm_mass: u32,
    pub green_worm_mass: u32,
    pub cave_spider: u32,
    pub red_naga: u32,
    pub giant_red_frog: u32,
    pub radiation_eye: u32,
    pub yellow_worm_mass: u32,
    pub gravity_hound: u32,
    pub inertia_hound: u32,
    pub dread: u32,
    pub dracolich: u32,
    pub dracolisk: u32,
    pub light_hound: u32,
    pub dark_hound: u32,
    pub pukelman: u32,
    pub night_mare: u32,
    pub drolem: u32,
}

#[derive(Copy, Clone, Default)]
pub struct BorgNear {
    pub morgoth: bool,
    pub breeder: bool,
    pub unique: i16,
    pub evil_unique: bool,
    pub summoner: bool,
    pub summoner_idx: i16,
}

impl Borg {
    /// `borg.trait[i]`
    pub fn tr(&self, i: u32) -> i32 {
        self.trait_[i as usize]
    }
}

/// borg.c's other globals.
pub struct CoreState {
    /// Configuration from borg.txt (`borg_cfg`), indexed by `BORG_*`.
    pub cfg: Vec<i32>,
    /// borg-reborn-rs (#520): the class lines of borg.txt
    /// (`borg_<name>@<class> = <value>`), as (setting, class `cidx`, value),
    /// and each such setting's common value (after the range checks), so a
    /// class change puts back the common value (`apply_class_settings`).
    pub cfg_class: Vec<(usize, usize, i32)>,
    pub cfg_common: Vec<(usize, i32)>,
    /// The Borg's own RNG state, swapped in around `borg_think()`
    /// (`borg_rand_local`).
    pub rand_local: u32,
    /// `borg_engine_date`: `__DATE__` of the C build this was transpiled
    /// from (shown by the version command only).
    pub engine_date: &'static str,
    /// Steps left before a clean cancel (`borg_step`).
    pub step: u16,
    /// Current panel offset (`w_x`, `w_y`).
    pub w_x: i32,
    pub w_y: i32,
}

impl Default for CoreState {
    fn default() -> Self {
        CoreState {
            cfg: Vec::new(),
            cfg_class: Vec::new(),
            cfg_common: Vec::new(),
            rand_local: 0,
            engine_date: "Nov  4 2026",
            step: 0,
            w_x: 0,
            w_y: 0,
        }
    }
}

impl BorgState {
    /// `borg_cfg[i]`
    pub fn cfg(&self, i: u32) -> i32 {
        self.core.cfg[i as usize]
    }
}

/// The `inkey_hack` callback: capture control from the game and feed it
/// keypresses (`borg_entry_point`).
extern "C" fn borg_entry_point(flush_first: core::ffi::c_int) -> keypress {
    crate::engine::enter(|st| {
        let k = generate_keypress(st, flush_first != 0);
        crate::borg_io::borg_save_keypress(st, k)
    })
}

/// Install or remove the keypress hook (`borg_update_entrypoint`).
pub fn borg_update_entrypoint(start: bool) {
    engine::set_inkey_hack(if start { Some(borg_entry_point) } else { None });
}

/// Check for Borg deactivation or player death
/// (`check_for_deactivate_or_death`). May set the key to return.
fn check_for_deactivate_or_death(st: &mut BorgState, key: &mut keypress) -> bool {
    if !st.borg.status.active {
        borg_note(st, "# Removing keypress hook");
        engine::set_inkey_hack(None);
        borg_flush(st);
        engine::flush_input();
        crate::borg_init::borg_reset_settings(st);
        key.code = ESCAPE;
        return true;
    }

    if engine::player_is_dead() && st.borg.status.respawning == 0 {
        let died_from = engine::player_died_from();
        if st.borg.tr(BI_CLEVEL) >= st.cfg(BORG_DUMP_LEVEL)
            || died_from.windows(10).any(|w| w == b"starvation")
        {
            crate::borg_log::borg_write_map(st, false);
        }
        crate::borg_log::borg_log_death(st);
        crate::borg_log::borg_log_death_data(st);
        borg_flush(st);
        crate::borg_messages::borg_parse(st, None);
        crate::borg_messages_react::borg_clear_reactions(st);
        crate::borg_think::borg_oops(st, "player died");
        key.code = ktrl(b'C');
        return true;
    }

    if st.borg.tr(BI_KING) != 0 {
        if st.cfg(BORG_STOP_KING) != 0 {
            crate::borg_log::borg_write_map(st, false);
            crate::borg_think::borg_oops(st, "retire");
        }
        if st.cfg(BORG_RESPAWN_WINNERS) != 0 {
            crate::borg_log::borg_write_map(st, false);
            crate::borg_log::borg_log_death(st);
            crate::borg_log::borg_log_death_data(st);
            borg_flush(st);
            crate::borg_reincarnate::borg_force_reincarnate(st);
            return false;
        }
    }

    if st.borg.tr(BI_CDEPTH) == st.cfg(BORG_STOP_DLEVEL) {
        crate::borg_think::borg_oops(st, "Auto-stop for user DLevel.");
        key.code = ktrl(b'C');
        return true;
    }

    if st.borg.tr(BI_CLEVEL) == st.cfg(BORG_STOP_CLEVEL) {
        crate::borg_think::borg_oops(st, "Auto-stop for user CLevel.");
        key.code = ktrl(b'C');
        return true;
    }

    // HACK to end all hacks, allow the borg to stop if money scumming
    if st.borg.tr(BI_GOLD) > st.cfg(BORG_MONEY_SCUM_AMOUNT)
        && st.cfg(BORG_MONEY_SCUM_AMOUNT) != 0
        && st.borg.tr(BI_CDEPTH) == 0
        && st.cfg(BORG_SELF_SCUM) == 0
    {
        crate::borg_think::borg_oops(st, "Money Scum complete.");
        key.code = ktrl(b'C');
        return true;
    }

    false
}

/// Stop if the user pressed a key (`user_abort`).
fn user_abort(st: &mut BorgState) -> bool {
    let (ev_type, ev_key) = engine::term_inkey(false, true);
    if !st.borg.in_shop
        && ((ev_type & EVT_KBRD != 0 && ev_key.code > 0 && ev_key.code != 10)
            || ev_type == EVT_DISCONNECT)
    {
        if ev_type == EVT_DISCONNECT {
            crate::borg_think::borg_oops(st, "terminal disconnect abort");
        } else {
            let k = ev_key.code;
            if (32..=126).contains(&k) {
                borg_note(st, &format!("# User key press <{}><{}>", k, k as u8 as char));
            } else {
                borg_note(st, &format!("# User key press <{}>", k));
            }
            // "%c" of the event type: the low byte as a char
            let mut msg = format!("# Key type was <{}><", ev_type).into_bytes();
            msg.push(ev_type as u8);
            msg.push(b'>');
            crate::borg_io::borg_note_bytes(st, &msg);
            crate::borg_think::borg_oops(st, "user abort");
        }
        return true;
    }
    false
}

/// The human-in-the-loop handover (`BORG_TOWN_PLAYER=1`).
///
/// While the character is in town, the Borg's input hook returns no key at
/// all, and the engine reads the keyboard instead: the player has the
/// controls in town, and the Borg has them in the dungeon. The Borg also
/// does nothing in town - no shop, no equipment, no decision - which is
/// what makes the handover safe: its keys and the player's keys never mix.
///
/// Off unless the environment variable says so, so the headless arms (the
/// null arm among them) are untouched.
fn player_in_town(st: &BorgState) -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    let on = *ON.get_or_init(|| {
        std::env::var("BORG_TOWN_PLAYER")
            .map(|value| value == "1" || value.eq_ignore_ascii_case("true"))
            .unwrap_or(false)
    });
    on && st.borg.tr(BI_CDEPTH) == 0
}

/// Return one keypress to the game (`generate_keypress`).
fn generate_keypress(st: &mut BorgState, flush_first: bool) -> keypress {
    let mut key = keypress { type_0: EVT_KBRD, code: 0, mods: 0 };

    let (cx, cy) = engine::term_locate();
    let cursor = loc { x: cx, y: cy };
    engine::term_fresh();

    // Analyze the player's current stats (before any check that uses them)
    crate::borg_trait::borg_notice_player(st);

    if check_for_deactivate_or_death(st, &mut key) {
        return key;
    }

    // The handover: in town, the player has the keyboard. The state is
    // read first, so the record is of the state the player is looking at.
    if player_in_town(st) {
        // Look at the screen, so the Borg knows the town the player is
        // walking through (the store doors, the walls, the player). The
        // Borg needs that to visit a store on its own later.
        crate::borg_update::borg_update(st);
        crate::borg_item::borg_find_all_items(st);
        crate::borg_town_dump::dump_town_state(st);
        // borg_update above is where the Borg notices a new level (the
        // depth against old_depth), so it already records the town here.
        // The line below says the same thing once more, so the next level
        // is a new level even at the depth it left from (up the stairs
        // from DL1 and back down; recall up and down to the same max
        // depth) should the update above ever move: redundant, harmless.
        st.borg.status.old_depth = 0;
        // A key the Borg queued before the handover must not be pressed
        // on the next level: generate_keypress hands queued keys out
        // before the Borg thinks.
        borg_flush(st);

        // The session object log: the player's purchases and pickups show
        // up in the pack, and the pack is the only place they show up.
        crate::borg_object_log::log_acquisitions(st);

        key.type_0 = EVT_NONE;
        return key;
    }

    if flush_first && borg_inkey(st, false) != 0 {
        borg_note(st, "# Flushing keypress buffer");
        borg_flush(st);
    }

    // Messages at the top of the screen; some need an answer right away
    if crate::borg_messages::borg_get_messages(st, &mut key, cursor) {
        return key;
    }

    crate::borg_messages::borg_parse(st, None);
    st.borg.dont_react = false;

    // A failure has occurred and the game is repeating a command: stop
    // repeating (patched carry 0152, official `9e4fdff`)
    if crate::borg_item_use::no_repeat() && st.update.failure && engine::cmd_get_nrepeats() > 0 {
        st.update.failure = false;
        key.code = ESCAPE;

        // clear the canceled message
        borg_keypress(st, u32::from(b' '));
        return key;
    }

    let borg_ch = borg_inkey(st, true);
    if borg_ch != 0 {
        key.code = borg_ch;
        return key;
    }

    if st.fight_attack.pending_unseen.has_targets() && engine::inkey_flag() {
        crate::borg_unseen_belief::confirm_attack(st);
    }

    if user_abort(st) {
        key.code = ESCAPE;
        return key;
    }

    // Keep him active in town
    if st.borg.tr(BI_CDEPTH) >= 1 {
        st.borg.in_shop = false;
    }

    // Don't interrupt our own resting or a repeating command
    if engine::player_resting() != 0 || engine::cmd_get_nrepeats() > 0 {
        key.type_0 = EVT_NONE;
        return key;
    }

    if st.borg.status.respawning != 0 {
        if !engine::player_is_dead() {
            crate::borg_reincarnate::borg_reincarnate_end(st);
            st.borg.status.respawning = 0;
        } else {
            key.code = ESCAPE;
            return key;
        }
    }

    st.borg.targeting = false;

    // borg-reborn-rs (#939): a think is not a repeat, so the activation that
    // owned a remembered item answer (borg_recharging) is over.
    crate::borg_io::borg_clear_queued_item(st);

    // Swap in the Borg's own RNG around thinking
    let (rand_quick, rand_value) = engine::rand_state();
    engine::set_rand_state(true, st.core.rand_local);

    #[cfg(feature = "test-force-nested")]
    force_nested_entry(st);

    while !crate::borg_think::borg_think(st) {}

    crate::borg_log::borg_display_status(st);

    st.core.rand_local = engine::rand_state().1;
    engine::set_rand_state(rand_quick, rand_value);

    // Allow stepping to induce a clean cancel
    if st.core.step != 0 {
        st.core.step -= 1;
        if st.core.step == 0 {
            st.borg.status.cancel = true;
        }
    }

    let borg_ch = borg_inkey(st, true);
    if borg_ch != 0 {
        key.code = borg_ch;
        return key;
    }

    crate::borg_think::borg_oops(st, "normal abort");
    key.code = ESCAPE;
    key
}

/// Test only (`test-force-nested`, harness/regress/nested): every 500th
/// think step shows two 70-byte messages. With `auto_more` off the second
/// one makes the engine flush and wait for a key, which calls the Borg's
/// input hook again while this turn runs: a nested entry (see
/// `engine::enter` and docs/SELF-REVIEW.md U1).
#[cfg(feature = "test-force-nested")]
fn force_nested_entry(st: &mut BorgState) {
    use std::sync::atomic::{AtomicU32, Ordering};
    static STEPS: AtomicU32 = AtomicU32::new(0);
    if STEPS.fetch_add(1, Ordering::Relaxed) % 500 == 499 {
        engine::msg(st, &[b'x'; 70]);
        engine::msg(st, &[b'y'; 70]);
    }
}
