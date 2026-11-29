//! borg-reborn-rs (#1417): the Home gate reserve.
//!
//! The shops sell few of the consumables the Borg needs to pass the next
//! depth gates (`borg_prepared`: Scrolls of Teleportation, Potions of
//! Healing and Speed, ...), so a reserve builds only from what the Borg finds
//! or sees in the Black Market, a trip at a time. With `town_home_gate_reserve`
//! it banks them at Home once max depth reaches `town_home_gate_min_depth`:
//!
//! * **deposit**: a carried stack of a reserve kind keeps what the next gate
//!   and the trip need and stores the rest, up to the target, even when it is
//!   not overweight and when Home already holds the kind (`KitItem::gate_reserve`);
//! * **buy**: a Home purchase tops a kind up below its target;
//! * **withdraw**: when the descent target reaches a gate, [`withdraw`] takes
//!   from Home what the pack lacks for it. The gates keep counting the pack.
//!
//! The reserve kinds are the supply group's capabilities
//! (`borg_town_home_budget::Capability`) except the spare book; the Home
//! slots they fill are that group's 8 (#1435). Clear Mind, Emergency, Terror
//! and Cure Critical/Serious Wounds (#1433) are not in it.
use crate::borg_headers::borg_item_h::borg_item;
use crate::borg_headers::borg_trait_h::{BI_MAXDEPTH, BI_MAXSP};
use crate::borg_store::BORG_HOME;
use crate::borg_town_home_budget::{capability_of, copies_of, Capability};
use crate::borg_town_record::action;
use crate::borg_town_shadow::TownAction;
use crate::params::{value as param, Param};
use crate::state::BorgState;

/// The depth gates that ask for a count of a capability, from `borg_prepared`:
/// (the gate's first depth, the count it asks for), in depth order.
pub(crate) fn gates(capability: Capability) -> Vec<(i32, i32)> {
    let band = |depth: Param, count: Param| (param(depth), param(count));
    let mut gates = match capability {
        // The prepared gates and `borg_restock`'s escape rows (DL10, DL20), both read
        // `BI_ATELEPORT + BI_AESCAPE`; the DL36 row reads Teleport Level too (`deficit`).
        Capability::Teleport => vec![band(Param::prepared_dl10_min_depth, Param::prepared_dl10_min_teleports),
            band(Param::restock_dl10_min_depth, Param::restock_dl10_min_teleports),
            band(Param::restock_dl20_min_depth, Param::restock_dl20_min_teleports),
            band(Param::prepared_dl26_min_depth, Param::prepared_dl26_min_teleports)],
        Capability::Heal => vec![band(Param::prepared_dl46_min_depth, Param::prepared_dl46_min_heal),
            band(Param::prepared_dl56_min_depth, Param::prepared_dl56_min_heal),
            band(Param::prepared_dl100_min_depth, Param::prepared_dl100_min_healing_potions)],
        Capability::BigHeal => vec![band(Param::prepared_dl46_min_depth, Param::prepared_dl46_min_star_heal),
            band(Param::prepared_dl56_min_depth, Param::prepared_dl56_min_star_heal),
            band(Param::prepared_dl100_min_depth, Param::prepared_dl100_min_star_heal_or_life)],
        // The DL36 row of `borg_restock`: Teleport Level scrolls count with the teleports.
        Capability::LevelEscape => vec![band(Param::restock_dl36_min_depth, Param::restock_dl36_min_teleport_or_teleport_level)],
        Capability::Speed => vec![band(Param::prepared_dl100_min_depth, Param::prepared_dl100_min_speed_potions)],
        Capability::Mana => vec![band(Param::prepared_dl100_min_depth, Param::prepared_dl100_min_restore_mana)],
        _ => Vec::new(),
    };
    gates.retain(|&(_, count)| count > 0);
    gates.sort_unstable();
    gates
}

