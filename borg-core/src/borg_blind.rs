//! borg-reborn-rs (#1714, #1713): the damage the Borg is observed to take, and
//! the blind heal.
//!
//! While blind the Borg's danger is wrong in both directions: monsters it
//! cannot see are not in `st.kills`, so the danger without fear reads 0, and
//! the danger with fear is the fear regions' sum, pinned at `danger_maximum`.
//! The Human Rogue 1935149248 (zoo run 46873531621, `3916bf7f`; borg-cemetery
//! D-4f47e6c0) was blind at 30 of its 31 last thinks, lost 8 to 75 HP a world
//! tick, drank 24 cure potions for the blindness (the cheapest first: 13 Cure
//! Light, 10 Cure Serious, 1 Cure Critical) and none for its HP, and died
//! with 9 Potions of Cure Critical Wounds.
//!
//! **The observed damage** (`observe`, at the start of each dungeon think):
//! the HP lost since the last think, against the HP the Borg had then plus
//! what its last heal restores (`expect_heal`, the engine's HEAL_HP:
//! `max(base, missing * m / 100)`, capped by the HP missing,
//! effect-handler-attack.c:201-230; the values from object.txt). The losses
//! of the last `blind_damage_window` game turns are kept on the level; the
//! observed damage is the largest of them (owner, 2026-12-02: the peak, not
//! the mean). It reads HP only, so it holds whatever the Borg sees.
//!
//! **The blind heal** (`blind_heal_rounds`, `borg_heal`'s first check): while
//! blind, when the HP is at most that many rounds of the observed damage, the
//! Borg heals before it cures the blindness. Every potion and staff it uses
//! here also cures blindness (CURE:BLIND, object.txt), so one action does
//! both. When no heal it carries outlasts the next round, it first tries an
//! escape that works blind: the Staff of Teleportation, then the teleport
//! activation (a spell cannot be cast blind, player-util.c:1096; a scroll
//! cannot be read, cmd-obj.c:748).

use crate::borg_headers::borg_trait_h::*;
use crate::borg_io::borg_note;
use crate::engine;
use crate::headers::list_tvals_h::{TV_POTION, TV_ROD, TV_STAFF};
use crate::params::{value as param, Param};
use crate::state::BorgState;

/// The observed-damage record (`BorgState.borg.damage_watch`).
#[derive(Clone, Default, Debug, PartialEq, Eq)]
pub struct DamageWatch {
    /// The game turn of the last observed think (0: none yet).
    pub turn: i32,
    /// Its dungeon level.
    pub depth: i32,
    /// Its HP.
    pub hp: i32,
    /// What the potions drunk since restore (engine HEAL_HP, capped): a
    /// potion cannot fail.
    pub heal: i32,
    /// What the staffs and rods used since restore, unless the engine
    /// reported the use failed (`device_message`; review of #1716, finding 1:
    /// a failed use counted as a heal made up damage).
    pub device_heal: i32,
    /// (game turn, HP lost) of the thinks in the window.
    pub losses: Vec<(i32, i32)>,
}

impl DamageWatch {
    /// One think: the HP lost since the last one (`hp + heal`, at most the
    /// maximum, less the HP now), kept for `window` game turns. A new level,
    /// a turn that goes back or a gap longer than the window starts over.
    pub(crate) fn step(&mut self, now: i32, depth: i32, hp: i32, maxhp: i32, window: i32) {
        let same = self.turn > 0 && depth == self.depth && now >= self.turn && now - self.turn <= window;
        if !same {
            self.losses.clear();
        } else if now > self.turn {
            let expected = (self.hp + self.heal + self.device_heal).min(maxhp);
            self.losses.push((now, (expected - hp).max(0)));
        }
        self.losses.retain(|&(t, _)| now - t <= window);
        // A second think in the same game turn keeps the heal already
        // expected (the action has not been taken yet).
        if now > self.turn || !same {
            self.heal = 0;
            self.device_heal = 0;
        }
        self.turn = now;
        self.depth = depth;
        self.hp = hp;
    }

