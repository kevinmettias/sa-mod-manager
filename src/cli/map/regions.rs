//! `map --regions`: how much of each category is done in each city and county.

use crate::capabilities::world_map::WorldMapModel;
use crate::capabilities::world_map::regions::Tally;
use crate::prelude::AppError;
use super::super::{print_json_report, usage_error};

/// The region of this name, in capitals or not.
pub(super) fn region_named(model: &WorldMapModel, name: &str) -> Result<String, AppError>
{
    let tallies = model.regions();
    let regions = tallies.regions();
    let found = regions.iter().find(|region| return region.to_lowercase() == name.trim().to_lowercase());
    return found.map(|region| return (*region).to_string()).ok_or_else(|| {
        return match regions.as_slice()
        {
            [] => usage_error("this map has no regions"),
            regions => usage_error(&format!("this map has no region `{name}`; it has {}", regions.join(", "))),
        };
    });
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
    fn a_region_says_what_is_left_or_that_it_is_done()
    {
        assert_eq!(in_words(Tally { done: 4, missing: 6, unsure: 0, total: 10 }), "4 of 10 done, 6 left");
        assert_eq!(in_words(Tally { done: 3, missing: 0, unsure: 0, total: 3 }), "all 3 done");
        assert_eq!(in_words(Tally { done: 0, missing: 0, unsure: 5, total: 5 }), "nobody can tell which of these 5 are done");
    }
}
