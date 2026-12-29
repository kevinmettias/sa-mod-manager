//! The cards of the checklist put together. Categories stand by whether the
//! game's own 100% needs them, and districts or people by what is left there. In
//! both, what has to wait for the story stands behind what can be gone on with,
//! and what is complete stands last.

use super::super::super::window::{CardOrder, ChecklistFilter, ChecklistGrouping};
use super::listing::{ItemGroup, ListedItem};
use super::sections::{When, when_of};
use super::super::hint::Hint;
use super::super::hints;
use crate::capabilities::progress::Availability;

/// So many rows of cards are taken in at a glance, and need no headings.
const ROWS_WITHOUT_HEADINGS: usize = 3;

/// The same for categories, whose cards do not tell at a glance what they are for.
const ROWS_OF_CATEGORIES_WITHOUT_HEADINGS: usize = 1;

/// Fewer categories that wait stay among the others: a heading for each would take
/// more room than it saves.
const LEAST_THAT_WAIT: usize = 3;

/// By what the cards are put together.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Together
{
    /// The order itself says something, as that of the story does.
    AsTheyAre,
    /// By what can be done there.
    ByStanding,
    /// By whether the game's own 100% needs them, where the package says that, and
    /// by whether they wait, unless the list is of what is done.
    ByNeed { is_told: bool, parts_waiting: bool },
}

/// Nothing of it can be done now, and something will open. What was missed never does.
pub(super) fn waits(group: &ItemGroup) -> bool
{
    return group.open.now == 0 && group.items.iter().any(|item| return when_of(item.state, item.standing.as_ref()) == When::Later);
}

impl Together
{
    pub(super) fn of(grouping: ChecklistGrouping, filter: ChecklistFilter, tells_needed: bool) -> Self
    {
        return match grouping
        {
            ChecklistGrouping::Category => Self::ByNeed { is_told: tells_needed, parts_waiting: filter != ChecklistFilter::Done },
            ChecklistGrouping::Area | ChecklistGrouping::Region | ChecklistGrouping::Person => Self::ByStanding,
            ChecklistGrouping::Nearest | ChecklistGrouping::Story => Self::AsTheyAre,
        };
    }

    /// Under which heading a group belongs.
    fn head_of(self, group: &ItemGroup) -> CardHead
    {
        return match self
        {
            Self::AsTheyAre => CardHead::Standing(When::Unsaid),
            Self::ByStanding => CardHead::Standing(match group.when()
            {
                When::Missed => When::Unsaid,
                when => when,
            }),
            Self::ByNeed { .. } if group.is_complete() => CardHead::Standing(When::Done),
            Self::ByNeed { .. } if group.is_goal => CardHead::Goals,
            Self::ByNeed { is_told, parts_waiting } => match (parts_waiting && waits(group), is_told, group.is_extra)
            {
                (true, false, _) => CardHead::Standing(When::Later),
                (false, false, _) if parts_waiting && group.open.now > 0 => CardHead::Standing(When::Now),
                (false, false, _) => CardHead::Standing(When::Unsaid),
                (true, true, false) => CardHead::NeededLater,
                (false, true, false) => CardHead::Needed,
                (true, true, true) => CardHead::ExtraLater,
                (false, true, true) => CardHead::Extra,
            },
        };
    }
}

/// What stands over cards that belong together. What comes first here stands
/// first on the page.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum CardHead
{
    /// What the player goes for, until it is complete.
    Goals,
    Needed,
    /// The same, and nothing of it can be done yet.
    NeededLater,
    Extra,
    ExtraLater,
    Standing(When),
}

impl CardHead
{
    /// Nothing under it can be done yet. Those cards are low, to leave the room to
    /// what the player can go on with.
    pub(super) fn is_later(self) -> bool
    {
        return matches!(self, Self::NeededLater | Self::ExtraLater | Self::Standing(When::Later));
    }

    /// The heading over the same cards without a word of when they open.
    fn with_the_others(self) -> Self
    {
        return match self
        {
            Self::NeededLater => Self::Needed,
            Self::ExtraLater => Self::Extra,
            other => other,
        };
    }

    pub(super) fn is_extra(self) -> bool
    {
        return matches!(self, Self::Extra | Self::ExtraLater);
    }

