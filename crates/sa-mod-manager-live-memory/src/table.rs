//! The places somebody found and gave a name: what is there, of which kind, and whether
//! it is held at a value.

mod exchange;
#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
mod tests;

pub use self::exchange::{Imported, from_exchange, to_exchange};

use crate::place::{Names, Place};
use crate::space::Space;
use sa_mod_manager_byte_editing::values::{Number, NumberKind, ValueKind};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

const USUAL_TEXT_BYTES: usize = 32;

/// A value and what it means.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Choice
{
    pub value: String,
    pub name: String,
}

/// One row, as it is written in a file.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Entry
{
    /// Unique in its table.
    pub id: String,
    pub name: String,
    /// The headings it stands under, `Player/Skills`.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub group: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// Where it is, as [`Place`] reads it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub at: Option<String>,
    /// What it is, as [`ValueKind`] reads it.
    #[serde(rename = "type", skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    /// How many bytes a text or a row of bytes has.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub length: Option<usize>,
    /// Only these bits of the number: the first, and how many.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bits: Option<[u32; 2]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max: Option<f64>,
    #[serde(skip_serializing_if = "is_false")]
    pub hex: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub choices: Vec<Choice>,
    /// A script in the language of [`crate::script`] in place of a value.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub script: Option<String>,
}

