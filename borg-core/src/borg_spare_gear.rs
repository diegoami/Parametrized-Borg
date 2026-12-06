//! Compare known loadouts and melee swap roles before disposing of spares.
use crate::borg_headers::borg_item_h::borg_item;
use crate::borg_headers::borg_trait_h::*;
use crate::borg_item::{inven_wield, quiver_start};
use crate::headers::list_player_flags_h::PF_FAST_SHOT;
use crate::headers::list_tvals_h::*;
use crate::headers::list_object_modifiers_h::OBJ_MOD_SHOTS;
use crate::headers::list_stats_h::{OBJ_MOD_WIS, STAT_WIS};
use crate::headers::list_object_flags_h::{
    OF_AFRAID, OF_AGGRAVATE, OF_DRAIN_EXP, OF_FEATHER, OF_FRAGILE, OF_IMPAIR_HP, OF_IMPAIR_MANA, OF_NO_FUEL, OF_NO_TELEPORT, OF_STICKY,
};
use crate::{engine, state::BorgState};

pub(crate) fn equipment_slot(item: &borg_item) -> Option<usize> {
    match u32::from(item.tval) {
        TV_HAFTED | TV_POLEARM | TV_SWORD | TV_BOW | TV_SOFT_ARMOR | TV_HARD_ARMOR
        | TV_DRAG_ARMOR | TV_CLOAK | TV_SHIELD | TV_HELM | TV_CROWN | TV_GLOVES
        | TV_BOOTS => usize::try_from(crate::borg_inventory::borg_wield_slot(item)).ok(),
        _ => None,
    }
}

fn other_properties_cover(worn: &borg_item, spare: &borg_item) -> bool {
    properties_cover(worn, spare, &[])
}

fn properties_cover(worn: &borg_item, spare: &borg_item, other_slots: &[&borg_item]) -> bool {
    // Keep a visible situational advantage even when another slot supplies it today.
    // A different brand, slay, resistance, or modifier can matter after another swap.
    let mut benefits = spare.flags;
    for flag in [OF_IMPAIR_HP, OF_IMPAIR_MANA, OF_AFRAID, OF_NO_TELEPORT, OF_AGGRAVATE, OF_DRAIN_EXP, OF_STICKY, OF_FRAGILE] {
        if engine::flag_has(&worn.flags, flag as i32) && !engine::flag_has(&spare.flags, flag as i32) {
            return false;
        }
        let bit = (flag as i32 - engine::FLAG_START) as usize;
        benefits[bit / 8] &= !(1 << (bit % 8));
    }
    worn.flags.iter().zip(benefits).all(|(have, need)| have & need == need)
        && worn.modifiers.iter().zip(&spare.modifiers).all(|(have, need)| have >= need)
        && worn.el_info.iter().zip(&spare.el_info).enumerate().all(|(index, (have, need))| {
            have.res_level >= need.res_level || (have.res_level >= 0 && other_slots.iter()
                .any(|item| item.el_info[index].res_level >= need.res_level))
        })
}

pub(crate) fn known_properties_cover(worn: &borg_item, spare: &borg_item) -> bool {
    properties_and_attack_cover(worn, spare, &[])
}

fn properties_and_attack_cover(worn: &borg_item, spare: &borg_item, other_slots: &[&borg_item]) -> bool {
    properties_cover(worn, spare, other_slots)
        && worn.brands.iter().zip(&spare.brands).all(|(have, need)| *have || !*need)
        && worn.slays.iter().zip(&spare.slays).all(|(have, need)| have >= need)
}

#[derive(Debug, PartialEq, Eq)]
struct Kit {
    ammunition: i32,
    measures: [i64; 9],
}

impl Kit {
    fn observe(st: &BorgState) -> Self {
        let tr = |trait_| st.borg.tr(trait_);
        let wield = inven_wield() as usize;
        let bow = &st.items.items[wield + 1];
        let melee = Melee::observe(st);
        // player-attack.c:chance_of_melee_hit_base, chance_of_missile_hit_base,
        // hit_chance (89–142, 196–219). At any fixed target AC, hit probability
        // is monotone in the attack rating. Compare rating and damage
        // independently so a low-AC/high-AC tradeoff always survives.
        let launcher_hit = tr(BI_THB) + 3 * (tr(BI_TOHIT) + tr(BI_BTOHIT));
        let shots = if bow.iqty == 0 { 0 } else if tr(BI_HEAVYBOW) != 0 { 10 } else {
            // player-calcs.c:2264–2287, shots per turn in tenths.
            let modifiers: i32 = st.items.items[wield..quiver_start() as usize].iter()
                .filter(|item| item.iqty > 0)
                .map(|item| i32::from(item.modifiers[OBJ_MOD_SHOTS as usize])).sum();
            let class_shots = if engine::player_has(PF_FAST_SHOT) { tr(BI_CLEVEL) / 3 } else { 0 };
            (10 + modifiers + class_shots).max(10)
        };
        let ammunition = tr(BI_AMMO_TVAL);
        let launcher_rate = i64::from(tr(BI_AMMO_POWER)) * i64::from(shots);
        let launcher_damage = i64::from((tr(BI_AMMO_SIDES) + 1 + 2 * tr(BI_BTODAM)).max(0)) * launcher_rate;
        let room = tr(BI_CARRY) / 2 - tr(BI_WEIGHT);
        let shortfall = (crate::borg_town_utility::departure_room().weight - i64::from(room)).max(0);
        let spell_armor: i32 = st.items.items[wield + 6..quiver_start() as usize].iter()
            .filter(|item| item.iqty > 0).map(|item| i32::from(item.weight)).sum();
        let mana_penalty = if engine::class_total_spells() > 0 {
            ((spell_armor - engine::class_spell_weight()) / 10).max(0)
        } else { 0 };
        Self {
            ammunition,
            measures: [
                i64::from(tr(BI_ARMOR)), i64::from(tr(BI_SPEED)), -shortfall,
                melee.damage(1), i64::from(melee.hit),
                launcher_damage, launcher_rate, i64::from(launcher_hit),
                -i64::from(mana_penalty),
            ],
        }
    }

    fn dominates(&self, other: &Self) -> bool {
        self.ammunition == other.ammunition
            && self.measures != other.measures
            && self.measures.iter().zip(other.measures).all(|(have, need)| *have >= need)
    }
}

struct Melee {
    dice: i32,
    bonus: i32,
    blows: i32,
    hit: i32,
    armor: i32,
    speed: i32,
    saving_throw: i32,
}

impl Melee {
    fn observe(st: &BorgState) -> Self {
        let tr = |trait_| st.borg.tr(trait_);
        let weapon = &st.items.items[inven_wield() as usize];
        Self {
            dice: tr(BI_WDD) * (tr(BI_WDS) + 1),
            bonus: 2 * (tr(BI_TODAM) + tr(BI_WTODAM)),
            blows: if weapon.iqty == 0 || tr(BI_HEAVYWEPON) != 0 { 100 }
                else { crate::borg_trait::borg_calc_blows_hundredths(st, weapon) },
            hit: tr(BI_THN) + 3 * (tr(BI_TOHIT) + tr(BI_WTOHIT)),
            armor: tr(BI_ARMOR),
            speed: tr(BI_SPEED),
            saving_throw: tr(BI_SAV),
        }
    }

    // player-attack.c:melee_damage and py_attack_real (480–495, 786–828).
    // Standard combat multiplies the dice, then adds flat damage. Use twice
    // the mean per blow to keep half points, before criticals and accuracy.
    fn per_blow(&self, multiplier: i32) -> i32 {
        (self.dice * multiplier + self.bonus).max(0)
    }

    fn damage(&self, multiplier: i32) -> i64 {
        i64::from(self.per_blow(multiplier)) * i64::from(self.blows)
    }
}

pub(crate) fn melee_weapon(item: &borg_item) -> bool {
    item.iqty > 0 && matches!(u32::from(item.tval), TV_HAFTED | TV_POLEARM | TV_SWORD)
}

fn known_gear(item: &borg_item) -> bool {
    item.iqty > 0 && item.aware && item.ident && !item.cursed && !item.curses.contains(&true)
}

fn known_melee(item: &borg_item) -> bool {
    melee_weapon(item) && known_gear(item)
}

/// Compare worn gear and alternatives that will still be available after
/// disposal. For Home cleanup, also consider durable alternatives in Home.
fn redundant_melee(st: &mut BorgState, spare_slot: usize, at_home: bool) -> bool {
    use crate::headers::list_options_h::OPT_birth_percent_damage;
    let wield = inven_wield() as usize;
    let worn = st.items.items[wield];
    let spare = if at_home { st.store.shops[crate::borg_store::BORG_HOME].ware[spare_slot] }
        else { st.items.items[spare_slot] };
    if !known_melee(&spare) || spare.art_idx != 0 || spare.activ_idx != 0
        || !known_melee(&worn) || engine::player_opt(OPT_birth_percent_damage)
    {
        return false;
    }
    use crate::headers::object_h::EL_INFO_IGNORE;
    let covers = |candidate: &borg_item| {
        known_melee(candidate) && candidate.weight <= spare.weight
            && other_properties_cover(candidate, &spare)
            && candidate.el_info.iter().zip(&spare.el_info)
                .all(|(have, need)| u32::from(need.flags & !have.flags) & EL_INFO_IGNORE == 0)
            && candidate.brands.iter().zip(&spare.brands).all(|(have, need)| *have || !*need)
            && candidate.slays.iter().zip(&spare.slays).all(|(&have, &need)| need <= 1 || have > 1)
    };
    let candidates: Vec<_> = st.items.items[..wield].iter().enumerate()
        .filter(|(slot, item)| (at_home || *slot != spare_slot) && covers(item))
        .map(|(slot, item)| (Some(slot), *item, at_home || slot < spare_slot))
        .chain(at_home.then(|| &st.store.shops[crate::borg_store::BORG_HOME].ware)
            .into_iter().flatten().enumerate()
            .filter(|(slot, item)| *slot != spare_slot && covers(item))
            .map(|(slot, item)| (None, *item, slot < spare_slot)))
        .chain(covers(&worn).then_some((None, worn, true)))
        .collect();
    if candidates.is_empty() { return false; }

    let borg = st.borg.clone();
    let traits = st.traits.clone();
    let home = st.home.clone();
    let do_spell = std::mem::replace(&mut st.think.do_spell, false);
    let equip = |st: &mut BorgState, item: borg_item| {
        st.items.items[wield] = borg_item { iqty: 1, ..item };
        crate::borg_trait::borg_notice(st, false);
        Melee::observe(st)
    };
    if !at_home { st.items.items[spare_slot].iqty = 0; }
    let redundant = candidates.into_iter().any(|(slot, candidate, preferred_on_tie)| {
        let saved = slot.map(|slot| {
            let item = st.items.items[slot];
            st.items.items[slot].iqty = 0;
            item
        });
        let baseline = equip(st, worn);
        let alternative = equip(st, spare);
        let better = equip(st, candidate);
        if let Some((slot, saved)) = slot.zip(saved) { st.items.items[slot] = saved; }

        // A general-purpose role matters if the primary weapon cannot fill
        // it. Otherwise compare the spare's actual slay and brand roles.
        let general_role = baseline.hit < alternative.hit || baseline.damage(1) < alternative.damage(1);
        let damage_covers = |have, need| better.damage(have) >= alternative.damage(need)
            && (!at_home || better.per_blow(have) >= alternative.per_blow(need));
        let slays_covered = candidate.slays.iter().zip(&spare.slays)
            .all(|(&have, &need)| need <= 1 || damage_covers(have, need));
        let brands_covered = spare.brands.iter().enumerate().all(|(index, &needed)| {
            if !needed { return true; }
            // obj-slays.c:get_monster_brand_multiplier, 323–340.
            let (_, vulnerable, multiplier) = engine::brand_resist_vuln_multiplier(index);
            damage_covers(multiplier, multiplier)
                && (vulnerable == 0 || damage_covers(2 * multiplier, 2 * multiplier))
        });
        // Compare accuracy independently. A low-AC hit rate can hide an
        // accuracy advantage against the tougher members of the same race.
        better.hit >= alternative.hit && better.armor >= alternative.armor
            && better.speed >= alternative.speed && (!general_role || damage_covers(1, 1))
            && slays_covered && brands_covered
            && (candidate.weight < spare.weight || better.hit > alternative.hit
                || better.armor > alternative.armor || better.speed > alternative.speed
                || candidate.slays.iter().zip(&spare.slays).any(|(&have, &need)|
                    need > 1 && better.damage(have) > alternative.damage(need))
                || (better.damage(1), preferred_on_tie) > (alternative.damage(1), false))
    });
    st.items.items[wield] = worn;
    if !at_home { st.items.items[spare_slot] = spare; }
    st.borg = borg;
    st.traits = traits;
    st.home = home;
    st.think.do_spell = do_spell;
    redundant
}

fn armour(item: &borg_item) -> bool {
    matches!(u32::from(item.tval), TV_SOFT_ARMOR | TV_HARD_ARMOR | TV_DRAG_ARMOR
        | TV_CLOAK | TV_SHIELD | TV_HELM | TV_CROWN | TV_GLOVES | TV_BOOTS)
}

// A matched launcher subtype has the same ammunition and base firing
// mechanism. For armour, weight also covers the caster's mana burden.
// #1309: with `observed`, a retained candidate covers by its visible
// properties when it has no known curse.
fn static_gear_covers(
    candidate: &borg_item, spare: &borg_item, other_slots: &[&borg_item], preferred_on_tie: bool, observed: bool,
) -> bool {
    let defence = |item: &borg_item| i32::from(item.ac) + i32::from(item.to_a);
    let launcher = u32::from(spare.tval) == TV_BOW;
    (known_gear(candidate) || observed && observed_gear(candidate)) && (!launcher || candidate.sval == spare.sval && candidate.pval >= spare.pval)
        && candidate.weight <= spare.weight && defence(candidate) >= defence(spare)
        && candidate.to_h >= spare.to_h && candidate.to_d >= spare.to_d
        && properties_and_attack_cover(candidate, spare, other_slots)
        && (preferred_on_tie || candidate.weight < spare.weight || defence(candidate) > defence(spare)
            || candidate.to_h > spare.to_h || candidate.to_d > spare.to_d
            || launcher && candidate.pval > spare.pval)
}

fn redundant_static_gear(st: &BorgState, spare: &borg_item, spare_slot: usize, at_home: bool) -> bool {
    if !known_gear(spare) || spare.art_idx != 0 || spare.activ_idx != 0 {
        return false;
    }
    let Some(slot) = equipment_slot(spare) else { return false; };
    let wield = inven_wield() as usize;
    let other_slots: Vec<_> = if at_home && armour(spare) {
        st.items.items[wield..quiver_start() as usize].iter().enumerate()
            .filter(|(index, item)| wield + index != slot && item.iqty > 0 && !item.cursed)
            .map(|(_, item)| item).collect()
    } else { Vec::new() };
    let beats = |candidate: &borg_item, preferred| {
        candidate.iqty > 0 && equipment_slot(candidate) == Some(slot)
            && static_gear_covers(candidate, spare, &other_slots, preferred, false)
    };
    beats(&st.items.items[slot], true)
        || st.items.items[..wield].iter().enumerate().any(|(index, item)| {
            (at_home || index != spare_slot) && beats(item, at_home || index < spare_slot)
        })
        || (at_home && st.store.shops[crate::borg_store::BORG_HOME].ware.iter().enumerate().any(|(index, item)| {
            index != spare_slot && beats(item, index < spare_slot)
        }))
}

pub(crate) fn redundant_carried_launcher(st: &BorgState, slot: usize) -> bool {
    let spare = &st.items.items[slot];
    u32::from(spare.tval) == TV_BOW && !crate::borg_junk::is_swap(st, slot as i32)
        && redundant_static_gear(st, spare, slot, false)
}

