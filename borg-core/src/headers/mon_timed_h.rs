//! `/home/user/borg-rs/angband/src/mon-timed.h`
#[allow(unused_imports)]
use super::*;
pub type C2RustUnnamedH_33 = ::core::ffi::c_uint;

extern "C" {
    pub fn monster_effect_level(mon: *const super::monster_h::monster, effect_type: ::core::ffi::c_int) -> ::core::ffi::c_int;
}
