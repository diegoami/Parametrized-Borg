//! `angband/src/borg/borg-item.h`
/// `borg_item` (borg-item.c, converted).
pub use crate::borg_item::BorgItem as borg_item;
pub type C2RustUnnamedH_44 = ::core::ffi::c_uint;
/// The Borg's own brand indices (borg-item.h): weak (x2) and strong (x3)
/// brands of each element, in the order of the game's brand table
/// (`borg_init_item` checks it). Patched carry 0153.
pub const BORG_BRAND_NONE: usize = 0;
pub const BORG_BRAND_POIS2: usize = 1;
pub const BORG_BRAND_COLD2: usize = 2;
pub const BORG_BRAND_FIRE2: usize = 3;
pub const BORG_BRAND_ELEC2: usize = 4;
pub const BORG_BRAND_ACID2: usize = 5;
pub const BORG_BRAND_POIS3: usize = 6;
pub const BORG_BRAND_COLD3: usize = 7;
pub const BORG_BRAND_FIRE3: usize = 8;
pub const BORG_BRAND_ELEC3: usize = 9;
pub const BORG_BRAND_ACID3: usize = 10;
pub const BORG_BRAND_MAX: usize = 11;
pub const BORG_CURSE_MAX: C2RustUnnamedH_44 = 28;
pub const BORG_CURSE_AIR_SWING: C2RustUnnamedH_44 = 27;
pub const BORG_CURSE_STEELSKIN: C2RustUnnamedH_44 = 26;
pub const BORG_CURSE_CHILLED_TO_THE_BONE: C2RustUnnamedH_44 = 25;
pub const BORG_CURSE_BURNING_UP: C2RustUnnamedH_44 = 24;
pub const BORG_CURSE_TREACHEROUS_WEAPON: C2RustUnnamedH_44 = 23;
pub const BORG_CURSE_ANTI_TELEPORTATION: C2RustUnnamedH_44 = 22;
pub const BORG_CURSE_STONE: C2RustUnnamedH_44 = 21;
pub const BORG_CURSE_COWARDICE: C2RustUnnamedH_44 = 20;
pub const BORG_CURSE_IMPAIR_HITPOINT_RECOVERY: C2RustUnnamedH_44 = 19;
pub const BORG_CURSE_IMPAIR_MANA_RECOVERY: C2RustUnnamedH_44 = 18;
pub const BORG_CURSE_UNDEAD_SUMMON: C2RustUnnamedH_44 = 17;
pub const BORG_CURSE_DEMON_SUMMON: C2RustUnnamedH_44 = 16;
pub const BORG_CURSE_DRAGON_SUMMON: C2RustUnnamedH_44 = 15;
pub const BORG_CURSE_PARALYSIS: C2RustUnnamedH_44 = 14;
pub const BORG_CURSE_HALLUCINATION: C2RustUnnamedH_44 = 13;
pub const BORG_CURSE_SIREN: C2RustUnnamedH_44 = 12;
pub const BORG_CURSE_POISON: C2RustUnnamedH_44 = 11;
pub const BORG_CURSE_ANNOYANCE: C2RustUnnamedH_44 = 10;
pub const BORG_CURSE_SLOWNESS: C2RustUnnamedH_44 = 9;
pub const BORG_CURSE_CLUMSINESS: C2RustUnnamedH_44 = 8;
pub const BORG_CURSE_WEAKNESS: C2RustUnnamedH_44 = 7;
pub const BORG_CURSE_IRRITATION: C2RustUnnamedH_44 = 6;
pub const BORG_CURSE_ENVELOPING: C2RustUnnamedH_44 = 5;
pub const BORG_CURSE_SICKLINESS: C2RustUnnamedH_44 = 4;
pub const BORG_CURSE_DULLNESS: C2RustUnnamedH_44 = 3;
pub const BORG_CURSE_TELEPORTATION: C2RustUnnamedH_44 = 2;
pub const BORG_CURSE_VULNERABILITY: C2RustUnnamedH_44 = 1;
pub const BORG_CURSE_UNKNOWN: C2RustUnnamedH_44 = 0;