    /// What stands over the cards, and what there is to say about it.
    pub(super) fn hint(self) -> &'static Hint
    {
        return match self
        {
            Self::Goals => &hints::completion::CARDS_GOALS,
            Self::Needed => &hints::completion::CARDS_NEEDED,
            Self::NeededLater => &hints::completion::CARDS_NEEDED_LATER,
            Self::Extra => &hints::completion::CARDS_EXTRA,
            Self::ExtraLater => &hints::completion::CARDS_EXTRA_LATER,
            Self::Standing(When::Now) => &hints::completion::CARDS_NOW,
            Self::Standing(When::Later) => &hints::completion::CARDS_NOTHING_YET,
            Self::Standing(When::Unsaid | When::Missed) => &hints::completion::CARDS_LEFT,
            Self::Standing(When::Done) => &hints::completion::CARDS_COMPLETE,
        };
    }
}

/// Cards that stand together, and what stands over them.
pub(super) struct CardSection<'a>
{
    /// None where the cards are few or all of one kind.
    pub(super) head: Option<CardHead>,
    pub(super) groups: Vec<&'a ItemGroup>,
}

/// The nearest item of a group and how far it is: one that does not wait, or
/// else any that is listed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct NearestItem
{
    /// It has to wait, or was missed.
    is_shut: bool,
    distance: f64,
}

impl NearestItem
{
    pub(super) fn of(group: &ItemGroup) -> Option<Self>
    {
        let nearest = |is_shut: bool| {
            let is_meant = |item: &&ListedItem| {
                return matches!(when_of(item.state, item.standing.as_ref()), When::Later | When::Missed) == is_shut;
            };
            let distances = group.items.iter().filter(is_meant).filter_map(ListedItem::distance);
            return distances.min_by(f64::total_cmp).map(|distance| return Self { is_shut, distance });
        };
        return nearest(false).or_else(|| return nearest(true));
    }

    /// How far it is, where the way to it is of use today.
    pub(super) fn way(&self) -> Option<f64>
    {
        return (!self.is_shut).then_some(self.distance);
    }

    /// First what does not wait, and of that the nearest.
    fn compare(one: Option<&Self>, other: Option<&Self>) -> std::cmp::Ordering
    {
        return match (one, other)
        {
            (Some(one), Some(other)) => one.is_shut.cmp(&other.is_shut).then(one.distance.total_cmp(&other.distance)),
            (one, other) => one.is_none().cmp(&other.is_none()),
        };
    }
}

/// What has to happen before anything of a group can be done.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Opening
{
    /// How many missions away the first of its items is.
    pub(super) away: usize,
    /// `after “Ann: The Bridge”`.
    pub(super) hint: String,
    /// `3 missions away`; nothing where only time has to pass.
    pub(super) distance: Option<String>,
    /// All that the first item waits for: `“Ann: The Bridge”, 3 missions away`.
    pub(super) missions: Option<String>,
}

impl Opening
{
    /// Nothing where something can be done now, and where nobody says what the
    /// items wait for.
    pub(super) fn of(group: &ItemGroup) -> Option<Self>
    {
        if group.open.now > 0
        {
            return None;
        }
        let waiting = |item: &ListedItem| {
            let standing = item.standing.as_ref().filter(|_| return when_of(item.state, item.standing.as_ref()) == When::Later)?;
            let Availability::Later(waiting) = &standing.availability else
            {
                return None;
            };
            let is_told = !waiting.after.is_empty() || waiting.from.is_some();
            let missions = (!waiting.after.is_empty()).then(|| return waiting.in_words());
            let distance = waiting.away_in_words();
            return standing.hint().filter(|_| return is_told).map(|hint| return Self { away: waiting.away, hint, distance, missions });
        };
        return group.items.iter().filter_map(waiting).min_by_key(|opening| return opening.away);
    }

    /// What stands over the cards that wait for the same: `After “Ann: The Bridge”,
    /// 3 missions away`.
    pub(super) fn over_the_cards(&self) -> String
    {
        let words = [Some(self.hint.as_str()), self.distance.as_deref()].into_iter().flatten().collect::<Vec<_>>().join(", ");
        let mut letters = words.chars();
        return letters.next().map(|first| return first.to_uppercase().chain(letters).collect()).unwrap_or_default();
    }