/// What the gates ask the pack for at `depth`: the count of the deepest gate
/// at or above it. The DL100 stock rows are left out: the static entry point
/// (`borg_prepared.rs`, #1417 review) skips `borg_prepared_aux`, so they are
/// hoarding targets only, not gates a departure checks.
pub(crate) fn requirement(capability: Capability, depth: i32) -> i32 {
    let aux = param(Param::prepared_dl100_min_depth);
    gates(capability).iter().filter(|&&(from, _)| from <= depth && from < aux).map(|&(_, count)| count).max().unwrap_or(0)
}

/// The depth the next trip is checked at: the Recall check depth of
/// `leave_town` (`recall_check_depth`), else DL1, where the town stairs lead
/// and no gate asks for anything (#1445).
pub(crate) fn departure_depth(st: &BorgState) -> i32 {
    crate::borg_think_dungeon_util::recall_check_depth(st).unwrap_or(1)
}

/// The copies a gate still lacks at `depth`, by the traits `borg_prepared`
/// reads, so any other provider (a spell, an escape item, *Healing*) counts:
/// teleports `BI_ATELEPORT + BI_AESCAPE`; Healing `BI_AHEAL` unless enough
/// *Healing* (`BI_AEZHEAL`) stands in; *Healing* only while the Healing count
/// is short too.
pub(crate) fn deficit(st: &BorgState, capability: Capability, depth: i32) -> i32 {
    use crate::borg_headers::borg_trait_h::{BI_AEZHEAL, BI_AHEAL};
    let need = requirement(capability, depth);
    let tr = |t| st.borg.tr(t);
    let star = requirement(Capability::BigHeal, depth);
    let heal_short = tr(BI_AEZHEAL) < star && tr(BI_AHEAL) < requirement(Capability::Heal, depth);
    let lacks = match capability {
        // PR #1459 review: the counts readiness reads (`teleport_uses`: charged staves
        // only, none under a teleport block), not the legacy aggregate.
        Capability::Teleport => need - crate::borg_prepared::teleport_uses(st, &|p| param(p), false),
        // The DL36 row counts Teleport Level scrolls with the teleports.
        Capability::LevelEscape => dl36_lacks(st, depth),
        Capability::Heal if tr(BI_AEZHEAL) < star => need - tr(BI_AHEAL),
        Capability::BigHeal if heal_short => need - tr(BI_AEZHEAL),
        _ => 0,
    };
    lacks.max(0)
}

/// What `borg_restock`'s DL36 row still lacks at `depth`.
fn dl36_lacks(st: &BorgState, depth: i32) -> i32 {
    if depth < param(Param::restock_dl36_min_depth) { return 0; }
    param(Param::restock_dl36_min_teleport_or_teleport_level)
        - crate::borg_prepared::teleport_uses(st, &|p| param(p), true)
}

/// The whole devices to take so the charges the engine hands over
/// (`floor(charges * taken / items)`, store.c / obj-util.c distribute) cover
/// `lacks`; all of them when none does.
pub(crate) fn device_items_for(lacks: i32, charges: i32, items: i32) -> i32 {
    if items <= 0 || charges <= 0 { return 0; }
    (1..=items).find(|&taken| charges * taken / items >= lacks).unwrap_or(items)
}

/// The copies to hold in all (pack and Home) at `max_depth`: the count of the
/// `lookahead`-th gate past it, or the deepest gate's when fewer lie ahead,
/// at least the count of the gate it has passed. A capability no gate names
/// uses `town_home_reserve_target`.
pub(crate) fn reserve_target_at(gates: &[(i32, i32)], max_depth: i32, lookahead: i32, fallback: i32) -> i32 {
    if gates.is_empty() { return fallback; }
    let passed = gates.iter().filter(|&&(from, _)| from <= max_depth).map(|&(_, count)| count).max().unwrap_or(0);
    let ahead: Vec<i32> = gates.iter().filter(|&&(from, _)| from > max_depth).map(|&(_, count)| count).collect();
    let next = if lookahead <= 0 { None } else { ahead.get(lookahead as usize - 1).or(ahead.last()).copied() };
    next.unwrap_or(passed).max(passed)
}

