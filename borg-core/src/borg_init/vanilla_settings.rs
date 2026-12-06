//! Settings retained by the upstream C Borg.
//!
//! The town-profile tooling reads the default registry from `borg_init.rs`.
//! Keep the vanilla-only entries here so it reads the settings of its build.

use super::{b, i, BorgSetting};

pub(super) const MUNCHKIN_START: BorgSetting = b(c"borg_munchkin_start", false);
pub(super) const MUNCHKIN_LEVEL: BorgSetting = i(c"borg_munchkin_level", 12);
pub(super) const MUNCHKIN_DEPTH: BorgSetting = i(c"borg_munchkin_depth", 16);
pub(super) const LUNAL_MODE: BorgSetting = b(c"borg_lunal_mode", false);
pub(super) const SELF_LUNAL: BorgSetting = b(c"borg_self_lunal", false);
