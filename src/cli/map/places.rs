//! `--places`: the places of the map that are no items of the checklist, such as shops,
//! pool tables, doors and weapons that lie there again and again.

use crate::capabilities::world_map::WorldMapModel;
use crate::capabilities::world_map::useful_places::{UsefulPlace, UsefulPlaces};
use crate::prelude::AppError;
use super::super::print_json_report;
use super::regions::{MapPart, part_named};

/// What the user wants to see of them.
pub(super) struct PlacesAsked<'a>
{
    /// Only those of whose kind, name or note this is a part.
    pub(super) search: Option<&'a str>,
    /// Only those in this city, county or district.
    pub(super) region: Option<&'a str>,
}

pub(super) fn print_places(model: &WorldMapModel, asked: &PlacesAsked<'_>, is_json: bool) -> Result<(), AppError>
{
    let part = asked.region.map(|region| return part_named(model, region)).transpose()?;
    let found: Vec<(&UsefulPlaces, Vec<&UsefulPlace>)> = model
        .landmarks
        .useful_places
        .iter()
        .filter(|kind| return kind.spec.listed_under.is_some())
        .map(|kind| return (kind, fitting(model, kind, asked.search, part.as_ref())))
        .filter(|(_, places)| return !places.is_empty())
        .collect();
    if is_json
    {
        let kinds = found.iter().map(|(kind, places)| {
            return serde_json::json!({
                "name": kind.spec.name,
                "listed_under": kind.spec.listed_under,
                "note": kind.spec.note,
                "places": places.iter().map(|place| return as_json(model, place)).collect::<Vec<_>>(),
            });
        });
        let kinds: Vec<serde_json::Value> = kinds.collect();
        return print_json_report(&serde_json::json!({ "package": model.package, "kinds": kinds }));
    }
    if found.is_empty()
    {
        println!("No place fits.");
    }
    let mut heading = None;
    for (kind, places) in &found
    {
        if heading != kind.spec.listed_under.as_ref()
        {
            heading = kind.spec.listed_under.as_ref();
            println!("{}", heading.map_or("", String::as_str));
        }
        println!("  {}: {}", kind.spec.name, places.len());
        places.iter().for_each(|place| println!("    {}", in_words(model, place)));
    }
    return Ok(());
}

fn fitting<'m>(model: &WorldMapModel, kind: &'m UsefulPlaces, search: Option<&str>, part: Option<&MapPart>) -> Vec<&'m UsefulPlace>
{
    let words = search.map(|words| return words.trim().to_lowercase()).unwrap_or_default();
    let has_words = |text: Option<&String>| return text.is_some_and(|text| return text.to_lowercase().contains(&words));
    let is_meant = has_words(Some(&kind.spec.name));
    let is_there = |place: &UsefulPlace| {
        return match part
        {
            None => true,
            Some(MapPart::Region(region)) => model.region_at(place.world) == Some(region.as_str()),
            Some(MapPart::District(district)) => model.district_at(place.world) == Some(district.as_str()),
        };
    };
    let fits = |place: &&UsefulPlace| return is_there(place) && (is_meant || has_words(place.name.as_ref()) || has_words(place.note.as_ref()));
    return kind.places.iter().filter(fits).collect();
}

fn as_json(model: &WorldMapModel, place: &UsefulPlace) -> serde_json::Value
{
    return serde_json::json!({
        "world": place.world,
        "end": place.end,
        "name": place.name,
        "note": place.note,
        "district": model.district_at(place.world),
        "region": model.region_at(place.world),
    });
}

/// `24-7, Idlewood, Los Santos: Open 8:00 to 22:00`.
fn in_words(model: &WorldMapModel, place: &UsefulPlace) -> String
{
    let [x, y] = place.world;
    let mut parts: Vec<String> = place.name.iter().cloned().collect();
    parts.extend([model.district_at(place.world), model.region_at(place.world)].into_iter().flatten().map(str::to_string));
    parts.dedup();
    if parts.is_empty()
    {
        parts.push(format!("{x:.0}, {y:.0}"));
    }
    let note = place.note.as_ref().map(|note| return format!(": {note}")).unwrap_or_default();
    return format!("{}{note}", parts.join(", "));
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::capabilities::world_map::useful_places::UsefulPlacesSpec;

    #[test]
    fn a_search_keeps_the_kind_or_the_single_place_that_it_names()
    {
        let model = super::super::tests::sample_map_model();
        let place = |x: f64, name: &str, note: Option<&str>| {
            return UsefulPlace { name: Some(name.to_string()), note: note.map(str::to_string), ..UsefulPlace::at([x, 0.0], None) };
        };
        let spec = UsefulPlacesSpec {
            name: "Doors".to_string(),
            items: Vec::new(),
            codec: None,
            own: Vec::new(),
            named: Vec::new(),
            listed_under: Some("Ways in".to_string()),
            symbol: None,
            is_hidden_at_first: false,
            only_with: None,
            note: None,
        };
        let kind = UsefulPlaces { spec, places: vec![place(1.0, "Bar", None), place(2.0, "Shop", Some("Open at night"))] };
        let count = |search: Option<&str>| return fitting(&model, &kind, search, None).len();
        assert_eq!([count(None), count(Some("DOOR")), count(Some("bar")), count(Some("night")), count(Some("roof"))], [2, 2, 1, 1, 0]);
        assert_eq!(in_words(&model, &place(2.0, "Shop", Some("Open at night"))).split(": ").last(), Some("Open at night"));
    }
}