pub(crate) fn reserve_target(capability: Capability, max_depth: i32) -> i32 {
    reserve_target_at(&gates(capability), max_depth, param(Param::town_home_gate_lookahead),
        param(Param::town_home_reserve_target).max(1))
}

/// The copies a carried stack keeps: what the pack needs, and every copy
/// beyond what Home still wants to reach the target.
pub(crate) fn pack_keep(pack: i32, home: i32, need: i32, target: i32) -> i32 {
    need.max(pack - (target - home).max(0)).clamp(0, pack.max(0))
}

/// The routine is on: the switch, the Home reserve policy, and a max depth at
/// `town_home_gate_min_depth` (hoarding starts well before the gates ask).
pub(crate) fn active(st: &BorgState) -> bool {
    param(Param::town_home_gate_reserve) != 0 && crate::borg_town_home::enabled(st)
        && st.borg.tr(BI_MAXDEPTH) >= param(Param::town_home_gate_min_depth)
}

/// The capability a reserve kind serves; the caster-only ones only for a caster.
pub(crate) fn kind_of(st: &BorgState, item: &borg_item) -> Option<Capability> {
    let capability = capability_of(st, item)?;
    match capability {
        Capability::Book => None,
        Capability::Mana if st.borg.tr(BI_MAXSP) <= 0 => None,
        other => Some(other),
    }
}

/// (copies carried, copies at Home) of a capability.
pub(crate) fn held(st: &BorgState, capability: Capability) -> (i32, i32) {
    let count = |items: &[borg_item]| items.iter().filter(|it| it.iqty > 0 && capability_of(st, it) == Some(capability)
        && (!device(it) || crate::borg_item_use::ranged_device_reliable(st, it)))
        .map(copies_of).sum::<i32>();
    let pack = crate::borg_item::inven_wield() as usize;
    (count(&st.items.items[..pack]), count(&st.store.shops[BORG_HOME].ware))
}

/// A Scroll of Teleportation: it counts for the DL36 row as well as the teleports.
fn scroll_of_teleportation(st: &BorgState, item: &borg_item) -> bool {
    u32::from(item.tval) == crate::headers::list_tvals_h::TV_SCROLL && i32::from(item.sval) == st.item_val.sv_scroll_teleport
}

fn device(item: &borg_item) -> bool {
    use crate::headers::list_tvals_h::{TV_ROD, TV_STAFF, TV_WAND};
    matches!(u32::from(item.tval), TV_STAFF | TV_WAND | TV_ROD)
}

/// #1447: the copies of a capability's keep that fall to one stack when the
/// capability sits in several carried stacks: the earlier stacks keep first.
pub(crate) fn share_keep(keep_total: i32, earlier_copies: i32, copies: i32) -> i32 {
    (keep_total - earlier_copies).clamp(0, copies.max(0))
}