pub(crate) fn redundant_home_gear(st: &mut BorgState, slot: usize) -> bool {
    let spare = st.store.shops[crate::borg_store::BORG_HOME].ware[slot];
    crate::borg_junk::gear_alternatives() == 0 && crate::borg_junk::exploration_first()
        && !crate::borg_town_live::retained_home_gear(st, slot)
        && if melee_weapon(&spare) { redundant_melee(st, slot, true) }
            else { redundant_static_gear(st, &spare, slot, true) }
}

// Stable order for equivalent gear: keep it worn if possible, then at Home
// so it uses no pack space, then in the earliest stack at either location.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum GearLocation {
    Worn(usize),
    Home(usize),
    Pack(usize),
}

fn covered_copies<T>(
    spare: &(GearLocation, T), candidates: &[(GearLocation, T, u8)], quantity: u8, worn_capacity: u8,
    cutoff: usize, covers: impl Fn(&T, &T) -> bool,
) -> u8 {
    let mut better = Vec::new();
    let mut keep = worn_capacity;
    for (location, candidate, copies) in candidates {
        if !covers(candidate, &spare.1) { continue; }
        if covers(&spare.1, candidate) {
            if *location < spare.0 { keep = keep.saturating_sub(*copies); }
        } else if !better.iter().any(|&other| covers(other, candidate) && covers(candidate, other)) {
            better.push(candidate);
            if better.len() == cutoff.max(usize::from(worn_capacity)) { return quantity; }
        }
    }
    // Keep enough equivalent copies to fill the slot(s) at once. Extra
    // copies never count toward releasing the last usable option.
    quantity.saturating_sub(keep)
}

fn ranked_slot(item: &borg_item) -> Option<usize> {
    match u32::from(item.tval) {
        TV_RING | TV_AMULET | TV_DIGGING => usize::try_from(crate::borg_inventory::borg_wield_slot(item)).ok(),
        TV_LIGHT if engine::flag_has(&item.flags, OF_NO_FUEL as i32) => Some(inven_wield() as usize + 5),
        _ => equipment_slot(item),
    }
}

pub(crate) fn can_rank(item: &borg_item) -> bool {
    known_gear(item) && !item.needs_ident && ranked_slot(item).is_some()
}

fn visible_artifact_weapon(item: &borg_item) -> bool {
    // A named weapon can show its dice and bonuses before every rune is
    // known. Use those facts for comparison, and leave wear eligibility
    // to the ordinary identification and curse checks.
    melee_weapon(item) && item.aware && item.art_idx != 0 && item.dd > 0 && item.ds > 0
        && item.to_h > 0 && item.to_d > 0 && !item.cursed && !item.curses.contains(&true)
}

pub(crate) struct GearPlan {
    pub upgrade: Option<(GearLocation, usize)>,
    pub stock: Vec<GearStock>,
}

pub(crate) struct GearStock {
    pub source: GearLocation,
    pub stash: u8,
    pub release: u8,
    /// Review of #1311: the piece improves on the gear worn now. While the
    /// plan's upgrade is not yet worn, it is not released.
    pub beats_worn: bool,
}

#[derive(Clone, Copy)]
struct GearChoice {
    source: GearLocation,
    item: borg_item,
    power: i32,
    lighter: bool,
    backup: bool,
    wearable: bool,
    /// #1309: retained gear that is not fully known. It ranks as a backup
    /// and covers by its visible properties, but the plan never wears,
    /// stores or releases it.
    observed: bool,
    /// Review of #1314: false for a partly known artifact under randarts.
    /// Its visible properties cover nothing, even while it is worn.
    trusted: bool,
}

/// The known benefits any of `items` gives, as one item. Drawbacks are left
/// out, so a kept piece's curse never makes a candidate look distinct.
fn combined_properties<'a>(items: impl Iterator<Item = &'a borg_item>) -> borg_item {
    let mut combined = crate::borg_item::blank_item();
    for item in items {
        for (have, gives) in combined.flags.iter_mut().zip(&item.flags) { *have |= gives; }
        for (have, gives) in combined.modifiers.iter_mut().zip(&item.modifiers) { *have = (*have).max(*gives); }
        for (have, gives) in combined.el_info.iter_mut().zip(&item.el_info) {
            have.res_level = have.res_level.max(gives.res_level);
            have.flags |= gives.flags;
        }
        for (have, gives) in combined.brands.iter_mut().zip(&item.brands) { *have |= gives; }
        for (have, gives) in combined.slays.iter_mut().zip(&item.slays) { *have = (*have).max(*gives); }
    }
    for flag in [OF_IMPAIR_HP, OF_IMPAIR_MANA, OF_AFRAID, OF_NO_TELEPORT, OF_AGGRAVATE, OF_DRAIN_EXP, OF_STICKY, OF_FRAGILE] {
        let bit = (flag as i32 - engine::FLAG_START) as usize;
        combined.flags[bit / 8] &= !(1 << (bit % 8));
    }
    combined
}

/// #1316: a resist or protection `item` gives that neither `kept` nor
/// `kit` (the worn equipment, every slot) gives: an element's resistance,
/// Free Action, See Invisible, Hold Life, protection from blindness or
/// confusion, or telepathy.
fn adds_protection(kept: &borg_item, kit: &borg_item, item: &borg_item) -> bool {
    use crate::headers::list_object_flags_h::{OF_FREE_ACT, OF_HOLD_LIFE, OF_PROT_BLIND, OF_PROT_CONF, OF_SEE_INVIS, OF_TELEPATHY};
    let resist = item.el_info.iter().enumerate().any(|(element, gives)| gives.res_level > 0
        && gives.res_level > kept.el_info[element].res_level.max(kit.el_info[element].res_level));
    resist || [OF_FREE_ACT, OF_SEE_INVIS, OF_HOLD_LIFE, OF_PROT_BLIND, OF_PROT_CONF, OF_TELEPATHY].iter().any(|&flag| {
        let has = |it: &borg_item| engine::flag_has(&it.flags, flag as i32);
        has(item) && !has(kept) && !has(kit)
    })
}

/// #1310: `extra` further backups beyond the regular `capacity` stay only
/// when each supplies a known property that no worn piece and no better
/// kept backup gives, and only at Home, or in the pack while Home has room
/// to store it (`home_room`). #1316: with `protections`, the worn kit, an
/// extra that adds a protection nothing kept or worn gives does not count
/// against `extra`.
#[cfg(test)]
fn backup_counts(choices: &[GearChoice], worn: &[usize], capacity: usize, extra: usize, home_room: bool,
    protections: Option<&borg_item>) -> Vec<u8> {
    backup_plan(choices, worn, capacity, extra, home_room, protections).0
}

/// `backup_counts`, and the choice the lighter-alternative role picked (#1416
/// rereview: the cap keeps that role).
fn backup_plan(choices: &[GearChoice], worn: &[usize], capacity: usize, extra: usize, home_room: bool,
    protections: Option<&borg_item>) -> (Vec<u8>, Option<usize>) {
    let mut lighter_pick = None;
    let mut keep = vec![0; choices.len()];
    for &index in worn {
        keep[index] += 1;
    }
    let mut ranked: Vec<_> = (0..choices.len()).filter(|&index| choices[index].backup).collect();
    let nothing = crate::borg_item::blank_item();
    ranked.sort_by_key(|&i| {
        // Review of #1314: an untrusted worn piece covers nothing.
        let distinct = capacity == 1 && worn.iter().any(|&w| choices[w].item.iqty > 0
            && !known_properties_cover(if choices[w].trusted { &choices[w].item } else { &nothing }, &choices[i].item));
        // A stealth cloak is an alternate exploration kit. Keep the best
        // cloak for that use when the primary supplies no stealth.
        let stealth = crate::headers::list_object_modifiers_h::OBJ_MOD_STEALTH as usize;
        let stealth_backup = distinct && u32::from(choices[i].item.tval) == TV_CLOAK
            && choices[i].item.modifiers[stealth] > 0
            && worn.iter().all(|&w| !choices[w].trusted || choices[w].item.modifiers[stealth] <= 0);
        (std::cmp::Reverse(stealth_backup), std::cmp::Reverse(distinct), std::cmp::Reverse(choices[i].power), choices[i].source)
    });
    let mut regular = Vec::new();
    for &index in &ranked {
        if capacity == 1 && worn.iter().any(|&i| crate::borg_town_home::same_variant(&choices[i].item, &choices[index].item)
            && choices[i].item.iqty > 0) { continue; }
        let copies = usize::from(choices[index].item.iqty - keep[index]).min(capacity - regular.len());
        keep[index] += copies as u8;
        regular.extend(std::iter::repeat_n(index, copies));
        if regular.len() == capacity { break; }
    }
    if capacity == 1 {
        // Require a pound of relief. Compare with both selected pieces
        // so an already-light runner-up fills the role.
        let light_limit = worn.iter().chain(&regular).map(|&i| choices[i].item.weight)
            .min().unwrap_or(0).saturating_sub(10);
        if let Some(index) = ranked.iter().copied().find(|&i| keep[i] == 0 && choices[i].lighter
            && choices[i].item.weight <= light_limit)
        {
            keep[index] = 1;
            lighter_pick = Some(index);
        }
    }
    let mut extras = 0;
    for &index in &ranked {
        let capped = extras >= extra;
        if capped && protections.is_none() { break; }
        let item = &choices[index].item;
        let at_home = matches!(choices[index].source, GearLocation::Home(_));
        // Review of #1314: a property counts as covered when any kept piece
        // gives it, so test the combined coverage of the kept gear.
        // Review of #1314: an untrusted piece stays worn or kept but covers nothing.
        let kept = (0..choices.len()).filter(|&kept| kept != index && keep[kept] > 0 && choices[kept].item.iqty > 0
                && choices[kept].trusted)
            .map(|kept| &choices[kept].item);
        let combined = combined_properties(kept);
        let covered = known_properties_cover(&combined, item);
        let protection = protections.is_some_and(|kit| adds_protection(&combined, kit, item));
        if keep[index] == 0 && !covered && (at_home || home_room) && (!capped || protection) {
            keep[index] = 1;
            extras += usize::from(!protection);
        }
    }
    (keep, lighter_pick)
}

pub(crate) fn planned_slot(item: &borg_item) -> Option<usize> {
    // A tunnelling tool is not a weapon backup. Fueled lights have their
    // own reserve based on remaining turns.
    ((can_rank(item) || visible_artifact_weapon(item)) && !item.one_ring
        && u32::from(item.tval) != TV_DIGGING).then(|| ranked_slot(item)).flatten()
}

fn protected_gear(st: &BorgState, item: &borg_item, source: GearLocation) -> bool {
    item.art_idx != 0 || item.activ_idx != 0
        || matches!(source, GearLocation::Home(slot) if crate::borg_town_live::retained_home_gear(st, slot))
}

fn observed_gear(item: &borg_item) -> bool {
    item.iqty > 0 && item.aware && !item.cursed && !item.curses.contains(&true)
}

/// #1309: gear the Borg keeps whatever the plan says (worn, an artifact, a
/// known activation or a staged loadout) covers spares by its visible
/// properties, a lower bound on what it gives, even with unknown runes or
/// an untried activation. A known curse still excludes it. Standard
/// artifacts carry at most one hidden curse (artifact.txt: Calris).
/// A retained choice that can count toward the two alternatives an
/// unresolved melee spare needs. Review of #1313: an untrusted piece, a
/// partly known artifact under randarts, counts for nothing, even worn.
fn melee_cover_choice(entry: &GearChoice, kept: u8) -> bool {
    entry.trusted && (can_rank(&entry.item) || visible_artifact_weapon(&entry.item) || entry.observed)
        && (kept > 0 || entry.item.art_idx != 0 || entry.observed)
}

fn retained_cover(st: &BorgState, item: &borg_item, source: GearLocation) -> bool {
    cover_eligible(item, matches!(source, GearLocation::Worn(_)), protected_gear(st, item, source),
        engine::player_opt(crate::headers::list_options_h::OPT_birth_randarts))
}

fn cover_eligible(item: &borg_item, worn: bool, protected: bool, randarts: bool) -> bool {
    // Review of #1313: a random artifact can carry any curse, so with
    // randarts a partly known artifact covers nothing, as in #1311.
    observed_gear(item) && !item.one_ring && u32::from(item.tval) != TV_DIGGING
        && (worn || protected) && !(randarts && item.art_idx != 0)
}

fn uninspected_gear(item: &borg_item) -> bool {
    if !item.aware || item.iqty == 0 || !item.needs_ident || item.art_idx != 0 || item.ego_idx != 0
        || item.cursed || item.curses.contains(&true) || !(armour(item) || melee_weapon(item)) { return false; }
    item.desc.iter().map(|&c| c as u8).skip_while(|&c| c != b'{')
        .take_while(|&c| c != 0).eq(*b"{??}")
}

/// #1308: wearable pack gear whose runes are not all known. The game marks
/// such an item `{??}` (obj-desc.c:541,570). An apparently plain item has
/// the mark only while it carries a rune the player has not learned
/// (obj-knowledge.c:678-746), so the mark is evidence of a hidden property.
/// Artifacts, known activations, known curses, swaps, staged loadouts and
/// inscriptions other than the game's own tags keep their protections.
pub(crate) fn unknown_rune_spare(st: &BorgState, slot: usize) -> bool {
    let item = &st.items.items[slot];
    if item.iqty == 0 || !item.aware || !item.needs_ident || item.art_idx != 0 || item.activ_idx != 0
        || item.one_ring || item.cursed || item.curses.contains(&true) || !wearable_tval(item.tval)
        || crate::borg_junk::is_swap(st, slot as i32)
    {
        return false;
    }
    game_tags_only(&item.desc)
}

/// The tvals `borg_wield_slot` gives an equipment slot.
pub(crate) fn wearable_tval(tval: u8) -> bool {
    matches!(u32::from(tval), TV_SWORD | TV_POLEARM | TV_HAFTED | TV_DIGGING | TV_DRAG_ARMOR | TV_HARD_ARMOR
        | TV_SOFT_ARMOR | TV_SHIELD | TV_CROWN | TV_HELM | TV_BOW | TV_RING | TV_AMULET | TV_LIGHT
        | TV_CLOAK | TV_GLOVES | TV_BOOTS)
}

/// #1308: a shop sale teaches every rune of the item, even when the shop
/// pays nothing (store.c:532-534 and 1948-1952).
pub(crate) fn teaches_on_sale(item: &borg_item) -> bool {
    item.needs_ident && wearable_tval(item.tval)
}

/// The inscription holds only the game's own tags. obj-desc.c:
/// obj_desc_inscrip joins the player's note and those tags with ", "
/// inside one pair of braces.
pub(crate) fn game_tags_only(desc: &[core::ffi::c_char]) -> bool {
    let desc: Vec<u8> = desc.iter().map(|&c| c as u8).take_while(|&c| c != 0).collect();
    let Some(open) = desc.iter().position(|&c| c == b'{') else { return true; };
    let inner = desc[open + 1..].split(|&c| c == b'}').next().unwrap_or(&[]);
    inner.split(|&c| c == b',').all(|tag| matches!(tag.trim_ascii(), b"??" | b"ignore" | b"tried"))
}

