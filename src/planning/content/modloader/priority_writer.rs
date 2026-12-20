//! Compatibility facade for the extracted ModLoader priority renderer.

pub(crate) use sa_mod_manager_modloader_ini::{
    MODLOADER_PRIORITY_MIN, MODLOADER_PRIORITY_PAIR_DIVISOR_I32,
    MODLOADER_PRIORITY_PAIR_DIVISOR_I64, render_modloader_priority_ini, spread_priority,
};