/// The copies (in stack units) a carried stack keeps, for `KitItem::gate_reserve`;
/// `None` when it is not a reserve kind. A device is stored whole or not at all.
pub(crate) fn keep(st: &BorgState, item: &borg_item, slot: usize) -> Option<i32> {
    if !active(st) { return None; }
    let capability = kind_of(st, item)?;
    let depth = st.borg.tr(BI_MAXDEPTH);
    let (pack, home) = held(st, capability);
    // A withdrawal that is due wins over banking the same kind.
    if deficit(st, capability, departure_depth(st)) > 0
        || scroll_of_teleportation(st, item) && deficit(st, Capability::LevelEscape, departure_depth(st)) > 0
    { return Some(i32::from(item.iqty)); }
    // A Scroll of Teleportation also counts for the DL36 row: its floor is the larger.
    let need = requirement(capability, departure_depth(st)).max(if scroll_of_teleportation(st, item) {
        requirement(Capability::LevelEscape, departure_depth(st))
    } else { 0 });
    let keep = pack_keep(pack, home, need, reserve_target(capability, depth));
    // This visit's withdrawal stays carried.
    if crate::borg_town_live::home_moved(st, item, false) { return Some(i32::from(item.iqty)); }
    // The gate needs the whole stack carried: that is a floor, not permission (PR #1459).
    if need >= pack && pack > 0 && !device(item) { return Some(i32::from(item.iqty)); }
    // PR #1459 rereview: a device leaves whole, and its charges are counted: it stays
    // when the pack would fall short of the need without it.
    if device(item) && pack - copies_of(item) < need { return Some(i32::from(item.iqty)); }
    // Home at its target wants nothing: the stack is an ordinary one.
    if keep >= pack { return None; }
    Some(if device(item) {
        if keep >= pack { i32::from(item.iqty) } else { 0 }
    } else {
        // `keep` is the stack-wide count; the planner's floor is per stack, and
        // a carried capability may sit in more than one stack: keep it all in
        // the first stack and none of the others' copies beyond what is wanted.
        let earlier: i32 = st.items.items[..slot].iter()
            .filter(|it| it.iqty > 0 && capability_of(st, it) == Some(capability)).map(copies_of).sum();
        share_keep(keep, earlier, i32::from(item.iqty))
    })
}

/// Whether a Home purchase of this ware (one copy) tops a reserve kind up.
pub(crate) fn wants_more(st: &BorgState, item: &borg_item) -> bool {
    if !active(st) { return false; }
    let Some(capability) = kind_of(st, item) else { return false; };
    let (pack, home) = held(st, capability);
    pack + home < reserve_target(capability, st.borg.tr(BI_MAXDEPTH))
}

