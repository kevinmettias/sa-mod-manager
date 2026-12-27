//! The shopping block: the prices the script changed, then one flag for each
//! piece of clothing, tattoo and haircut the player bought.

use super::super::address::{FieldKind, ResolvedField};
use super::super::schema::{
    address_index, array_base, field, payload_u32, resolve_table_field, unknown_address,
};
use super::{SaSaveFile, AppError};

pub(crate) const SHOPPING_BLOCK: usize = 22;

/// The number of changed prices stands before them.
const PRICES_OFFSET: usize = 4;
const PRICE_BYTES: usize = 8;

/// A changed price: the item by the key of its name, and what it costs.
pub(super) const PRICE_FIELDS: [(&str, usize, FieldKind); 2] = [
    ("item", 0x00, FieldKind::U32),
    ("price", 0x04, FieldKind::U32),
];

/// Where the number of flags stands: after the last changed price.
pub(crate) fn size_offset(save: &SaSaveFile) -> usize
{
    let prices = payload_u32(save, SHOPPING_BLOCK, 0);
    return prices.saturating_mul(PRICE_BYTES).saturating_add(PRICES_OFFSET);
}

/// How many changed prices and how many flags the save holds.
pub(super) fn shopping_counts(save: &SaSaveFile) -> (usize, usize)
{
    return (
        payload_u32(save, SHOPPING_BLOCK, 0),
        payload_u32(save, SHOPPING_BLOCK, size_offset(save)),
    );
}

pub(super) fn resolve_shopping(
    save: &SaSaveFile,
    address: &str,
    parts: &[&str],
) -> Result<ResolvedField, AppError>
{
    let (prices, flags) = shopping_counts(save);
    let past_the_end = |name: &str, which: usize, count: usize| {
        return AppError::Usage(format!(
            "shopping.{name} {which} does not exist; the save holds {count}"
        ));
    };
    match parts.get(1).copied().unwrap_or("")
    {
        "count" => field(save, address, SHOPPING_BLOCK, 0, FieldKind::U32, 0),
        "size" => field(save, address, SHOPPING_BLOCK, size_offset(save), FieldKind::U32, 0),
        "price" =>
        {
            let which = address_index(parts, 2)?;
            let entry = array_base(save, SHOPPING_BLOCK, which, prices, PRICE_BYTES, PRICES_OFFSET)
                .ok_or_else(|| return past_the_end("price", which, prices))?;
            let name = parts.get(3).copied().unwrap_or("");
            resolve_table_field(save, address, SHOPPING_BLOCK, entry, &PRICE_FIELDS, name)
        }
        "flag" =>
        {
            let which = address_index(parts, 2)?;
            let first = size_offset(save).saturating_add(4);
            let flag = array_base(save, SHOPPING_BLOCK, which, flags, 1, first)
                .ok_or_else(|| return past_the_end("flag", which, flags))?;
            field(save, address, SHOPPING_BLOCK, flag, FieldKind::U8, 0)
        }
        _ => Err(unknown_address(address)),
    }
}