/// #1308: keep at most one unknown-rune spare per equipment slot (two for
/// the ring fingers), the best by its visible value. A stack keeps one copy;
/// the engine stacks only identical gear (obj-pile.c:object_similar). The
/// rest leaves at the next safe opportunity.
pub(crate) fn unknown_rune_excess(st: &BorgState, whole_stack: bool) -> Option<crate::borg_junk::SurplusDrop> {
    // Review of #1312: while Identify Rune is usable, `borg_test_stuff`
    // gets its attempt first. The cleanup runs earlier in the dungeon think.
    // Usable means a scroll the Borg can read now (borg_trait.rs adds 1000 to
    // BI_AID for a learned spell; borg_read_scroll needs light, sight, a
    // clear head and memory) or the spell with the mana to cast it now.
    if st.borg.tr(BI_AID) % 1000 > 0 && crate::borg_item_use::can_read_now(st)
        || crate::borg_magic::borg_spell_okay(st, crate::borg_headers::borg_magic_h::IDENTIFY_RUNE)
    {
        return None;
    }
    let pack = inven_wield() as usize;
    let group = |item: &borg_item| (crate::borg_inventory::borg_wield_slot(item), u32::from(item.tval) == TV_DIGGING);
    let spares: Vec<_> = (0..pack).filter(|&slot| unknown_rune_spare(st, slot)).collect();
    let mut keep = vec![0u8; pack];
    let mut groups: Vec<_> = spares.iter().map(|&slot| group(&st.items.items[slot])).collect();
    groups.sort_unstable();
    groups.dedup();
    for key in groups {
        let mut ranked: Vec<_> = spares.iter().copied().filter(|&slot| group(&st.items.items[slot]) == key).collect();
        ranked.sort_by_key(|&slot| {
            let item = &st.items.items[slot];
            (std::cmp::Reverse(item.value), item.weight, slot)
        });
        let capacity = if u32::from(st.items.items[ranked[0]].tval) == TV_RING { 2 } else { 1 };
        for slot in ranked.into_iter().take(capacity) {
            keep[slot] = 1;
        }
    }
    spares.into_iter().find_map(|slot| {
        let quantity = st.items.items[slot].iqty - keep[slot];
        (quantity > 0 && (!whole_stack || keep[slot] == 0))
            .then_some(crate::borg_junk::SurplusDrop { slot, quantity, sell_first: true })
    })
}

pub(crate) fn cleanup_slot(st: &BorgState, item: &borg_item) -> Option<usize> {
    planned_slot(item).or_else(|| {
        uninspected_cleanup_slot(item, st.borg.tr(BI_AID) > 0)
    })
}

fn uninspected_cleanup_slot(item: &borg_item, can_identify: bool) -> Option<usize> {
    (uninspected_gear(item) && (!can_identify || armour(item) && item.iqty > 1))
        .then(|| ranked_slot(item)).flatten()
}

/// #1416: a spare melee weapon stack for the cap.
struct CapEntry {
    copies: u8,
    /// A swap or staged loadout: counted, never released.
    pinned: bool,
    /// The lighter alternative the plan chose (owner: the backup and the
    /// lighter alternative): it keeps its place after the pinned stacks.
    reserved: bool,
    power: i32,
    weight: i32,
    source: GearLocation,
}

/// #1416: how many copies of each stack stay under a cap of `cap` spares.
/// Pinned stacks stay and use the room first; the others follow by power,
/// then the lighter weapon, then the earlier location.
fn cap_spares(entries: &[CapEntry], cap: usize) -> Vec<u8> {
    let mut order: Vec<usize> = (0..entries.len()).collect();
    order.sort_by_key(|&i| (std::cmp::Reverse(entries[i].pinned), std::cmp::Reverse(entries[i].reserved),
        std::cmp::Reverse(entries[i].power), entries[i].weight, entries[i].source));
    let mut room = cap;
    let mut allowed = vec![0u8; entries.len()];
    for i in order {
        let entry = &entries[i];
        allowed[i] = if entry.pinned { entry.copies } else { entry.copies.min(room.min(255) as u8) };
        room = room.saturating_sub(usize::from(allowed[i]));
    }
    allowed
}

pub(crate) fn gear_plan(st: &mut BorgState, slot: usize, include_home: bool) -> GearPlan {
    let pack = inven_wield() as usize;
    let ring = slot == pack + 3;
    let slots = if ring { slot - 1..=slot } else { slot..=slot };
    let capacity = if ring { 2 } else { 1 };
    // borg-reborn-rs (review of #1583, P2): with the carry cost, a Home piece
    // is offered when wearing it is worth more than the speed the kit then
    // costs: the planner's own comparison (`Kit::worn_added` against the power
    // need's value of its durable gain, `borg_town_carry::worn_effect`).
    let home_pays: Vec<bool> = {
        let ware: Vec<borg_item> = st.store.shops[crate::borg_store::BORG_HOME].ware.clone();
        match crate::borg_town_carry::live(st) {
            // Re-review of #1583 (P2): a ring is priced on each finger it can
            // go on (an empty one included, as the engine fills it), and
            // offered when one of them pays.
            Some(kit) if include_home => ware.iter().map(|item| {
                if item.iqty == 0 { return false; }
                // Second re-review of #1583 (P2): only a finger it can go on.
                // Third re-review of #1583 (P2): the finger the wear command will
                // use: an empty one first (the engine fills it before it lets an
                // occupied one be replaced), else one the ring can replace.
                let empty: Vec<usize> = slots.clone().filter(|&destination| st.items.items[destination].iqty == 0).collect();
                let legal: Vec<usize> = if empty.is_empty() {
                    slots.clone().filter(|&destination| crate::borg_item_wear::allows_ranked_wear(item, &st.items.items[destination])).collect()
                } else { empty };
                legal.into_iter().any(|destination| {
                    let (gain, wear) = crate::borg_town_carry::worn_effect(st, item, destination);
                    let value = crate::borg_town_utility::Utility::of(st, &[], false).power(gain);
                    value > kit.worn_added(0, i64::from(item.weight), wear)
                })
            }).collect(),
            _ => vec![true; ware.len()],
        }
    };
    let choice = |(source, item): (GearLocation, borg_item)| {
        let observed = !can_rank(&item) && !visible_artifact_weapon(&item)
            && retained_cover(st, &item, source);
        // Review of #1313: nor does a partly known artifact weapon take the
        // backup's place under randarts.
        let randart_guess = !can_rank(&item) && visible_artifact_weapon(&item)
            && engine::player_opt(crate::headers::list_options_h::OPT_birth_randarts);
        let available = match source {
            GearLocation::Home(index) => !crate::borg_town_live::retained_home_gear(st, index)
                && !crate::borg_town_live::buy_rejected(st, crate::borg_store::BORG_HOME as i16, index)
                && crate::borg_town_live::shopping_weight_capacity(st, item.weight) > 0
                && home_pays.get(index).copied().unwrap_or(true),
            _ => true,
        };
        GearChoice {
            source, item, power: i32::MIN, lighter: false,
            backup: planned_slot(&item) == Some(slot) && !randart_guess || observed,
            observed,
            trusted: !(item.art_idx != 0 && !can_rank(&item)
                && engine::player_opt(crate::headers::list_options_h::OPT_birth_randarts)),
            wearable: available && (can_rank(&item) || matches!(source, GearLocation::Pack(_))
                && visible_artifact_weapon(&item)
                && !engine::player_opt(crate::headers::list_options_h::OPT_birth_randarts)),
        }
    };
    let mut choices: Vec<_> = slots.clone().map(|i| choice((GearLocation::Worn(i), st.items.items[i])))
        .chain(st.store.shops[crate::borg_store::BORG_HOME].ware.iter().copied().enumerate()
            .filter(|(index, item)| include_home && (planned_slot(item) == Some(slot)
                || planned_slot(item).is_none() && retained_cover(st, item, GearLocation::Home(*index)) && ranked_slot(item) == Some(slot)))
            .map(|(i, item)| choice((GearLocation::Home(i), item))))
        .chain(st.items.items[..pack].iter().copied().enumerate()
            .filter(|(index, item)| planned_slot(item) == Some(slot)
                || planned_slot(item).is_none() && retained_cover(st, item, GearLocation::Pack(*index)) && ranked_slot(item) == Some(slot))
            .map(|(i, item)| choice((GearLocation::Pack(i), item))))
        .collect();
    let can_identify = st.borg.tr(BI_AID) > 0;
    let uninspected: Vec<_> = st.items.items[..pack].iter().copied().enumerate()
        .filter(|(index, item)| uninspected_cleanup_slot(item, can_identify) == Some(slot)
            && !protected_gear(st, item, GearLocation::Pack(*index)))
        .collect();
    if choices.len() == capacity && uninspected.is_empty() {
        return GearPlan { upgrade: None, stock: Vec::new() };
    }

    let items = st.items.items.clone();
    let borg = st.borg.clone();
    let traits = st.traits.clone();
    let home = st.home.clone();
    let do_spell = std::mem::replace(&mut st.think.do_spell, false);
    // Judge the fit of gear to wear, independent of how many of the
    // prospective spares are temporarily in the pack.
    for entry in &choices[capacity..] {
        if let GearLocation::Pack(i) = entry.source { st.items.items[i].iqty = 0; }
    }
    let destinations: Vec<_> = slots.collect();
    let current: Vec<_> = (0..capacity).collect();
    let pack_has_room = engine::pack_slots_free() > 0;
    let evaluate = |st: &mut BorgState, kit: &[usize], choices: &[GearChoice]| {
        for (&index, &target) in kit.iter().zip(&destinations) {
            let item = choices[index].item;
            st.items.items[target] = borg_item { iqty: item.iqty.min(1), ..item };
        }
        crate::borg_trait::borg_notice(st, false);
        (crate::borg_power::borg_power_equipment(st),
            super::borg_town_loadout::keeps_capabilities(&borg.trait_, &st.borg.trait_))
    };
    let wear_allowed = |choices: &[GearChoice], i: usize, target: usize| {
        if i < capacity { return i == target; }
        choices[i].wearable && match choices[i].source {
            GearLocation::Pack(source) => {
                // Use the real inventory for capacity and the ring prompt.
                let old = &items[destinations[target]];
                crate::borg_item_wear::allows_ranked_wear(&choices[i].item, old)
                    && (old.iqty == 0 || items[source].iqty == 1 || pack_has_room)
            }
            _ => crate::borg_item_wear::allows_ranked_wear(&choices[i].item, &items[destinations[target]]),
        }
    };
    let (baseline, _) = evaluate(st, &current, &choices);
    let mut best = current.clone();
    let mut best_power = baseline;
    // borg-reborn-rs (#1361, `wear_digger_keeps_weapon`): a worn digger
    // gives way to any combat weapon the plan can wear, whatever their
    // power. A digger only tunnels, and the engine wields a carried one for
    // each tunnelling turn by itself (cmd-cave.c:534-583).
    let digger = |i: usize| u32::from(choices[i].item.tval) == TV_DIGGING;
    let replace_digger = !ring && slot == pack && digger(0)
        && crate::params::value(crate::params::Param::wear_digger_keeps_weapon) != 0
        && (capacity..choices.len()).any(|i| !digger(i) && wear_allowed(&choices, i, 0));
    if replace_digger { best_power = i32::MIN; }
    // Evaluate both fingers together. A stack with two copies is allowed
    // to supply both, and we keep the current arrangement on a tie.
    for first in 0..choices.len() {
        if !wear_allowed(&choices, first, 0) { continue; }
        if replace_digger && digger(first) { continue; }
        if ring {
            for second in 0..choices.len() {
                if !wear_allowed(&choices, second, 1) || first == second && choices[first].item.iqty < 2 { continue; }
                let trial = [first, second];
                let (power, _) = evaluate(st, &trial, &choices);
                if power > best_power { best.copy_from_slice(&trial); best_power = power; }
            }
        } else {
            let (power, _) = evaluate(st, &[first], &choices);
            if power > best_power { best[0] = first; best_power = power; }
        }
    }
    if ring {
        for i in 0..choices.len() {
            for target in 0..capacity {
                if i < capacity && i != target || i == best[1 - target] && choices[i].item.iqty < 2 { continue; }
                let mut trial = best.clone();
                trial[target] = i;
                let (power, _) = evaluate(st, &trial, &choices);
                choices[i].power = choices[i].power.max(power);
            }
        }
    } else {
        for i in 0..choices.len() {
            let (power, preserves) = evaluate(st, &[i], &choices);
            choices[i].power = power;
            choices[i].lighter = preserves;
        }
    }
    // #1310: `junk_gear_alternatives` backups per slot, each a full set for
    // the ring fingers. Home room is the remembered free Home stacks.
    let extra = crate::borg_junk::gear_alternatives().saturating_sub(1) * capacity;
    let home_room = st.store.shops[crate::borg_store::BORG_HOME].ware.iter().any(|ware| ware.iqty == 0);
    // #1316: what the worn equipment gives, every slot, for the protection
    // exemption.
    // Review of #1325: from the snapshot taken before the trials, which
    // leave the last candidate in the equipment slots.
    // #1416: the protection exemption never applies to melee weapons while
    // the cap is on.
    let melee_cap = if slot == pack { crate::borg_town_live::home_melee_spares() } else { 0 };
    let worn_kit = (crate::borg_town_live::home_backup_protections() && melee_cap == 0).then(|| {
        let wield = inven_wield() as usize;
        combined_properties(items[wield..quiver_start() as usize].iter().filter(|item| item.iqty > 0))
    });
    let (keep, lighter_pick) = backup_plan(&choices, &best, capacity, extra, home_room, worn_kit.as_ref());
    let beats_worn: Vec<bool> = (0..choices.len()).map(|i| {
        if i < capacity { return false; }
        if !ring { return choices[i].power > baseline; }
        (0..capacity).any(|target| {
            if i == current[1 - target] && choices[i].item.iqty < 2 { return false; }
            let mut trial = current.clone();
            trial[target] = i;
            evaluate(st, &trial, &choices).0 > baseline
        })
    }).collect();
    let mut observed_releases = Vec::new();
    if slot == pack && !uninspected.is_empty()
        && !engine::player_opt(crate::headers::list_options_h::OPT_birth_percent_damage)
    {
        let swap = st.trait_swap.weapon_swap;
        // #1307: an alternative covers when it can be wielded at all. Pack
        // room and the current carry allowance limit the wear or withdrawal,
        // not whether the option exists.
        let randarts = engine::player_opt(crate::headers::list_options_h::OPT_birth_randarts);
        let cover_available: Vec<_> = choices.iter().enumerate().map(|(index, entry)| {
            index < capacity || crate::borg_item_wear::allows_ranked_wear(&entry.item, &items[destinations[0]])
                && (can_rank(&entry.item) || entry.observed || !randarts && visible_artifact_weapon(&entry.item)
                    && matches!(entry.source, GearLocation::Pack(_)))
                && match entry.source {
                    GearLocation::Home(i) => !crate::borg_town_live::buy_rejected(st, crate::borg_store::BORG_HOME as i16, i),
                    _ => true,
                }
        }).collect();
        for &(index, _) in &uninspected {
            st.items.items[index].iqty = 0;
        }
        let mut observe = |item: borg_item| {
            st.items.items[slot] = borg_item { iqty: 1, ..item };
            crate::borg_trait::borg_notice(st, false);
            Melee::observe(st)
        };
        // Count retained alternatives only. Protected artifacts remain
        // available even when they were not selected as the regular backup.
        let alternatives: Vec<_> = choices.iter().zip(&keep).enumerate().filter(|(index, (entry, count))| {
            cover_available[*index] && melee_cover_choice(entry, **count)
        }).map(|(_, (entry, _))| (entry.item, observe(entry.item))).collect();
        let other_worn: Vec<_> = items[pack + 1..quiver_start() as usize].iter()
            .filter(|item| item.iqty > 0 && !item.cursed).collect();
        let wisdom_casting = crate::borg_magic::borg_spell_stat() == STAT_WIS as i32;
        for &(index, item) in &uninspected {
            if swap == index as i32 + 1 { continue; }
            let spare = observe(item);
            let mut covering = alternatives.iter().filter(|(candidate, trial)| {
                observed_melee_properties_cover(candidate, trial, &item, &spare, &other_worn, wisdom_casting)
                    && melee_damage_roles_cover(candidate, trial, &item, &spare)
            });
            if covering.next().is_some_and(|(first, _)| covering.any(|(candidate, _)| {
                !crate::borg_town_home::same_variant(first, candidate)
            })) {
                observed_releases.push((index, item.iqty));
            }
        }
    }

    st.items.items = items;
    st.borg = borg;
    st.traits = traits;
    st.home = home;
    st.think.do_spell = do_spell;

    let upgrade = best.iter().enumerate().filter(|&(target, &i)| target != i)
        // The engine always uses the open finger before asking which ring
        // to replace. Fill it first if the pair changes both slots.
        .min_by_key(|&(target, _)| choices[target].item.iqty != 0)
        .map(|(target, &i)| (choices[i].source, destinations[target]));
    let worn_copies = |index: usize| best.iter().filter(|&&i| i == index).count() as u8;
    // #1416: at most `melee_cap` spare melee weapons in all. An artifact or
    // a known activation no longer lifts a weapon out of the count.
    // PR #1459 rereview: an active swap pins the one copy the engine wields, not the
    // whole stack; a staged Home loadout or an inscribed stack is pinned whole.
    let is_swap_stack = |entry: &GearChoice| {
        matches!(entry.source, GearLocation::Pack(i) if crate::borg_junk::is_swap(st, i as i32))
    };
    let whole_pinned = |entry: &GearChoice| {
        matches!(entry.source, GearLocation::Home(i) if crate::borg_town_live::retained_home_gear(st, i))
            || entry.item.desc.contains(&(b'{' as core::ffi::c_char))
    };
    let allowed: Option<Vec<u8>> = (melee_cap > 0).then(|| {
        // The stack each entry belongs to (the lighter copy is split from its stack).
        let mut owners: Vec<usize> = Vec::new();
        let entries: Vec<_> = choices.iter().zip(&keep).enumerate().skip(capacity).flat_map(|(index, (entry, &kept))| {
            let pinned = whole_pinned(entry) || entry.observed;
            let swap_copy = is_swap_stack(entry) && !pinned;
            let present = entry.item.iqty.saturating_sub(worn_copies(index));
            // Rereview of #1416: every eligible spare counts by the same rule, an
            // artifact or an activation as any other; the ranking by power decides.
            let _ = kept;
            let counted = if pinned || entry.backup || protected_gear(st, &entry.item, entry.source) { present }
                else { kept.saturating_sub(worn_copies(index)) };
            let weight = i32::from(entry.item.weight);
            let make = |copies, reserved| CapEntry { copies, pinned, reserved, power: entry.power, weight, source: entry.source };
            // PR #1459 rereview: the lighter role is one copy; the rest of a stack
            // competes by power like any other spare.
            if swap_copy {
                // One copy is the swap, pinned; the others compete like any spare.
                owners.push(index);
                let mut parts = vec![CapEntry { copies: 1, pinned: true, reserved: false, power: entry.power, weight, source: entry.source }];
                if counted > 1 {
                    owners.push(index);
                    parts.push(make(counted - 1, false));
                }
                parts
            } else if lighter_pick == Some(index) && !pinned && counted > 1 {
                owners.extend([index, index]);
                vec![make(1, true), make(counted - 1, false)]
            } else {
                owners.push(index);
                vec![make(counted, lighter_pick == Some(index))]
            }
        }).collect();
        let by_entry = cap_spares(&entries, melee_cap);
        let mut allowed = vec![0u8; choices.len() - capacity];
        for (owner, copies) in owners.iter().zip(by_entry) { allowed[owner - capacity] += copies; }
        allowed
    });
    let mut stock: Vec<_> = choices.iter().zip(&keep).enumerate().skip(capacity).map(|(index, (entry, &keep))| {
        let item = entry.item;
        if let Some(allowed) = &allowed {
            let allowed = allowed[index - capacity];
            let pinned = whole_pinned(entry) || entry.observed;
            let stash = if entry.observed { 0 } else { (keep - worn_copies(index)).min(allowed) };
            let release = if pinned { 0 } else { item.iqty.saturating_sub(worn_copies(index) + allowed) };
            return GearStock { source: entry.source, stash, release, beats_worn: beats_worn[index] };
        }
        // #1307: the active weapon or armour swap stays, as in every other
        // cleanup path.
        let protected = protected_gear(st, &item, entry.source)
            || item.desc.contains(&(b'{' as core::ffi::c_char))
            || matches!(entry.source, GearLocation::Pack(i) if crate::borg_junk::is_swap(st, i as i32));
        GearStock {
            source: entry.source,
            stash: if entry.observed { 0 } else { keep - worn_copies(index) },
            release: if protected || entry.observed { 0 } else { item.iqty - keep },
            beats_worn: beats_worn[index],
        }
    }).collect();
    // obj-pile.c:object_similar requires matching actual armour properties
    // for a stack. Keep one copy available to teach any unresolved rune.
    for (index, item) in uninspected.into_iter().filter(|(_, item)| armour(item)) {
        let covered = !can_identify && !crate::borg_junk::is_swap(st, index as i32) && choices.iter().zip(&keep).filter(|(entry, qty)| {
            (**qty > 0 && can_rank(&entry.item) || entry.observed)
                && static_gear_covers(&entry.item, &item, &[], false, entry.observed)
        }).take(2).count() == 2;
        let release = if covered { item.iqty } else { item.iqty - 1 };
        if release > 0 {
            observed_releases.push((index, release));
        }
    }
    stock.extend(observed_releases.into_iter().map(|(index, release)| GearStock {
        source: GearLocation::Pack(index), stash: 0, release, beats_worn: false,
    }));
    GearPlan { upgrade, stock }
}

