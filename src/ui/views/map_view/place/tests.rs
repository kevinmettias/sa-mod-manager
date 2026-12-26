use super::*;
use super::super::super::super::san_andreas_mod_ui::sample_map;

#[test]
fn items_at_one_position_are_one_place()
{
    let mut map = sample_map();
    let markers = &mut map.model.markers;
    let world = markers.first().and_then(|marker| return marker.world).expect("the first marker has a place");
    let second = markers.get_mut(1).expect("a second marker");
    second.world = Some(world);
    let first = map.model.markers.first().expect("a marker");
    let place = Place::of(&map, first);
    assert!(place.is_shared());
    assert_eq!(place.items.iter().map(|(index, _)| return *index).collect::<Vec<_>>(), [0, 1]);
    assert!(place.summary().ends_with("of 2 done"), "{}", place.summary());
}
