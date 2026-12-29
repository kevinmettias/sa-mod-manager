//! What an expression comes to.

use super::nodes::NodeId;
use std::borrow::Cow;
use std::rc::Rc;

#[derive(Clone, Debug)]
pub(crate) enum Value
{
    Nothing,
    Whole(i128),
    Real(f64),
    Flag(bool),
    Character(u32),
    /// The bytes, since a template compares a text with bytes that are none.
    Text(Rc<Vec<u8>>),
    Row(Rc<Vec<Value>>),
    /// Everything that was given to a function beyond what it names.
    Rest(Rc<Vec<Value>>),
    /// An entry of the enumeration with this number.
    Entry(u32, i128),
    Field(NodeId),
    /// A variable of the function that calls: which frame, and which of its variables.
    Variable(usize, usize),
}

impl Value
{
    pub fn text(text: impl AsRef<[u8]>) -> Self
    {
        return Self::Text(Rc::new(text.as_ref().to_vec()));
    }

    pub fn of_length(length: u64) -> Self
    {
        return Self::Whole(i128::from(length));
    }

    /// The whole number that this is, or that is left of it without its fraction.
    pub fn whole(&self) -> Option<i128>
    {
        return match self
        {
            Self::Whole(number) | Self::Entry(_, number) => Some(*number),
            Self::Flag(flag) => Some(i128::from(*flag)),
            Self::Character(code) => Some(i128::from(*code)),
            #[expect(clippy::cast_possible_truncation, reason = "a number is cut to a whole one, and to the nearest limit where it is too large")]
            Self::Real(number) => Some(*number as i128),
            _ => None,
        };
    }

    pub fn real(&self) -> Option<f64>
    {
        return match self
        {
            Self::Real(number) => Some(*number),
            #[expect(clippy::cast_precision_loss, reason = "a number with a fraction is asked for")]
            _ => self.whole().map(|number| return number as f64),
        };
    }

    pub fn is_true(&self) -> bool
    {
        return match self
        {
            Self::Nothing => false,
            Self::Real(number) => number.abs() > 0.0,
            Self::Text(text) => !text.is_empty(),
            Self::Row(row) | Self::Rest(row) => !row.is_empty(),
            Self::Field(_) | Self::Variable(..) => true,
            _ => self.whole() != Some(0),
        };
    }

    /// The bytes of a text or of one character.
    pub fn bytes(&self) -> Option<Cow<'_, [u8]>>
    {
        return match self
        {
            Self::Text(text) => Some(Cow::Borrowed(text.as_slice())),
            Self::Character(code) => Some(Cow::Owned(character_bytes(*code))),
            Self::Nothing => Some(Cow::Borrowed(&[])),
            _ => None,
        };
    }

    /// What this is, as a fault speaks of it.
    pub fn kind_name(&self) -> &'static str
    {
        return match self
        {
            Self::Nothing => "nothing",
            Self::Whole(_) | Self::Real(_) => "a number",
            Self::Flag(_) => "a yes or no",
            Self::Character(_) => "a character",
            Self::Text(_) => "a text",
            Self::Row(_) | Self::Rest(_) => "a list",
            Self::Entry(..) => "an entry of an enumeration",
            Self::Field(_) | Self::Variable(..) => "a structure",
        };
    }
}

/// A character up to 255 is the byte it was read from, and any other what UTF-8 writes for it.
pub(super) fn character_bytes(code: u32) -> Vec<u8>
{
    if let Ok(byte) = u8::try_from(code)
    {
        return vec![byte];
    }
    let character = char::from_u32(code).unwrap_or(char::REPLACEMENT_CHARACTER);
    return character.encode_utf8(&mut [0; 4]).as_bytes().to_vec();
}
