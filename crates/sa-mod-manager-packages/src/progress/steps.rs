//! Items that are done in steps, such as the meetings with a stranger: how many
//! are behind the player, and whether the next one can take place now.

use crate::prelude::*;
use super::prices::amount;
use super::save_fields::SaveFields;
use super::schema::{ProgressCategory, ProgressLayout};
use super::story::item_key;
use crate::save_layout::AnnotatedLayout;

#[cfg(test)]
mod tests;

/// `steps` of an item. A category has the same table for what its items share.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct StepsSchema
{
    /// What several of them are called: `meetings`.
    called: Option<String>,
    /// How many there are.
    count: Option<usize>,
    /// The record of the save that has `field`, `open` and `until`. Without it
    /// they are whole paths.
    record: Option<String>,
    /// Holds the number of the next step.
    field: Option<String>,
    /// The number of the first step, 1 unless given. The story has not opened the
    /// item while `field` holds less.
    first: Option<i64>,
    /// What `field` holds once no step is left.
    finished: Option<i64>,
    /// Holds 0 while the next step has to wait.
    open: Option<String>,
    /// The day of the game until which it waits.
    until: Option<DateFields>,
    /// The day of the game at which it was saved, always by whole paths.
    now: Option<DateFields>,
}

/// The fields with a day of the game's calendar and a time on it.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct DateFields
{
    day: String,
    month: Option<String>,
    hour: Option<String>,
    minute: Option<String>,
}

impl DateFields
{
    fn in_record(&self, path: &impl Fn(&str) -> String) -> Self
    {
        let of = |field: &Option<String>| return field.as_deref().map(path);
        return Self { day: path(&self.day), month: of(&self.month), hour: of(&self.hour), minute: of(&self.minute) };
    }

    /// The point in time, unless the save has none there.
    fn read(&self, number: &impl Fn(&str) -> Option<i64>) -> Option<GameTime>
    {
        let of = |field: &Option<String>| return field.as_deref().and_then(number);
        let is_there = |value: &i64| return *value >= 0;
        return Some(GameTime {
            day: number(&self.day).filter(is_there)?,
            month: of(&self.month),
            hour: of(&self.hour).filter(is_there),
            minute: of(&self.minute).filter(is_there).unwrap_or(0),
        });
    }
}

/// The steps of one item, with every path in full.
#[derive(Clone, Debug)]
pub(super) struct StepsSpec
{
    called: String,
    count: usize,
    field: String,
    first: i64,
    finished: Option<i64>,
    open: Option<String>,
    until: Option<DateFields>,
    now: Option<DateFields>,
}

impl StepsSchema
{
    /// What an item says itself and, where it says nothing, its category.
    pub(super) fn resolve(&self, shared: Option<&Self>) -> Result<StepsSpec, String>
    {
        let nothing = Self::default();
        let shared = shared.unwrap_or(&nothing);
        let or_shared = |own: &Option<String>, shared: &Option<String>| return own.clone().or_else(|| return shared.clone());
        let record = or_shared(&self.record, &shared.record);
        let path = |field: &str| {
            return match &record
            {
                Some(record) => format!("{record}.{field}"),
                None => field.to_string(),
            };
        };
        let count = self.count.or(shared.count).filter(|count| return *count > 0);
        let open = or_shared(&self.open, &shared.open);
        let until = self.until.as_ref().or(shared.until.as_ref());
        if until.is_some() && open.is_none()
        {
            return Err("`steps` has `until` without `open`, which says whether it still waits".to_string());
        }
        return Ok(StepsSpec {
            called: or_shared(&self.called, &shared.called)
                .filter(|called| return !called.trim().is_empty())
                .ok_or("`steps` needs `called`, the word for several of them")?,
            count: count.ok_or("`steps` needs a `count` of 1 or more")?,
            field: path(&or_shared(&self.field, &shared.field).ok_or("`steps` needs the `field` with the number of the next one")?),
            first: self.first.or(shared.first).unwrap_or(1),
            finished: self.finished.or(shared.finished),
            open: open.as_deref().map(path),
            until: until.map(|until| return until.in_record(&path)),
            now: self.now.as_ref().or(shared.now.as_ref()).cloned(),
        });
    }
}

/// How far an item with steps is in one save.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ItemSteps
{
    /// What several of them are called: `meetings`.
    pub called: String,
    pub done: usize,
    pub count: usize,
    /// Nothing once all are done, and for an amount, which has no next one to wait for.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next: Option<NextStep>,
}

/// Whether the next step can take place.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "kebab-case")]
pub enum NextStep
{
    Now,
    Waits
    {
        /// The day and the time of the game, where the save has them.
        #[serde(skip_serializing_if = "Option::is_none")]
        until: Option<String>,
        /// How long that is from the time of the save.
        #[serde(skip_serializing_if = "Option::is_none")]
        away: Option<String>,
    },
    /// The story has not come to the first one.
    NotOpen,
}