#[expect(clippy::trivially_copy_pass_by_ref, reason = "serde asks for it")]
fn is_false(value: &bool) -> bool
{
    return !value;
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Table
{
    #[serde(rename = "entry")]
    pub entries: Vec<Entry>,
}

/// A value that was read, or why there is none.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reading
{
    /// Where it is now.
    pub at: Option<u64>,
    pub text: Option<String>,
    /// What the value means, where the row says so.
    pub choice: Option<String>,
}

/// The place, the kind and the length of a row that holds a value.
#[derive(Clone, Debug, PartialEq)]
struct Value
{
    place: Place,
    kind: ValueKind,
    length: usize,
}

impl Entry
{
    fn value(&self) -> Result<Value, String>
    {
        let at = self.at.as_ref().ok_or_else(|| return format!("`{}` has no place", self.name))?;
        let kind = ValueKind::parse(self.kind.as_deref().unwrap_or("i32"))?;
        let length = kind.length().or(self.length).unwrap_or(USUAL_TEXT_BYTES);
        return Ok(Value { place: Place::parse(at)?, kind, length });
    }

    /// Whether the row says something that can be used.
    ///
    /// # Errors
    /// What is wrong with it.
    pub fn check(&self) -> Result<(), String>
    {
        let named = |why: String| return format!("`{}`: {why}", if self.name.is_empty() { &self.id } else { &self.name });
        if self.script.is_some()
        {
            return if self.at.is_none() { Ok(()) } else { Err(named("a row is a value or a script, not both".to_string())) };
        }
        if self.at.is_none() && self.kind.is_none()
        {
            return Ok(());
        }
        let value = self.value().map_err(named)?;
        let limits = [self.min, self.max].into_iter().flatten();
        if !matches!(value.kind, ValueKind::Number(..)) && (self.bits.is_some() || limits.count() > 0)
        {
            return Err(named("only a number has bits, a least and a most".to_string()));
        }
        for choice in &self.choices
        {
            value.kind.encode(&choice.value).map_err(named)?;
        }
        return Ok(());
    }

    /// What is there now.
    #[must_use]
    pub fn read(&self, space: &dyn Space, names: &Names) -> Reading
    {
        let nothing = Reading { at: None, text: None, choice: None };
        let Ok(value) = self.value() else
        {
            return nothing;
        };
        let Some(at) = value.place.find(space, names) else
        {
            return nothing;
        };
        let text = space.bytes(at, value.length).and_then(|bytes| return self.show(value.kind, &bytes));
        let choice = text.as_ref().and_then(|text| return self.choices.iter().find(|choice| return is_same(value.kind, &choice.value, text)));
        return Reading { at: Some(at), choice: choice.map(|choice| return choice.name.clone()), text };
    }

    fn show(&self, kind: ValueKind, bytes: &[u8]) -> Option<String>
    {
        let ValueKind::Number(number, endian) = kind else
        {
            return kind.show(bytes);
        };
        let found = number.decode(bytes, endian)?;
        let Some(whole) = found.as_whole() else
        {
            return Some(found.to_string());
        };
        let whole = self.bits.map_or(whole, |[from, count]| return whole.checked_shr(from).unwrap_or(0) & low_bits(count));
        let digits = number.length().saturating_mul(2);
        return Some(if self.hex && whole >= 0 { format!("0x{whole:0digits$X}") } else { whole.to_string() });
    }

    /// The bytes that make the row say `text`, where `now` are the ones that are there.
    fn encode(&self, kind: ValueKind, text: &str, now: &[u8]) -> Result<Vec<u8>, String>
    {
        let by_name = self.choices.iter().find(|choice| return choice.name.eq_ignore_ascii_case(text.trim()));
        let text = by_name.map_or(text, |choice| return choice.value.as_str());
        let ValueKind::Number(number, endian) = kind else
        {
            let mut bytes = kind.encode(text)?;
            if bytes.len() > now.len()
            {
                return Err(format!("`{text}` takes {} bytes, and there are {}", bytes.len(), now.len()));
            }
            // A text that is shorter than the one before must not show the end of it.
            bytes.resize(now.len(), 0);
            return Ok(bytes);
        };
        let wanted = number.parse(text)?;
        self.refuse_outside(wanted)?;
        let Some([from, count]) = self.bits else
        {
            return number.encode(wanted, endian);
        };
        let whole = wanted.as_whole().ok_or("only a whole number has bits")?;
        let mask = low_bits(count);
        if !(0..=mask).contains(&whole)
        {
            return Err(format!("{whole} does not fit into {count} bits"));
        }
        let before = number.decode(now, endian).and_then(Number::as_whole).unwrap_or(0);
        let placed = |bits: i128| return bits.checked_shl(from).unwrap_or(0);
        return number.encode(Number::Whole((before & !placed(mask)) | placed(whole)), endian);
    }

    fn refuse_outside(&self, wanted: Number) -> Result<(), String>
    {
        let number = wanted.as_f64();
        if self.min.is_some_and(|least| return number < least) || self.max.is_some_and(|most| return number > most)
        {
            let bound = |limit: Option<f64>| return limit.map_or("any".to_string(), |limit| return limit.to_string());
            return Err(format!("{wanted} is outside of what `{}` may be, {} to {}", self.name, bound(self.min), bound(self.max)));
        }
        return Ok(());
    }

    /// Put `text` there. Gives the bytes that were there before.
    ///
    /// # Errors
    /// When the value is none for this row, or the place is not there.
    pub fn write(&self, space: &dyn Space, names: &Names, text: &str) -> Result<Vec<u8>, String>
    {
        let value = self.value()?;
        let at = value.place.find(space, names).ok_or_else(|| return format!("`{}` is nowhere at the moment", self.name))?;
        let now = space.bytes(at, value.length).ok_or_else(|| return format!("`{}` cannot be read at {at:#x}", self.name))?;
        space.write(at, &self.encode(value.kind, text, &now)?)?;
        return Ok(now);
    }
}

fn low_bits(count: u32) -> i128
{
    return 1_i128.checked_shl(count.min(64)).unwrap_or(0).saturating_sub(1);
}

/// `0x10` and `16` are the same number.
fn is_same(kind: ValueKind, one: &str, other: &str) -> bool
{
    let ValueKind::Number(number, _) = kind else
    {
        return one == other;
    };
    let parsed = |text: &str| return if number.is_real() { number.parse(text).ok() } else { NumberKind::I64.parse(text).or_else(|_| return number.parse(text)).ok() };
    return parsed(one).zip(parsed(other)).is_some_and(|(one, other)| return one == other);
}

/// In which direction a held value may still go.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Hold
{
    #[default]
    Still,
    /// It may grow, and is then held at what it has grown to.
    MayRise,
    MayFall,
}

/// The rows that are held at a value, by their id.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Holding
{
    held: BTreeMap<String, (Hold, String)>,
}

impl Holding
{
    pub fn hold(&mut self, id: &str, hold: Hold, value: &str)
    {
        self.held.insert(id.to_string(), (hold, value.to_string()));
    }

    pub fn release(&mut self, id: &str)
    {
        self.held.remove(id);
    }

    #[must_use]
    pub fn of(&self, id: &str) -> Option<Hold>
    {
        return self.held.get(id).map(|(hold, _)| return *hold);
    }

    #[must_use]
    pub fn is_empty(&self) -> bool
    {
        return self.held.is_empty();
    }

    /// Put every held value back. To be called again and again, some ten times a second.
    /// Gives what went wrong, by the id of the row; a place that is not there is no fault, since it may come.
    pub fn keep(&mut self, table: &Table, space: &dyn Space, names: &Names) -> Vec<(String, String)>
    {
        let mut faults = Vec::new();
        for (id, (hold, value)) in &mut self.held
        {
            let Some(entry) = table.entries.iter().find(|entry| return entry.id == *id) else
            {
                continue;
            };
            let Some(now) = entry.read(space, names).text else
            {
                continue;
            };
            let number = |text: &str| return ValueKind::parse(entry.kind.as_deref().unwrap_or("i32")).ok().and_then(|kind| {
                return if let ValueKind::Number(number, _) = kind { number.parse(text).ok().map(Number::as_f64) } else { None };
            });
            let has_gone = |is_allowed: fn(f64, f64) -> bool| return number(&now).zip(number(value)).is_some_and(|(now, held)| return is_allowed(now, held));
            let is_let_go = match hold
            {
                Hold::Still => false,
                Hold::MayRise => has_gone(|now, held| return now > held),
                Hold::MayFall => has_gone(|now, held| return now < held),
            };
            if is_let_go
            {
                *value = now;
                continue;
            }
            if now != *value
                && let Err(why) = entry.write(space, names, value)
            {
                faults.push((id.clone(), why));
            }
        }
        return faults;
    }
}
