//! A preset as it applies to one save, and what is left of it to do.

use super::PresetText;
use std::cmp::Ordering;

/// A preset as it applies to one save.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct FittedPreset
{
    pub(crate) text: PresetText,
    wanted: Vec<WantedValue>,
}

/// What a preset wants of one field.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct WantedValue
{
    pub(crate) address: String,
    /// In the form the save editor shows.
    pub(crate) value: String,
    /// More than the value is as good as the value.
    pub(crate) is_least: bool,
    /// The save itself has what is wanted.
    pub(crate) is_held: bool,
    /// The meaning of the field is documented, and not verified.
    pub(crate) is_unproven: bool,
}

/// One field that has to change for a preset.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct PresetChange<'p>
{
    pub(crate) address: &'p str,
    /// `None` when the value the save has will do, so that an edit of the field
    /// only has to be taken back.
    pub(crate) value: Option<&'p str>,
    /// The field would be written, and its meaning is not verified.
    pub(crate) is_unproven: bool,
}

impl FittedPreset
{
    pub(crate) fn new(text: PresetText, wanted: Vec<WantedValue>) -> Self
    {
        return Self { text, wanted };
    }

    /// Whether the preset has a say in what a field holds.
    pub(crate) fn sets(&self, address: &str) -> bool
    {
        return self.wanted.iter().any(|wanted| return wanted.address == address);
    }

    /// What is left to do. `staged` answers with the value an address is about
    /// to get, from the user or from another preset; without one the save's own
    /// value counts.
    pub(crate) fn changes<'s>(&self, staged: impl Fn(&str) -> Option<&'s str>) -> Vec<PresetChange<'_>>
    {
        return self.wanted.iter().filter_map(|wanted| return wanted.change(staged(&wanted.address))).collect();
    }
}

impl WantedValue
{
    fn change(&self, staged: Option<&str>) -> Option<PresetChange<'_>>
    {
        let is_done = staged.map_or(self.is_held, |staged| return self.is_met_by(staged));
        if is_done
        {
            return None;
        }
        return Some(PresetChange {
            address: &self.address,
            value: (!self.is_held).then_some(self.value.as_str()),
            is_unproven: self.is_unproven && !self.is_held,
        });
    }

    fn is_met_by(&self, staged: &str) -> bool
    {
        if staged == self.value
        {
            return true;
        }
        return match number(staged).zip(number(&self.value)).map(|(staged, wanted)| return staged.total_cmp(&wanted))
        {
            Some(Ordering::Equal) => true,
            Some(Ordering::Greater) => self.is_least,
            Some(Ordering::Less) | None => false,
        };
    }
}

/// A typed value as a number. Yes is 1.
fn number(value: &str) -> Option<f64>
{
    return match value.trim()
    {
        "true" => Some(1.0),
        "false" => Some(0.0),
        other => other.parse().ok(),
    };
}

#[cfg(test)]
mod tests
{
    use super::*;

    fn wanted(value: &str, is_least: bool, is_held: bool) -> WantedValue
    {
        return WantedValue { address: "player.cash".to_string(), value: value.to_string(), is_least, is_held, is_unproven: true };
    }

    /// The value the field gets, and `None` when nothing is left to do.
    fn next<'w>(wanted: &'w WantedValue, staged: Option<&str>) -> Option<Option<&'w str>>
    {
        return wanted.change(staged).map(|change| return change.value);
    }

    #[test]
    fn what_is_staged_counts_and_not_only_what_the_save_has()
    {
        let ten_million = wanted("10000000", true, false);
        assert_eq!(next(&ten_million, None), Some(Some("10000000")));
        assert_eq!(next(&ten_million, Some("15000000")), None, "more was typed in");
        assert_eq!(next(&ten_million, Some("10000000.00")), None);
        assert_eq!(next(&ten_million, Some("5")), Some(Some("10000000")));
        assert_eq!(next(&ten_million, Some("lots")), Some(Some("10000000")));

        let exactly = wanted("0", false, false);
        assert_eq!(next(&exactly, Some("3")), Some(Some("0")));
        assert_eq!(next(&exactly, Some("false")), None);
    }

    #[test]
    fn an_edit_is_taken_back_when_the_save_itself_has_what_is_wanted()
    {
        let abilities = wanted("0.85", false, true);
        assert_eq!(next(&abilities, None), None);
        assert_eq!(next(&abilities, Some("0")), Some(None));
        assert_eq!(abilities.change(Some("0")).map(|change| return change.is_unproven), Some(false), "nothing is written");

        let most = wanted("200", true, true);
        assert_eq!(next(&most, Some("5")), Some(None), "the save has 200 or more");
        assert_eq!(next(&most, Some("250")), None);
    }
}