impl StepsSpec
{
    fn read(&self, fields: &SaveFields<'_>) -> Option<ItemSteps>
    {
        let number = |path: &str| {
            let value = fields.value(path)?;
            return value.as_i64().or_else(|| return value.as_bool().map(i64::from));
        };
        let next = number(&self.field)?;
        let behind = usize::try_from(next.saturating_sub(self.first)).unwrap_or(0);
        let done = if self.finished == Some(next) { self.count } else { behind.min(self.count) };
        let state = if next < self.first { NextStep::NotOpen } else { self.next(&number) };
        return Some(ItemSteps {
            called: self.called.clone(),
            done,
            count: self.count,
            next: (done < self.count).then_some(state),
        });
    }

    fn next(&self, number: &impl Fn(&str) -> Option<i64>) -> NextStep
    {
        if self.open.as_deref().and_then(number) != Some(0)
        {
            return NextStep::Now;
        }
        let until = self.until.as_ref().and_then(|until| return until.read(number));
        let now = self.now.as_ref().and_then(|now| return now.read(number));
        let minutes = until.zip(now).and_then(|(until, now)| return now.minutes_to(until));
        let is_months_ago = until.zip(now).and_then(|(until, now)| return now.months_to(until)).is_some_and(|months| return months < 0);
        // The game looks at its clock now and then, and may not have done so yet.
        if is_months_ago || minutes.is_some_and(|minutes| return minutes <= 0)
        {
            return NextStep::Now;
        }
        return NextStep::Waits { until: until.map(|until| return until.in_words(now)), away: minutes.map(length_in_words) };
    }
}

/// A point in time of a game that counts days and hours.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct GameTime
{
    day: i64,
    month: Option<i64>,
    hour: Option<i64>,
    minute: i64,
}

/// From December to January the number of the month goes back by this much.
const YEAR_TURN: i64 = 11;
const MINUTES_OF_AN_HOUR: i64 = 60;
const HOURS_OF_A_DAY: i64 = 24;

impl GameTime
{
    /// How many months it is to another point, which is before this one below 0:
    /// from December to January it is 1. Nothing when a month is not known.
    fn months_to(self, other: Self) -> Option<i64>
    {
        let months = other.month.zip(self.month).and_then(|(other, own)| return other.checked_sub(own))?;
        return Some(match months
        {
            YEAR_TURN => -1,
            _ if months.checked_neg() == Some(YEAR_TURN) => 1,
            _ => months,
        });
    }

    /// The minutes of the game until a later point. Nothing from one month to
    /// another: how many days a month has, the game does not say.
    fn minutes_to(self, later: Self) -> Option<i64>
    {
        if self.months_to(later).is_some_and(|months| return months != 0)
        {
            return None;
        }
        let minutes = |time: Self| {
            let hours = time.day.checked_mul(HOURS_OF_A_DAY)?.checked_add(time.hour?)?;
            return hours.checked_mul(MINUTES_OF_AN_HOUR)?.checked_add(time.minute);
        };
        return minutes(later)?.checked_sub(minutes(self)?);
    }

    /// `day 11, 14:03`, as seen from `now`.
    fn in_words(self, now: Option<Self>) -> String
    {
        let is_next_month = now.and_then(|now| return now.months_to(self)).is_some_and(|months| return months > 0);
        let month = if is_next_month { " of the next month" } else { "" };
        let time = self.hour.map_or_else(String::new, |hour| return format!(", {hour}:{:02}", self.minute));
        return format!("day {}{month}{time}", self.day);
    }
}

/// `3 days`, `5 hours` or `20 minutes`: what is left, to the nearest of them.
fn length_in_words(minutes: i64) -> String
{
    const DAY: i64 = HOURS_OF_A_DAY * MINUTES_OF_AN_HOUR;
    const TWO_DAYS: i64 = 2 * DAY;
    const TWO_HOURS: i64 = 2 * MINUTES_OF_AN_HOUR;
    let rounded = |unit: i64, half: i64| return minutes.saturating_add(half).checked_div(unit).unwrap_or(0);
    let counted = |count: i64, one: &str| return if count == 1 { format!("1 {one}") } else { format!("{count} {one}s") };
    return match minutes
    {
        TWO_DAYS.. => counted(rounded(DAY, DAY / 2), "day"),
        TWO_HOURS.. => counted(rounded(MINUTES_OF_AN_HOUR, MINUTES_OF_AN_HOUR / 2), "hour"),
        _ => counted(minutes, "minute"),
    };
}

impl ItemSteps
{
    /// The number of the step that comes next, from 1. The last one, once all are done.
    #[must_use]
    pub fn number(&self) -> usize
    {
        return self.done.saturating_add(1).min(self.count);
    }

    /// `2 of 3 meetings, the third from day 11, 14:03`. Nothing for a single
    /// step: whether it is done is all there is to say. Nothing for 0% either, as it
    /// stands at everything that was never tried.
    #[must_use]
    pub fn in_words(&self) -> Option<String>
    {
        if self.count < 2 || (self.is_percent() && self.done == 0)
        {
            return None;
        }
        if self.is_percent() && self.count == 100
        {
            return self.in_brief();
        }
        let which = nth(self.number());
        let next = match &self.next
        {
            None | Some(NextStep::NotOpen) => String::new(),
            Some(NextStep::Now) => format!(", the {which} can take place now"),
            Some(NextStep::Waits { until: None, .. }) => format!(", the {which} comes later"),
            Some(NextStep::Waits { until: Some(until), away }) =>
            {
                let away = away.as_ref().map_or_else(String::new, |away| return format!(", in {away} of the game"));
                format!(", the {which} from {until}{away}")
            }
        };
        let [done, count] = self.figures();
        if self.is_time()
        {
            return Some(format!("{done} of {count}{next}"));
        }
        let gap = if self.is_percent() { "" } else { " " };
        return Some(format!("{done} of {count}{gap}{}{next}", self.called));
    }

