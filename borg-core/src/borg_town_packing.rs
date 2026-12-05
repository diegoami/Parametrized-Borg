//! Recorded conservative quiver packing, including forty-unit expansion bands.
use std::collections::{BTreeMap, BTreeSet};
use crate::borg_town_solve::{Choice, Group, GroupKey};
use crate::borg_town_stock::{Candidate, Stock};
use crate::headers::list_tvals_h::{TV_ARROW, TV_BOLT, TV_SHOT};
use crate::state::BorgState;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Packing {
    pub block: i64,
    pub used: i64,
    /// Ammo class and room in its EXISTING compatible quiver stacks.
    pub classes: Vec<[i64; 2]>,
    /// #1652: `[percent, reserve]`: the copies a purchase adds past the first
    /// allocation and `reserve` usable shots are worth `percent` of their
    /// value (`borg_town_quiver`). None = full value (the setting at 100, or
    /// a record from before it).
    pub extra: Option<[i64; 2]>,
}
fn ammo(tval: u8) -> bool { matches!(u32::from(tval), TV_ARROW | TV_BOLT | TV_SHOT) }

pub fn quiver_units(st: &BorgState) -> i64 {
    let start = crate::borg_item::quiver_start() as usize;
    let mult = i64::from(crate::engine::z_info().thrown_quiver_mult).max(1);
    st.items.items.iter().skip(start).filter(|i| i.iqty > 0)
        .map(|i| i64::from(i.iqty) * if ammo(i.tval) { 1 } else { mult }).sum()
}
pub fn reserved(st: &BorgState) -> i32 {
    let block = i64::from(crate::engine::z_info().quiver_slot_size).max(1);
    slots_for_units(quiver_units(st), block)
}
/// obj-gear.c:pack_slots_used: the quiver's units fill whole blocks and one
/// more slot for any remainder, whatever number of entries (stacks) hold them.
pub fn slots_for_units(units: i64, block: i64) -> i32 {
    (units.max(0) as u64).div_ceil(block.max(1) as u64) as i32
}
impl Packing {
    pub fn of(st: &BorgState, stock: &Stock) -> Self {
        let block = i64::from(crate::engine::z_info().quiver_slot_size).max(1);
        let mut classes = BTreeMap::<u16, i64>::new();
        for c in stock.candidates.iter().filter(|c| ammo(c.tval)) {
            let room = crate::engine::store_stock(&st.access, usize::from(c.shop))
                .get(usize::from(c.slot)).map_or(0, |o| i64::from(o.quiver_stack_room()));
            if room == 0 && c.slots_cost == 0 { continue; }
            classes.entry(c.class).and_modify(|v| *v = (*v).min(room)).or_insert(room);
        }
        let extra = crate::borg_town_quiver::enabled()
            .then(|| [crate::borg_town_quiver::extra_percent(), crate::borg_town_quiver::reserve()]);
        Self { block, used: quiver_units(st), classes: classes.into_iter().map(|(c,n)| [i64::from(c),n]).collect(), extra }
    }
    pub fn valid(&self) -> bool {
        self.block > 0 && self.used >= 0 && self.classes.iter().all(|r| (0..=u16::MAX as i64).contains(&r[0]) && r[1] >= 0)
            && self.extra.is_none_or(|[percent, reserve]| (0..100).contains(&percent) && reserve >= 0)
    }
    /// #1652: of the ammunition `picks` adds to the quiver, the copies past
    /// the first allocation and the class reserve, and the percent they are
    /// worth; None when every copy keeps its full value.
    pub fn extra_copies(&self, picks: &[(usize, i32)], candidates: &[Candidate]) -> Option<(i64, i64)> {
        let [percent, reserve] = self.extra?;
        let added: i64 = picks.iter().filter(|&&(i, _)| ammo(candidates[i].tval)).map(|&(_, n)| i64::from(n.max(0))).sum();
        let extra = crate::borg_town_quiver::extra_copies(self.used, added, self.block, reserve);
        (extra > 0).then_some((extra, percent))
    }
    /// `picks` less its last `extra` copies of ammunition: what the purchase
    /// is worth at full value.
    pub fn full_value_picks(picks: &[(usize, i32)], candidates: &[Candidate], extra: i64) -> Vec<(usize, i32)> {
        let mut left = extra;
        let mut out: Vec<(usize, i32)> = picks.to_vec();
        for pick in out.iter_mut().rev() {
            if left <= 0 { break; }
            if !ammo(candidates[pick.0].tval) { continue; }
            let take = left.min(i64::from(pick.1.max(0))) as i32;
            pick.1 -= take;
            left -= i64::from(take);
        }
        out.retain(|&(_, n)| n > 0);
        out
    }
    pub fn room(&self, class: u16) -> Option<i64> { self.classes.iter().find(|r| r[0] == i64::from(class)).map(|r| r[1]) }
    /// Do not model multiple new quiver blocks as one pack slot. Existing
    /// joins are bounded by their real capacity; other ammo classes are
    /// bounded to one block (`slots` then charges their units on the aggregate).
    /// Live execution buys one then refreshes these facts.
    pub fn bound(&self, groups: Vec<Group>, candidates: &[Candidate]) -> Vec<Group> {
        groups.into_iter().map(|mut g| {
            if let GroupKey::Class(class) = g.key {
                if let Some(room) = self.room(class) {
                    let max = if room > 0 { room } else { self.block };
                    g.options.retain(|o| o.picks.iter().map(|&(i,n)| {
                        debug_assert_eq!(candidates[i].class, class); i64::from(n)
                    }).sum::<i64>() <= max);
                }
            }
            g
        }).collect()
    }
    pub fn slots(&self, picks: &[(usize, i32)], candidates: &[Candidate]) -> i32 {
        let mut ordinary = BTreeSet::new();
        let mut joined = 0;
        for &(i,n) in picks {
            let c = &candidates[i];
            match self.room(c.class) {
                // #1622 (A3·11): the quiver's slots are charged on the aggregate
                // units (obj-gear.c:pack_slots_used: ceil(units / block)), so a
                // copy of an ammunition kind with no stack to join takes an empty
                // quiver entry and costs a pack slot only where the units pass a
                // block boundary, not an ordinary slot of its own. (More than
                // `quiver_size` entries would spill into the pack: not modeled.)
                Some(_) => joined += i64::from(n),
                None if c.slots_cost > 0 => { ordinary.insert(c.class); },
                None => {},
            }
        }
        let before = (self.used as u64).div_ceil(self.block as u64);
        let after = ((self.used + joined) as u64).div_ceil(self.block as u64);
        ordinary.len() as i32 + (after - before) as i32
    }
    pub fn reprice(&self, choice: &mut Choice, candidates: &[Candidate]) { choice.slots = self.slots(&choice.picks, candidates); }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn c(class: u16) -> Candidate { Candidate { shop:0,slot:0,kind:1,tval:TV_ARROW as u8,sval:0,price:1,qty:99,weight:2,slots_cost:1,stack_count:0,class } }
    #[test]
    fn joining_quiver_is_free_until_native_pack_expansion_boundary() {
        let p=Packing {block:40,used:2,classes:vec![[0,38]],extra:None};let cs=[c(0)];
        assert_eq!(p.slots(&[(0,1)],&cs),0);
        assert_eq!(p.slots(&[(0,38)],&cs),0);
        let p=Packing {block:40,used:39,classes:vec![[0,20]],extra:None};
        assert_eq!(p.slots(&[(0,1)],&cs),0);assert_eq!(p.slots(&[(0,2)],&cs),1);
    }
    #[test]
    fn the_quiver_takes_slots_by_units_not_by_entries() {
        // #1622 (A3·1): an ordinary arrow and an enchanted one are two entries and
        // 2 units: one pack slot, as the game counts it (23 slots, 22 used).
        assert_eq!(slots_for_units(2, 40), 1);
        assert_eq!(slots_for_units(0, 40), 0);
        assert_eq!(slots_for_units(40, 40), 1);
        assert_eq!(slots_for_units(41, 40), 2);
        // Three kinds of 30 are 90 units: three slots; of 20, two.
        assert_eq!(slots_for_units(90, 40), 3);
        assert_eq!(slots_for_units(60, 40), 2);
    }
    #[test]
    fn a_new_ammunition_kind_fits_in_a_block_the_quiver_already_pays_for() {
        // #1622 (A3·11): one arrow in the quiver (a 40-unit block paid), a bolt
        // with no stack to join: 39 units are free, so 1 to 39 bolts cost no
        // slot, and the 40th crosses into a second block.
        let p = Packing { block: 40, used: 1, classes: vec![[0, 0]], extra: None };
        let cs = [c(0)];
        assert_eq!(p.slots(&[(0, 1)], &cs), 0);
        assert_eq!(p.slots(&[(0, 39)], &cs), 0);
        assert_eq!(p.slots(&[(0, 40)], &cs), 1);
        // An empty quiver: the first copy opens the first block.
        let p = Packing { block: 40, used: 0, classes: vec![[0, 0]], extra: None };
        assert_eq!(p.slots(&[(0, 1)], &cs), 1);
        // Two new kinds of 20 in a block with 39 free: one block between them.
        let p = Packing { block: 40, used: 1, classes: vec![[0, 0], [1, 0]], extra: None };
        assert_eq!(p.slots(&[(0, 20), (1, 19)], &[c(0), c(1)]), 0);
        assert_eq!(p.slots(&[(0, 20), (1, 20)], &[c(0), c(1)]), 1);
    }
    #[test]
    fn different_ammunition_kinds_share_reserved_quiver_room_once() {
        let p=Packing {block:40,used:39,classes:vec![[0,10],[1,10]], extra: None};let cs=[c(0),c(1)];
        assert_eq!(p.slots(&[(0,1),(1,1)],&cs),1);
        let p=Packing {block:40,used:40,classes:vec![[0,0]], extra: None};assert_eq!(p.slots(&[(0,40)],&cs),1);
    }

