//! How long the training takes: the quickest way at each level, one after the
//! other until the target.

use super::{Pace, Training, Way};

/// The quickest ways from one level to another.
pub(super) struct Plan<'a>
{
    /// The way to begin with.
    pub(super) first: Option<&'a Way>,
    /// Nothing when no way that is open leads to the target.
    pub(super) seconds: Option<u64>,
}

/// Take the way with the least time a point until it stops helping, then the
/// next. A way that stops short of the target is only a start.
pub(super) fn quickest_plan<'a>(open: &[&'a Way], from: f64, target: f64) -> Plan<'a>
{
    let mut left = open.to_vec();
    let mut first = None;
    let mut level = from;
    let mut seconds = Some(0.0f64);
    while level < target
    {
        left.retain(|way| return way.up_to > level);
        let quickest = left
            .iter()
            .enumerate()
            .min_by(|(_, one), (_, other)| return one.seconds_a_point(level).total_cmp(&other.seconds_a_point(level)))
            .map(|(place, way)| return (place, *way));
        let Some((place, best)) = quickest else
        {
            return Plan { first, seconds: None };
        };
        first = first.or(Some(best));
        let until = best.leads_to(level).min(target);
        seconds = seconds.zip(best.seconds_from(level, until)).map(|(before, more)| return before + more);
        if matches!(best.pace, Pace::Once { .. })
        {
            left.remove(place);
        }
        level = until;
    }
    return Plan { first, seconds: seconds.map(whole_seconds) };
}

impl Way
{
    /// The level it can bring someone to who has this one.
    fn leads_to(&self, from: f64) -> f64
    {
        return match &self.pace
        {
            Pace::Once { gives: Some(points), .. } => (from + points).min(self.up_to),
            Pace::Once { .. } | Pace::Steady { .. } | Pace::Unknown => self.up_to,
        };
    }

    /// The seconds from one level to another, where they are known.
    fn seconds_from(&self, from: f64, to: f64) -> Option<f64>
    {
        return match &self.pace
        {
            Pace::Steady { seconds, .. } => Some(self.times(from, to) * seconds),
            Pace::Once { seconds, .. } => Some(*seconds),
            Pace::Unknown => None,
        };
    }

    /// How often it has to be done to come from one level to another.
    fn times(&self, from: f64, to: f64) -> f64
    {
        return match &self.pace
        {
            Pace::Steady { gain, .. } => ((to - from).max(0.0) / gain).ceil(),
            Pace::Once { .. } | Pace::Unknown => 1.0,
        };
    }

    pub(super) fn seconds_a_point(&self, from: f64) -> f64
    {
        return match &self.pace
        {
            Pace::Steady { gain, seconds, .. } => seconds / gain,
            Pace::Once { seconds, .. } => seconds / (self.leads_to(from) - from).max(1.0),
            // What has a time goes first.
            Pace::Unknown => f64::INFINITY,
        };
    }

    /// Worth waiting for: it takes less than two thirds of the time.
    pub(super) fn is_much_better_than(&self, other: &Way, from: f64) -> bool
    {
        return self.seconds_a_point(from) * 1.5 < other.seconds_a_point(from);
    }

    /// The way as it is told for the level of a save.
    pub(super) fn training(&self, from: f64, opens_after: Vec<String>) -> Training
    {
        let amount = match &self.pace
        {
            Pace::Steady { each: Some(each), .. } =>
            {
                let times = whole_seconds(self.times(from, self.up_to));
                // "3 runs of 175 m": the first word is what is counted.
                let (counted, rest) = each.split_at(each.find(' ').unwrap_or(each.len()));
                Some(format!("{times} {counted}{}{rest}", if times == 1 { "" } else { "s" }))
            }
            _ => None,
        };
        let up_to = self.leads_to(from);
        return Training {
            what: self.what.clone(),
            place: self.place.clone(),
            note: self.note.clone(),
            amount,
            up_to,
            seconds: self.seconds_from(from, up_to).map(whole_seconds),
            opens_after,
        };
    }
}

/// A time or a number of times, which are never below nothing or beyond a year.
fn whole_seconds(seconds: f64) -> u64
{
    return format!("{:.0}", seconds.clamp(0.0, 31_536_000.0)).parse().unwrap_or(0);
}
