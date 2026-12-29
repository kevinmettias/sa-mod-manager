//! What a package says about an item besides when it opens, one thing at a time:
//! at what hour, who calls, what it needs. What fits none of these is its note.

use crate::prelude::*;
use crate::search_words::{SearchWords, has_word};
use super::super::prices::Price;
use super::super::skills::time_in_words;
use super::super::steps::ItemSteps;
use super::hours::Hours;

/// What a fact is about, in the order in which facts are told.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum FactKind
{
    Steps,
    When,
    Call,
    Place,
    Needs,
    Price,
    Training,
    Reward,
    Risk,
}

impl FactKind
{
    /// The word that stands before the fact.
    pub fn label(self) -> &'static str
    {
        return match self
        {
            Self::Steps => "So far",
            Self::When => "Time",
            Self::Call => "Call",
            Self::Place => "Where",
            Self::Needs => "Needs",
            Self::Price => "Costs",
            Self::Training => "Train first",
            Self::Reward => "Reward",
            Self::Risk => "Careful",
        };
    }
}

/// The facts of one item, as `story.toml` has them.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Facts
{
    /// How far the save is with something that is done in steps.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub steps: Option<ItemSteps>,
    /// The hours of the day at which it can be started.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hours: Option<Hours>,
    /// When it can be started, where that is no span of hours.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub when: Option<String>,
    /// Who calls before it opens.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub call: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub place: Option<String>,
    /// What the player must have or bring, besides what the story asks for.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub needs: Vec<String>,
    /// What it costs, and how much of that this save holds.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub price: Option<Price>,
    /// The skills that are too low for it in this save.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub training: Vec<LowSkill>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reward: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub risk: Option<String>,
    /// The risk ends with something that is still to come. Its text says with what.
    #[serde(skip)]
    pub risk_passes: bool,
    /// Anything else, in sentences.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// A skill below the level that an item asks for.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct LowSkill
{
    pub name: String,
    pub from: u64,
    pub to: u64,
    /// How long that takes, where it is known.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub seconds: Option<u64>,
}

impl LowSkill
{
    /// "Cycling from 100 to 200, about 3 min".
    fn in_words(&self) -> String
    {
        let time = self.seconds.map_or_else(String::new, |seconds| return format!(", {}", time_in_words(seconds)));
        return format!("{} from {} to {}{time}", self.name, self.from, self.to);
    }
}

impl Facts
{
    pub fn is_empty(&self) -> bool
    {
        return self.note.is_none() && self.rows().is_empty();
    }

    /// The hours or days at which it can be started, without the time of the save.
    pub fn opening_times(&self) -> Option<String>
    {
        return self.hours.as_ref().map(Hours::span).or_else(|| return self.when.clone());
    }

    /// What a search looks through: what the item is, takes and brings. The risk is the
    /// same for a whole part of the map, and the price and the steps are those of the save.
    pub fn searched(&self) -> impl Iterator<Item = &str>
    {
        let before = [&self.when, &self.call, &self.place].into_iter().flatten();
        let behind = [&self.reward, &self.note].into_iter().flatten();
        return before.chain(&self.needs).chain(behind).map(String::as_str);
    }

    /// The one of them that has the most of these words, the first where several have as
    /// many. Without words there is none.
    pub fn with_words(&self, words: &SearchWords) -> Option<&str>
    {
        let found = |text: &str| return words.iter().filter(|word| return has_word(text, word)).count();
        let most = self.searched().map(found).max().filter(|most| return *most > 0)?;
        return self.searched().find(|text| return found(text) == most);
    }

    /// Whether one of them has a word, which is given in small letters.
    pub fn have_word(&self, word: &str) -> bool
    {
        return self.searched().any(|text| return has_word(text, word));
    }

    /// What the package says of every one of these alike, for a line above all of them.
    /// Nothing when they are fewer than two. What hangs on the save is left out, and so is
    /// the risk, which holds for a part of the map.
    pub fn shared_by<'f>(all: impl IntoIterator<Item = &'f Self>) -> Self
    {
        let mut all = all.into_iter().peekable();
        let Some(first) = all.next().filter(|_| return all.peek().is_some()) else
        {
            return Self::default();
        };
        let (when, call, place) = (first.when.clone(), first.call.clone(), first.place.clone());
        let mut shared = Self { when, call, place, needs: first.needs.clone(), reward: first.reward.clone(), note: first.note.clone(), ..Self::default() };
        for facts in all
        {
            let told = [
                (&mut shared.when, &facts.when),
                (&mut shared.call, &facts.call),
                (&mut shared.place, &facts.place),
                (&mut shared.reward, &facts.reward),
                (&mut shared.note, &facts.note),
            ];
            for (one, other) in told
            {
                one.take_if(|one| return Some(&*one) != other.as_ref());
            }
            if shared.needs != facts.needs
            {
                shared.needs.clear();
            }
        }
        return shared;
    }

    /// Every fact but the note, in the order to tell them.
    pub fn rows(&self) -> Vec<(FactKind, String)>
    {
        let needs = (!self.needs.is_empty()).then(|| return self.needs.join(", "));
        let training: Vec<String> = self.training.iter().map(LowSkill::in_words).collect();
        let rows = [
            (FactKind::Steps, self.steps.as_ref().and_then(ItemSteps::in_words)),
            (FactKind::When, self.hours.as_ref().map(Hours::in_words).or_else(|| return self.when.clone())),
            (FactKind::Call, self.call.clone()),
            (FactKind::Place, self.place.clone()),
            (FactKind::Needs, needs),
            (FactKind::Price, self.price.as_ref().map(Price::in_words)),
            (FactKind::Training, (!training.is_empty()).then(|| return training.join("; "))),
            (FactKind::Reward, self.reward.clone()),
            (FactKind::Risk, self.risk.clone()),
        ];
        return rows.into_iter().filter_map(|(kind, text)| return Some((kind, text?))).collect();
    }

    /// All of it on one line: `Time: 9:00 to 17:00. Needs: a car.`
    pub fn in_words(&self) -> Option<String>
    {
        let rows = self.rows().into_iter().map(|(kind, text)| return format!("{}: {text}.", kind.label()));
        let words: Vec<String> = rows.chain(self.note.clone()).collect();
        return (!words.is_empty()).then(|| return words.join(" "));
    }
}

