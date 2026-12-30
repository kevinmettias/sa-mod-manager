//! What is on the map, as a phone is told it: every kind with its sign, and every place that
//! the lists beside the map do not leave out.

use std::collections::BTreeMap;

use sa_mod_manager_phone_map::content::{Kind, Mark, Places, State};

use super::markers::{look_of, look_of_marker};
use super::super::super::window::{MapPanelState, ShownMap};
use crate::capabilities::world_map::pins::Hiding;
use crate::capabilities::world_map::{MapMarker, MarkerState};

fn state_of(marker: &MapMarker) -> State
{
    return match marker.state
    {
        MarkerState::Done => State::Done,
        _ if marker.can_be_done_now() => State::Open,
        _ => State::Later,
    };
}

/// Everything on this map. `icons` has the number of each of the game's own icons.
pub(crate) fn phone_places(panel: &MapPanelState, map: &ShownMap, title: &str, icons: &BTreeMap<String, usize>) -> Places
{
    let number = |name: Option<&str>| return name.and_then(|name| return icons.get(name)).copied();
    // The marks name their kind by its place in this list, so it has all of them: those of the
    // checklist first, then any kind that only a mark names (a map of made-up marks).
    let mut ids: Vec<String> = map.model.progress.categories.iter().map(|category| return category.id.clone()).collect();
    for marker in &map.model.markers
    {
        if !ids.contains(&marker.category)
        {
            ids.push(marker.category.clone());
        }
    }
    let kinds: Vec<Kind> = ids.iter().map(|id| {
        let of_kind = || return map.model.markers.iter().filter(|marker| return marker.category == *id && !marker.is_left_out);
        let look = look_of(map, id);
        let name = map.model.progress.categories.iter().find(|category| return category.id == *id).map_or_else(|| return id.clone(), |category| return category.name.clone());
        return Kind {
            name,
            color: look.color_in_words(),
            icon: number(look.icon_name()),
            sign: look.sign_in_words(),
            is_shown: panel.shows_category(id),
            done: of_kind().filter(|marker| return marker.state == MarkerState::Done).count(),
            all: of_kind().count(),
        };
    }).collect();
    let unsaved = panel.changes.as_ref().filter(|changes| return changes.is_unsaved);
    let marks = map.model.markers.iter().enumerate().filter_map(|(index, marker)| {
        if marker.is_left_out || panel.pins.hiding(marker) == Some(Hiding::Invisible)
        {
            return None;
        }
        // A mark whose kind the checklist does not list (a map of made-up marks) takes the first kind.
        let kind = ids.iter().position(|id| return *id == marker.category).unwrap_or(0);
        let icon = number(look_of_marker(map, marker).icon_name());
        let facts = marker.standing.as_ref().map(|standing| return &standing.facts);
        return Some(Mark {
            kind,
            icon: icon.filter(|icon| return kinds.get(kind).is_none_or(|kind| return kind.icon != Some(*icon))),
            name: marker.item_name.clone(),
            area: marker.district_in_words().map(std::borrow::Cow::into_owned),
            hint: facts.filter(|_| return marker.state != MarkerState::Done).and_then(|facts| return facts.in_words()),
            at: map.place(marker)?.into(),
            world: marker.world?,
            state: state_of(marker),
            is_unsaved: unsaved.is_some_and(|changes| return changes.all().iter().any(|change| return change.marker == index)),
        });
    });
    return Places { title: title.to_string(), marks: marks.collect(), kinds, is_in_metres: map.model.layout.routes.is_in_metres };
}

#[cfg(test)]
mod tests
{
    use super::*;
    use super::super::super::super::window::sample_map;

    #[test]
    fn a_phone_is_told_what_is_on_the_map_and_nothing_else()
    {
        let map = sample_map();
        let mut panel = MapPanelState::default();
        let told = phone_places(&panel, &map, "A game", &BTreeMap::new());
        let placed = map.model.markers.iter().filter(|marker| return !marker.is_left_out && map.place(marker).is_some()).count();
        assert!(placed > 0);
        let kinds: std::collections::BTreeSet<&str> = map.model.markers.iter().map(|marker| return marker.category.as_str()).collect();
        assert_eq!((told.marks.len(), told.kinds.len(), told.title.as_str()), (placed, kinds.len(), "A game"));
        assert!(told.kinds.iter().all(|kind| return kind.is_shown && kind.color.starts_with('#') && kind.icon.is_none()));
        assert!(told.kinds.iter().all(|kind| return kind.sign.letter.is_empty() != kind.sign.shape.is_empty()), "each has one sign");
        assert!(told.marks.iter().all(|mark| return mark.at.iter().all(|side| return (0.0..=1.0).contains(side))));
        // Neither a folder nor the name of a save goes over the network.
        let text = format!("{told:?}");
        assert!(!text.contains(":\\") && !text.contains(&map.save.path.display().to_string()), "{text}");

        let first = map.model.markers.first().expect("a marker");
        panel.hidden_categories.insert(first.category.clone());
        let kind = |told: &Places| return told.kinds.iter().filter(|kind| return !kind.is_shown).count();
        assert_eq!(kind(&phone_places(&panel, &map, "A game", &BTreeMap::new())), 1);
    }
}
