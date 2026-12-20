//! Compatibility facade for the extracted ModLoader priority renderer.

#[cfg(feature = "modloader-ini")]
pub(crate) use sa_mod_manager_modloader_ini::{
    MODLOADER_PRIORITY_MIN, MODLOADER_PRIORITY_PAIR_DIVISOR_I32,
    MODLOADER_PRIORITY_PAIR_DIVISOR_I64, render_modloader_priority_ini, spread_priority,
};

#[cfg(not(feature = "modloader-ini"))]
mod unavailable
{
    use std::collections::BTreeMap;

    pub(crate) const MODLOADER_PRIORITY_MIN: i32 = 1;
    pub(crate) const MODLOADER_PRIORITY_PAIR_DIVISOR_I32: i32 = 2;
    pub(crate) const MODLOADER_PRIORITY_PAIR_DIVISOR_I64: i64 = 2;

    pub(crate) fn spread_priority(_rank: usize, _count: usize, limit: i32) -> i32
    {
        return limit.max(MODLOADER_PRIORITY_PAIR_DIVISOR_I32)
            / MODLOADER_PRIORITY_PAIR_DIVISOR_I32;
    }

    pub(crate) fn render_modloader_priority_ini(
        _existing: Option<&str>,
        _profile: &str,
        _limit: i32,
        _folder_priorities: &BTreeMap<String, i32>,
    ) -> Option<String>
    {
        return None;
    }
}

#[cfg(not(feature = "modloader-ini"))]
pub(crate) use self::unavailable::{
    MODLOADER_PRIORITY_MIN, MODLOADER_PRIORITY_PAIR_DIVISOR_I32,
    MODLOADER_PRIORITY_PAIR_DIVISOR_I64, render_modloader_priority_ini, spread_priority,
};