// Use only the observed loadout. A small Wisdom bonus can be redundant for
// a non-Wisdom caster when it does not improve the actual saving throw.
fn observed_melee_properties_cover(
    candidate: &borg_item, better: &Melee, item: &borg_item, spare: &Melee,
    other_worn: &[&borg_item], wisdom_casting: bool,
) -> bool {
    let mut required = *item;
    if !wisdom_casting && better.saving_throw >= spare.saving_throw {
        required.modifiers[OBJ_MOD_WIS as usize] = 0;
    }
    // Feather Fall is already available with either weapon in this kit.
    if other_worn.iter().any(|gear| engine::flag_has(&gear.flags, OF_FEATHER as i32)) {
        let bit = (OF_FEATHER as i32 - engine::FLAG_START) as usize;
        required.flags[bit / 8] &= !(1 << (bit % 8));
    }
    candidate.weight <= item.weight
        && properties_and_attack_cover(candidate, &required, other_worn)
        && better.hit >= spare.hit && better.armor >= spare.armor && better.speed >= spare.speed
        && better.saving_throw >= spare.saving_throw && better.damage(1) >= spare.damage(1)
}

fn melee_damage_roles_cover(have: &borg_item, better: &Melee, need: &borg_item, spare: &Melee) -> bool {
    need.slays.iter().zip(&have.slays)
        .all(|(&need, &have)| need <= 1 || better.damage(have) >= spare.damage(need))
        && need.brands.iter().enumerate().all(|(index, &needed)| {
            if !needed { return true; }
            let (_, vulnerable, multiplier) = engine::brand_resist_vuln_multiplier(index);
            better.damage(multiplier) >= spare.damage(multiplier)
                && (vulnerable == 0 || better.damage(2 * multiplier) >= spare.damage(2 * multiplier))
        })
}

/// A digger and the digging skill the character gets with it wielded.
type Digger = (borg_item, i32);

/// borg-reborn-rs (#1464): how a digger ranks against another, best first:
/// the resulting digging skill, then the lighter tool, then its combat
/// bonuses. Two equal tools tie.
fn digger_rank((item, skill): &Digger) -> (i32, std::cmp::Reverse<i32>, i32) {
    (*skill, std::cmp::Reverse(i32::from(item.weight)), i32::from(item.to_h) + i32::from(item.to_d))
}

/// borg-reborn-rs (#1464, `digger_keep_best`): one digging tool is enough.
/// The copies of `spare` to release: all of them when a worn or carried
/// digger ranks above it, all but the first of an exact tie (the stable
/// order of `GearLocation`), none when no other usable digger exists. A
/// digger at Home is no peer (nothing fetches one for the dungeon), and a
/// combat weapon never is one. The callers pass only peers that can be
/// ranked, which are known and not cursed, so the tool kept is usable.
fn redundant_digger_copies(spare: &(GearLocation, Digger), peers: &[(GearLocation, Digger, u8)]) -> u8 {
    let peers: Vec<_> = peers.iter()
        .filter(|(source, (item, _), _)| !matches!(source, GearLocation::Home(_))
            && u32::from(item.tval) == TV_DIGGING)
        .cloned().collect();
    covered_copies(spare, &peers, spare.1.0.iqty, 1, 1,
        |have, need| (need.0.activ_idx == 0 || have.0.activ_idx == need.0.activ_idx)
            && digger_rank(have) >= digger_rank(need))
}

/// borg-reborn-rs (#1464): the digging skill the character has with each of
/// `diggers` in the weapon slot, as the Borg's own notice computes it: the
/// tool's digging, the Strength its modifier gives, its weight when it can
/// be held, and the runes known (the engine picks its tool the same way,
/// player-util.c:744-789, player-calcs.c:2240-2246, 2291-2307). Like the
/// melee trials, the kit is restored afterwards.
fn digging_skills(st: &mut BorgState, slot: usize, diggers: &[borg_item]) -> Vec<i32> {
    let items = st.items.items.clone();
    let borg = st.borg.clone();
    let traits = st.traits.clone();
    let home = st.home.clone();
    // Review of #1467: the notice also rebuilds the teleport readiness the
    // depth gates read from the real loadout.
    let readiness = st.prepared.readiness();
    let do_spell = std::mem::replace(&mut st.think.do_spell, false);
    let skills = diggers.iter().map(|item| {
        st.items.items[slot] = borg_item { iqty: 1, ..*item };
        crate::borg_trait::borg_notice(st, false);
        st.borg.tr(BI_DIG)
    }).collect();
    st.items.items = items;
    st.borg = borg;
    st.traits = traits;
    st.home = home;
    st.prepared.set_readiness(readiness);
    st.think.do_spell = do_spell;
    skills
}

/// borg-reborn-rs (#1464, review of #1467): the pack slot of the carried
/// digger that ranks strictly above the digger now wielded, for a safe
/// replacement; the displaced tool is then an ordinary spare and goes with
/// the pack cleanup. None when no digger is wielded (a combat weapon is
/// never replaced, #1361), when it is cursed or sticky, or when no carried
/// known, uncursed digger beats it.
pub(crate) fn better_digger_than_wielded(st: &mut BorgState) -> Option<usize> {
    if crate::params::value(crate::params::Param::digger_keep_best) == 0 { return None; }
    let wield = inven_wield() as usize;
    let worn = st.items.items[wield];
    if worn.iqty == 0 || u32::from(worn.tval) != TV_DIGGING || worn.cursed || worn.curses.contains(&true)
        || engine::flag_has(&worn.flags, OF_STICKY as i32) { return None; }
    // Review of #1467: as in the routine wear trial, an encumbered Borg
    // does not give up Strength for a replacement, which would slow it
    // before the displaced tool could be shed.
    let encumbered = st.borg.tr(BI_ISENCUMB) != 0;
    let str_mod = crate::headers::list_stats_h::OBJ_MOD_STR as usize;
    let slots: Vec<usize> = (0..wield).filter(|&i| {
        let item = &st.items.items[i];
        u32::from(item.tval) == TV_DIGGING && can_rank(item)
            && !(encumbered && worn.modifiers[str_mod] > item.modifiers[str_mod])
    }).collect();
    if slots.is_empty() { return None; }
    let tools: Vec<_> = std::iter::once(worn).chain(slots.iter().map(|&i| st.items.items[i])).collect();
    let skills = digging_skills(st, wield, &tools);
    let ranks: Vec<_> = tools.iter().zip(&skills).map(|(item, &skill)| digger_rank(&(*item, skill))).collect();
    let mut best = None;
    for (n, &slot) in slots.iter().enumerate() {
        if ranks[n + 1] > ranks[0] && best.is_none_or(|(_, rank)| ranks[n + 1] > rank) {
            best = Some((slot, ranks[n + 1]));
        }
    }
    best.map(|(slot, _)| slot)
}

/// `digger_keep_best` applies to this spare.
fn digger_mode(spare: &borg_item) -> bool {
    u32::from(spare.tval) == TV_DIGGING && crate::params::value(crate::params::Param::digger_keep_best) != 0
}

pub(crate) fn redundant_copies(st: &mut BorgState, location: GearLocation, cutoff: usize) -> u8 {
    let wield = inven_wield() as usize;
    let home = &st.store.shops[crate::borg_store::BORG_HOME].ware;
    let spare = match location {
        GearLocation::Pack(index) => st.items.items[index],
        GearLocation::Home(index) => home[index],
        GearLocation::Worn(_) => return 0,
    };
    if !can_rank(&spare) || protected_gear(st, &spare, location)
        || spare.desc.contains(&(b'{' as core::ffi::c_char))
        || matches!(location, GearLocation::Pack(i) if crate::borg_junk::is_swap(st, i as i32)
            && !digger_mode(&spare))
    {
        return 0;
    }
    let randarts = engine::player_opt(crate::headers::list_options_h::OPT_birth_randarts);
    let slot = ranked_slot(&spare).expect("ranked gear has a slot");
    let ring = u32::from(spare.tval) == TV_RING;
    let digger = u32::from(spare.tval) == TV_DIGGING;
    let worn_capacity = if ring { 2 } else { 1 };
    let covers_activation = |have: &borg_item, need: &borg_item| {
        need.activ_idx == 0 || have.activ_idx == need.activ_idx
    };
    let peers: Vec<_> = (slot + 1 - usize::from(worn_capacity)..=slot)
        .map(|i| (GearLocation::Worn(i), &st.items.items[i]))
        .chain(home.iter().enumerate().map(|(i, item)| (GearLocation::Home(i), item)))
        .chain(st.items.items[..wield].iter().enumerate().map(|(i, item)| (GearLocation::Pack(i), item)))
        .filter(|(source, item)| *source != location && (can_rank(item)
            || !randarts && visible_artifact_weapon(item) && item.kind == spare.kind && item.weight <= spare.weight
            || retained_cover(st, item, *source))
            && ranked_slot(item) == Some(slot)
            && (u32::from(item.tval) == TV_DIGGING) == digger)
        .map(|(source, item)| (source, *item, item.iqty)).collect();
    if digger_mode(&spare) {
        // The weapon swap is no reason to keep a weaker digger: one tool is
        // chosen across the worn and carried diggers, and the swap follows.
        let peers: Vec<_> = peers.into_iter()
            .filter(|(source, item, _)| !matches!(source, GearLocation::Home(_)) && u32::from(item.tval) == TV_DIGGING)
            .collect();
        let tools: Vec<_> = std::iter::once(spare).chain(peers.iter().map(|(_, item, _)| *item)).collect();
        let skills = digging_skills(st, slot, &tools);
        let peers: Vec<_> = peers.into_iter().zip(&skills[1..]).map(|((source, item, copies), &skill)| (source, (item, skill), copies)).collect();
        return redundant_digger_copies(&(location, (spare, skills[0])), &peers);
    }
    if !melee_weapon(&spare) {
        return covered_copies(&(location, spare), &peers, spare.iqty, worn_capacity, cutoff,
            |have, need| covers_activation(have, need) && (!digger || have.pval >= need.pval)
                && static_gear_covers(have, need, &[], true, true));
    }
    if peers.is_empty() || engine::player_opt(crate::headers::list_options_h::OPT_birth_percent_damage) {
        return spare.iqty - 1;
    }

    // Test one weapon at a time with the same character and remaining kit.
    // The candidate and all other weapons removed here are the pack options
    // being compared, not weight that a particular trial has to carry.
    let items = st.items.items.clone();
    let borg = st.borg.clone();
    let traits = st.traits.clone();
    let home = st.home.clone();
    let do_spell = std::mem::replace(&mut st.think.do_spell, false);
    for item in &mut st.items.items[..wield] {
        if melee_weapon(item) { item.iqty = 0; }
    }
    let mut evaluate = |item| {
        st.items.items[slot] = borg_item { iqty: 1, ..item };
        crate::borg_trait::borg_notice(st, false);
        let melee = Melee::observe(st);
        let free_weight = (st.borg.tr(BI_CARRY) / 2 - st.borg.tr(BI_WEIGHT)).min(0);
        (item, melee, free_weight)
    };
    let sample = evaluate(spare);
    let peers: Vec<_> = peers.into_iter().map(|(source, item, copies)| (source, evaluate(item), copies)).collect();
    st.items.items = items;
    st.borg = borg;
    st.traits = traits;
    st.home = home;
    st.think.do_spell = do_spell;
    covered_copies(&(location, sample), &peers, spare.iqty, worn_capacity, cutoff,
        |(have, better, room), (need, worse, required)| {
            (need.ident || need.art_idx == 0 || have.art_idx == need.art_idx) && covers_activation(have, need)
                && properties_and_attack_cover(have, need, &[])
                && room >= required && better.speed >= worse.speed && better.armor >= worse.armor
                && better.hit >= worse.hit && better.damage(1) >= worse.damage(1)
                && melee_damage_roles_cover(have, better, need, worse)
        })
}

