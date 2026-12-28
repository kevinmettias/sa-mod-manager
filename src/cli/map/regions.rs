//! The parts of the map on the command line: `--region`, which keeps to one of them, and
//! `--regions`, how much of each category is done in each city and county.

use crate::capabilities::package_store::misspelled_name;
use crate::capabilities::world_map::{MapMarker, WorldMapModel};
use crate::capabilities::world_map::regions::Tally;
use crate::prelude::AppError;
use super::super::{print_json_report, usage_error};

/// A part of the map that has a name.
#[derive(Debug, PartialEq)]
pub(super) enum MapPart
{
    /// A city or a county.
    Region(String),
    /// One district of it.
    District(String),
}

impl MapPart
{
    pub(super) fn holds(&self, marker: &MapMarker) -> bool
    {
        return match self
        {
            Self::Region(name) => marker.is_in_region(name),
            Self::District(name) => marker.area.as_deref() == Some(name.as_str()),
        };
    }
}

/// The part of the map of this name, in capitals or not. A city comes before a
/// district that is called the same.
pub(super) fn part_named(model: &WorldMapModel, name: &str) -> Result<MapPart, AppError>
{
    let wanted = name.trim().to_lowercase();
    let tallies = model.regions();
    let regions = tallies.regions();
    if let Some(region) = regions.iter().find(|region| return region.to_lowercase() == wanted)
    {
        return Ok(MapPart::Region((*region).to_string()));
    }
    let drawn = model.districts();
    let of_markers = model.markers.iter().filter_map(|marker| return marker.area.as_deref());
    let districts: Vec<&str> = drawn.iter().map(|district| return district.name.as_str()).chain(of_markers).collect();
    if let Some(district) = districts.iter().find(|district| return district.to_lowercase() == wanted)
    {
        return Ok(MapPart::District((*district).to_string()));
    }
    let known = regions.iter().chain(&districts).copied();
    return Err(usage_error(&match (misspelled_name(name.trim(), known), regions.as_slice())
    {
        (Some(meant), _) => format!("this map has no region or district `{name}`; did you mean `{meant}`?"),
        (None, []) => "this map has no regions".to_string(),
        (None, regions) => format!("this map has no region or district `{name}`; it has {}, and the districts in them", regions.join(", ")),
    }));
}

pub(super) fn print_regions(model: &WorldMapModel, save: &str, is_json: bool) -> Result<(), AppError>
{
    let tallies = model.regions();
    // In the order of the checklist, and only what lies in the region.
    let categories_in = |region: &str| {
        let ids = model.progress.categories.iter().map(|category| return (category.id.as_str(), category.name.as_str()));
        let tallied = ids.map(|(id, name)| return (id, name, tallies.cell(region, id)));
        return tallied.filter(|(_, _, tally)| return tally.total > 0).collect::<Vec<(&str, &str, Tally)>>();
    };
    if is_json
    {
        let regions = tallies.regions().into_iter().map(|region| {
            let categories = categories_in(region).into_iter().map(|(id, _, tally)| {
                return serde_json::json!({ "category": id, "done": tally.done, "unsure": tally.unsure, "total": tally.total });
            });
            let all = tallies.region(region);
            return serde_json::json!({
                "region": region,
                "done": all.done,
                "unsure": all.unsure,
                "total": all.total,
                "categories": categories.collect::<Vec<_>>(),
            });
        });
        return print_json_report(&serde_json::json!({
            "package": model.package,
            "save": save,
            "regions": regions.collect::<Vec<_>>(),
        }));
    }
    println!("save: {save}");
    for region in tallies.regions()
    {
        println!("{region}: {}", in_words(tallies.region(region)));
        for (_, name, tally) in categories_in(region)
        {
            println!("  {name}: {}", in_words(tally));
        }
    }
    return Ok(());
}

fn in_words(tally: Tally) -> String
{
    return match (tally.left(), tally.unsure)
    {
        (0, _) => format!("all {} done", tally.total),
        (left, 0) => format!("{}, {left} left", tally.in_words()),
        _ => tally.in_words(),
    };
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn a_part_of_the_map_is_a_city_or_one_of_its_districts()
    {
        let mut model = super::super::tests::sample_map_model();
        let mut pier = model.markers.first().expect("a marker").clone();
        pier.area = Some("The Pier".to_string());
        model.markers.push(pier);
        let held = |name: &str| {
            let part = part_named(&model, name)?;
            return Ok::<_, AppError>(model.markers.iter().filter(|marker| return part.holds(marker)).count());
        };
        assert_eq!(held(" harbour ").expect("the city"), 2, "and not only the district of the same name");
        assert_eq!(held("the pier").expect("a district"), 1);
        let refused = |name: &str| return held(name).expect_err("no such part").to_string();
        assert!(refused("The Peer").contains("did you mean `The Pier`?"), "{}", refused("The Peer"));
        assert!(refused("Nowhere at all").contains("it has Harbour, and the districts"), "{}", refused("Nowhere at all"));
    }

    #[test]
    fn a_region_says_what_is_left_or_that_it_is_done()
    {
        assert_eq!(in_words(Tally { done: 4, missing: 6, unsure: 0, total: 10 }), "4 of 10 done, 6 left");
        assert_eq!(in_words(Tally { done: 3, missing: 0, unsure: 0, total: 3 }), "all 3 done");
        assert_eq!(in_words(Tally { done: 0, missing: 0, unsure: 5, total: 5 }), "nobody can tell which of these 5 are done");
    }
}
