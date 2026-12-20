//! Adapter over the extracted Special K crate's local wrapper configuration.

pub(super) use sa_mod_manager_special_k::{
    ConfigPolicy, SPECIAL_K_SA_INI, UTF16_LE_BOM, utf16le_with_bom,
};

/// One UTF-16 code unit is two bytes.
#[cfg(test)]
pub(super) const UTF16_CODE_UNIT_BYTES: usize = 2;