/// Assess the kit after leaving the entire spare stack or the displaced
/// piece behind. borg_notice reads only the Borg's known item copies.
pub(crate) fn inferior(st: &mut BorgState, pack_slot: usize) -> bool {
    let spare = st.items.items[pack_slot];
    if spare.iqty == 0 || !spare.aware || spare.curses.contains(&true)
        || crate::borg_junk::is_swap(st, pack_slot as i32)
        || inspection_pending(st, &spare)
    {
        return false;
    }
    if redundant_carried_launcher(st, pack_slot) || redundant_melee(st, pack_slot, false) { return true; }
    if crate::borg_town_home::known_special(&spare) { return false; }
    let Some(slot) = equipment_slot(&spare) else { return false; };
    let worn = st.items.items[slot];
    // A digger in the weapon slot may only be equipped for tunnelling.
    if worn.iqty == 0 || worn.cursed || u32::from(worn.tval) == TV_DIGGING
        || !known_properties_cover(&worn, &spare)
    {
        return false;
    }
    let borg = st.borg.clone();
    let traits = st.traits.clone();
    let home = st.home.clone();
    let items = st.items.items.clone();
    let do_spell = std::mem::replace(&mut st.think.do_spell, false);
    st.items.items[pack_slot].iqty = 0;
    crate::borg_trait::borg_notice(st, false);
    let current = Kit::observe(st);
    st.items.items[slot] = borg_item { iqty: 1, ..spare };
    crate::borg_trait::borg_notice(st, false);
    let alternative = Kit::observe(st);
    st.items.items = items;
    st.borg = borg;
    st.traits = traits;
    st.home = home;
    st.think.do_spell = do_spell;
    current.dominates(&alternative)
}

pub(crate) fn inspection_pending(st: &BorgState, item: &borg_item) -> bool {
    item.needs_ident && st.borg.tr(BI_AID) > 0 && equipment_slot(item).is_some()
}

#[cfg(feature = "test-town-loadout")]
pub(crate) fn fixture(st: &mut BorgState, case: &str) -> bool {
    let wield = inven_wield() as usize;
    if case == "protection-backup" {
        // #1316 (review of #1325): the trials leave the last candidate, a
        // carried rNexus robe, in the body slot. The worn kit must come from
        // the real equipment, so that robe still adds a missing protection.
        use crate::headers::list_elements_h::{ELEM_FIRE, ELEM_NEXUS};
        use crate::headers::list_object_flags_h::OF_FREE_ACT;
        use GearLocation::{Home, Pack};
        let body = wield + 6;
        let home = crate::borg_store::BORG_HOME;
        let empty = crate::borg_item::blank_item();
        let robe = borg_item { iqty: 1, aware: true, ident: true, value: 800,
            tval: TV_SOFT_ARMOR as u8, ac: 2, weight: 20, ..empty };
        st.items.items[..wield].fill(empty);
        st.store.shops[home].ware.fill(empty);
        st.trait_swap.weapon_swap = 0;
        st.trait_swap.armour_swap = 0;
        // The worn Free Action robe stays best; the rFire robe at Home is the
        // regular backup; the carried rNexus robe is the extra.
        let mut worn = borg_item { to_a: 6, ..robe };
        let bit = (OF_FREE_ACT as i32 - engine::FLAG_START) as usize;
        worn.flags[bit / 8] |= 1 << (bit % 8);
        st.items.items[body] = worn;
        let mut fire = borg_item { to_a: 4, ..robe };
        fire.el_info[ELEM_FIRE as usize].res_level = 1;
        st.store.shops[home].ware[0] = fire;
        let mut nexus = robe;
        nexus.el_info[ELEM_NEXUS as usize].res_level = 1;
        st.items.items[0] = nexus;
        assert!(crate::borg_town_live::home_backup_protections());
        assert_eq!(crate::borg_junk::gear_alternatives(), 1, "one regular backup per slot");
        let plan = gear_plan(st, body, true);
        assert_eq!(plan.upgrade, None, "the worn robe stays");
        let entry = |source| plan.stock.iter().find(|entry| entry.source == source).map(|e| e.release);
        assert_eq!(entry(Home(0)), Some(0), "the rFire robe is the regular backup");
        assert_eq!(entry(Pack(0)), Some(0), "the only rNexus source is kept beyond the count");
        assert_eq!(st.items.items[body].to_a, 6, "the plan restores the worn robe");
        println!("#1264 exploration pack passed: {case}");
        std::process::exit(0);
    }
    if matches!(case, "ranked-gear" | "weight-blocked-upgrade") {
        use GearLocation::{Home, Pack};
        let worn_slot = wield + 6;
        let home = crate::borg_store::BORG_HOME;
        let robe = borg_item { iqty: 5, aware: true, ident: true, value: 800,
            tval: TV_SOFT_ARMOR as u8, ac: 2, weight: 20, ..crate::borg_item::blank_item() };
        let better = borg_item { iqty: 1, to_a: 4, ..robe };
        let best = borg_item { to_a: 6, ..better };
        let empty = crate::borg_item::blank_item();
        st.items.items[..wield].fill(empty);
        st.store.shops[home].ware.fill(empty);
        if case == "weight-blocked-upgrade" {
            st.items.items[worn_slot] = borg_item { iqty: 1, ..robe };
            st.items.items[0] = better;
            st.store.shops[home].ware[0] = best;
            st.borg.trait_[BI_WEIGHT as usize] = st.borg.tr(BI_CARRY) / 2 - 5;
            assert_eq!(crate::borg_town_live::shopping_weight_capacity(st, best.weight), 0);
            let plan = gear_plan(st, worn_slot, true);
            assert_eq!(plan.upgrade, Some((Pack(0), worn_slot)));
            assert!(plan.stock.iter().any(|entry| entry.source == Home(0) && entry.release == 0));
            st.items.items[0].desc[0] = b'!' as core::ffi::c_char;
            assert_eq!(gear_plan(st, worn_slot, true).upgrade, None);
            println!("#1264 exploration pack passed: {case}");
            std::process::exit(0);
        }
        st.items.items[0] = robe;
        st.items.items[worn_slot] = best;
        st.store.shops[home].ware[1] = better;
        assert_eq!(redundant_copies(st, Pack(0), 2), 5, "worn and Home clear the valuable stack");
        assert_eq!(redundant_copies(st, Pack(0), 3), 4, "keep one copy without a third better option");
        st.store.shops[home].ware[0] = robe;
        st.store.shops[home].ware[1] = empty;
        st.items.items[0] = better;
        assert_eq!(redundant_copies(st, Home(0), 2), 5, "worn and pack clear the Home stack");
        st.items.items[worn_slot] = empty;
        st.store.shops[home].ware[1] = best;
        assert_eq!(redundant_copies(st, Home(0), 2), 5, "pack and Home clear the Home stack");
        st.store.shops[home].ware[0] = empty;
        assert_eq!(redundant_copies(st, Pack(0), 2), 0, "the last two choices stay");
        st.items.items[0] = borg_item { iqty: 1, ..robe };
        st.items.items[0].el_info[0].res_level = 1;
        st.items.items[worn_slot] = better;
        assert_eq!(redundant_copies(st, Pack(0), 2), 0, "keep the only resistance swap");

        st.items.items[0] = borg_item { ident: false, needs_ident: true, ..robe };
        for (index, byte) in b"{??}".iter().enumerate() {
            st.items.items[0].desc[index] = *byte as core::ffi::c_char;
        }
        st.items.items[worn_slot] = best;
        st.store.shops[home].ware[1] = better;
        st.borg.trait_[BI_AID as usize] = 1;
        let plan = gear_plan(st, worn_slot, true);
        assert!(plan.stock.iter().any(|entry| entry.source == Pack(0) && entry.release == 4),
            "trim the valuable uninspected stack while keeping one copy for identification");
        st.borg.trait_[BI_AID as usize] = 0;
        let plan = gear_plan(st, worn_slot, true);
        assert!(plan.stock.iter().any(|entry| entry.source == Pack(0) && entry.release == 5),
            "two retained alternatives cover the uninspected armour");
        st.store.shops[home].ware[1] = empty;
        let plan = gear_plan(st, worn_slot, true);
        assert!(plan.stock.iter().any(|entry| entry.source == Pack(0) && entry.release == 4),
            "keep one unresolved armour copy when fewer than two alternatives cover it");

        let weapon = borg_item { iqty: 1, aware: true, ident: true, weight: 40,
            tval: TV_SWORD as u8, dd: 2, ds: 6, to_h: 10, to_d: 20, ..empty };
        st.items.items[wield] = weapon;
        st.store.shops[home].ware[1] = borg_item { to_d: 19, ..weapon };
        let mut spare = borg_item { iqty: 2, ident: false, needs_ident: true, to_h: 0, to_d: 0, ..weapon };
        for (index, byte) in b"{??}".iter().enumerate() {
            spare.desc[index] = *byte as core::ffi::c_char;
        }
        st.items.items[0] = spare;
        let release = |st: &mut BorgState, include_home| {
            gear_plan(st, wield, include_home).stock.iter()
                .find(|entry| entry.source == Pack(0)).map_or(0, |entry| entry.release)
        };
        assert_eq!(release(st, true), 2, "worn weapon and Home backup cover the stack");
        assert_eq!(release(st, false), 0, "one alternative is insufficient");
        st.items.items[0].activ_idx = 1;
        assert_eq!(release(st, true), 0, "protect a known activation despite unresolved runes");
        st.items.items[0].activ_idx = 0;
        st.borg.trait_[BI_AID as usize] = 1;
        assert_eq!(release(st, true), 0, "give identification priority");
        st.borg.trait_[BI_AID as usize] = 0;

        let undead = crate::headers::list_mon_race_flags_h::RF_UNDEAD as usize;
        st.items.items[0].slays[undead] = 3;
        st.items.items[wield].slays[undead] = 3;
        st.store.shops[home].ware[1].slays[undead] = 3;
        assert_eq!(release(st, true), 2, "both alternatives cover the slay damage");
        st.store.shops[home].ware[1].dd = 1;
        st.store.shops[home].ware[1].ds = 2;
        st.store.shops[home].ware[1].to_d = 10;
        assert_eq!(release(st, true), 0,
            "keep the spare when the Home backup wins on base damage but loses against undead");
        println!("#1264 exploration pack passed: {case}");
        std::process::exit(0);
    }
    if case == "melee-cap" {
        melee_cap_fixture(st);
        println!("#1264 exploration pack passed: {case}");
        std::process::exit(0);
    }
    if case == "ranked-cleanup" {
        ranked_cleanup_fixture(st);
        println!("#1264 exploration pack passed: {case}");
        std::process::exit(0);
    }
    if case == "digger-keep-best" {
        digger_keep_best_fixture(st);
        println!("#1264 exploration pack passed: {case}");
        std::process::exit(0);
    }
    if case == "gear" {
        let slot = st.items.items[..wield].iter()
            .position(|item| item.iqty > 0 && u32::from(item.tval) == TV_POLEARM)
            .expect("the fixture carries a Trident");
        assert!(inferior(st, slot), "the worn Dagger beats the Trident");
        let trident = st.items.items[slot];
        st.items.items[slot].ident = false;
        st.borg.trait_[BI_AID as usize] = 1;
        assert!(inferior(st, slot), "an unknown effect alone cannot be learned from a rune scroll");
        st.items.items[slot].needs_ident = true;
        assert!(!inferior(st, slot), "give the Borg its remaining rune-identification chance");
        st.borg.trait_[BI_AID as usize] = 0;
        assert!(inferior(st, slot), "without a way to identify runes, compare known properties");
        st.items.items[slot] = trident;
        st.items.items[slot].slays[1] = 3;
        assert!(!inferior(st, slot), "the Trident has a slay the Dagger lacks");
        st.items.items[slot] = trident;
        let fragile = (OF_FRAGILE as i32 - engine::FLAG_START) as usize;
        st.items.items[slot].flags[fragile / 8] |= 1 << (fragile % 8);
        st.items.items[slot].cursed = true;
        assert!(inferior(st, slot), "a known drawback does not make inferior gear useful");
        st.items.items[slot] = trident;
        let dagger = st.items.items[wield];
        st.items.items[wield].tval = TV_DIGGING as u8;
        assert!(!inferior(st, slot), "a digger does not replace the combat weapon");
        st.items.items[wield] = dagger;

        let peer_slot = st.items.items[..wield].iter().position(|item| u32::from(item.tval) == TV_FOOD)
            .expect("replace the fixture food while comparing two melee alternatives");
        let peer_before = st.items.items[peer_slot];
        let mut slayer = borg_item { ident: true, needs_ident: false, ..trident };
        let dragon = crate::headers::list_mon_race_flags_h::RF_DRAGON as usize;
        slayer.slays[dragon] = 3;
        slayer.ego_idx = 1;
        st.items.items[slot] = slayer;
        assert!(!inferior(st, slot), "keep the only dragon swap");
        st.items.items[peer_slot] = borg_item { to_h: slayer.to_h + 1, to_d: slayer.to_d + 1, ..slayer };
        assert!(inferior(st, slot), "the better carried slayer fills the same role");
        assert!(!inferior(st, peer_slot), "keep the better slayer");
        st.items.items[slot].activ_idx = 1;
        assert!(!inferior(st, slot), "the slayer has its own activation");
        st.items.items[slot] = slayer;
        st.items.items[slot].slays[dragon] = 5;
        assert!(!inferior(st, slot), "the weaker slay cannot cover higher dragon damage");
        st.items.items[slot] = trident;
        st.items.items[peer_slot] = peer_before;

        let body = wield + 6;
        let slot = st.items.items[..wield].iter()
            .position(|item| item.iqty > 0 && u32::from(item.tval) == TV_HARD_ARMOR)
            .expect("the fixture carries Metal Scale Mail");
        let plate = st.items.items[slot];
        assert!(inferior(st, slot), "the worn soft armour beats the spare hard armour");
        st.items.items[slot].to_a += 20;
        assert!(!inferior(st, slot), "keep a known armour upgrade");
        st.items.items[slot] = plate;
        st.items.items[body].weight += 1200;
        assert!(!inferior(st, slot), "keep the spare that prevents a slowdown");
        println!("#1264 exploration pack passed: {case}");
        std::process::exit(0);
    }

    assert_eq!(case, "recall-control");
    let recall = |item: &borg_item| item.iqty > 0 && u32::from(item.tval) == TV_SCROLL
        && i32::from(item.sval) == st.item_val.sv_scroll_word_of_recall;
    if !st.items.items[..wield].iter().any(recall) {
        assert!(!crate::borg_junk::exploration_first(), "the protected Recall was lost");
        println!("#1264 exploration pack passed: {case}");
        std::process::exit(0);
    }
    assert!(st.items.items[..wield].iter().all(|item| item.iqty > 0), "fixture must fill the pack");
    // The control isolates the reserve rule by making Recall the sole
    // candidate. The independent full-pack tests use the unmodified kit.
    let items = st.items.items.clone();
    for item in &mut st.items.items[..wield] {
        if !recall(item) {
            item.art_idx = 1;
        }
    }
    let dropped = crate::borg_junk::borg_drop_hole(st, false);
    st.items.items = items;
    assert_ne!(dropped, crate::borg_junk::exploration_first());
    if !dropped {
        println!("#1264 exploration pack passed: {case}");
        std::process::exit(0);
    }
    true
}