    /// The hint for a narrow card, without the one who gives the mission: `after
    /// “The Bridge”`. Nothing where the name does not say who that is.
    pub(super) fn hint_without_giver(&self) -> Option<String>
    {
        let (before, rest) = self.hint.split_once('“')?;
        let (name, behind) = rest.split_once('”')?;
        let (_, mission) = name.split_once(": ")?;
        return Some(format!("{before}“{mission}”{behind}"));
    }
}

/// Cards that wait, by what they wait for, so that it is said once above many of them
/// and not on each. The few that wait for something else stay together, without it.
/// All keep the order they had, and the first of them decides where they stand.
pub(super) fn by_opening<'a>(waiting: &[&'a ItemGroup]) -> Vec<(Option<Opening>, Vec<&'a ItemGroup>)>
{
    let openings: Vec<Option<Opening>> = waiting.iter().map(|group| return Opening::of(group)).collect();
    let alike = |one: &Opening, other: &Option<Opening>| return other.as_ref().is_some_and(|other| return other.hint == one.hint && other.away == one.away);
    let is_shared = |opening: &Opening| return openings.iter().filter(|other| return alike(opening, other)).count() >= LEAST_THAT_WAIT;
    let mut parts: Vec<(Option<Opening>, Vec<&ItemGroup>)> = Vec::new();
    for (group, opening) in waiting.iter().zip(&openings)
    {
        let head = opening.as_ref().filter(|opening| return is_shared(opening));
        let place = parts.iter_mut().find(|(other, _)| return head.map_or(other.is_none(), |head| return alike(head, other)));
        match place
        {
            Some((_, groups)) => groups.push(group),
            None => parts.push((head.cloned(), vec![group])),
        }
    }
    return parts;
}

/// Put the cards in the order that was asked for. Those that are equal in it
/// keep the one they had.
pub(super) fn put_in_order(groups: &mut Vec<&ItemGroup>, order: CardOrder)
{
    match order
    {
        CardOrder::Game => {}
        // Of those with nothing to do now, the ones that open next come first.
        CardOrder::MostNow => groups.sort_by_cached_key(|group| {
            return (std::cmp::Reverse(group.open.for_good()), Opening::of(group).map_or(usize::MAX, |opening| return opening.away));
        }),
        CardOrder::NearlyDone => groups.sort_by(|one, other| return other.percent.total_cmp(&one.percent)),
        CardOrder::Nearest =>
        {
            let mut placed: Vec<(Option<NearestItem>, &ItemGroup)> = groups.iter().map(|group| return (NearestItem::of(group), *group)).collect();
            placed.sort_by(|(one, _), (other, _)| return NearestItem::compare(one.as_ref(), other.as_ref()));
            *groups = placed.into_iter().map(|(_, group)| return group).collect();
        }
        CardOrder::MostToGain =>
        {
            groups.sort_by(|one, other| return other.worth.total_cmp(&one.worth));
        }
        CardOrder::Name => groups.sort_by_cached_key(|group| return group.name.to_lowercase()),
    }
}

/// The cards in their sections, each in the order it had. Goals stand first also
/// where the cards need no headings. In the order of the game, what waits stands by
/// how soon it opens.
pub(super) fn card_sections<'a>(mut groups: Vec<&'a ItemGroup>, columns: usize, together: Together, order: CardOrder) -> Vec<CardSection<'a>>
{
    let rows = match together
    {
        Together::ByNeed { .. } => ROWS_OF_CATEGORIES_WITHOUT_HEADINGS,
        Together::ByStanding | Together::AsTheyAre => ROWS_WITHOUT_HEADINGS,
    };
    let heads: Vec<CardHead> = groups.iter().map(|group| return together.head_of(group)).collect();
    let is_worth_it = |head: CardHead| return heads.iter().filter(|other| return **other == head).count() >= LEAST_THAT_WAIT;
    let head_of = |group: &ItemGroup| {
        let head = together.head_of(group);
        return if is_worth_it(head) { head } else { head.with_the_others() };
    };
    let mut found: Vec<CardHead> = groups.iter().map(|group| return head_of(group)).collect();
    found.sort_unstable();
    found.dedup();
    if found.len() < 2 || groups.len() <= columns.saturating_mul(rows)
    {
        groups.sort_by_key(|group| return head_of(group) != CardHead::Goals);
        return vec![CardSection { head: None, groups }];
    }
    let section = |head: CardHead| {
        let mut those: Vec<&ItemGroup> = groups.iter().copied().filter(|group| return head_of(group) == head).collect();
        if head.is_later() && order == CardOrder::Game
        {
            those.sort_by_cached_key(|group| return Opening::of(group).map_or(usize::MAX, |opening| return opening.away));
        }
        return CardSection { head: Some(head), groups: those };
    };
    return found.into_iter().map(section).collect();
}

