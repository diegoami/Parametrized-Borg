//! borg-reborn-rs (#1652): the quiver's extra pack allocations.
//!
//! Angband charges the quiver one pack slot per `quiver_slot_size` units
//! (40, `lib/gamedata/constants.txt:138` `carry-cap:quiver-slot-size`), on the
//! units of all its entries together (`obj-gear.c:pack_slots_used:257-295`; a
//! thrown weapon counts `thrown-quiver-mult`, 5, a copy): eight stacks holding 124
//! shots take four slots, not eight, and dropping one stack frees a slot only
//! when the units left fall below a multiple of 40.
//!
//! `town_quiver_extra_slot_percent` (per class) is the share of its value that
//! ammunition keeps once it lies past the quiver's first allocation and past
//! the class's reserve: a class that shoots poorly gives its extra
//! allocations up for a better use of the slot more readily than a shooter
//! does. Two decisions read it:
//!
//! * **giving way** ([`release_one_allocation`]): in town, when the planner
//!   left a slot-opening purchase out for want of a pack slot
//!   (`borg_town_shadow::LivePlan::slot_value`), the cheapest set of whole
//!   quiver stacks whose removal frees at least one allocation goes, if its
//!   shooting value at the class's percent is below what the slot buys.
//!   Removing a stack that leaves the quiver in as many allocations frees
//!   nothing and earns nothing. Whole stacks only: the drop inscribes the
//!   stack `borg ignore`, which a partial drop would leave on the copies
//!   kept, so a quiver of one stack never gives way.
//! * **buying** (`borg_town_packing::Packing::extra`): the copies of a
//!   purchase that land past the first allocation and the reserve are worth
//!   the class's percent of their value, so a low-value top-up into an extra
//!   allocation does not crowd out a better ware.
//!
//! 100 (the compiled default) keeps today's play: no trim and no scaling.
use crate::params::{value, Param};

/// The class's percent (0 to 100); 100 = off.
pub(crate) fn extra_percent() -> i64 {
    i64::from(value(Param::town_quiver_extra_slot_percent)).clamp(0, 100)
}

pub(crate) fn enabled() -> bool {
    extra_percent() < 100
}

/// The usable shots the quiver trims never cut into: the largest of the town
/// trim reserve (a floor of shots), the Ranger's soft cap (shots each worth
/// the same up to it) and the ranged reserve (shots or flasks priced as a
/// trip requirement). These mean different things, but the existing trims
/// (`borg_junk::town_enchanted_quiver_surplus`, #1556) already floor the shots
/// at their largest, and the allocation trim keeps the same floor so that it
/// never drops below what another rule of the kit counts on. As shipped,
/// only the trim reserve is set below the Ranger, which runs this off.
pub(crate) fn reserve() -> i64 {
    i64::from(value(Param::town_quiver_trim_reserve)
        .max(value(Param::town_ranger_arrows_max))
        .max(value(Param::town_ranged_reserve))
        .max(0))
}

/// The allocations `units` quiver units take (`obj-gear.c:pack_slots_used:257-295`).
pub(crate) fn allocations(units: u32, block: u32) -> u32 {
    units.div_ceil(block.max(1))
}

/// The copies of `added` new units that land past the first allocation and
/// past `reserve`, on a quiver holding `used` units: those are worth the
/// class's percent. The first allocation and the reserve keep their value.
pub(crate) fn extra_copies(used: i64, added: i64, block: i64, reserve: i64) -> i64 {
    let full = block.max(1).max(reserve);
    (used.max(0) + added.max(0) - full.max(used.max(0))).clamp(0, added.max(0))
}

/// `value` with the part `extra` brings scaled to `percent`: what the
/// copies in the first allocation and the reserve are worth (`base`), plus
/// `percent` of what the copies past them add.
pub(crate) fn scaled_value(base: i64, all: i64, percent: i64) -> i64 {
    base + (all - base) * percent.clamp(0, 100) / 100
}

/// One quiver entry, as the allocation trim sees it.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct Entry {
    /// Its quiver units (copies, times `thrown_quiver_mult` for a thrown weapon).
    pub units: u32,
    /// Copies counted in the usable reserve (0 for ammunition the launcher
    /// cannot fire).
    pub usable: u32,
    /// The trim may remove the stack: known ordinary ammunition, no ego, no
    /// artifact, no curse, no inscription.
    pub eligible: bool,
    /// What a copy shoots for (its doubled average damage): of two sets with
    /// the same loss, the one removing the weaker shots goes.
    pub rank: i64,
}