/// #1416: at most `town_home_melee_spares` spare melee weapons at Home and in
/// the pack together, an artifact counting like any other. Runs with
/// `junk_gear_alternatives` 3, so that spares with distinct brands are kept
/// as extras and only the cap can release them.
#[cfg(feature = "test-town-loadout")]
fn melee_cap_fixture(st: &mut BorgState) {
    use GearLocation::{Home, Pack};
    let cap = crate::borg_town_live::home_melee_spares();
    assert!(crate::borg_town_live::gear_home_backups(), "the fixture runs the ranked policy");
    let alternatives = crate::borg_junk::gear_alternatives();
    assert!(matches!(alternatives, 1 | 3), "the fixture runs at the shipped 1 or at 3");
    let wield = inven_wield() as usize;
    let home = crate::borg_store::BORG_HOME;
    let empty = crate::borg_item::blank_item();
    let reset = |st: &mut BorgState| {
        st.items.items[..wield].fill(empty);
        st.store.shops[home].ware.fill(empty);
        st.trait_swap.weapon_swap = 0;
        st.trait_swap.armour_swap = 0;
    };
    let weapon = borg_item { iqty: 1, aware: true, ident: true, weight: 40, value: 500,
        tval: TV_SWORD as u8, dd: 6, ds: 12, to_h: 30, to_d: 60, ..empty };
    let spare = |to_d: i16, brand: usize, artifact: bool| {
        let mut item = borg_item { to_d, art_idx: u8::from(artifact) * 7, dd: 2, ds: 6, to_h: 10, ..weapon };
        // `brand` names an element (1 lightning, 2 fire, 3 cold; 4 is the brand
        // that carries no value: the Borg now values poison too, so the
        // artifact would no longer be the low-power spare); the Borg reads
        // brands by its own brand index (patched carry 0153).
        use crate::borg_headers::borg_item_h::*;
        item.brands[[BORG_BRAND_ACID2, BORG_BRAND_ELEC2, BORG_BRAND_FIRE2, BORG_BRAND_COLD2, BORG_BRAND_NONE][brand]] = true;
        item
    };
    let kept = |st: &mut BorgState| -> Vec<(GearLocation, u8)> {
        gear_plan(st, wield, true).stock.iter().map(|entry| (entry.source, 1 - entry.release)).collect()
    };
    let total = |kept: &[(GearLocation, u8)]| kept.iter().map(|(_, n)| u32::from(*n)).sum::<u32>();
    let release = |kept: &[(GearLocation, u8)], source| kept.iter().find(|(s, _)| *s == source).map(|(_, n)| 1 - n);

    // #1448: at the shipped one alternative per slot an artifact and two
    // ordinary spares meet the same cap: the two highest-power spares stay.
    if alternatives == 1 {
        reset(st);
        st.items.items[wield] = weapon;
        st.store.shops[home].ware[0] = spare(18, 1, false);
        st.items.items[0] = spare(10, 4, true);
        st.items.items[1] = spare(17, 2, false);
        assert_eq!(gear_plan(st, wield, true).upgrade, None);
        let plan = kept(st);
        if cap == 0 {
            assert_eq!(release(&plan, Pack(0)), Some(0), "no cap: the artifact is never released");
        } else {
            assert_eq!(total(&plan), cap as u32, "{plan:?}");
            assert_eq!(release(&plan, Pack(0)), Some(1), "the low-power artifact leaves, not a higher-power spare: {plan:?}");
            assert_eq!(release(&plan, Home(0)), Some(0));
            assert_eq!(release(&plan, Pack(1)), Some(0));
        }
        return;
    }

    // At Home: three plain spares and the lowest-ranked is an artifact in the pack.
    reset(st);
    st.items.items[wield] = weapon;
    st.store.shops[home].ware[0] = spare(18, 1, false);
    st.store.shops[home].ware[1] = spare(17, 2, false);
    st.store.shops[home].ware[2] = spare(16, 3, false);
    st.items.items[0] = spare(10, 4, true);
    assert_eq!(gear_plan(st, wield, true).upgrade, None, "the worn weapon stays the best");
    let plan = kept(st);
    if cap == 0 {
        assert_eq!(total(&plan), 4, "no cap: the artifact is never released");
        assert_eq!(release(&plan, Pack(0)), Some(0));
    } else {
        assert_eq!(total(&plan), cap as u32, "the cap counts Home and the pack together");
        assert_eq!(release(&plan, Home(0)), Some(0), "the best spare stays");
        assert_eq!(release(&plan, Pack(0)), Some(1), "the lowest-ranked spare, an artifact, leaves");
    }

    // In the pack alone, on a quiet dungeon turn: three spares, one an artifact.
    reset(st);
    st.items.items[wield] = weapon;
    st.items.items[0] = spare(18, 1, false);
    st.items.items[1] = spare(17, 2, false);
    st.items.items[2] = spare(10, 3, true);
    st.store.shops[home].ware[0] = empty;
    let drop = crate::borg_junk::ranked_pack_spare(st, crate::borg_junk::gear_alternatives());
    if cap == 0 {
        assert!(drop.is_none(), "no cap: three distinct spares stay");
    } else {
        let drop = drop.expect("the third spare is dropped");
        assert_eq!((drop.slot, drop.quantity), (2, 1), "the artifact ranks lowest");
    }
}

#[cfg(feature = "test-town-loadout")]
/// borg-reborn-rs (#1464): the Blackguard's three tools of turn 3,435,921
/// converge to the one that digs best, through the shared rule that the
/// dungeon drop and the town sale both use, even when the weapon swap points
/// at a weaker one; a lone tool stays with a better one at Home, and the
/// worn combat weapon is never judged.
fn digger_keep_best_fixture(st: &mut BorgState) {
    use crate::headers::list_object_flags_h::OF_DIG_1;
    use crate::headers::list_object_modifiers_h::OBJ_MOD_TUNNEL;
    use GearLocation::{Home, Pack};
    assert_eq!(crate::params::value(crate::params::Param::digger_keep_best), 1, "the fixture runs the shipped flag");
    let wield = inven_wield() as usize;
    let home = crate::borg_store::BORG_HOME;
    let empty = crate::borg_item::blank_item();
    st.items.items[..wield].fill(empty);
    st.store.shops[home].ware.fill(empty);
    st.trait_swap.weapon_swap = 0;
    st.trait_swap.armour_swap = 0;
    let weapon = st.items.items[wield];
    assert!(melee_weapon(&weapon), "the fixture kit wields a combat weapon");
    let bit = (OF_DIG_1 as i32 - engine::FLAG_START) as usize;
    let shovel = |to_h: i16, to_d: i16, tunnel: i16| {
        let mut item = borg_item { iqty: 1, aware: true, ident: true, value: 300, weight: 60,
            tval: TV_DIGGING as u8, dd: 1, ds: 2, to_h, to_d, ..empty };
        item.flags[bit / 8] |= 1 << (bit % 8);
        item.modifiers[OBJ_MOD_TUNNEL as usize] = tunnel;
        item
    };
    let slot = wield;
    let digging_4 = shovel(4, 1, 3);
    let earthquakes = shovel(10, 9, 5);
    let digging_7 = shovel(7, 5, 3);
    let skills = digging_skills(st, slot, &[digging_4, earthquakes, digging_7]);
    assert!(skills[1] > skills[0], "Earthquakes dig better: {skills:?}");
    st.items.items[0] = digging_4;
    st.items.items[1] = earthquakes;
    st.items.items[2] = digging_7;
    let release = |st: &mut BorgState, slot| redundant_copies(st, Pack(slot), crate::borg_junk::unplanned_gear_cutoff());
    assert_eq!([release(st, 0), release(st, 1), release(st, 2)], [1, 0, 1]);
    // The swap pointing at a weaker tool does not keep it.
    st.trait_swap.weapon_swap = 1;
    assert_eq!(release(st, 0), 1, "a swap on the weaker shovel does not keep it");
    // Both disposal paths pick the same tool, and a second pass the third.
    let drop = crate::borg_junk::unplanned_pack_excess(st, false).expect("a weaker shovel goes");
    assert_eq!((drop.slot, drop.quantity), (0, 1));
    st.items.items[0] = empty;
    st.trait_swap.weapon_swap = 0;
    let drop = crate::borg_junk::unplanned_pack_excess(st, false).expect("the other weaker shovel goes");
    assert_eq!((drop.slot, drop.quantity), (2, 1));
    st.items.items[2] = empty;
    assert!(crate::borg_junk::unplanned_pack_excess(st, false).is_none(), "one tool is left");
    assert_eq!(release(st, 1), 0);
    // A lone usable tool stays, with a better one at Home, in the single
    // rule and in the shared cleanup entry point alike (review of #1467).
    st.items.items[1] = digging_4;
    st.store.shops[home].ware[0] = earthquakes;
    assert_eq!(release(st, 1), 0, "the only carried digger stays");
    assert!(crate::borg_junk::unplanned_pack_excess(st, false).is_none(), "the cleanup keeps the only carried digger");
    // Scoring a digger leaves the real loadout's teleport readiness alone,
    // when the pass releases nothing and when it releases one.
    st.prepared.set_readiness([3, 4, 2, 7]);
    assert_eq!(release(st, 1), 0);
    st.items.items[2] = earthquakes;
    assert_eq!(release(st, 1), 1);
    st.items.items[2] = empty;
    assert_eq!(st.prepared.readiness(), [3, 4, 2, 7], "readiness is restored, the staff's charges too (#1450)");
    assert_eq!(redundant_copies(st, Home(0), crate::borg_junk::unplanned_gear_cutoff()), 0);
    // A carried better tool releases the weaker one at Home.
    st.items.items[1] = earthquakes;
    st.store.shops[home].ware[0] = digging_4;
    assert_eq!(redundant_copies(st, Home(0), crate::borg_junk::unplanned_gear_cutoff()), 1);
    // The worn combat weapon is no digger: it is never released, and no
    // carried digger replaces it (#1361).
    assert_eq!(st.items.items[wield].tval, weapon.tval);
    assert!(crate::borg_junk::unplanned_pack_excess(st, false).is_none());
    assert_eq!(better_digger_than_wielded(st), None, "a digger never replaces the combat weapon");

    // Review of #1467: a weaker wielded digger gives way to a better carried
    // one, and the displaced tool is then an ordinary spare.
    st.items.items[..wield].fill(empty);
    st.store.shops[home].ware.fill(empty);
    st.items.items[wield] = digging_4;
    st.items.items[0] = earthquakes;
    assert_eq!(better_digger_than_wielded(st), Some(0), "the better carried digger replaces the wielded one");
    assert_eq!(release(st, 0), 0, "the better tool is no spare");
    assert!(crate::borg_item_wear::borg_wear_stuff(st), "the wear routine wields it");
    st.items.items[wield] = earthquakes;
    st.items.items[0] = digging_4;
    assert_eq!(better_digger_than_wielded(st), None, "it does not wield back");
    assert_eq!(release(st, 0), 1, "the displaced shovel is a spare");
    assert!(!crate::borg_item_wear::borg_wear_stuff(st), "nothing is left to wear");
    // An encumbered Borg keeps a wielded digger that gives Strength.
    let mut strong = digging_4;
    strong.modifiers[crate::headers::list_stats_h::OBJ_MOD_STR as usize] = 2;
    st.items.items[wield] = strong;
    st.items.items[0] = earthquakes;
    assert_eq!(better_digger_than_wielded(st), Some(0), "the better digger replaces it when not encumbered");
    st.borg.trait_[BI_ISENCUMB as usize] = 1;
    assert_eq!(better_digger_than_wielded(st), None, "an encumbered Borg keeps the Strength");
    st.items.items[0] = borg_item { modifiers: strong.modifiers, ..earthquakes };
    assert_eq!(better_digger_than_wielded(st), Some(0), "the Strength is kept by the better digger");
    st.borg.trait_[BI_ISENCUMB as usize] = 0;
    // A cursed wielded digger, or one that digs as well, stays.
    st.items.items[wield] = borg_item { cursed: true, ..digging_4 };
    st.items.items[0] = earthquakes;
    assert_eq!(better_digger_than_wielded(st), None, "a cursed wielded digger is not replaced");
    st.items.items[wield] = digging_4;
    st.items.items[0] = digging_4;
    assert_eq!(better_digger_than_wielded(st), None, "an equal digger is not worth a wield");
    st.items.items[wield] = weapon;
}