    /// The engine said the last device use failed: it healed nothing.
    pub(crate) fn device_failed(&mut self) {
        self.device_heal = 0;
    }

    /// The largest loss in the window (0: none).
    pub(crate) fn peak(&self) -> i32 {
        self.losses.iter().map(|&(_, l)| l).max().unwrap_or(0)
    }
}

/// At the start of each dungeon think.
pub(crate) fn observe(st: &mut BorgState) {
    let (now, depth, hp, maxhp) = (engine::game_turn(), st.borg.tr(BI_CDEPTH), st.borg.tr(BI_CURHP), st.borg.tr(BI_MAXHP));
    let window = param(Param::blind_damage_window);
    st.borg.damage_watch.step(now, depth, hp, maxhp, window);
}

/// The observed damage: the largest HP loss between two thinks in the
/// window.
pub(crate) fn observed_damage(st: &BorgState) -> i32 {
    st.borg.damage_watch.peak()
}

/// The engine's HEAL_HP: `max(missing * m / 100, base)`, at most the HP
/// missing (effect-handler-attack.c:201-230).
pub(crate) fn heal_hp(missing: i32, base: i32, m: i32) -> i32 {
    if missing <= 0 {
        return 0;
    }
    (missing * m / 100).max(base).min(missing)
}

/// HEAL_HP's (base, m) of a healing item (object.txt), or None.
fn heal_dice(st: &BorgState, tval: u32, sval: i32) -> Option<(i32, i32)> {
    let v = &st.item_val;
    if tval == TV_POTION {
        if sval == v.sv_potion_cure_light { return Some((20, 0)); }
        if sval == v.sv_potion_cure_serious { return Some((40, 0)); }
        if sval == v.sv_potion_cure_critical { return Some((60, 0)); }
        if sval == v.sv_potion_healing { return Some((300, 35)); }
        if sval == v.sv_potion_star_healing { return Some((1200, 0)); }
        if sval == v.sv_potion_life { return Some((5000, 0)); }
    } else if tval == TV_STAFF {
        if sval == v.sv_staff_cure_light { return Some((20, 0)); }
        if sval == v.sv_staff_healing { return Some((300, 35)); }
        if sval == v.sv_staff_holiness { return Some((50, 0)); }
    } else if tval == TV_ROD && sval == v.sv_rod_healing {
        return Some((500, 0));
    }
    None
}

/// The Borg quaffed, used or zapped an item: what it heals, for the next
/// think's loss. Called by the item uses; no key, no draw.
pub(crate) fn expect_heal(st: &mut BorgState, tval: u32, sval: i32) {
    if let Some((base, m)) = heal_dice(st, tval, sval) {
        let missing = st.borg.tr(BI_MAXHP) - st.borg.tr(BI_CURHP);
        let healed = heal_hp(missing, base, m);
        if tval == TV_POTION {
            st.borg.damage_watch.heal += healed;
        } else {
            st.borg.damage_watch.device_heal += healed;
        }
    }
}

/// The engine's messages for a staff or rod that did not act: a failed roll
/// ("You failed to use the staff properly.", "You failed to zap the rod
/// properly.", cmd-obj.c:66-93), no charge ("The staff has no charges
/// left.", cmd-obj.c:83) or still charging ("That rod is still charging.",
/// cmd-obj.c:852).
pub(crate) fn device_use_failed(msg: &[u8]) -> bool {
    msg == b"You failed to use the staff properly."
        || msg == b"You failed to zap the rod properly."
        || msg.ends_with(b"has no charges left.")
        || msg == b"That rod is still charging."
}

/// Every message (`borg_parse_msg`): a device that did not act healed
/// nothing.
pub(crate) fn device_message(st: &mut BorgState, msg: &[u8]) {
    if device_use_failed(msg) {
        st.borg.damage_watch.device_failed();
    }
}

