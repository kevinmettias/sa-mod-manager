//! Of a list of things to do the first of each kind: what is named where there is
//! no room for all of them, and which kind comes before which.

use crate::capabilities::progress::{ItemStanding, StoryStanding};

/// When it is the turn of a thing that can be done now. The game's own 100% comes before
/// what it does not need, and in both what lacks nothing before what needs more money or
/// skill than the save has. Of what is left the story comes first, because it opens the rest.
/// What the package advises to wait with gives way to all that is needed, and what the story
/// takes back again comes last of all.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Turn
{
    /// The story takes back what is done of it now.
    pub(super) is_in_vain: bool,
    /// Known not to count for the game's own 100%.
    pub(super) is_extra: bool,
    /// What speaks against it now ends with something that is still to come.
    pub(super) is_better_later: bool,
    /// Money or skill is missing for it.
    pub(super) is_short: bool,
    /// The story does not go on with it.
    pub(super) is_beside_story: bool,
}

impl Turn
{
    pub(super) fn of(standing: Option<&ItemStanding>, is_needed: Option<bool>) -> Self
    {
        return Self {
            is_in_vain: standing.is_some_and(ItemStanding::is_in_vain),
            is_extra: is_needed == Some(false),
            is_better_later: standing.is_some_and(ItemStanding::is_better_later),
            is_short: !standing.is_none_or(ItemStanding::is_within_reach),
            is_beside_story: true,
        };
    }

    /// The same for this item of a category, which can be the next mission.
    pub(super) fn in_story(self, story: Option<&StoryStanding>, [category, item]: [&str; 2]) -> Self
    {
        return Self { is_beside_story: !story.is_some_and(|story| return story.goes_on_with(category, item)), ..self };
    }
}

/// The first thing of one kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct FirstOfKind
{
    /// Its place in the list.
    pub(super) at: usize,
    /// How many others of its kind are in the list.
    pub(super) others: usize,
    pub(super) turn: Turn,
}

/// The first of each kind, in the order of the list. A thing gives way to another of its
/// kind whose turn comes sooner, and the kinds stand in the order of their turns.
pub(super) fn first_of_each_kind<'l>(things: impl Iterator<Item = (&'l str, Turn)>) -> Vec<FirstOfKind>
{
    let mut firsts: Vec<(&str, FirstOfKind)> = Vec::new();
    for (at, (kind, turn)) in things.enumerate()
    {
        let Some((_, first)) = firsts.iter_mut().find(|(known, _)| return *known == kind)
        else
        {
            firsts.push((kind, FirstOfKind { at, others: 0, turn }));
            continue;
        };
        first.others = first.others.saturating_add(1);
        if turn < first.turn
        {
            (first.at, first.turn) = (at, turn);
        }
    }
    let mut firsts: Vec<FirstOfKind> = firsts.into_iter().map(|(_, first)| return first).collect();
    firsts.sort_by_key(|first| return (first.turn, first.at));
    return firsts;
}

/// The words over what the game's own 100% does not need.
const EXTRA_WORDS: &str = "Extra content, not needed for 100%";

/// The words over what the package advises to wait with. Each of them says why.
const LATER_WORDS: &str = "Better later";

/// The words over what is of no use yet.
const VAIN_WORDS: &str = "The story takes these back again";

/// The words that stand between the kinds, where the distances begin anew. Each is said once.
pub(super) struct TurnWords
{
    short: Option<&'static str>,
    later: Option<&'static str>,
    extra: Option<&'static str>,
    in_vain: Option<&'static str>,
}