    /// #1652, acceptance 3: a top-up into an extra allocation is priced at the
    /// class's percent past the first allocation and the reserve; the copies
    /// within them keep their value, and other wares are untouched.
    #[test]
    fn a_top_up_past_the_first_allocation_and_reserve_is_scaled() {
        let mut potion = c(1);
        potion.tval = crate::headers::list_tvals_h::TV_POTION as u8;
        let cs = [c(0), potion];
        let mage = Packing { block: 40, used: 124, classes: vec![[0, 10]], extra: Some([30, 30]) };
        assert_eq!(mage.extra_copies(&[(0, 3), (1, 2)], &cs), Some((3, 30)));
        assert_eq!(Packing::full_value_picks(&[(0, 3), (1, 2)], &cs, 3), vec![(1, 2)]);
        // The first allocation keeps its value: 20 shots bought into an empty quiver.
        let empty = Packing { used: 0, ..mage.clone() };
        assert_eq!(empty.extra_copies(&[(0, 20)], &cs), None);
        // Past it, only the copies beyond: 30 held, 15 bought, 5 extra.
        let some = Packing { used: 30, ..mage.clone() };
        assert_eq!(some.extra_copies(&[(0, 15)], &cs), Some((5, 30)));
        assert_eq!(Packing::full_value_picks(&[(0, 15)], &cs, 5), vec![(0, 10)]);
        // Off (a Ranger, or the setting at 100): nothing is scaled.
        let off = Packing { extra: None, ..mage };
        assert_eq!(off.extra_copies(&[(0, 3)], &cs), None);
    }
}