/// `blind_heal_rounds` is on, the Borg is blind and, with the observed damage
/// `d` a think, its HP lasts at most that many rounds.
pub(crate) fn threatened(rounds: i32, blind: bool, hp: i32, d: i32) -> bool {
    rounds > 0 && blind && d > 0 && hp <= rounds.saturating_mul(d)
}

/// The order of the blind heal's options, by what each heals now (`heals`,
/// the engine's HEAL_HP for the HP missing): first, in ascending order, those
/// that cover the observed damage `d`; then, when none of those acts, the
/// others from the largest down. Indices into `heals`.
pub(crate) fn heal_order(heals: &[i32], d: i32) -> Vec<usize> {
    let mut covers: Vec<usize> = (0..heals.len()).filter(|&i| heals[i] >= d).collect();
    covers.sort_by_key(|&i| (heals[i], i));
    let mut short: Vec<usize> = (0..heals.len()).filter(|&i| heals[i] < d).collect();
    short.sort_by_key(|&i| (std::cmp::Reverse(heals[i]), i));
    covers.extend(short);
    covers
}

/// What the blind heal decides from what each option heals now (`heals`,
/// -1 for one it cannot or may not use), the observed damage `d` and the HP:
/// the best heal; whether an escape comes first (no heal outlasts the next
/// round, `d >= hp + best`); the options to try, in `heal_order`.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct BlindChoice {
    pub best: i32,
    pub escape_first: bool,
    pub order: Vec<usize>,
}

pub(crate) fn blind_choice(heals: &[i32], d: i32, hp: i32) -> BlindChoice {
    let best = heals.iter().copied().max().unwrap_or(-1).max(0);
    let order = heal_order(heals, d).into_iter().filter(|&i| heals[i] >= 0).collect();
    BlindChoice { best, escape_first: d >= hp.saturating_add(best), order }
}

/// The ez-heal reserve of `borg_heal`'s "Fixing Confusion/Blind" (the
/// Potions of *Healing* and Life): HP down at least
/// `caution_blind_confused_star_loss`, or the danger above the HP times
/// `caution_blind_confused_danger_multiplier` with more than
/// `caution_blind_confused_min_loss` down.
pub(crate) fn star_heal_allowed(hp_down: i32, danger: i32, hp: i32, star_loss: i32, multiplier: i32, min_loss: i32) -> bool {
    hp_down >= star_loss || (danger > hp.saturating_mul(multiplier) && hp_down > min_loss)
}

/// One option of the blind heal: its name (the note), the item, and whether
/// its reserve allows it now.
struct HealOption {
    name: &'static str,
    tval: u32,
    sval: i32,
    allowed: bool,
}