/// What to be careful of, and what puts an end to it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Risk
{
    pub(super) text: String,
    /// Once this item or event is done, the risk is gone.
    pub(super) until: Option<String>,
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn a_fact_is_found_by_its_words_but_not_the_risk_around_it()
    {
        let text = |text: &str| return Some(text.to_string());
        let facts = Facts {
            place: text("Drives about in the Barrio District"),
            needs: vec!["35% muscle".to_string()],
            reward: text("A buggy"),
            risk: text("Police hunt you here"),
            note: text("Guarded by bikers."),
            ..Facts::default()
        };
        let found = |words: &str| return facts.with_words(&SearchWords::new(words)).map(str::to_string);
        assert_eq!(found(" barrio "), text("Drives about in the Barrio District"));
        assert_eq!((found("35%"), found("BIKERS")), (text("35% muscle"), text("Guarded by bikers.")));
        assert_eq!((found("police"), found("  "), found("yacht")), (None, None, None));
        assert_eq!(found("a bikers guarded"), text("Guarded by bikers."), "the one with the most of them");
        assert!(facts.have_word("buggy") && !facts.have_word("police"));
    }

    #[test]
    fn what_all_of_them_have_is_told_once()
    {
        let text = |text: &str| return Some(text.to_string());
        let shirt = |reward: &str| {
            return Facts { place: text("Binco: Ganton"), needs: vec!["a wardrobe".to_string()], reward: text(reward), risk: text("Police"), ..Facts::default() };
        };
        let (red, blue) = (shirt("Red"), shirt("Blue"));
        let shared = Facts::shared_by([&red, &blue]);
        assert_eq!(shared, Facts { place: red.place.clone(), needs: red.needs.clone(), ..Facts::default() });
        let elsewhere = Facts { place: text("Zip"), ..Facts::default() };
        assert_eq!(Facts::shared_by([&red, &blue, &elsewhere]), Facts::default());
        assert_eq!((Facts::shared_by([&red]), Facts::shared_by([])), (Facts::default(), Facts::default()), "one alone shares nothing");
    }

    #[test]
    fn facts_are_told_in_one_order_and_on_one_line()
    {
        assert!(Facts::default().is_empty());
        assert_eq!(Facts::default().in_words(), None);
        let facts = Facts {
            note: Some("It has two parts.".to_string()),
            needs: vec!["a car".to_string(), "some luck".to_string()],
            when: Some("9:00 to 17:00".to_string()),
            ..Facts::default()
        };
        assert!(!facts.is_empty());
        assert_eq!(facts.opening_times(), facts.when);
        let hours = Hours::parse(&["9:00".to_string(), "17:00".to_string()]);
        assert_eq!(Facts { hours, ..Facts::default() }.opening_times().as_deref(), Some("9:00 to 17:00"));
        assert_eq!(
            facts.rows(),
            [(FactKind::When, "9:00 to 17:00".to_string()), (FactKind::Needs, "a car, some luck".to_string())]
        );
        assert_eq!(facts.in_words().as_deref(), Some("Time: 9:00 to 17:00. Needs: a car, some luck. It has two parts."));
    }
}
