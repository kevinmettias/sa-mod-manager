//! What follows on a mission of the story, on its card: the missions that open with it,
//! what else does, who gives missions from then on, and what it takes away.

use std::cmp::Reverse;
use std::collections::HashSet;
use eframe::egui;
use super::MapAction;
use super::super::fact_table::{explained_row, explained_value, warning_ink};
use super::super::hint::Explained;
use super::super::hints::marker_card as hints;
use super::super::super::theme::colors;
use super::super::super::window::ShownMap;
use crate::capabilities::progress::{Milestone, StoryItem};
use crate::capabilities::world_map::MapMarker;

/// More missions than this are only counted.
const MISSIONS_NAMED: usize = 4;
/// The same for the kinds of other things.
const KINDS_NAMED: usize = 5;

/// The lines about what follows on this item. A click on a mission goes to it.
pub(super) fn following(ui: &mut egui::Ui, map: &ShownMap, marker: &MapMarker) -> Option<MapAction>
{
    let milestone = map.model.progress.story.as_ref()?.milestone(&marker.category, &marker.item_id)?;
    let mut action = None;
    if !milestone.leads_to.is_empty()
    {
        explained_row(ui, &hints::THEN_COMES, |ui| {
            if let [only] = milestone.leads_to.as_slice()
            {
                action = mission_link(ui, map, only);
                return;
            }
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                for next in milestone.leads_to.iter().take(MISSIONS_NAMED)
                {
                    action = mission_link(ui, map, next).or(action.take());
                }
                if let Some(more) = milestone.leads_to.len().checked_sub(MISSIONS_NAMED).filter(|more| return *more > 0)
                {
                    ui.label(format!("and {more} more")).explained(&hints::THEN_COMES);
                }
            });
        });
    }
    let reward = marker.standing.as_ref().and_then(|standing| return standing.facts.reward.as_deref());
    if let Some(words) = also_opens(milestone, reward.unwrap_or_default())
    {
        explained_value(ui, &hints::ALSO_OPENS, &words, colors(ui).text);
    }
    if let Some(words) = kinds_in_words(&each_name_once(milestone.ends.iter()))
    {
        explained_value(ui, &hints::TAKES_AWAY, &words, warning_ink(ui));
    }
    return action;
}

/// The name of a mission, to go to where it starts when the map has it.
fn mission_link(ui: &mut egui::Ui, map: &ShownMap, mission: &StoryItem) -> Option<MapAction>
{
    let is_it = |marker: &MapMarker| return marker.category == mission.category_id && marker.item_id == mission.id;
    let Some(place) = map.model.markers.iter().position(is_it) else
    {
        ui.label(&mission.name).explained(&hints::THEN_COMES);
        return None;
    };
    return ui.link(&mission.name).explained(&hints::THEN_COMES_LINK).clicked().then_some(MapAction::GoTo(place));
}

/// "Missions of Zero, Snapshots (50), Michelle"; nothing when nothing else opens, or when the
/// card says it already.
fn also_opens(milestone: &Milestone, reward: &str) -> Option<String>
{
    let people = (!milestone.people.is_empty()).then(|| return format!("Missions of {}", milestone.people.join(" and ")));
    let reward = reward.to_lowercase();
    let next = milestone.leads_to.iter().map(|next| return next.name.as_str());
    let told: HashSet<&str> = next.chain([milestone.mission.name.as_str()]).collect();
    // What has a name of its own here stands for its medal and its aims as well.
    let named: HashSet<&str> = milestone.opens.iter().map(|item| return item.name.as_str()).filter(|name| return !name.contains(": ")).collect();
    let is_told = |item: &&StoryItem| {
        let is_about_named = item.name.contains(": ") && is_about(item, &named);
        return is_about(item, &told) || is_about_named || is_in_reward(item, &reward);
    };
    let others = each_name_once(milestone.opens.iter().filter(|item| return !is_told(item)));
    let words: Vec<String> = people.into_iter().chain(kinds_in_words(&others)).collect();
    return (!words.is_empty()).then(|| return words.join(", "));
}

/// Whether the item is one of these once more, on a list of its own: its medal, one of the
/// aims in it, or playing it with somebody else. Such a name has the other in it.
fn is_about(item: &StoryItem, names: &HashSet<&str>) -> bool
{
    return item.name.split(": ").any(|part| return names.contains(part)) || names.contains(item.name.as_str());
}

/// Whether the reward names it, which is written in small letters. What stands before the
/// last colon of a name only says of what kind it is.
fn is_in_reward(item: &StoryItem, reward: &str) -> bool
{
    let own = item.name.rsplit(": ").next().unwrap_or_default().to_lowercase();
    return !own.is_empty() && reward.contains(&own);
}