/// #1307: one cleanup routine must not block or undo another. Runs with the
/// shipped ranked policy (`junk_gear_alternatives` 1, Home backups on).
#[cfg(feature = "test-town-loadout")]
fn ranked_cleanup_fixture(st: &mut BorgState) {
    use crate::headers::list_object_flags_h::OF_LIGHT_2;
    use GearLocation::Pack;
    assert!(crate::borg_town_live::gear_home_backups(), "the fixture runs the shipped ranked policy");
    let wield = inven_wield() as usize;
    let body = wield + 6;
    let home = crate::borg_store::BORG_HOME;
    let empty = crate::borg_item::blank_item();
    let robe = borg_item { iqty: 1, aware: true, ident: true, value: 800,
        tval: TV_SOFT_ARMOR as u8, ac: 2, weight: 20, ..empty };
    let better = borg_item { to_a: 4, ..robe };
    let best = borg_item { to_a: 6, ..robe };
    let reset = |st: &mut BorgState| {
        st.items.items[..wield].fill(empty);
        st.store.shops[home].ware.fill(empty);
        st.trait_swap.weapon_swap = 0;
        st.trait_swap.armour_swap = 0;
    };

    // A planned upgrade the wear routine cannot make on this level no
    // longer protects the spare that ranks below both pieces.
    reset(st);
    st.items.items[body] = better;
    st.items.items[0] = best;
    st.items.items[1] = robe;
    assert_eq!(gear_plan(st, body, true).upgrade, Some((Pack(0), body)));
    let level = st.borg.time.level;
    st.borg.time.level = st.borg.time.now
        .wrapping_sub(crate::params::value(crate::params::Param::wear_best_max_turns) + 1);
    assert!(!crate::borg_item_wear::borg_wear_stuff(st), "the level timer blocks wearing");
    let drop = crate::borg_junk::ranked_pack_spare(st, crate::borg_junk::gear_alternatives())
        .expect("release the spare below the worn piece and the upgrade");
    assert_eq!((drop.slot, drop.quantity), (1, 1));
    // Review of #1311: with the upgrade still in the pack and the backup at
    // Home, a carried piece that beats the worn one stays.
    st.items.items[body] = borg_item { to_a: 1, ..robe };
    st.items.items[0] = borg_item { to_a: 8, ..robe };
    st.store.shops[home].ware[0] = borg_item { to_a: 6, ..robe };
    st.items.items[1] = borg_item { to_a: 4, ..robe };
    st.items.items[2] = robe;
    assert_eq!(gear_plan(st, body, true).upgrade, Some((Pack(0), body)));
    let drop = crate::borg_junk::ranked_pack_spare(st, crate::borg_junk::gear_alternatives())
        .expect("release the spare below the worn piece");
    assert_eq!((drop.slot, drop.quantity), (2, 1), "keep the spare that beats the worn piece");
    st.borg.time.level = level;

    // The active swap stays in both ranked paths.
    reset(st);
    st.items.items[body] = best;
    st.store.shops[home].ware[0] = better;
    st.items.items[0] = borg_item { iqty: 3, ..robe };
    let release = |st: &mut BorgState| gear_plan(st, body, true).stock.iter()
        .find(|entry| entry.source == Pack(0)).map_or(0, |entry| entry.release);
    assert_eq!(release(st), 3);
    assert_eq!(redundant_copies(st, Pack(0), 2), 3);
    st.trait_swap.armour_swap = 1;
    assert_eq!(release(st), 0, "keep the active armour swap");
    assert_eq!(redundant_copies(st, Pack(0), 2), 0, "keep the active armour swap");

    // An alternative covers an unresolved weapon whatever the carried
    // weight or the free pack slots.
    reset(st);
    let weapon = borg_item { iqty: 1, aware: true, ident: true, weight: 40,
        tval: TV_SWORD as u8, dd: 2, ds: 6, to_h: 10, to_d: 20, ..empty };
    let worn_weapon = st.items.items[wield];
    st.items.items[wield] = weapon;
    let mut spare = borg_item { ident: false, needs_ident: true, to_h: 0, to_d: 0, ..weapon };
    for (index, byte) in b"{??}".iter().enumerate() {
        spare.desc[index] = *byte as core::ffi::c_char;
    }
    st.items.items[0] = spare;
    st.store.shops[home].ware[0] = borg_item { to_d: 19, ..weapon };
    let released = |st: &mut BorgState| gear_plan(st, wield, true).stock.iter()
        .find(|entry| entry.source == Pack(0)).map_or(0, |entry| entry.release);
    let weight = st.borg.tr(BI_WEIGHT);
    st.borg.trait_[BI_WEIGHT as usize] = st.borg.tr(BI_CARRY) / 2 + 500;
    assert_eq!(crate::borg_town_live::shopping_weight_capacity(st, weapon.weight), 0);
    assert_eq!(released(st), 1, "a heavy pack does not remove the Home alternative");
    st.borg.trait_[BI_WEIGHT as usize] = weight;
    st.store.shops[home].ware[0] = empty;
    st.items.items[1] = borg_item { iqty: 2, to_d: 19, ..weapon };
    assert_eq!(engine::pack_slots_free(), 0, "the fixture kit fills the pack");
    assert_eq!(released(st), 1, "a full pack does not remove the stacked alternative");
    st.items.items[wield] = worn_weapon;

    // Permanent lights follow the ranked plan alone: one backup stays.
    reset(st);
    let light_slot = wield + 5;
    let worn_light = st.items.items[light_slot];
    let mut lantern = borg_item { iqty: 1, aware: true, ident: true, value: 300, kind: 1,
        tval: TV_LIGHT as u8, weight: 50, ..empty };
    for flag in [OF_NO_FUEL, OF_LIGHT_2] {
        let bit = (flag as i32 - engine::FLAG_START) as usize;
        lantern.flags[bit / 8] |= 1 << (bit % 8);
    }
    let spare_lantern = lantern;
    lantern.modifiers[crate::headers::list_object_modifiers_h::OBJ_MOD_LIGHT as usize] = 1;
    st.items.items[light_slot] = lantern;
    st.items.items[0] = spare_lantern;
    st.items.items[1] = spare_lantern;
    assert_eq!(crate::borg_light::surplus_light(st), None, "the gear plan owns permanent lights");
    let plan = gear_plan(st, light_slot, true);
    let released: Vec<_> = [Pack(0), Pack(1)].iter().map(|source| plan.stock.iter()
        .find(|entry| entry.source == *source).map_or(0, |entry| entry.release)).collect();
    assert_eq!(released, [0, 1], "keep one permanent backup");
    st.items.items[light_slot] = worn_light;

    // #1308: one unknown-rune spare per slot, two for the ring fingers.
    reset(st);
    st.borg.trait_[BI_AID as usize] = 0;
    let unknown = |item: borg_item| {
        let mut item = borg_item { ident: false, needs_ident: true, ..item };
        for (index, byte) in b"{??}".iter().enumerate() {
            item.desc[index] = *byte as core::ffi::c_char;
        }
        item
    };
    let dagger = borg_item { iqty: 1, aware: true, value: 100, tval: TV_SWORD as u8, weight: 12,
        dd: 1, ds: 4, ..empty };
    st.items.items[0] = unknown(dagger);
    st.items.items[1] = unknown(borg_item { value: 300, ego_idx: 5, ..dagger });
    st.items.items[2] = unknown(borg_item { tval: TV_BOW as u8, weight: 5, ..dagger });
    st.items.items[3] = unknown(borg_item { iqty: 3, ..robe });
    let excess = |st: &BorgState, whole| unknown_rune_excess(st, whole).map(|drop| (drop.slot, drop.quantity));
    st.borg.trait_[BI_AID as usize] = 1;
    assert_eq!(excess(st, false), None, "identification comes before the cap");
    let blind = st.borg.tr(BI_ISBLIND);
    st.borg.trait_[BI_ISBLIND as usize] = 1;
    assert_eq!(excess(st, false), Some((0, 1)), "a scroll the Borg cannot read does not hold the cap");
    st.borg.trait_[BI_ISBLIND as usize] = blind;
    st.borg.trait_[BI_AID as usize] = 1000;
    assert!(!crate::borg_magic::borg_spell_okay(st, crate::borg_headers::borg_magic_h::IDENTIFY_RUNE));
    assert_eq!(excess(st, false), Some((0, 1)), "a spell the Borg cannot cast now does not hold the cap");
    st.borg.trait_[BI_AID as usize] = 0;
    assert_eq!(excess(st, false), Some((0, 1)), "the lower-valued unknown dagger leaves");
    st.items.items[0] = empty;
    assert_eq!(excess(st, false), Some((3, 2)), "an unknown stack keeps one copy");
    assert_eq!(excess(st, true), None, "trimming a stack frees no pack slot");
    st.items.items[3] = empty;
    assert_eq!(excess(st, false), None, "one unknown weapon and one unknown launcher stay");
    st.items.items[0] = unknown(dagger);
    for (index, byte) in b"{@w1, ??}".iter().enumerate() {
        st.items.items[0].desc[index] = *byte as core::ffi::c_char;
    }
    assert_eq!(excess(st, false), None, "a deliberate inscription keeps its protection");
    reset(st);
    let ring = borg_item { iqty: 1, aware: true, value: 200, tval: TV_RING as u8, weight: 1, ..empty };
    for slot in 0..3 {
        st.items.items[slot] = unknown(borg_item { value: 200 + slot as i32, ..ring });
    }
    assert_eq!(excess(st, false), Some((0, 1)), "two unknown rings fill both fingers");
    st.trait_swap.armour_swap = 1;
    assert_eq!(excess(st, false), None, "the active swap is not an unknown spare");

    // #1309: retained gear covers by its visible properties. A worn,
    // partly known artifact cloak and a carried artifact cloak with an
    // untried activation release the plain cloak (#1304's cloak slot).
    reset(st);
    let cloak_slot = wield + 7;
    let worn_cloak = st.items.items[cloak_slot];
    let cloak = borg_item { iqty: 1, aware: true, ident: true, value: 100, tval: TV_CLOAK as u8,
        ac: 1, weight: 10, ..empty };
    st.items.items[cloak_slot] = borg_item { to_a: 12, ident: false, needs_ident: true, art_idx: 3, ..cloak };
    st.items.items[0] = borg_item { to_a: 15, art_idx: 9, activ_idx: 5, ident: false, ..cloak };
    st.items.items[1] = borg_item { to_a: 10, ..cloak };
    let entry = |st: &mut BorgState, source| gear_plan(st, cloak_slot, true).stock.into_iter()
        .find(|entry| entry.source == source).map(|entry| (entry.stash, entry.release));
    assert_eq!(entry(st, Pack(1)), Some((0, 1)), "the retained artifacts cover the plain cloak");
    assert_eq!(entry(st, Pack(0)), Some((0, 0)), "the plan never stores or releases retained gear");
    st.borg.trait_[BI_AID as usize] = 0;
    st.items.items[2] = unknown(borg_item { iqty: 2, ..cloak });
    assert_eq!(entry(st, Pack(2)), Some((0, 2)), "two retained artifacts cover unresolved armour");
    st.items.items[2] = empty;
    st.items.items[0].cursed = true;
    assert_eq!(entry(st, Pack(1)), Some((1, 0)), "a known curse removes the cover: the plain cloak is the backup");
    st.items.items[cloak_slot] = worn_cloak;
}

#[cfg(test)]
mod tests {
    use super::*;

    /// borg-reborn-rs (#1464): the ranking and the release of a spare digger,
    /// given the skill each tool gives (`digging_skills` measures it with the
    /// engine's Strength and weight terms in the native case).
    #[test]
    fn one_digger_is_kept_the_best() {
        // (to-hit, to-dam, weight in 1/10 lb, skill)
        let tool = |to_h: i16, to_d: i16, weight: i16, skill: i32| -> Digger {
            (borg_item { iqty: 1, aware: true, ident: true, tval: TV_DIGGING as u8, weight, to_h, to_d,
                ..crate::borg_item::blank_item() }, skill)
        };
        let release = |spare: usize, kit: &[Digger]| {
            let peers: Vec<_> = kit.iter().enumerate()
                .filter(|(i, _)| *i != spare)
                .map(|(i, tool)| (GearLocation::Pack(i), *tool, tool.0.iqty)).collect();
            redundant_digger_copies(&(GearLocation::Pack(spare), kit[spare]), &peers)
        };
        // Two plain shovels of one weight: the better combat bonuses stay.
        let plain = [tool(1, 5, 60, 26), tool(3, 5, 60, 26)];
        assert_eq!([release(0, &plain), release(1, &plain)], [1, 0]);
        // Lighter first, whatever the bonuses.
        let light = [tool(3, 5, 60, 26), tool(0, 0, 45, 26)];
        assert_eq!([release(0, &light), release(1, &light)], [1, 0]);
        // An exact tie keeps the first.
        let twins = [tool(1, 5, 60, 26), tool(1, 5, 60, 26)];
        assert_eq!([release(0, &twins), release(1, &twins)], [0, 1]);
        // The skill of the character decides first: a heavy tool that
        // cannot be held digs worse than its flags say.
        let heavy = [tool(0, 0, 250, 40), tool(9, 9, 60, 55)];
        assert_eq!([release(0, &heavy), release(1, &heavy)], [1, 0]);
        // The recorded three tools of turn 3,435,921: a Shovel of Digging
        // (+4,+1), the Earthquakes (+10,+9) and a Shovel of Digging (+7,+5).
        let kit = [tool(4, 1, 60, 66), tool(10, 9, 60, 86), tool(7, 5, 60, 66)];
        assert_eq!([release(0, &kit), release(1, &kit), release(2, &kit)], [1, 0, 1]);
        // The only digger stays, and a worn weaker one does not release a better spare.
        assert_eq!(release(0, &kit[..1]), 0);
        let worn = [(GearLocation::Worn(0), tool(0, 0, 60, 26), 1)];
        assert_eq!(redundant_digger_copies(&(GearLocation::Pack(0), kit[0]), &worn), 0);
        // A digger at Home is no alternative to the only carried one, and a
        // combat weapon never is.
        let home = [(GearLocation::Home(0), kit[1], 1)];
        assert_eq!(redundant_digger_copies(&(GearLocation::Pack(0), kit[0]), &home), 0);
        let sword = [(GearLocation::Worn(0), (borg_item { tval: TV_SWORD as u8, ..kit[1].0 }, 86), 1)];
        assert_eq!(redundant_digger_copies(&(GearLocation::Pack(0), kit[0]), &sword), 0);
        // A better carried tool releases the weaker one at Home.
        let carried = [(GearLocation::Pack(0), kit[1], 1)];
        assert_eq!(redundant_digger_copies(&(GearLocation::Home(0), kit[0]), &carried), 1);
    }

    #[test]
    fn unknown_rune_tags_and_shop_learning() {
        let desc = |text: &[u8]| {
            let mut out = [0 as core::ffi::c_char; 80];
            for (d, &s) in out.iter_mut().zip(text) { *d = s as core::ffi::c_char; }
            out
        };
        assert!(game_tags_only(&desc(b"a Dagger (1d4) (+6,+2) {??}")));
        assert!(game_tags_only(&desc(b"a Dagger (1d4) (+6,+2) {ignore, ??}")));
        assert!(game_tags_only(&desc(b"a Dagger (1d4) (+6,+2)")));
        assert!(!game_tags_only(&desc(b"a Dagger (1d4) (+6,+2) {@w1, ??}")), "keep a deliberate inscription");
        let mut sling = borg_item { tval: TV_BOW as u8, needs_ident: true, ..crate::borg_item::blank_item() };
        assert!(teaches_on_sale(&sling));
        sling.needs_ident = false;
        assert!(!teaches_on_sale(&sling), "a known item teaches nothing");
        let scroll = borg_item { tval: TV_SCROLL as u8, needs_ident: true, ..sling };
        assert!(!teaches_on_sale(&scroll), "flavours follow their own sale policy");
    }

    #[test]
    fn an_untrusted_worn_randart_does_not_make_a_backup_look_covered() {
        use crate::headers::list_elements_h::ELEM_FIRE;
        let boots = |source, power: i32| {
            let item = borg_item { iqty: 1, tval: TV_BOOTS as u8, weight: 20, to_a: power as i16,
                ..crate::borg_item::blank_item() };
            GearChoice { source, item, power, lighter: false, backup: true, wearable: true, observed: false, trusted: true }
        };
        let mut choices = [boots(GearLocation::Worn(0), 30), boots(GearLocation::Pack(0), 15), boots(GearLocation::Pack(1), 20)];
        choices[0].item.el_info[ELEM_FIRE as usize].res_level = 1;
        choices[1].item.el_info[ELEM_FIRE as usize].res_level = 1;
        assert_eq!(backup_counts(&choices, &[0], 1, 0, true, None), [1, 0, 1], "the worn boots cover rFire, so power decides");
        choices[0].trusted = false;
        assert_eq!(backup_counts(&choices, &[0], 1, 0, true, None), [1, 1, 0], "a partly known randart covers nothing");
    }

    #[test]
    fn an_untrusted_worn_randart_weapon_is_no_melee_alternative() {
        let item = borg_item { iqty: 1, aware: true, tval: TV_SWORD as u8, art_idx: 4, dd: 2, ds: 5,
            to_h: 9, to_d: 12, ..crate::borg_item::blank_item() };
        let mut worn = GearChoice { source: GearLocation::Worn(0), item, power: 0, lighter: false,
            backup: false, wearable: true, observed: false, trusted: true };
        assert!(melee_cover_choice(&worn, 1), "a visible standard artifact weapon covers");
        worn.trusted = false;
        assert!(!melee_cover_choice(&worn, 1), "a partly known randart weapon does not, even worn");
    }

    #[test]
    fn retained_cover_excludes_known_curses_and_randarts() {
        let cloak = borg_item { iqty: 1, aware: true, tval: TV_CLOAK as u8, art_idx: 9, activ_idx: 5,
            ..crate::borg_item::blank_item() };
        assert!(cover_eligible(&cloak, false, true, false), "a retained standard artifact covers");
        assert!(!cover_eligible(&cloak, false, true, true), "a partly known random artifact covers nothing");
        assert!(!cover_eligible(&borg_item { cursed: true, ..cloak }, false, true, false), "a known curse removes the cover");
        let plain = borg_item { art_idx: 0, activ_idx: 0, ..cloak };
        assert!(cover_eligible(&plain, true, false, true), "worn plain gear covers under randarts");
        assert!(!cover_eligible(&plain, false, false, false), "an unprotected spare is not retained");
    }