    /// The same for a line that has little room: `12%`, `2 of 3`. Nothing before
    /// anything of it is done.
    #[must_use]
    pub fn in_brief(&self) -> Option<String>
    {
        if self.count < 2 || self.done == 0
        {
            return None;
        }
        let [done, count] = self.figures();
        return Some(if self.is_percent() { format!("{done}%") } else { format!("{done} of {count}") });
    }

    pub(super) fn is_percent(&self) -> bool
    {
        return self.called == "%";
    }

    /// Nobody can read so many seconds, so they are told in hours and minutes.
    pub(super) fn is_time(&self) -> bool
    {
        return self.called == "seconds";
    }

    fn figures(&self) -> [String; 2]
    {
        return [self.done, self.count].map(|number| return if self.is_time() { time_in_words(number) } else { grouped(number) });
    }

    /// How much of the whole is done, from 0 to 1.
    #[must_use]
    pub fn share(&self) -> f32
    {
        // cast: allow a count, of which a picture shows about a hundredth
        let [done, count] = [self.done, self.count].map(|number| return number as f32);
        return if self.count == 0 { 0.0 } else { (done / count).clamp(0.0, 1.0) };
    }

    /// How far it is and was before: `0 → 11`, `12% → 18%` or `4 min → 1 h 5 min`.
    #[must_use]
    pub fn in_words_from(&self, was: Option<usize>) -> String
    {
        let now = self.figure(self.done);
        return was.map_or_else(|| return format!("now {now}"), |was| return format!("{} → {now}", self.figure(was)));
    }

    /// So many of them by themselves: `1,240`, or `12%`.
    fn figure(&self, number: usize) -> String
    {
        if self.is_time()
        {
            return time_in_words(number);
        }
        return if self.is_percent() { format!("{number}%") } else { grouped(number) };
    }
}

/// `16 h 5 min`, `4 min 10 s` or `50 s`: so many seconds by their two largest parts.
fn time_in_words(seconds: usize) -> String
{
    let parts = [(3600, "h"), (60, "min"), (1, "s")];
    let mut left = seconds;
    let counted = parts.map(|(unit, called)| {
        let count = left.checked_div(unit).unwrap_or(0);
        left = left.checked_rem(unit).unwrap_or(0);
        return (count, called);
    });
    let largest = counted.iter().skip_while(|(count, _)| return *count == 0).take(2);
    let told: Vec<String> = largest.filter(|(count, _)| return *count > 0).map(|(count, called)| return format!("{count} {called}")).collect();
    return if told.is_empty() { "0 min".to_string() } else { told.join(" ") };
}

/// `1,240`
fn grouped(number: usize) -> String
{
    return u64::try_from(number).map_or_else(|_| return number.to_string(), |number| return amount("", number));
}

/// `third`, or `number 12` for what has a long word.
fn nth(number: usize) -> String
{
    const WORDS: [&str; 10] = ["first", "second", "third", "fourth", "fifth", "sixth", "seventh", "eighth", "ninth", "tenth"];
    let word = number.checked_sub(1).and_then(|index| return WORDS.get(index));
    return word.map_or_else(|| return format!("number {number}"), |word| return (*word).to_string());
}

impl ProgressLayout
{
    /// How far every item with steps or an amount is, by its key. A category that reads
    /// a file beside the save has none here.
    #[must_use]
    pub fn item_steps(&self, annotated: &AnnotatedLayout) -> BTreeMap<String, ItemSteps>
    {
        let fields = SaveFields::new(annotated, &BTreeSet::new());
        return self.steps_in(|category| return category.companion.is_none().then_some(&fields));
    }

    /// The same with `fields_of` for the file each category is read from, if it could be.
    pub(super) fn steps_in<'fields, 'save: 'fields>(
        &self,
        fields_of: impl Fn(&ProgressCategory) -> Option<&'fields SaveFields<'save>>,
    ) -> BTreeMap<String, ItemSteps>
    {
        let mut found = BTreeMap::new();
        for category in &self.categories
        {
            let Some(fields) = fields_of(category) else
            {
                continue;
            };
            for (index, steps) in &category.steps
            {
                if let (Some(item), Some(steps)) = (category.items.get(*index), steps.read(fields))
                {
                    found.insert(item_key(&category.id, &item.id), steps);
                }
            }
            for (index, amount) in &category.amounts
            {
                if let (Some(item), Some(steps)) = (category.items.get(*index), amount.read(fields))
                {
                    found.insert(item_key(&category.id, &item.id), steps);
                }
            }
        }
        return found;
    }
}
