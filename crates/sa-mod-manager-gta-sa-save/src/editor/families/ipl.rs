//! The IPL block's per-placement visibility flags.

use super::super::address::{FieldKind, ResolvedField};
use super::super::schema::{
    address_index, field,
    unknown_address,
};
use super::{SaSaveFile, AppError};

pub(super) const IPL_BLOCK: usize = 21;

pub(super) const IPL_FLAG_OFFSET: usize = 4;

pub(super) const IPL_FLAGS: usize = 255;

pub(super) fn resolve_ipl(
    save: &SaSaveFile,
    address: &str,
    parts: &[&str],
) -> Result<ResolvedField, AppError>
{
    match parts.get(1).copied().unwrap_or("")
    {
        "limit" => field(save, address, IPL_BLOCK, 0, FieldKind::U32, 0),
        "flag" =>
        {
            let which = address_index(parts, 2)?;
            if which >= IPL_FLAGS
            {
                return Err(AppError::Usage(format!(
                    "ipl.flag {which} is not 0..{}",
                    IPL_FLAGS.saturating_sub(1)
                )));
            }
            field(
                save,
                address,
                IPL_BLOCK,
                IPL_FLAG_OFFSET.saturating_add(which),
                FieldKind::U8,
                0,
            )
        }
        _ => Err(unknown_address(address)),
    }
}
