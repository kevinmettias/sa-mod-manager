//! The shopping block: owned clothes, tattoos and haircuts.

use super::super::address::{FieldKind, ResolvedField};
use super::super::schema::{
    address_index, field, payload_u32,
    unknown_address,
};
use super::{SaSaveFile, AppError};

pub(super) const SHOPPING_BLOCK: usize = 22;

pub(super) const SHOPPING_FLAG_OFFSET: usize = 8;

pub(super) fn resolve_shopping(
    save: &SaSaveFile,
    address: &str,
    parts: &[&str],
) -> Result<ResolvedField, AppError>
{
    match parts.get(1).copied().unwrap_or("")
    {
        "count" => field(save, address, SHOPPING_BLOCK, 0, FieldKind::U32, 0),
        "size" => field(save, address, SHOPPING_BLOCK, 4, FieldKind::U32, 0),
        "flag" =>
        {
            let count = payload_u32(save, SHOPPING_BLOCK, 0);
            let size = payload_u32(save, SHOPPING_BLOCK, 4);
            if count != 0
            {
                return Err(AppError::Usage(
                    "shopping flags are stored only when the entry count is zero".to_string(),
                ));
            }
            let which = address_index(parts, 2)?;
            if which >= size
            {
                return Err(AppError::Usage(format!(
                    "shopping.flag {which} is not 0..{}",
                    size.saturating_sub(1)
                )));
            }
            let offset = SHOPPING_FLAG_OFFSET.saturating_add(which);
            if offset >= save.payload(SHOPPING_BLOCK).len()
            {
                return Err(AppError::Usage(format!(
                    "shopping.flag {which} lies past block 22's payload"
                )));
            }
            field(save, address, SHOPPING_BLOCK, offset, FieldKind::U8, 0)
        }
        _ => Err(unknown_address(address)),
    }
}