#[cfg(test)]
pub(super) mod tests
{
    use super::*;
    use super::super::listing::OpenNow;
    use super::super::super::super::window::KnownPlace;
    use crate::capabilities::progress::{Facts, ItemStanding, MissedBy, Waiting};
    use crate::capabilities::world_map::MarkerState;

    pub(in super::super) fn group(name: &str, (done, total): (usize, usize), is_extra: bool, now: usize) -> ItemGroup
    {
        let mut open = OpenNow::default();
        open.now = now;
        return ItemGroup {
            key: name.to_lowercase(),
            name: name.to_string(),
            done,
            total,
            percent: if total == 0 { 0.0 } else { done as f64 * 100.0 / total as f64 },
            left: String::new(),
            open,
            is_extra,
            is_goal: false,
            gain: None,
            worth: 0.0,
            category: Some(0),
            region: None,
            kinds: Vec::new(),
            listed_kinds: Vec::new(),
            items: Vec::new(),
            beside: None,
            drawn: usize::MAX,
            note: None,
        };
    }

    #[test]
    fn what_many_cards_wait_for_is_said_once_above_them()
    {
        let waits = |name: &str, mission: &str, away: usize| {
            let waiting = Waiting { after: vec![mission.to_string()], away, missions: away, ..Waiting::default() };
            return ItemGroup { items: vec![item(None, Availability::Later(waiting))], ..group(name, (0, 2), false, 0) };
        };
        let groups = [("A", "The Bridge", 3), ("B", "The Key", 4), ("C", "The Bridge", 3), ("D", "The Bridge", 3), ("E", "The Door", 5)];
        let groups = groups.map(|(name, mission, away)| return waits(name, mission, away));
        let shown: Vec<&ItemGroup> = groups.iter().collect();
        let in_words = |(opening, groups): (Option<Opening>, Vec<&ItemGroup>)| {
            let names = groups.iter().map(|group| return group.name.as_str()).collect::<String>();
            return opening.map_or(names.clone(), |opening| return format!("{}: {names}", opening.over_the_cards()));
        };
        let told: Vec<String> = by_opening(&shown).into_iter().map(in_words).collect();
        assert_eq!(told, ["After \u{201c}The Bridge\u{201d}, 3 missions away: ACD", "BE"], "one or two say it themselves");
        assert!(by_opening(&[]).is_empty());
    }