/// `borg_heal`'s first check (`blind_heal_rounds`): blind and threatened,
/// escape when no heal it may use outlasts the next round, else heal (the
/// cheapest heal that covers the observed damage, else the largest). False
/// when it does not apply or nothing acted: the blindness cure and the
/// Healing Levels follow.
pub(crate) fn blind_heal(st: &mut BorgState) -> bool {
    use crate::borg_inventory::borg_slot;
    use crate::borg_item_use::{borg_activate_item, borg_quaff_potion, borg_use_staff_fail, borg_zap_rod, rod_fires, staff_fires};

    let rounds = param(Param::blind_heal_rounds);
    let blind = st.borg.tr(BI_ISBLIND) != 0;
    let hp = st.borg.tr(BI_CURHP);
    let d = observed_damage(st);
    if !threatened(rounds, blind, hp, d) {
        return false;
    }
    let missing = st.borg.tr(BI_MAXHP) - hp;
    // Review of #1716, finding 3: the emergency heals count too, each behind
    // its own reserve, so a Borg that carries one does not teleport for want
    // of a heal.
    let star = star_heal_allowed(
        missing,
        d,
        hp,
        param(Param::caution_blind_confused_star_loss),
        param(Param::caution_blind_confused_danger_multiplier),
        param(Param::caution_blind_confused_min_loss),
    );
    let v = &st.item_val;
    let options = [
        HealOption { name: "Cure Light Wounds", tval: TV_POTION, sval: v.sv_potion_cure_light, allowed: true },
        HealOption { name: "Staff of Cure Light Wounds", tval: TV_STAFF, sval: v.sv_staff_cure_light, allowed: true },
        HealOption { name: "Cure Serious Wounds", tval: TV_POTION, sval: v.sv_potion_cure_serious, allowed: true },
        HealOption { name: "Cure Critical Wounds", tval: TV_POTION, sval: v.sv_potion_cure_critical, allowed: true },
        HealOption { name: "Staff of Healing", tval: TV_STAFF, sval: v.sv_staff_healing, allowed: true },
        // HEAL_HP 500, no CURE:BLIND (object.txt): it heals, the blindness stays.
        HealOption { name: "Rod of Healing", tval: TV_ROD, sval: v.sv_rod_healing, allowed: true },
        // The blind chain's reserve (`caution_blind_heal_loss`).
        HealOption { name: "Healing", tval: TV_POTION, sval: v.sv_potion_healing, allowed: missing >= param(Param::caution_blind_heal_loss) },
        HealOption { name: "*Healing*", tval: TV_POTION, sval: v.sv_potion_star_healing, allowed: star },
        HealOption { name: "Life", tval: TV_POTION, sval: v.sv_potion_life, allowed: star },
    ];
    // What each usable option heals now (-1: absent, would not fire, or held
    // back by its reserve).
    let mut heals = Vec::with_capacity(options.len());
    for o in &options {
        let usable = o.allowed
            && match o.tval {
                TV_STAFF => staff_fires(st, o.sval),
                TV_ROD => rod_fires(st, o.sval),
                _ => borg_slot(st, o.tval as i32, o.sval) >= 0,
            };
        heals.push(if usable { heal_dice(st, o.tval, o.sval).map_or(0, |(b, m)| heal_hp(missing, b, m)) } else { -1 });
    }
    let choice = blind_choice(&heals, d, hp);
    borg_note(st, &format!("# Blind: observed damage {d} a think, HP {hp}, best heal {}: heal first ({rounds} rounds, #1714)", choice.best));
    if choice.escape_first {
        // No heal outlasts the next round: an escape that works blind.
        if borg_use_staff_fail(st, st.item_val.sv_staff_teleportation) {
            borg_note(st, "# Blind: no heal outlasts the next round: Staff of Teleportation (#1714)");
            return true;
        }
        let tele = st.act.tele_long;
        if borg_activate_item(st, tele) {
            borg_note(st, "# Blind: no heal outlasts the next round: teleport activation (#1714)");
            return true;
        }
    }
    for i in choice.order {
        let (name, tval, sval) = (options[i].name, options[i].tval, options[i].sval);
        let used = match tval {
            TV_STAFF => borg_use_staff_fail(st, sval),
            TV_ROD => borg_zap_rod(st, sval),
            _ => borg_quaff_potion(st, sval),
        };
        if used {
            borg_note(st, &format!("# Blind: healing with {name} ({} HP) against {d} a think (#1714)", heals[i]));
            return true;
        }
    }
    false
}

/// The danger the rest of `borg_heal` reads (its confusion and blindness
/// cures, its Healing Levels; review of #1716, finding 4) while blind with
/// `blind_heal_rounds` on and some damage observed: the observed damage, not
/// the fear sum (pinned at `danger_maximum` by unseen monsters).
pub(crate) fn heal_level_danger(st: &BorgState, danger: i32) -> i32 {
    let d = observed_damage(st);
    if param(Param::blind_heal_rounds) > 0 && st.borg.tr(BI_ISBLIND) != 0 && d > 0 {
        d
    } else {
        danger
    }
}

