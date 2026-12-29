//! Changing the value of a field: what one types for it, and the bytes that it becomes.

use super::{Field, FieldValue};
use sa_mod_manager_byte_editing::source::ByteSource;
use sa_mod_manager_byte_editing::values::{Endian, NumberKind, ValueKind, parse_whole};

/// An array with more entries than this is changed one entry at a time.
const MOST_AT_ONCE: u64 = 64;
/// A longer text or stretch is no line that one would type over.
const LONGEST: u64 = 4096;

impl Field
{
    /// The value as it can be typed over, without the names and the words that a template puts around it. Nothing for
    /// what has no value of its own, such as a structure.
    #[must_use]
    pub fn typed_value(&self, source: &dyn ByteSource) -> Option<String>
    {
        if self.length == 0 || self.length > LONGEST
        {
            return None;
        }
        let bytes = source.bytes(self.at, usize::try_from(self.length).ok()?)?;
        return match &self.value
        {
            FieldValue::Group => None,
            FieldValue::One(kind) => kind.show(&bytes),
            FieldValue::Flag(_) => Some(bytes.iter().any(|byte| return *byte != 0).to_string()),
            FieldValue::Row { kind, count } if *count <= MOST_AT_ONCE =>
            {
                let width = bytes.len().checked_div(usize::try_from(*count).ok()?)?;
                let entries: Option<Vec<String>> = bytes.chunks(width.max(1)).map(|entry| return kind.show(entry)).collect();
                entries.map(|entries| return entries.join(", "))
            }
            FieldValue::Row { .. } => None,
            FieldValue::Enumerated { kind, name, .. } => name.clone().or_else(|| return kind.show(&bytes)),
            FieldValue::Bits { value, name, .. } => Some(name.clone().unwrap_or_else(|| return value.to_string())),
            FieldValue::Pointer { to, .. } => Some(format!("{to:#X}")),
        };
    }

    /// The names that the value can have, when the template gives it any.
    #[must_use]
    pub fn choices(&self) -> Vec<&str>
    {
        return match &self.value
        {
            FieldValue::Enumerated { choices, .. } => choices.iter().map(|(name, _)| return name.as_str()).collect(),
            FieldValue::Flag(_) => vec!["false", "true"],
            _ => Vec::new(),
        };
    }

    /// One entry of an array of plain numbers, as a field of its own.
    #[must_use]
    pub fn entry(&self, index: u64) -> Option<Self>
    {
        let FieldValue::Row { kind, count } = &self.value else
        {
            return None;
        };
        let length = self.length.checked_div(*count).filter(|_| return index < *count)?;
        let at = self.at.checked_add(index.checked_mul(length)?)?;
        let type_name = self.type_name.split('[').next().unwrap_or_default().to_string();
        return Some(Self { name: format!("[{index}]"), type_name, at, length, value: FieldValue::One(*kind), shown: None, color: self.color, comment: None, is_hidden: false, children: Vec::new() });
    }

    /// The bytes of the whole field, once its value is what `text` says.
    ///
    /// # Errors
    /// When `text` is no value for it, or the file is not any more as the template found it.
    pub fn changed(&self, text: &str, source: &dyn ByteSource) -> Result<Vec<u8>, String>
    {
        let length = usize::try_from(self.length).map_err(|err| return err.to_string())?;
        let has_changed = || return "the file is not as it was when the template read it; run the template again".to_string();
        let bytes = source.bytes(self.at, length).ok_or_else(has_changed)?;
        return match &self.value
        {
            FieldValue::Group => Err(format!("`{}` holds other fields; change the value of one of them", self.name)),
            FieldValue::One(kind) =>
            {
                let new = kind.encode_for(text, length)?;
                // Without a length of its own a text goes on to its zero, and what comes next begins right behind it.
                let ends_by_itself = matches!(kind, ValueKind::Text(_)) && !self.type_name.contains('[');
                let shown = |bytes: &[u8]| return kind.show(bytes).map_or(0, |shown| return shown.chars().count());
                if ends_by_itself && shown(&new) != shown(&bytes)
                {
                    return Err(format!("`{}` has to stay {} letters long, as what comes after it begins right behind it", self.name, shown(&bytes)));
                }
                Ok(new)
            }
            FieldValue::Flag(kind) => match text.trim().to_ascii_lowercase().as_str()
            {
                "true" | "yes" | "1" => flag(*kind, 1, length),
                "false" | "no" | "0" => flag(*kind, 0, length),
                other => Err(format!("`{other}` is neither true nor false")),
            },
            FieldValue::Row { kind, count } =>
            {
                let count = usize::try_from(*count).map_err(|err| return err.to_string())?;
                let entries: Vec<&str> = text.split(',').collect();
                if entries.len() != count
                {
                    return Err(format!("`{}` has {count} values, and these are {}", self.name, entries.len()));
                }
                let width = length.checked_div(count).unwrap_or(0);
                let entries: Result<Vec<Vec<u8>>, String> = entries.iter().map(|entry| return kind.encode_for(entry.trim(), width)).collect();
                entries.map(|entries| return entries.concat())
            }
            FieldValue::Enumerated { kind, choices, .. } =>
            {
                let number = chosen(text, choices).map_or_else(|| return text.trim().to_string(), |number| return number.to_string());
                kind.encode_for(&number, length).map_err(|why| return if choices.is_empty() { why } else { format!("{why}; the names are {}", some_of(choices)) })
            }
            FieldValue::Bits { kind, from, count, value, .. } =>
            {
                let asked = bits_of(text, *count)?;
                // The field says what its bits are now. That tells which end of the number is first, and whether they
                // are still where the template found them.
                let is_big = [is_big(*kind), !is_big(*kind)].into_iter().find(|is_big| return bits(&bytes, *is_big, *from, *count) == Some(*value));
                with_bits(&bytes, is_big.ok_or_else(has_changed)?, *from, *count, asked).ok_or_else(|| return format!("`{}` cannot be changed", self.name))
            }
            FieldValue::Pointer { kind, to } =>
            {
                // It may count from another place than the beginning of the file, and keeps on doing so.
                let now = kind.show(&bytes).and_then(|shown| return parse_whole(&shown).ok()).ok_or_else(has_changed)?;
                let asked = parse_whole(text)?;
                let written = asked.checked_sub(i128::from(*to)).and_then(|by| return now.checked_add(by)).ok_or_else(|| return format!("`{text}` is too large"))?;
                kind.encode_for(&written.to_string(), length)
            }
        };
    }
}