    fn told(groups: &[ItemGroup], columns: usize, order: CardOrder, is_told: bool) -> Vec<String>
    {
        let mut shown: Vec<&ItemGroup> = groups.iter().collect();
        put_in_order(&mut shown, order);
        let in_words = |section: CardSection<'_>| {
            let cards = section.groups.iter().map(|group| return group.name.as_str()).collect::<Vec<_>>().join(", ");
            return section.head.map_or(cards.clone(), |head| return format!("{}: {cards}", head.hint().name));
        };
        return card_sections(shown, columns, Together::ByNeed { is_told, parts_waiting: true }, order).into_iter().map(in_words).collect();
    }

    pub(in super::super) fn item(distance: Option<f64>, availability: Availability) -> ListedItem
    {
        let standing = Some(ItemStanding { availability, facts: Facts::default(), name: String::new(), category: String::new() });
        return ListedItem {
            category_id: "tags".to_string(),
            category: "Tags".to_string(),
            id: String::new(),
            name: String::new(),
            state: MarkerState::Missing,
            place: Some(KnownPlace { area: None, region: None, beside: None, distance, near: None }),
            is_needed: None,
            worth: None,
            hint: String::new(),
            standing,
            person: None,
            characters: Vec::new(),
        };
    }

    #[test]
    fn only_the_parts_of_the_story_keep_their_own_order()
    {
        let is_ordered = |grouping: ChecklistGrouping| return Together::of(grouping, ChecklistFilter::ToDo, true) != Together::AsTheyAre;
        assert!([ChecklistGrouping::Category, ChecklistGrouping::Area, ChecklistGrouping::Region, ChecklistGrouping::Person].into_iter().all(is_ordered));
        assert!(!is_ordered(ChecklistGrouping::Story));
    }

    #[test]
    fn what_still_adds_the_most_to_the_games_percentage_stands_first()
    {
        let with = |name: &str, worth: f64| return ItemGroup { worth, ..group(name, (1, 4), false, 1) };
        let groups = [with("Silent", 0.0), with("Nearly", 5.0), with("Small", 10.0), with("Large", 20.0)];
        assert_eq!(told(&groups, 9, CardOrder::MostToGain, false), ["Large, Small, Nearly, Silent"]);
    }

    #[test]
    fn goals_stand_first_until_they_are_complete()
    {
        let goal = |name: &str, done: usize, is_extra: bool| return ItemGroup { is_goal: true, ..group(name, (done, 4), is_extra, 1) };
        let groups = [group("Races", (1, 4), false, 1), goal("Jumps", 1, true), goal("Tags", 0, false), goal("Gyms", 4, false)];
        assert_eq!(told(&groups, 9, CardOrder::Game, true), ["Jumps, Tags, Races, Gyms"], "one row needs no headings");
        assert_eq!(told(&groups, 2, CardOrder::Game, true), ["Your goals: Jumps, Tags", "Needed for 100%: Races", "Complete: Gyms"]);
        assert_eq!(told(&groups, 2, CardOrder::Name, false), ["Your goals: Jumps, Tags", "Something to do now: Races", "Complete: Gyms"]);
    }

    #[test]
    fn categories_that_wait_stand_apart_where_they_are_several()
    {
        let waiting = |name: &str, done: usize, is_extra: bool, away: usize| {
            let after = vec!["The Bridge".to_string(); away];
            let mut waits = group(name, (done, 9), is_extra, 0);
            waits.items = vec![item(None, Availability::Later(Waiting { after, away, ..Waiting::default() }))];
            return waits;
        };
        let mut lost = group("Lost", (0, 9), false, 0);
        lost.items = vec![item(None, Availability::Missed { by: MissedBy::Ended("The Bridge".to_string()) })];
        let groups = [lost, waiting("Desert", 0, false, 30), group("Races", (1, 4), false, 1), waiting("Assets", 1, false, 3), waiting("Schools", 0, false, 15), waiting("Girls", 0, true, 2)];
        assert_eq!(
            told(&groups, 2, CardOrder::Game, true),
            ["Needed for 100%: Lost, Races", "Needed for 100%, opens later: Assets, Schools, Desert", "Extra content, not needed for 100%: Girls"],
            "the first to open stands first, and a single one stays where it was"
        );
        assert_eq!(
            told(&groups, 2, CardOrder::Name, true).get(1).map(String::as_str),
            Some("Needed for 100%, opens later: Assets, Desert, Schools"),
            "an order that was asked for holds"
        );
        let done = Together::of(ChecklistGrouping::Category, ChecklistFilter::Done, true);
        assert_eq!(card_sections(groups.iter().collect(), 2, done, CardOrder::Game).len(), 2, "what is done waits for nothing");
    }

    #[test]
    fn a_card_with_nothing_to_do_now_tells_what_opens_it_first()
    {
        let after = |mission: &str, away: usize| {
            let waiting = Waiting { after: vec![mission.to_string()], away, missions: away, from: None, ends: None, only_without: false };
            return item(None, Availability::Later(waiting));
        };
        let missed = || return item(None, Availability::Missed { by: MissedBy::Ended("The Bridge".to_string()) });
        let with = |name: &str, now: usize, items: Vec<ListedItem>| return ItemGroup { items, ..group(name, (0, 4), false, now) };
        let groups = [
            with("Gone", 0, vec![missed()]),
            with("Late", 0, vec![after("The End", 40)]),
            with("Soon", 0, vec![missed(), after("The End", 40), after("The Bridge", 3)]),
            with("Now", 1, vec![item(None, Availability::Now { ends: None }), after("The Bridge", 3)]),
        ];
        let openings = groups.each_ref().map(Opening::of);
        let distances = openings.each_ref().map(|opening| return opening.as_ref().and_then(|opening| return opening.distance.as_deref()));
        assert_eq!(distances, [None, Some("40 missions away"), Some("3 missions away"), None]);
        let hints = openings.map(|opening| return opening.map(|opening| return opening.hint));
        assert_eq!(hints, [None, Some("after “The End”".to_string()), Some("after “The Bridge”".to_string()), None]);
        let soon = groups.get(2).and_then(Opening::of).and_then(|opening| return opening.missions);
        assert!(soon.is_some_and(|missions| return missions.starts_with("“The Bridge”, ")), "how far off it is, for the one that asks");
        assert_eq!(told(&groups, 9, CardOrder::MostNow, true), ["Now, Soon, Late, Gone"]);
    }

    #[test]
    fn a_narrow_card_leaves_out_who_gives_the_mission()
    {
        let short = |hint: &str| {
            return Opening { away: 1, hint: hint.to_string(), distance: None, missions: None }.hint_without_giver();
        };
        assert_eq!(short("after “Ann: The Bridge” and 1 more").as_deref(), Some("after “The Bridge” and 1 more"));
        assert_eq!(short("after “The Bridge”"), None);
        assert_eq!(short("from Monday: noon"), None);
    }

    #[test]
    fn the_nearest_that_can_be_done_now_decides_which_card_stands_first()
    {
        let item = |distance: Option<f64>, is_now: bool| {
            let missed = Availability::Missed { by: MissedBy::Ended("The Bridge".to_string()) };
            return item(distance, if is_now { Availability::Now { ends: None } } else { missed });
        };
        let with = |name: &str, items: Vec<ListedItem>| return ItemGroup { items, ..group(name, (0, 4), false, 0) };
        let groups = [
            with("Unplaced", vec![item(None, true)]),
            with("Shut near by", vec![item(Some(5.0), false)]),
            with("Far", vec![item(Some(900.0), true), item(Some(1.0), false)]),
            with("Near", vec![item(Some(700.0), true), item(Some(40.0), true)]),
        ];
        assert_eq!(told(&groups, 9, CardOrder::Nearest, true), ["Near, Far, Shut near by, Unplaced"]);
        let ways = groups.each_ref().map(|group| return NearestItem::of(group).and_then(|nearest| return nearest.way()));
        assert_eq!(ways, [None, None, Some(900.0), Some(40.0)], "a way that leads to nothing is not told");
    }

    #[test]
    fn categories_stand_by_what_the_game_counts_and_the_complete_ones_last()
    {
        let groups = [
            group("Tags", (4, 4), false, 0),
            group("Jumps", (1, 4), true, 3),
            group("Missions", (2, 4), false, 1),
            group("Oysters", (3, 4), false, 0),
            group("Counted elsewhere", (0, 0), false, 0),
        ];
        let usual = ["Needed for 100%: Missions, Oysters, Counted elsewhere", "Extra content, not needed for 100%: Jumps", "Complete: Tags"];
        assert_eq!(told(&groups, 2, CardOrder::Game, true), usual);
        let nearly = told(&groups, 2, CardOrder::NearlyDone, true);
        assert_eq!(nearly.first().map(String::as_str), Some("Needed for 100%: Oysters, Missions, Counted elsewhere"));
        let now = told(&groups, 2, CardOrder::MostNow, true);
        assert_eq!(now.first().map(String::as_str), Some("Needed for 100%: Missions, Oysters, Counted elsewhere"));
        let names = told(&groups, 9, CardOrder::Name, true);
        assert_eq!(names, ["Counted elsewhere, Jumps, Missions, Oysters, Tags"], "one row needs no headings");
        let untold = told(&groups, 2, CardOrder::Game, false);
        assert_eq!(untold, ["Something to do now: Jumps, Missions", "Something left: Oysters, Counted elsewhere", "Complete: Tags"], "a package that says nothing of 100%");
    }
}
