//! What a compiled script's instructions work with, as far as it can be told
//! without running the script: constants and the places they come from.

use std::rc::Rc;

/// Bytes a script counts for one word when it moves an address.
const WORD_BYTES: i32 = 4;

/// One word on the script stack.
#[derive(Clone, Debug, PartialEq)]
pub enum Operand
{
    Integer(i32),
    Float(f32),
    Text(Rc<str>),
    /// The address of a variable.
    Address(Place),
    /// The value a variable holds.
    Word(Place),
    Unknown,
}

/// Where a variable starts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Root
{
    /// Shared by all scripts, and kept in a save.
    Global(i32),
    /// Of one script, for as long as it runs.
    Local(i32),
    /// Of one function. The first ones are its parameters.
    Frame(i32),
    /// Whatever a function's variable points at.
    Pointer(i32),
}

/// Which element of an array a place is in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Element
{
    /// The variable is no array, or nothing says that it is one.
    None,
    At(i32),
    /// The script works out the index.
    Computed,
}

/// One word a script can read or write.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Place
{
    pub root: Root,
    pub element: Element,
    pub word: i32,
}

impl Place
{
    #[must_use]
    pub fn new(root: Root) -> Self
    {
        return Self { root, element: Element::None, word: 0 };
    }

    /// The place `words` further on. Variables that follow each other are the
    /// same whether they are numbered or counted from the first.
    #[must_use]
    pub fn after(self, words: i32) -> Self
    {
        let moved = match (self.root, self.element)
        {
            (Root::Global(number), Element::None) => Root::Global(number.wrapping_add(words)),
            (Root::Local(number), Element::None) => Root::Local(number.wrapping_add(words)),
            (Root::Frame(number), Element::None) => Root::Frame(number.wrapping_add(words)),
            _ => return Self { word: self.word.wrapping_add(words), ..self },
        };
        return Self { root: moved, ..self };
    }
}

impl Operand
{
    /// The place this operand is the address of.
    pub(super) fn pointed(&self) -> Option<Place>
    {
        return match self
        {
            Self::Address(place) => Some(*place),
            Self::Word(Place { root: Root::Frame(number), element: Element::None, .. }) =>
            {
                Some(Place::new(Root::Pointer(*number)))
            }
            _ => None,
        };
    }

    /// The sum of two operands: a number, or an address moved by some bytes.
    pub(super) fn plus(self, other: &Self) -> Self
    {
        return match (&self, other)
        {
            (Self::Integer(left), Self::Integer(right)) =>
            {
                Self::Integer(left.wrapping_add(*right))
            }
            (address, Self::Integer(bytes)) if bytes.wrapping_rem(WORD_BYTES) == 0 =>
            {
                address.pointed().map_or(Self::Unknown, |place| {
                    return Self::Address(place.after(bytes.wrapping_div(WORD_BYTES)));
                })
            }
            _ => Self::Unknown,
        };
    }

    pub(super) fn negated(self) -> Self
    {
        return match self
        {
            Self::Integer(value) => Self::Integer(value.wrapping_neg()),
            Self::Float(value) => Self::Float(-value),
            _ => Self::Unknown,
        };
    }

    pub(super) fn as_float(self) -> Self
    {
        return match self
        {
            #[expect(clippy::cast_precision_loss, reason = "the game makes the same conversion")]
            Self::Integer(value) => Self::Float(value as f32),
            _ => Self::Unknown,
        };
    }

    /// The address of one element of the array at this address.
    pub(super) fn element(&self, index: &Self) -> Self
    {
        let Some(array) = self.pointed().filter(|place| {
            return place.element == Element::None && place.word == 0;
        })
        else
        {
            return Self::Unknown;
        };
        let element = match index
        {
            Self::Integer(index) => Element::At(*index),
            _ => Element::Computed,
        };
        return Self::Address(Place { element, ..array });
    }

    /// What is stored `word` words after the place this operand points at.
    pub(super) fn word_at(&self, word: i32) -> Self
    {
        return self.pointed().map_or(Self::Unknown, |place| Self::Word(place.after(word)));
    }
}