/// Before Recall or the stairs: when the departure depth reaches a gate the
/// pack falls short of (by the traits `borg_prepared` reads), take from Home
/// what it lacks, in whole items. The planner solves again after each step.
pub(crate) fn withdraw(st: &BorgState) -> Option<TownAction> {
    if !active(st) || !crate::borg_town_home_budget::moves_left(st) { return None; }
    let depth = departure_depth(st);
    for capability in Capability::ALL {
        let lacks = deficit(st, capability, depth);
        if lacks == 0 { continue; }
        let ware = &st.store.shops[BORG_HOME].ware;
        let stock = crate::engine::store_stock(&st.access, BORG_HOME);
        for (slot, item) in ware.iter().enumerate() {
            // The DL36 row counts Teleport Level scrolls and Scrolls of Teleportation, not staves.
            let matches = kind_of(st, item) == Some(capability)
                || capability == Capability::LevelEscape && scroll_of_teleportation(st, item);
            if item.iqty == 0 || !matches
                || crate::borg_town_live::home_moved(st, item, true)
                || crate::borg_town_live::buy_rejected(st, BORG_HOME as i16, slot)
                || crate::borg_town_live::shopping_weight_capacity(st, item.weight) <= 0
                || device(item) && !crate::borg_item_use::ranged_device_reliable(st, item)
            { continue; }
            let Some(offer) = stock.get(slot) else { continue; };
            // A Potion of Life adds to `BI_ALIFE`, not `BI_AEZHEAL`, the count the gates read.
            if capability == Capability::BigHeal && i32::from(item.sval) == st.item_val.sv_potion_life
                && u32::from(item.tval) == crate::headers::list_tvals_h::TV_POTION { continue; }
            let copies = if device(item) {
                device_items_for(lacks, copies_of(item), i32::from(item.iqty)).min(offer.carry_capacity())
            } else {
                lacks.min(copies_of(item)).min(offer.carry_capacity())
            };
            // What the engine hands over, not the clamped request, must add something.
            let transferred = if device(item) { copies_of(item) * copies / i32::from(item.iqty).max(1) } else { copies };
            if copies > 0 && transferred > 0 {
                return Some(TownAction { code: action::TAKE_HOME, at: [BORG_HOME as i64, slot as i64, i64::from(copies), 0] });
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_target_follows_the_next_gate() {
        let gates = [(10, 3), (26, 8)];
        assert_eq!(reserve_target_at(&gates, 5, 1, 5), 3, "DL5: stock for the DL10 gate");
        assert_eq!(reserve_target_at(&gates, 5, 2, 5), 8, "two gates ahead");
        assert_eq!(reserve_target_at(&gates, 5, 9, 5), 8, "fewer gates than the lookahead: the deepest");
        assert_eq!(reserve_target_at(&gates, 12, 1, 5), 8, "DL10 passed: the DL26 gate");
        assert_eq!(reserve_target_at(&gates, 30, 1, 5), 8, "every gate passed: the last count");
        assert_eq!(reserve_target_at(&gates, 5, 0, 5), 0, "no lookahead, no gate passed");
        assert_eq!(reserve_target_at(&gates, 12, 0, 5), 3, "the passed gate stays");
        assert_eq!(reserve_target_at(&[], 12, 1, 5), 5, "no gate names it: the parameter");
    }

    #[test]
    fn what_the_gates_ask_at_a_depth() {
        let teleports = requirement(Capability::Teleport, 9);
        assert_eq!(teleports, 0, "below the first gate");
        assert_eq!(requirement(Capability::Teleport, 10), param(Param::prepared_dl10_min_teleports));
        assert_eq!(requirement(Capability::Teleport, 40), param(Param::prepared_dl26_min_teleports));
        assert_eq!(requirement(Capability::Glyph, 100), 0, "no gate names a glyph");
    }

    #[test]
    fn the_pack_keeps_the_need_and_the_copies_home_no_longer_wants() {
        // 5 carried, 0 at Home, a target of 8: Home wants 8, so all 5 may go
        // down to the need of the coming gate.
        assert_eq!(pack_keep(5, 0, 3, 8), 3);
        assert_eq!(pack_keep(5, 0, 0, 8), 0, "no gate reached, no copy kept for it");
        // 5 carried, 6 at Home, target 8: Home wants 2 more, 3 stay carried.
        assert_eq!(pack_keep(5, 6, 0, 8), 3);
        // Home at the target: nothing more goes.
        assert_eq!(pack_keep(5, 8, 0, 8), 5);
        assert_eq!(pack_keep(5, 9, 0, 8), 5);
        assert_eq!(pack_keep(2, 0, 3, 8), 2, "never more than the pack holds");
    }

    /// A sole three-charge staff covers a two-use floor: it cannot leave whole.
    #[test]
    fn a_device_leaves_only_if_the_pack_still_meets_the_need() {
        let stays = |pack: i32, charges: i32, need: i32| pack - charges < need;
        assert!(stays(3, 3, 2), "the only staff, three charges, a floor of two");
        assert!(!stays(6, 3, 2), "another source covers the floor");
    }

    #[test]
    fn a_capability_in_several_stacks_keeps_in_slot_order() {
        assert_eq!(share_keep(3, 0, 5), 3, "the first stack keeps it all");
        assert_eq!(share_keep(3, 5, 4), 0, "the later stack keeps none");
        assert_eq!(share_keep(6, 4, 4), 2);
    }

    /// The engine hands over `floor(charges * taken / items)` charges of a split stack.
    #[test]
    fn devices_are_taken_in_whole_items_by_the_engine_split() {
        // Three staves, five charges: two give 3, so a lack of 4 takes all three.
        assert_eq!(device_items_for(3, 5, 3), 2);
        assert_eq!(device_items_for(4, 5, 3), 3);
        assert_eq!(device_items_for(9, 5, 3), 3, "all of them when none covers");
        assert_eq!(device_items_for(1, 0, 3), 0, "a depleted stack gives nothing");
        assert_eq!(device_items_for(1, 5, 1), 1);
    }
}
