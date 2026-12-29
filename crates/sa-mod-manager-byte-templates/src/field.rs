//! One field that a template found in the bytes.

mod changing;

use sa_mod_manager_byte_editing::source::ByteSource;
use sa_mod_manager_byte_editing::values::ValueKind;
use std::sync::Arc;

/// The most values of an array that are listed in one line.
const MOST_LISTED: u64 = 16;
/// The most bytes of a text or a stretch that are shown in one line.
const MOST_SHOWN: u64 = 256;

#[derive(Clone, Debug, PartialEq)]
pub struct Field
{
    pub name: String,
    pub type_name: String,
    /// Where it is in the source, whatever address the template gives its first byte.
    pub at: u64,
    pub length: u64,
    pub value: FieldValue,
    /// What a function or an attribute of the template wants to be shown instead of the value.
    pub shown: Option<String>,
    pub color: Option<[u8; 3]>,
    pub comment: Option<String>,
    pub is_hidden: bool,
    pub children: Vec<Field>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum FieldValue
{
    /// A structure, a union, or an array of them: what is in it are the children.
    Group,
    /// One value, which can be shown and written back with its kind. A text may be shorter
    /// than its field, and what follows its end is zeros.
    One(ValueKind),
    /// An array of plain numbers, which is one field however long it is.
    Row { kind: ValueKind, count: u64 },
    /// `name` is the entry that the value stands for, when there is one.
    Enumerated { kind: ValueKind, name: Option<String>, choices: Arc<Vec<(String, i128)>> },
    /// A yes or no.
    Flag(ValueKind),
    /// `count` bits of the number at the place of the field, from bit `from` on, where bit 0
    /// is the lowest. A kind of bytes stands for a number wider than there is a kind for.
    Bits { kind: ValueKind, from: u32, count: u32, value: u128, name: Option<String> },
    /// What it points at is its child, unless that is outside of the file.
    Pointer { kind: ValueKind, to: u64 },
}

impl Field
{
    /// The value as one line of text, read from `source` as it is now.
    #[must_use]
    pub fn shown_value(&self, source: &dyn ByteSource) -> String
    {
        if let Some(shown) = &self.shown
        {
            return shown.clone();
        }
        return match &self.value
        {
            FieldValue::Group => String::new(),
            FieldValue::One(kind) => self.shown_as(*kind, source),
            FieldValue::Flag(_) => {
                let is_set = source.bytes(self.at, 1).is_some_and(|bytes| return bytes != [0]);
                is_set.to_string()
            }
            FieldValue::Row { kind, count } => self.listed(*kind, *count, source),
            FieldValue::Enumerated { kind, name, .. } => {
                let number = self.shown_as(*kind, source);
                name.as_ref().map_or(number.clone(), |name| return format!("{name} ({number})"))
            }
            FieldValue::Bits { value, name, .. } => name.as_ref().map_or(value.to_string(), |name| return format!("{name} ({value})")),
            FieldValue::Pointer { to, .. } => format!("{to:#X}"),
        };
    }

    fn shown_as(&self, kind: ValueKind, source: &dyn ByteSource) -> String
    {
        let bytes = bytes_of(source, self.at, self.length.min(MOST_SHOWN));
        let more = if self.length > MOST_SHOWN { " ..." } else { "" };
        return kind.show(&bytes).map_or_else(String::new, |shown| return format!("{shown}{more}"));
    }

    fn listed(&self, kind: ValueKind, count: u64, source: &dyn ByteSource) -> String
    {
        let width = self.length.checked_div(count).unwrap_or_default();
        let bytes = bytes_of(source, self.at, width.saturating_mul(count.min(MOST_LISTED)));
        let shown = |entry: &[u8]| return kind.show(entry).unwrap_or_default();
        let entries: Vec<String> = bytes.chunks(usize::try_from(width).unwrap_or(1).max(1)).map(shown).collect();
        let more = if count > MOST_LISTED { ", ..." } else { "" };
        return format!("{}{more}", entries.join(", "));
    }
}

fn bytes_of(source: &dyn ByteSource, at: u64, length: u64) -> Vec<u8>
{
    return usize::try_from(length).ok().and_then(|length| return source.bytes(at, length)).unwrap_or_default();
}
