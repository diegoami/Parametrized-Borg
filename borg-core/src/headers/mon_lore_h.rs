//! Bindgen 0.73.2 declarations from Angband f4f05914 mon-lore.h and mon-predicate.h.
use super::monster_h::{monster, monster_blow, monster_drop, monster_friends, monster_friends_base, monster_mimic, monster_race};
use super::z_bitflag_h::bitflag;

unsafe extern "C" {
    pub fn monster_is_visible(mon: *const monster) -> bool;
}
#[repr(C)]
pub struct monster_lore {
    pub ridx: core::ffi::c_int,
    pub sights: u16,
    pub deaths: u16,
    pub pkills: u16,
    pub thefts: u16,
    pub tkills: u16,
    pub wake: u8,
    pub ignore: u8,
    pub drop_gold: u8,
    pub drop_item: u8,
    pub cast_innate: u8,
    pub cast_spell: u8,
    pub blows: *mut monster_blow,
    pub flags: [bitflag; 11usize],
    pub spell_flags: [bitflag; 12usize],
    pub drops: *mut monster_drop,
    pub friends: *mut monster_friends,
    pub friends_base: *mut monster_friends_base,
    pub mimic_kinds: *mut monster_mimic,
    pub all_known: bool,
    pub blow_known: *mut bool,
    pub armour_known: bool,
    pub drop_known: bool,
    pub sleep_known: bool,
    pub spell_freq_known: bool,
    pub innate_freq_known: bool,
}
unsafe extern "C" {
    pub fn get_lore(race: *const monster_race) -> *mut monster_lore;
}