    #[test]
    fn cloak_backup_keeps_stealth_and_requires_a_pound_for_an_extra_copy() {
        let cloak = |source, power, weight, stealth| {
            let mut item = borg_item { iqty: 1, tval: TV_CLOAK as u8, weight,
                to_a: power as i16, ..crate::borg_item::blank_item() };
            item.modifiers[crate::headers::list_object_modifiers_h::OBJ_MOD_STEALTH as usize] = stealth;
            GearChoice { source, item, power, lighter: true, backup: true, wearable: true, observed: false, trusted: true }
        };
        let choices = [
            cloak(GearLocation::Worn(0), 20, 25, 0),
            cloak(GearLocation::Home(0), 18, 25, 0),
            cloak(GearLocation::Pack(0), 10, 25, 2),
            cloak(GearLocation::Pack(1), 8, 16, 0),
            cloak(GearLocation::Pack(2), 7, 15, 0),
        ];
        assert_eq!(backup_counts(&choices, &[0], 1, 0, true, None), [1, 0, 1, 0, 1]);
    }

    #[test]
    fn extra_home_backups_need_a_distinct_property_and_home_room() {
        use crate::headers::list_elements_h::ELEM_NEXUS;
        use crate::headers::list_object_flags_h::OF_FREE_ACT;
        let boots = |source, power: i32| {
            let item = borg_item { iqty: 1, tval: TV_BOOTS as u8, weight: 20, to_a: power as i16,
                ..crate::borg_item::blank_item() };
            GearChoice { source, item, power, lighter: false, backup: true, wearable: true, observed: false, trusted: true }
        };
        let mut choices = [boots(GearLocation::Worn(0), 30), boots(GearLocation::Pack(0), 20),
            boots(GearLocation::Home(0), 19), boots(GearLocation::Pack(1), 18)];
        let bit = (OF_FREE_ACT as i32 - engine::FLAG_START) as usize;
        choices[1].item.flags[bit / 8] |= 1 << (bit % 8);
        choices[2].item.el_info[ELEM_NEXUS as usize].res_level = 1;
        assert_eq!(backup_counts(&choices, &[0], 1, 0, true, None), [1, 1, 0, 0], "one backup per slot");
        assert_eq!(backup_counts(&choices, &[0], 1, 1, false, None), [1, 1, 1, 0],
            "the rNexus boots stay at Home; the plain boots leave");
        choices[2].source = GearLocation::Pack(2);
        assert_eq!(backup_counts(&choices, &[0], 1, 1, false, None), [1, 1, 0, 0], "no Home room for a carried extra");
        assert_eq!(backup_counts(&choices, &[0], 1, 1, true, None), [1, 1, 1, 0]);
        assert_eq!(backup_counts(&choices, &[0], 1, 2, true, None), [1, 1, 1, 0], "no distinct property, no extra");

        // Worn Free Action and a kept rNexus backup together cover boots
        // with both.
        choices[0].item.flags[bit / 8] |= 1 << (bit % 8);
        choices[1].item.flags[bit / 8] &= !(1 << (bit % 8));
        choices[1].item.el_info[ELEM_NEXUS as usize].res_level = 1;
        choices[2].item.flags[bit / 8] |= 1 << (bit % 8);
        assert_eq!(backup_counts(&choices, &[0], 1, 1, true, None), [1, 1, 0, 0], "every property is already kept");

        // A partly known worn randart that appears to give Free Action
        // covers nothing: the fully known extra with Free Action stays.
        choices[0].trusted = false;
        assert_eq!(backup_counts(&choices, &[0], 1, 1, true, None), [1, 1, 1, 0],
            "only the untrusted worn randart appears to cover the extra's property");
    }

    /// #1316: at one backup per slot (`extra` 0), an extra that adds a
    /// protection nothing kept or worn gives stays at Home and uses no count.
    #[test]
    fn protection_backups_do_not_count_against_the_limit() {
        use crate::headers::list_elements_h::{ELEM_NEXUS, ELEM_POIS};
        use crate::headers::list_object_flags_h::OF_FREE_ACT;
        let boots = |source, power: i32| {
            let item = borg_item { iqty: 1, tval: TV_BOOTS as u8, weight: 20, to_a: power as i16,
                ..crate::borg_item::blank_item() };
            GearChoice { source, item, power, lighter: false, backup: true, wearable: true, observed: false, trusted: true }
        };
        let mut choices = [boots(GearLocation::Worn(0), 30), boots(GearLocation::Pack(0), 20),
            boots(GearLocation::Home(0), 19), boots(GearLocation::Home(1), 18), boots(GearLocation::Pack(1), 17)];
        let bit = (OF_FREE_ACT as i32 - engine::FLAG_START) as usize;
        choices[1].item.flags[bit / 8] |= 1 << (bit % 8);
        choices[2].item.el_info[ELEM_NEXUS as usize].res_level = 1;
        choices[3].item.el_info[ELEM_POIS as usize].res_level = 1;
        let kit = crate::borg_item::blank_item();
        assert_eq!(backup_counts(&choices, &[0], 1, 0, true, None), [1, 1, 0, 0, 0], "#1310 at one backup");
        assert_eq!(backup_counts(&choices, &[0], 1, 0, true, Some(&kit)), [1, 1, 1, 1, 0],
            "rNexus and rPois stay at Home; the plain boots leave");
        let mut resists = kit;
        resists.el_info[ELEM_POIS as usize].res_level = 1;
        assert_eq!(backup_counts(&choices, &[0], 1, 0, true, Some(&resists)), [1, 1, 1, 0, 0],
            "rPois from another worn slot covers the rPois boots");
        choices[2].source = GearLocation::Pack(2);
        assert_eq!(backup_counts(&choices, &[0], 1, 0, false, Some(&kit)), [1, 1, 0, 1, 0],
            "a carried extra still needs Home room");
    }

    /// #1416: a cap of two spares counts artifacts like any other spare.
    /// Rereview of #1416: the lighter alternative the plan chose keeps a place
    /// after the active swap, whatever two heavier spares score.
    #[test]
    fn the_lighter_alternative_keeps_its_place_under_the_cap() {
        use GearLocation::{Home, Pack};
        let entry = |source, power, weight, pinned, reserved| CapEntry { copies: 1, pinned, reserved, power, weight, source };
        let stacks = [entry(Home(0), 80, 150, false, false), entry(Home(1), 70, 150, false, false),
            entry(Pack(0), 10, 50, false, true)];
        assert_eq!(cap_spares(&stacks, 2), [1, 0, 1], "the best spare and the lighter one");
        let with_swap = [entry(Pack(1), 5, 150, true, false), entry(Home(0), 80, 150, false, false),
            entry(Pack(0), 10, 50, false, true)];
        assert_eq!(cap_spares(&with_swap, 2), [1, 0, 1], "the swap and the lighter one; no room for the best");
        let no_light = [entry(Home(0), 80, 150, false, false), entry(Home(1), 70, 150, false, false),
            entry(Pack(0), 10, 50, false, false)];
        assert_eq!(cap_spares(&no_light, 2), [1, 1, 0], "no lighter pick: power decides");
    }

    /// PR #1459 rereview: a stack of two lighter weapons gives the lighter role one copy,
    /// and the regular backup keeps the other place.
    /// PR #1459 rereview: of a stack of active swap weapons one copy is pinned; the others
    /// compete, so a better spare keeps its place under the cap of two.
    #[test]
    fn only_one_copy_of_a_swap_stack_is_pinned() {
        use GearLocation::{Home, Pack};
        let part = |copies, pinned, source, power| CapEntry { copies, pinned, reserved: false, power, weight: 100, source };
        let entries = [part(1, true, Pack(0), 5), part(2, false, Pack(0), 5), part(1, false, Home(0), 80)];
        assert_eq!(cap_spares(&entries, 2), [1, 0, 1], "the swap copy and the better spare; the duplicates go");
    }

    #[test]
    fn a_stack_of_lighter_weapons_does_not_take_both_places() {
        use GearLocation::{Home, Pack};
        let stack = |copies, reserved, source, power, weight| CapEntry { copies, pinned: false, reserved, power, weight, source };
        // The stack split as `gear_plan` does: one reserved copy, the rest by power.
        let entries = [stack(1, true, Pack(0), 10, 50), stack(1, false, Pack(0), 10, 50), stack(1, false, Home(0), 80, 150)];
        assert_eq!(cap_spares(&entries, 2), [1, 0, 1], "the lighter copy and the regular backup");
    }

    #[test]
    fn the_melee_cap_ranks_by_power_then_weight() {
        use GearLocation::{Home, Pack};
        let entry = |source, copies, power, weight, pinned| CapEntry { copies, pinned, reserved: false, power, weight, source };
        let stacks = [entry(Home(0), 1, 50, 120, false), entry(Home(1), 1, 80, 150, false),
            entry(Pack(0), 1, 80, 100, false), entry(Pack(1), 1, 10, 50, false)];
        assert_eq!(cap_spares(&stacks, 2), [0, 1, 1, 0], "power first, the lighter on a tie");
        assert_eq!(cap_spares(&stacks, 0), [0, 0, 0, 0]);
        assert_eq!(cap_spares(&stacks, 8), [1, 1, 1, 1]);
        let stack = [entry(Pack(0), 3, 40, 100, false), entry(Home(0), 1, 90, 100, false)];
        assert_eq!(cap_spares(&stack, 2), [1, 1], "copies of one stack share the room");
        let swap = [entry(Pack(0), 1, 10, 100, true), entry(Home(0), 1, 90, 100, false), entry(Home(1), 1, 80, 100, false)];
        assert_eq!(cap_spares(&swap, 2), [1, 1, 0], "a pinned swap counts and stays");
        let pinned = [entry(Pack(0), 1, 10, 100, true), entry(Pack(1), 1, 10, 100, true), entry(Home(0), 1, 90, 100, false)];
        assert_eq!(cap_spares(&pinned, 1), [1, 1, 0], "pinned stacks stay even over the cap");
    }

    #[test]
    fn better_options_count_across_all_three_locations() {
        use GearLocation::{Home, Pack, Worn};
        let covers = |have: &i32, need: &i32| have >= need;
        for peers in [[(Worn(0), 6, 1), (Home(0), 5, 1)], [(Worn(0), 6, 1), (Pack(0), 5, 1)],
            [(Home(0), 6, 1), (Pack(0), 5, 1)]]
        {
            for spare in [Pack(1), Home(1)] {
                assert_eq!(covered_copies(&(spare, 1), &peers, 5, 1, 2, covers), 5);
                assert_eq!(covered_copies(&(spare, 1), &peers, 5, 1, 3, covers), 4);
            }
        }
    }

    #[test]
    fn cleanup_keeps_one_equivalent_option_and_preserves_distinct_roles() {
        use GearLocation::{Home, Pack, Worn};
        let covers = |have: &(i32, bool), need: &(i32, bool)| have.0 >= need.0 && (have.1 || !need.1);
        let mut gear = vec![(Worn(0), (8, false), 1), (Home(0), (8, false), 1), (Home(1), (7, false), 1),
            (Pack(0), (6, false), 1), (Pack(1), (5, true), 1)];
        // The same value on two stacks counts as one better option.
        assert_eq!(covered_copies(&(Pack(2), (7, false)), &gear[..2], 1, 1, 2, covers), 0);
        assert_eq!(covered_copies(&(Home(0), (8, false)), &gear[..1], 3, 2, 2, covers), 2);
        for i in (1..gear.len()).rev() {
            let (source, quality, copies) = gear.remove(i);
            if covered_copies(&(source, quality), &gear, copies, 1, 2, covers) == 0 {
                gear.insert(i, (source, quality, copies));
            }
        }
        assert_eq!(gear, [(Worn(0), (8, false), 1), (Home(1), (7, false), 1), (Pack(1), (5, true), 1)]);
    }

    #[test]
    fn an_uninspected_weapon_keeps_its_distinct_observed_roles() {
        let mut spare = crate::borg_item::blank_item();
        let candidate = spare;
        let mut trial = Melee { dice: 8, bonus: 0, blows: 100, hit: 10, armor: 10, speed: 110, saving_throw: 40 };
        let primary = Melee { dice: 12, ..trial };
        let bit = (OF_FEATHER as i32 - engine::FLAG_START) as usize;
        spare.flags[bit / 8] |= 1 << (bit % 8);
        spare.el_info[0].res_level = 1;
        spare.modifiers[OBJ_MOD_WIS as usize] = 3;
        let other_worn = spare;
        assert!(!observed_melee_properties_cover(&candidate, &primary, &spare, &trial, &[], false));
        assert!(observed_melee_properties_cover(&candidate, &primary, &spare, &trial, &[&other_worn], false));
        assert!(!observed_melee_properties_cover(&candidate, &primary, &spare, &trial, &[&other_worn], true));
        trial.saving_throw += 1;
        assert!(!observed_melee_properties_cover(&candidate, &primary, &spare, &trial, &[&other_worn], false));
        trial.saving_throw -= 1;
        spare.slays[1] = 3;
        assert!(!observed_melee_properties_cover(&candidate, &primary, &spare, &trial, &[&other_worn], false));
    }

    #[test]
    fn drawbacks_do_not_count_as_spare_advantages() {
        let mut spare = crate::borg_item::blank_item();
        let worn = spare;
        let bit = (OF_FRAGILE as i32 - engine::FLAG_START) as usize;
        spare.flags[bit / 8] |= 1 << (bit % 8);
        assert!(known_properties_cover(&worn, &spare));
        assert!(!known_properties_cover(&spare, &worn));
        spare.el_info[0].res_level = 1;
        assert!(!known_properties_cover(&worn, &spare));
        spare.el_info[0].res_level = 0;
        spare.slays[1] = 3;
        assert!(!known_properties_cover(&worn, &spare));
    }

    #[test]
    fn home_armour_keeps_uncovered_resistance_and_lighter_kits() {
        let mut spare = borg_item { iqty: 1, ident: true, aware: true, weight: 60,
            tval: TV_SOFT_ARMOR as u8, ac: 12, to_a: 1, ..crate::borg_item::blank_item() };
        let better = borg_item { to_a: 7, ..spare };
        spare.el_info[0].res_level = 1;
        let shield = spare;
        assert!(!static_gear_covers(&better, &spare, &[], true, false));
        assert!(static_gear_covers(&better, &spare, &[&shield], true, false));
        spare.weight -= 1;
        assert!(!static_gear_covers(&better, &spare, &[&shield], true, false));
        assert!(!static_gear_covers(&spare, &spare, &[], false, false));
        assert!(static_gear_covers(&spare, &spare, &[], true, false));
    }

    #[test]
    fn launcher_comparison_keeps_ammunition_and_accuracy_tradeoffs() {
        let sling = borg_item { iqty: 1, ident: true, aware: true, tval: TV_BOW as u8,
            sval: 1, pval: 2, weight: 5, to_h: 17, to_d: 6, ..crate::borg_item::blank_item() };
        let plain = borg_item { to_h: 5, to_d: 4, ..sling };
        let damage_sling = borg_item { to_h: 15, to_d: 8, ..sling };
        let bow = borg_item { sval: 2, ..plain };
        assert!(static_gear_covers(&sling, &plain, &[], false, false));
        assert!(!static_gear_covers(&sling, &damage_sling, &[], true, false));
        assert!(!static_gear_covers(&damage_sling, &sling, &[], true, false));
        assert!(!static_gear_covers(&sling, &bow, &[], true, false));
    }

    #[test]
    fn a_spare_survives_a_speed_or_accuracy_tradeoff() {
        let worn = Kit { ammunition: 0, measures: [20, 109, 0, 500, 30, 0, 0, 0, 0] };
        let mut spare = Kit { ammunition: 0, measures: [15, 109, 0, 450, 30, 0, 0, 0, 0] };
        assert!(worn.dominates(&spare));
        spare.measures[1] = 110;
        assert!(!worn.dominates(&spare));
        spare.measures[1] = 109;
        spare.measures[2] = 0;
        let mut burdened = Kit { ammunition: worn.ammunition, measures: worn.measures };
        burdened.measures[2] = -20;
        assert!(!burdened.dominates(&spare));
        spare.measures[4] = 35;
        assert!(!worn.dominates(&spare));
        assert!(!worn.dominates(&worn));
    }
}