/// The trim [`release_one_allocation`] chose: the quiver entries to drop,
/// weakest shots first, and their shooting value at the class's percent.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Release {
    pub entries: Vec<usize>,
    pub loss: i64,
}

/// More eligible entries than this are not searched exhaustively (the
/// quiver holds `quiver_size`, 10): the weakest stacks are then the only ones
/// tried.
const SEARCH: usize = 12;

/// The whole stacks whose removal frees a pack slot the quiver takes: the
/// set that lowers its allocations by one or more (review of #1653: a large
/// stack may free two), keeps at least one allocation and `reserve` usable
/// shots, and loses the least shooting value (`loss` of the
/// set, scaled to `percent`; None for a set that may not go), then the
/// weakest shots, then the fewest units.
/// `None` when the quiver takes one allocation or none, when no such set
/// exists, or when the cheapest costs `slot_value` or more: the slot is
/// worth less than the shots.
pub(crate) fn release_one_allocation(entries: &[Entry], block: u32, reserve: i64, percent: i64,
    slot_value: i64, loss: impl Fn(&[usize]) -> Option<i64>) -> Option<Release> {
    let block = block.max(1);
    let units: u32 = entries.iter().map(|e| e.units).sum();
    let have = allocations(units, block);
    if have < 2 || slot_value <= 0 { return None; }
    let need = units - (have - 1) * block;
    let usable: i64 = entries.iter().map(|e| i64::from(e.usable)).sum();
    let mut pool: Vec<usize> = (0..entries.len()).filter(|&i| entries[i].eligible && entries[i].units > 0).collect();
    pool.sort_by_key(|&i| (entries[i].rank, i));
    pool.truncate(SEARCH);
    let mut best: Option<((i64, i64, u32, Vec<usize>), Release)> = None;
    for mask in 1u32..(1 << pool.len()) {
        // `pool` is in rank order: the set's weakest stack comes first.
        let set: Vec<usize> = (0..pool.len()).filter(|b| mask & (1 << b) != 0).map(|b| pool[b]).collect();
        let removed: u32 = set.iter().map(|&i| entries[i].units).sum();
        // At least one allocation freed, and one kept.
        if removed < need || allocations(units - removed, block) == 0 { continue; }
        let kept = usable - set.iter().map(|&i| i64::from(entries[i].usable)).sum::<i64>();
        if kept < reserve { continue; }
        let Some(loss) = loss(&set) else { continue };
        let scaled = loss.max(0) * percent.clamp(0, 100) / 100;
        let shots: i64 = set.iter().map(|&i| entries[i].rank * i64::from(entries[i].units)).sum();
        let key = (scaled, shots, removed, set.clone());
        if best.as_ref().is_none_or(|(k, _)| key < *k) {
            best = Some((key, Release { entries: set, loss: scaled }));
        }
    }
    best.map(|(_, r)| r).filter(|r| r.loss < slot_value)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(units: u32, rank: i64) -> Entry { Entry { units, usable: units, eligible: true, rank } }

    /// A crowded kit: 124 shots in eight stacks, four allocations; what each
    /// shot is worth to the trip (the same model loss per copy for any class).
    fn mage_quiver() -> Vec<Entry> {
        vec![entry(40, 9), entry(20, 7), entry(15, 7), entry(12, 8), entry(10, 8), entry(10, 9), entry(9, 10), entry(8, 11)]
    }

    fn per_copy(entries: &[Entry], value: i64) -> impl Fn(&[usize]) -> Option<i64> + '_ {
        move |set: &[usize]| Some(set.iter().map(|&i| i64::from(entries[i].units) * value).sum())
    }

    /// #1652, acceptance 1: with the same crowded kit and the same slot to
    /// fill, a Mage (shooting skill 20+15 a level, class.txt) gives up an
    /// extra allocation that a Ranger (72+45) keeps.
    #[test]
    fn a_weak_shooter_gives_up_an_extra_allocation_a_ranger_keeps() {
        let q = mage_quiver();
        let slot_value = 100;
        let loss = per_copy(&q, 30);
        let mage = release_one_allocation(&q, 40, 30, 30, slot_value, &loss);
        let ranger = release_one_allocation(&q, 40, 30, 100, slot_value, &loss);
        let mage = mage.expect("the Mage frees a slot");
        assert!(mage.loss < slot_value);
        assert_eq!(ranger, None, "the Ranger's shots are worth more than the slot");
        // The same set, at full value, is what the Ranger would have lost.
        assert!(loss(&mage.entries).unwrap() >= slot_value);
    }

    /// #1652, acceptance 2: several low-value stacks together cross a
    /// boundary; one distinct stack that leaves the quiver in as many
    /// allocations earns no slot.
    #[test]
    fn several_stacks_cross_a_boundary_and_one_alone_earns_nothing() {
        // 124 units: four allocations; 4 units must go for three.
        let q = vec![entry(40, 9), entry(40, 9), entry(41, 9), entry(2, 1), entry(1, 1)];
        let free = |_: &[usize]| Some(0);
        let r = release_one_allocation(&q, 40, 0, 50, 1, free).expect("a slot is freed");
        assert_eq!(r.entries, vec![0], "the cheapest set that crosses: one 40-unit stack");
        // The two weak stacks alone (3 units) do not cross: with only them
        // eligible, nothing is freed.
        let mut only_weak = q.clone();
        for e in only_weak.iter_mut().take(3) { e.eligible = false; }
        assert_eq!(release_one_allocation(&only_weak, 40, 0, 50, 1, free), None);
        // One large stack may free two allocations and still be the only way.
        let q = vec![Entry { eligible: false, ..entry(30, 9) }, entry(60, 5)];
        let r = release_one_allocation(&q, 40, 0, 50, 1, free).expect("the large stack frees a slot");
        assert_eq!(r.entries, vec![1]);
        // A quiver of one stack never gives way: it would be emptied.
        assert_eq!(release_one_allocation(&[entry(60, 5)], 40, 0, 0, 1_000, free), None);
        // Three stacks of 2 that need 5 units: two stacks are not enough.
        let q = vec![entry(40, 9), entry(2, 1), entry(2, 2), entry(2, 3)];
        // 46 units, two allocations: 6 must go, so all three weak stacks.
        let r = release_one_allocation(&q, 40, 0, 50, 1, free).expect("a slot is freed");
        assert_eq!(r.entries, vec![1, 2, 3], "the weakest stack first");
        // Ranked weakest first, whatever their quiver order.
        let q = vec![entry(40, 9), entry(2, 3), entry(2, 1), entry(2, 2)];
        let r = release_one_allocation(&q, 40, 0, 50, 1, free).unwrap();
        assert_eq!(r.entries, vec![2, 3, 1]);
    }

    /// The weakest shots go first when the model prices the sets alike, and
    /// no set cuts into the reserve or the first allocation.
    #[test]
    fn the_best_shots_and_the_reserve_stay() {
        let q = vec![entry(30, 12), entry(30, 4), entry(30, 5)];
        let free = |_: &[usize]| Some(0);
        // 90 units, three allocations: 10 must go; the weakest stack goes.
        let r = release_one_allocation(&q, 40, 0, 30, 1, free).unwrap();
        assert_eq!(r.entries, vec![1]);
        // A reserve of 70 usable shots leaves no set: 90 - 30 = 60 < 70.
        assert_eq!(release_one_allocation(&q, 40, 70, 30, 1, free), None);
        // One allocation only: nothing to release, whatever the slot is worth.
        assert_eq!(release_one_allocation(&[entry(40, 1)], 40, 0, 0, 1_000, free), None);
    }

    /// #1652, acceptance 3 (the buying side): the copies of a top-up into an
    /// extra allocation are scaled; the first allocation and the class
    /// reserve keep their full value.
    #[test]
    fn only_copies_past_the_first_allocation_and_the_reserve_are_scaled() {
        // An empty quiver: the first 40 copies are full value.
        assert_eq!(extra_copies(0, 40, 40, 30), 0);
        assert_eq!(extra_copies(0, 45, 40, 30), 5);
        // A Ranger's reserve of 70 extends the full-value copies.
        assert_eq!(extra_copies(40, 30, 40, 70), 0);
        assert_eq!(extra_copies(60, 20, 40, 70), 10);
        // The recorded Mage: 124 shots, three more are all extra.
        assert_eq!(extra_copies(124, 3, 40, 30), 3);
        assert_eq!(scaled_value(10, 110, 30), 40);
        assert_eq!(scaled_value(10, 110, 100), 110);
        assert_eq!(scaled_value(10, 110, 0), 10);
    }
}
