//! What a save has to hold before one of its values means anything.

use crate::prelude::*;

/// A person who was not met yet, or who is gone, has a number in the save too.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SheetCondition
{
    pub field: String,
    /// This bit of the number is set, counted from 0.
    bit: Option<u32>,
    /// This bit of it is not set.
    no_bit: Option<u32>,
    at_least: Option<f64>,
    at_most: Option<f64>,
}

impl SheetCondition
{
    /// Why it asks for nothing.
    pub(super) fn fault(&self) -> Option<String>
    {
        let asks = self.bit.is_some() || self.no_bit.is_some() || self.at_least.is_some() || self.at_most.is_some();
        return (!asks).then(|| return format!("has a `when` for `{}` without `bit`, `no_bit`, `at_least` or `at_most`", self.field));
    }

    /// Whether it holds for what the save has in the field.
    pub(super) fn holds(&self, held: &str) -> bool
    {
        let has_bit = |bit: u32| return held.parse::<u64>().ok().and_then(|number| return number.checked_shr(bit)).is_some_and(|rest| return rest & 1 == 1);
        let is_within = |number: f64| {
            return self.at_least.is_none_or(|least| return number >= least) && self.at_most.is_none_or(|most| return number <= most);
        };
        return self.bit.is_none_or(has_bit) && self.no_bit.is_none_or(|bit| return !has_bit(bit)) && held.parse().is_ok_and(is_within);
    }
}