impl TurnWords
{
    /// For a list of these things.
    pub(super) fn of<'s>(listed: impl Iterator<Item = (Turn, Option<&'s ItemStanding>)>) -> Self
    {
        let needed = listed.filter(|(turn, _)| return !turn.is_extra && !turn.is_in_vain && !turn.is_better_later);
        let short = what_is_short(needed.filter_map(|(_, standing)| return standing));
        return Self { short, later: Some(LATER_WORDS), extra: Some(EXTRA_WORDS), in_vain: Some(VAIN_WORDS) };
    }

    /// What has to be said before a thing with this turn.
    pub(super) fn before(&mut self, turn: Turn) -> Option<&'static str>
    {
        return match (turn.is_in_vain, turn.is_extra)
        {
            (true, _) => self.in_vain.take(),
            (false, true) => self.extra.take(),
            (false, false) if turn.is_better_later => self.later.take(),
            (false, false) => self.short.take_if(|_| return turn.is_short),
        };
    }
}

/// What has to come before some of these things.
fn what_is_short<'s>(standings: impl Iterator<Item = &'s ItemStanding>) -> Option<&'static str>
{
    let (mut needs_training, mut needs_money) = (false, false);
    for standing in standings.filter(|standing| return !standing.is_within_reach())
    {
        needs_training |= !standing.facts.training.is_empty();
        needs_money |= standing.facts.price.as_ref().is_some_and(|price| return price.missing().is_some());
    }
    return match (needs_training, needs_money)
    {
        (true, true) => Some("After some training or money"),
        (true, false) => Some("After some training"),
        (false, true) => Some("With more money"),
        (false, false) => None,
    };
}

#[cfg(test)]
pub(super) mod tests
{
    use super::*;
    use crate::capabilities::progress::{Ending, Availability, Facts, LowSkill};

    /// What can be done now, once somebody has trained for it.
    pub(in super::super) fn too_hard() -> ItemStanding
    {
        let training = vec![LowSkill { name: "Driving".to_string(), from: 100, to: 200, seconds: None }];
        let facts = Facts { training, ..Facts::default() };
        return ItemStanding { availability: Availability::Now { ends: None }, facts, name: "8-Track".to_string(), category: "races".to_string() };
    }

    /// What can be done now and is taken back by a later mission.
    pub(in super::super) fn taken_back() -> ItemStanding
    {
        let ending = Ending {
            key: "missions/sabre".to_string(),
            name: "The Sabre".to_string(),
            decided_in: None,
            away: 1,
            missions: 1,
            at_any_time: false,
            again_after: vec!["Home".to_string()],
            takes_back: true,
            then: None,
        };
        return ItemStanding { availability: Availability::Now { ends: Some(ending) }, facts: Facts::default(), name: "Ground".to_string(), category: "ground".to_string() };
    }

    #[test]
    fn each_kind_is_named_once_with_its_first_thing()
    {
        let firsts = first_of_each_kind(["jumps", "races", "jumps", "jumps"].into_iter().map(|kind| return (kind, Turn::of(None, None))));
        let told: Vec<(usize, usize)> = firsts.iter().map(|first| return (first.at, first.others)).collect();
        assert_eq!(told, [(0, 2), (1, 0)]);
    }

    #[test]
    fn what_needs_more_skill_gives_way_to_what_does_not()
    {
        let hard = too_hard();
        let things = [("races", Some(&hard)), ("schools", Some(&hard)), ("jumps", None), ("races", None)];
        let things = things.into_iter().map(|(kind, standing)| return (kind, Turn::of(standing, None)));
        let told: Vec<(usize, usize)> = first_of_each_kind(things).iter().map(|first| return (first.at, first.others)).collect();
        assert_eq!(told, [(2, 0), (3, 1), (1, 0)]);
    }

    #[test]
    fn what_the_story_takes_back_comes_last_and_says_so()
    {
        let vain = Turn { is_in_vain: true, ..Turn::of(None, Some(true)) };
        let things = [("ground", vain), ("extra", Turn::of(None, Some(false))), ("jumps", Turn::of(None, Some(true)))];
        let told: Vec<usize> = first_of_each_kind(things.into_iter()).iter().map(|first| return first.at).collect();
        assert_eq!(told, [2, 1, 0]);
        let mut words = TurnWords::of(std::iter::empty());
        assert_eq!((words.before(vain), words.before(vain)), (Some(VAIN_WORDS), None), "it is said once");
    }