fn bits_of(text: &str, count: u32) -> Result<u128, String>
{
    let highest = 1_u128.checked_shl(count).map_or(u128::MAX, |over| return over.saturating_sub(1));
    let number = match text.trim().to_ascii_lowercase().as_str()
    {
        "true" | "yes" => 1,
        "false" | "no" => 0,
        _ => parse_whole(text)?,
    };
    let too_wide = || return format!("`{text}` has no room in {count} bits, which go up to {highest}");
    if number < 0
    {
        // Below 0 all the bits above the number are set.
        let lowest = i128::try_from(highest.checked_div(2).unwrap_or(0)).ok().and_then(|half| return half.checked_neg()?.checked_sub(1)).unwrap_or(i128::MIN);
        return if number < lowest { Err(too_wide()) } else { Ok(number.cast_unsigned() & highest) };
    }
    return u128::try_from(number).ok().filter(|number| return *number <= highest).ok_or_else(too_wide);
}

fn is_big(kind: ValueKind) -> bool
{
    return matches!(kind, ValueKind::Number(_, Endian::Big));
}

fn flag(kind: ValueKind, value: u8, length: usize) -> Result<Vec<u8>, String>
{
    return match kind
    {
        ValueKind::Number(..) => kind.encode_for(&value.to_string(), length),
        _ => ValueKind::Number(NumberKind::U8, Endian::Little).encode_for(&value.to_string(), length),
    };
}

fn chosen(text: &str, choices: &[(String, i128)]) -> Option<i128>
{
    let text = text.trim();
    let exact = choices.iter().find(|(name, _)| return name == text);
    return exact.or_else(|| return choices.iter().find(|(name, _)| return name.eq_ignore_ascii_case(text))).map(|(_, number)| return *number);
}

fn some_of(choices: &[(String, i128)]) -> String
{
    let names: Vec<&str> = choices.iter().take(12).map(|(name, _)| return name.as_str()).collect();
    return format!("{}{}", names.join(", "), if choices.len() > names.len() { " and others" } else { "" });
}

/// The byte and the bit in it that a bit of a number of these bytes is.
fn place_of_bit(length: usize, is_big: bool, bit: u32) -> Option<(usize, u32)>
{
    let byte = usize::try_from(bit.checked_div(8)?).ok()?;
    let index = if is_big { length.checked_sub(1)?.checked_sub(byte)? } else { byte };
    return Some((index, bit.checked_rem(8)?)).filter(|(index, _)| return *index < length);
}

fn bits(bytes: &[u8], is_big: bool, from: u32, count: u32) -> Option<u128>
{
    let mut value = 0_u128;
    for step in 0..count
    {
        let (byte, bit) = place_of_bit(bytes.len(), is_big, from.checked_add(step)?)?;
        let is_set = u128::from(bytes.get(byte)?.checked_shr(bit)? & 1);
        value |= is_set.checked_shl(step)?;
    }
    return Some(value);
}

fn with_bits(bytes: &[u8], is_big: bool, from: u32, count: u32, value: u128) -> Option<Vec<u8>>
{
    let mut bytes = bytes.to_vec();
    for step in 0..count
    {
        let (byte, bit) = place_of_bit(bytes.len(), is_big, from.checked_add(step)?)?;
        let mask = 1_u8.checked_shl(bit)?;
        let byte = bytes.get_mut(byte)?;
        *byte = if value.checked_shr(step)? & 1 == 1 { *byte | mask } else { *byte & !mask };
    }
    return Some(bytes);
}

