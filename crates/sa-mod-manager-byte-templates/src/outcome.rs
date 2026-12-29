//! What running a template comes to: fields, messages, and maybe a fault.

mod places;
#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
mod tests;

use self::places::Places;
use crate::fault::Fault;
use crate::field::Field;
use std::sync::OnceLock;

/// What a template may use, and what it is given.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunOptions
{
    /// Where in the source the template begins.
    pub start: u64,
    /// The address that the template gives the first byte of the source. With 0 it is the
    /// one that the template asks for itself.
    pub base: u64,
    pub most_fields: usize,
    /// How much work it may do. A few of these go to every value it works out.
    pub most_steps: u64,
    /// How deep structures and functions may be nested, which is never deeper than 512.
    pub most_depth: usize,
    /// The values of its `in` variables, by their names.
    pub inputs: Vec<(String, String)>,
}

impl Default for RunOptions
{
    fn default() -> Self
    {
        return Self { start: 0, base: 0, most_fields: 500_000, most_steps: 100_000_000, most_depth: 128, inputs: Vec::new() };
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Level
{
    Note,
    Warning,
    Error,
}

/// Something that the template says to whoever runs it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Message
{
    pub level: Level,
    pub text: String,
}

/// What a template found. What was found before a fault is in it.
#[derive(Clone, Debug, Default)]
pub struct Outcome
{
    pub fields: Vec<Field>,
    pub messages: Vec<Message>,
    /// What its `out` variables held at the end.
    pub outputs: Vec<(String, String)>,
    pub fault: Option<Fault>,
    /// Which field each byte belongs to, worked out when somebody asks for the first time.
    places: OnceLock<Places>,
}

/// A field and how deep it is: 0 for the ones that are in no other.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Walked<'f>
{
    pub depth: usize,
    pub field: &'f Field,
}

impl Outcome
{
    #[must_use]
    pub fn new(fields: Vec<Field>, messages: Vec<Message>, outputs: Vec<(String, String)>, fault: Option<Fault>) -> Self
    {
        return Self { fields, messages, outputs, fault, places: OnceLock::new() };
    }

    /// Every field, each before those that are in it.
    pub fn walk(&self) -> impl Iterator<Item = Walked<'_>>
    {
        let mut open = vec![self.fields.iter()];
        return std::iter::from_fn(move || {
            loop
            {
                let depth = open.len().checked_sub(1)?;
                let Some(field) = open.last_mut()?.next() else
                {
                    open.pop();
                    continue;
                };
                open.push(field.children.iter());
                return Some(Walked { depth, field });
            }
        });
    }

    /// The field that the byte at `at` belongs to, after all those it is in, the outermost
    /// first. Of several the shortest is the one that is meant. Nothing where there is none.
    ///
    /// The first call goes through all the fields and the others do not, so `fields` must
    /// not be changed in between.
    #[must_use]
    pub fn field_at(&self, at: u64) -> Vec<&Field>
    {
        let places = self.places.get_or_init(|| return Places::of(&self.fields));
        let mut path = Vec::new();
        let mut fields = &self.fields;
        for index in places.path_at(at)
        {
            let Some(field) = fields.get(index) else
            {
                break;
            };
            path.push(field);
            fields = &field.children;
        }
        return path;
    }
}
