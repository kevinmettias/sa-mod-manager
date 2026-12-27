//! Of a list of things to do the first of each kind: what is named where there is
//! no room for all of them.

use crate::capabilities::progress::ItemStanding;

/// The first thing of one kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct FirstOfKind
{
    /// Its place in the list.
    pub(super) at: usize,
    /// How many others of its kind are in the list.
    pub(super) others: usize,
    /// Neither money nor skill is missing for it.
    pub(super) is_within_reach: bool,
}

/// Whether neither money nor skill is missing for a thing.
pub(super) fn is_within_reach(standing: Option<&ItemStanding>) -> bool
{
    return standing.is_none_or(ItemStanding::is_within_reach);
}

/// The first of each kind, in the order of the list. A thing that needs more money
/// or skill than the save has gives way to one that does not, and a kind without
/// any such thing stands at the end.
pub(super) fn first_of_each_kind<'l>(things: impl Iterator<Item = (&'l str, Option<&'l ItemStanding>)>) -> Vec<FirstOfKind>
{
    let mut firsts: Vec<(&str, FirstOfKind)> = Vec::new();
    for (at, (kind, standing)) in things.enumerate()
    {
        let is_within_reach = is_within_reach(standing);
        let Some((_, first)) = firsts.iter_mut().find(|(known, _)| return *known == kind)
        else
        {
            firsts.push((kind, FirstOfKind { at, others: 0, is_within_reach }));
            continue;
        };
        first.others = first.others.saturating_add(1);
        if !first.is_within_reach && is_within_reach
        {
            (first.at, first.is_within_reach) = (at, true);
        }
    }
    let mut firsts: Vec<FirstOfKind> = firsts.into_iter().map(|(_, first)| return first).collect();
    firsts.sort_by_key(|first| return (!first.is_within_reach, first.at));
    return firsts;
}

#[cfg(test)]
pub(super) mod tests
{
    use super::*;
    use crate::capabilities::progress::{Availability, Facts, LowSkill};

    /// What can be done now, once somebody has trained for it.
    pub(in super::super) fn too_hard() -> ItemStanding
    {
        let training = vec![LowSkill { name: "Driving".to_string(), from: 100, to: 200, seconds: None }];
        let facts = Facts { training, ..Facts::default() };
        return ItemStanding { availability: Availability::Now { ends: None }, facts, name: "8-Track".to_string(), category: "races".to_string() };
    }

    #[test]
    fn each_kind_is_named_once_with_its_first_thing()
    {
        let firsts = first_of_each_kind(["jumps", "races", "jumps", "jumps"].into_iter().map(|kind| return (kind, None)));
        let told: Vec<(usize, usize)> = firsts.iter().map(|first| return (first.at, first.others)).collect();
        assert_eq!(told, [(0, 2), (1, 0)]);
    }

    #[test]
    fn what_needs_more_skill_gives_way_to_what_does_not()
    {
        let hard = too_hard();
        let things = [("races", Some(&hard)), ("schools", Some(&hard)), ("jumps", None), ("races", None)];
        let told: Vec<(usize, usize)> = first_of_each_kind(things.into_iter()).iter().map(|first| return (first.at, first.others)).collect();
        assert_eq!(told, [(2, 0), (3, 1), (1, 0)]);
    }
}