/// The danger a Rod of Curing is judged against (#1712): blind with some
/// damage observed, the observed damage (the danger sum cannot see the
/// attackers); otherwise the danger. No loss in the window means the damage
/// is unknown, not 0 (re-review of #1716: the first blind think after a reset
/// would otherwise let the rod take a heal's place), so the danger stands, as
/// in `heal_level_danger`.
pub(crate) fn rod_danger(st: &BorgState, danger: i32) -> i32 {
    let d = observed_damage(st);
    if st.borg.tr(BI_ISBLIND) != 0 && d > 0 { d } else { danger }
}

/// Review of #1716, finding 2: the Rod of Curing restores no HP, so where it
/// would take a potion's place it is used only when the Borg outlasts the
/// next round without a heal: the danger below the HP.
pub(crate) fn rod_survives(danger: i32, hp: i32) -> bool {
    danger < hp
}

/// A blow at `blow_turn` (0: none) on `blow_at`, within `turns` of `now`,
/// with the Borg still at `at`.
pub(crate) fn unseen_blow_here(now: i32, blow_turn: i32, turns: i32, at: (i32, i32), blow_at: (i32, i32)) -> bool {
    blow_turn > 0 && now >= blow_turn && now - blow_turn <= turns && at == blow_at
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_loss_counts_the_heal_the_borg_used() {
        let mut w = DamageWatch::default();
        w.step(100, 16, 150, 206, 30);
        assert_eq!(w.peak(), 0, "the first think has nothing to compare");
        // Cure Light Wounds (20) then 32 HP of blows: 150 + 20 - 32 = 138.
        w.heal = 20;
        w.step(110, 16, 138, 206, 30);
        assert_eq!(w.losses, vec![(110, 32)]);
        // A heal past the maximum counts only up to it.
        // 138 + 100 counts as 206.
        w.heal = 100;
        w.step(120, 16, 200, 206, 30);
        assert_eq!(w.losses.last(), Some(&(120, 6)));
        assert_eq!(w.peak(), 32, "the peak, not the mean (owner, 2026-12-02)");
        // HP gained beyond the heal is no loss.
        w.step(130, 16, 206, 206, 30);
        assert_eq!(w.losses.last(), Some(&(130, 0)));
    }

    #[test]
    fn the_window_and_the_level_bound_the_record() {
        let mut w = DamageWatch::default();
        w.step(100, 16, 200, 206, 30);
        w.step(110, 16, 150, 206, 30);
        assert_eq!(w.peak(), 50);
        w.step(120, 16, 150, 206, 30);
        w.step(130, 16, 150, 206, 30);
        w.step(141, 16, 150, 206, 30);
        assert_eq!(w.peak(), 0, "the 50 fell out of the 30-turn window");
        w.step(150, 16, 100, 206, 30);
        assert_eq!(w.peak(), 50);
        w.step(160, 15, 100, 206, 30);
        assert_eq!(w.peak(), 0, "a new level starts over");
        w.step(200, 15, 50, 206, 30);
        assert_eq!(w.peak(), 0, "a gap longer than the window starts over");
    }

    #[test]
    fn a_second_think_in_the_same_turn_keeps_the_expected_heal() {
        let mut w = DamageWatch::default();
        w.step(100, 5, 50, 100, 30);
        w.heal = 40;
        w.step(100, 5, 50, 100, 30);
        assert_eq!(w.heal, 40);
        assert!(w.losses.is_empty());
        w.step(110, 5, 70, 100, 30);
        assert_eq!(w.losses, vec![(110, 20)]);
        assert_eq!(w.heal, 0);
    }

    #[test]
    fn heal_hp_is_the_engine_formula() {
        assert_eq!(heal_hp(183, 60, 0), 60, "Cure Critical Wounds");
        assert_eq!(heal_hp(10, 60, 0), 10, "capped by the HP missing");
        assert_eq!(heal_hp(1000, 300, 35), 350, "Healing: 35% of the missing HP when larger");
        assert_eq!(heal_hp(400, 300, 35), 300);
        assert_eq!(heal_hp(0, 20, 0), 0);
    }

    #[test]
    fn threatened_counts_rounds_of_the_observed_damage() {
        // The Rogue's think at 23 HP, about 46 lost the think before.
        assert!(threatened(3, true, 23, 46));
        assert!(threatened(3, true, 138, 46), "three rounds of 46");
        assert!(!threatened(3, true, 139, 46));
        assert!(!threatened(0, true, 23, 46), "0: off (today's play)");
        assert!(!threatened(3, false, 23, 46), "sighted");
        assert!(!threatened(3, true, 23, 0), "nothing observed");
    }

    #[test]
    fn the_cheapest_heal_that_covers_the_damage_comes_first() {
        // Cure Light 20, its staff (absent), Cure Serious 40, Cure Critical 60,
        // Staff of Healing (absent).
        let heals = [20, -1, 40, 60, -1];
        assert_eq!(heal_order(&heals, 46)[0], 3, "Cure Critical, not Cure Serious, against 46");
        assert_eq!(heal_order(&heals, 30)[0], 2, "Cure Serious covers 30");
        assert_eq!(heal_order(&heals, 10)[0], 0, "Cure Light covers 10");
        // Nothing covers 75: the largest first.
        assert_eq!(&heal_order(&heals, 75)[..3], &[3, 2, 0]);
        // Without Cure Critical, Cure Serious is the largest left.
        assert_eq!(heal_order(&[20, -1, 40, -1, -1], 46)[0], 2);
    }

    /// Review of #1716, finding 1: a staff that failed healed nothing, so its
    /// heal does not turn into made-up damage (100 HP, a 60 HP staff fails,
    /// 10 HP of blows: the loss is 10, not 70).
    #[test]
    fn a_failed_device_heal_is_no_damage() {
        let mut st = BorgState::default();
        st.borg.damage_watch.step(100, 16, 100, 206, 30);
        st.borg.damage_watch.device_heal = 60;
        device_message(&mut st, b"You failed to use the staff properly.");
        st.borg.damage_watch.step(110, 16, 90, 206, 30);
        assert_eq!(st.borg.damage_watch.peak(), 10);
        // A staff that acted heals: 90 + 60 - 100 = 50 of blows.
        st.borg.damage_watch.device_heal = 60;
        st.borg.damage_watch.step(120, 16, 100, 206, 30);
        assert_eq!(st.borg.damage_watch.losses.last(), Some(&(120, 50)));
        // A potion cannot fail: the message does not touch it.
        st.borg.damage_watch.heal = 40;
        device_message(&mut st, b"You failed to zap the rod properly.");
        assert_eq!(st.borg.damage_watch.heal, 40);
        for msg in [
            &b"You failed to use the staff properly."[..],
            b"You failed to zap the rod properly.",
            b"The staff has no charges left.",
            b"That rod is still charging.",
        ] {
            assert!(device_use_failed(msg), "{}", String::from_utf8_lossy(msg));
        }
        assert!(!device_use_failed(b"You failed to pick the lock."));
        assert!(!device_use_failed(b"You feel better."));
    }

    /// Review of #1716, finding 2: the Rod of Curing heals nothing, so it
    /// takes a potion's place only when the Borg outlasts the next round
    /// without a heal. Blind, the danger it is judged against is the
    /// observed damage, not the capped fear sum.
    #[test]
    fn the_rod_goes_first_only_when_the_borg_survives_without_a_heal() {
        use crate::borg_headers::borg_trait_h::BI_MAX;
        let mut st = BorgState::default();
        st.borg.trait_ = vec![0; BI_MAX as usize];
        assert!(!rod_survives(50, 30), "30 HP against 50: the potion, not the rod");
        assert!(rod_survives(20, 30));
        assert_eq!(rod_danger(&st, 50), 50, "sighted: the danger itself");
        st.borg.trait_[BI_ISBLIND as usize] = 1;
        st.borg.damage_watch.losses = vec![(100, 50)];
        assert_eq!(rod_danger(&st, 2000), 50, "blind: the observed damage, not the cap");
        st.borg.trait_[BI_CURHP as usize] = 30;
        assert!(!rod_survives(rod_danger(&st, 2000), st.borg.tr(BI_CURHP)));
        st.borg.trait_[BI_CURHP as usize] = 60;
        assert!(rod_survives(rod_danger(&st, 2000), st.borg.tr(BI_CURHP)));
    }

    /// Re-review of #1716, P1: on the first blind think after a reset (no loss
    /// observed yet) the damage is unknown, not 0. HP 30 against a danger of
    /// 50: the heal, not the rod. A window of zero losses is no evidence
    /// either.
    #[test]
    fn a_cold_start_keeps_the_danger_for_the_rod() {
        use crate::borg_headers::borg_trait_h::BI_MAX;
        let mut st = BorgState::default();
        st.borg.trait_ = vec![0; BI_MAX as usize];
        st.borg.trait_[BI_ISBLIND as usize] = 1;
        st.borg.trait_[BI_CURHP as usize] = 30;
        assert!(st.borg.damage_watch.losses.is_empty());
        assert_eq!(rod_danger(&st, 50), 50);
        assert!(!rod_survives(rod_danger(&st, 50), st.borg.tr(BI_CURHP)));
        st.borg.damage_watch.losses = vec![(100, 0), (110, 0)];
        assert_eq!(rod_danger(&st, 50), 50);
        assert!(!rod_survives(rod_danger(&st, 50), st.borg.tr(BI_CURHP)));
        // Some damage observed: that is the danger (20 < 30: the rod).
        st.borg.damage_watch.losses.push((120, 20));
        assert!(rod_survives(rod_danger(&st, 50), st.borg.tr(BI_CURHP)));
    }

    /// Review of #1716, finding 3: a carried Potion of Healing the reserve
    /// allows is a heal that outlasts the round, so no teleport comes first;
    /// held back by its reserve, it is no heal.
    #[test]
    fn an_allowed_emergency_heal_prevents_the_escape() {
        // CLW, CLW staff, CSW, CCW, Staff of Healing, Rod of Healing, Healing,
        // *Healing*, Life: only the Potion of Healing (300) is carried.
        let mut heals = [-1; 9];
        heals[6] = 300;
        let c = blind_choice(&heals, 100, 30);
        assert!(!c.escape_first, "300 outlasts 100 against 30 HP");
        assert_eq!(c.order, vec![6]);
        assert_eq!(c.best, 300);
        heals[6] = -1; // held back (caution_blind_heal_loss) or absent
        let c = blind_choice(&heals, 100, 30);
        assert!(c.escape_first);
        assert!(c.order.is_empty());
        // The Rod of Healing (500) too, before a CCW that cannot cover 100.
        let mut heals = [-1; 9];
        heals[3] = 60;
        heals[5] = 500;
        let c = blind_choice(&heals, 100, 30);
        assert!(!c.escape_first);
        assert_eq!(c.order, vec![5, 3]);
        // The ez-heal reserve as borg_heal's "Fixing Confusion/Blind".
        assert!(star_heal_allowed(400, 0, 100, 400, 3, 100), "HP down at the star loss");
        assert!(star_heal_allowed(150, 301, 100, 400, 3, 100), "danger above 3x HP, 150 down");
        assert!(!star_heal_allowed(150, 300, 100, 400, 3, 100));
        assert!(!star_heal_allowed(100, 301, 100, 400, 3, 100), "not more than the minimum down");
    }

    #[test]
    fn only_a_recent_blow_on_this_square_is_adjacent() {
        assert!(unseen_blow_here(1000, 995, 20, (5, 5), (5, 5)));
        assert!(!unseen_blow_here(1000, 975, 20, (5, 5), (5, 5)), "too old");
        assert!(!unseen_blow_here(1000, 995, 20, (6, 5), (5, 5)), "the Borg moved");
        assert!(!unseen_blow_here(1000, 0, 20, (5, 5), (5, 5)), "no blow yet");
    }
}