    #[test]
    fn what_is_better_later_gives_way_to_the_story_and_to_what_is_needed()
    {
        let hard = too_hard();
        let wait = ItemStanding { facts: Facts { risk_passes: true, ..Facts::default() }, ..too_hard() };
        let later = Turn { is_beside_story: false, ..Turn::of(Some(&wait), Some(true)) };
        let mission = Turn { is_beside_story: false, ..Turn::of(None, Some(true)) };
        let told = |things: [(&str, Turn); 3]| return first_of_each_kind(things.into_iter()).iter().map(|first| return first.at).collect::<Vec<usize>>();
        assert_eq!(told([("missions", later), ("missions", mission), ("jumps", Turn::of(None, Some(true)))]), [1, 2], "the mission that is farther stands for the missions");
        assert_eq!(told([("missions", later), ("races", Turn::of(Some(&hard), Some(true))), ("extra", Turn::of(None, Some(false)))]), [1, 0, 2]);
        let mut words = TurnWords::of([(later, Some(&wait))].into_iter());
        assert_eq!((words.before(later), words.before(later)), (Some(LATER_WORDS), None), "it is said once");
    }

    #[test]
    fn the_mission_that_opens_the_rest_comes_before_what_is_nearer()
    {
        let mission = Turn { is_beside_story: false, ..Turn::of(None, Some(true)) };
        let hard = too_hard();
        let things = [("jumps", Turn::of(None, Some(true))), ("missions", mission), ("extra", Turn::of(None, Some(false)))];
        let told: Vec<usize> = first_of_each_kind(things.into_iter()).iter().map(|first| return first.at).collect();
        assert_eq!(told, [1, 0, 2]);
        let short = Turn { is_beside_story: false, ..Turn::of(Some(&hard), Some(true)) };
        let told: Vec<usize> = first_of_each_kind([("missions", short), ("jumps", Turn::of(None, None))].into_iter()).iter().map(|first| return first.at).collect();
        assert_eq!(told, [1, 0], "what cannot be done yet waits, whatever it is");
    }

    #[test]
    fn what_counts_for_the_whole_game_comes_before_what_does_not()
    {
        let hard = too_hard();
        let things = [("medals", None, Some(false)), ("jumps", None, Some(false)), ("races", Some(&hard), Some(true)), ("jumps", None, Some(true))];
        let things = things.into_iter().map(|(kind, standing, is_needed)| return (kind, Turn::of(standing, is_needed)));
        let told: Vec<usize> = first_of_each_kind(things).iter().map(|first| return first.at).collect();
        assert_eq!(told, [3, 2, 0], "the needed jump stands for the jumps, though the other is nearer");
    }

    #[test]
    fn each_part_of_the_list_says_once_what_it_is()
    {
        let hard = too_hard();
        let listed = [(Some(&hard), Some(true)), (Some(&hard), Some(true)), (None, Some(false)), (Some(&hard), Some(false))];
        let listed = listed.map(|(standing, is_needed)| return (Turn::of(standing, is_needed), standing));
        let mut words = TurnWords::of(listed.into_iter());
        assert_eq!(words.before(Turn::of(None, Some(true))), None, "what can simply be done says nothing");
        assert_eq!(listed.map(|(turn, _)| return words.before(turn)), [Some("After some training"), None, Some(EXTRA_WORDS), None]);
    }

    #[test]
    fn what_has_to_be_trained_for_stands_under_words_that_say_so()
    {
        let hard = too_hard();
        let easy = ItemStanding { facts: Facts::default(), ..too_hard() };
        assert_eq!(what_is_short([&easy, &hard].into_iter()), Some("After some training"));
        assert_eq!(what_is_short([&easy].into_iter()), None, "nothing is missing, so nothing is said");
    }
}