/// The items without those that are called as one before them: a mission and its medal
/// open together, and one of them is enough to say so.
fn each_name_once<'i>(items: impl Iterator<Item = &'i StoryItem>) -> Vec<&'i StoryItem>
{
    let mut names = HashSet::new();
    return items.filter(|item| return names.insert(item.name.as_str())).collect();
}

/// The items by their categories, the largest first: the name of the only one, or how
/// many there are.
fn kinds_in_words(items: &[&StoryItem]) -> Option<String>
{
    let mut kinds: Vec<(&str, Vec<&StoryItem>)> = Vec::new();
    for item in items.iter().copied()
    {
        match kinds.iter_mut().find(|(category, _)| return *category == item.category_id)
        {
            Some((_, known)) => known.push(item),
            None => kinds.push((&item.category_id, vec![item])),
        }
    }
    kinds.sort_by_key(|(_, items)| return Reverse(items.len()));
    let more = kinds.len().checked_sub(KINDS_NAMED).filter(|more| return *more > 0);
    let named = kinds.iter().take(KINDS_NAMED).filter_map(|(_, items)| {
        return match items.as_slice()
        {
            [only] => Some(only.name.clone()),
            [first, ..] => Some(format!("{} ({})", first.category, items.len())),
            [] => None,
        };
    });
    let more = more.map(|more| return if more == 1 { "and 1 more kind".to_string() } else { format!("and {more} more kinds") });
    let words: Vec<String> = named.chain(more).collect();
    return (!words.is_empty()).then(|| return words.join(", "));
}

#[cfg(test)]
mod tests
{
    use super::{also_opens, kinds_in_words};
    use crate::capabilities::progress::{Milestone, StoryItem};

    /// What `kinds_in_words` makes of these.
    fn told(items: &[StoryItem]) -> Option<String>
    {
        return kinds_in_words(&items.iter().collect::<Vec<_>>());
    }

    fn item(category: &str, id: &str) -> StoryItem
    {
        return StoryItem { category_id: category.to_string(), id: id.to_string(), category: format!("All {category}"), name: id.to_uppercase() };
    }

    #[test]
    fn one_item_has_its_name_and_several_are_counted_by_their_kind()
    {
        assert_eq!(told(&[]), None);
        let items = [item("dates", "bea"), item("photos", "a"), item("photos", "b")];
        assert_eq!(told(&items).as_deref(), Some("All photos (2), BEA"), "the largest kind comes first");
        let many: Vec<StoryItem> = ["a", "b", "c", "d", "e", "f", "g"].iter().map(|kind| return item(kind, "one")).collect();
        assert_eq!(told(&many).as_deref(), Some("ONE, ONE, ONE, ONE, ONE, and 2 more kinds"));
        assert_eq!(told(many.get(1..).unwrap_or_default()).as_deref(), Some("ONE, ONE, ONE, ONE, ONE, and 1 more kind"));
    }

    #[test]
    fn who_gives_missions_from_then_on_is_told_with_what_opens()
    {
        let mut milestone = Milestone { mission: item("missions", "first"), leads_to: Vec::new(), opens: Vec::new(), people: Vec::new(), ends: Vec::new() };
        assert_eq!(also_opens(&milestone, ""), None);
        milestone.people = vec!["Zero".to_string(), "Woozie".to_string()];
        assert_eq!(also_opens(&milestone, "").as_deref(), Some("Missions of Zero and Woozie"));
        milestone.opens = vec![item("dates", "bea")];
        assert_eq!(also_opens(&milestone, "").as_deref(), Some("Missions of Zero and Woozie, BEA"));
    }

    #[test]
    fn neither_the_mission_itself_nor_the_next_one_is_told_to_open()
    {
        let named = |category: &str, name: &str| return StoryItem { name: name.to_string(), ..item(category, "it") };
        let milestone = Milestone {
            mission: named("missions", "Room Service"),
            leads_to: vec![named("missions", "Rest in Peace")],
            opens: vec![
                named("medals", "Room Service"),
                named("together", "Ronin: Room Service"),
                named("aims", "Room Service: 5 headshots"),
                named("medals", "Rest in Peace"),
                named("strangers", "Border Patrol"),
                named("medals", "Border Patrol"),
                named("aims", "Border Patrol: unseen"),
                named("aims", "Rest in Peace: in 8:00"),
                named("shops", "Room Service Supplies"),
            ],
            people: Vec::new(),
            ends: Vec::new(),
        };
        assert_eq!(also_opens(&milestone, "").as_deref(), Some("Border Patrol, Room Service Supplies"));
        let rewarded = Milestone { opens: vec![named("rewards", "Vehicle: Jet bike"), named("rewards", "Gang: gimps")], leads_to: Vec::new(), ..milestone };
        assert_eq!(also_opens(&rewarded, "$16,000. The jet bike").as_deref(), Some("Gang: gimps"), "the reward names the other one");
    }
}
