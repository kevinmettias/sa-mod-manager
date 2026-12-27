//! `map --route`: a way through the missing markers, over the roads or by air.

use super::{MapArguments, in_area};
use crate::capabilities::world_map::roads::{Aim, Leg};
use crate::capabilities::world_map::route::{Travel, length_and_time, stops_through};
use crate::capabilities::world_map::{Danger, MapMarker, WorldMapModel};
use crate::prelude::AppError;
use super::super::{print_json_report, usage_error};

/// How the way is travelled, as `--by` names it.
pub(super) fn travel_from(text: &str) -> Result<Travel, AppError>
{
    return Travel::from_id(text).ok_or_else(|| {
        return usage_error("--by needs fastest or shortest, which follow the roads, or air, which goes straight");
    });
}

/// Whether the police hunts the player where a marker is, or worse.
fn is_in_closed_area(model: &WorldMapModel, marker: &MapMarker) -> bool
{
    let area = marker.world.and_then(|world| return model.closed_at(world));
    return area.is_some_and(|area| return area.danger >= Danger::Police);
}

/// The way through the missing markers among `shown`, stop by stop.
pub(super) fn print_route(
    model: &WorldMapModel,
    save: &str,
    shown: &[&MapMarker],
    arguments: &MapArguments,
) -> Result<(), AppError>
{
    let saved_at = model.players.first().map(|player| return player.world);
    let start = arguments.from.or(saved_at).ok_or_else(|| {
        return usage_error("this save does not say where the player is; name the start with --from X,Y");
    })?;
    let travel = match arguments.travel
    {
        Some(Travel::Road(_)) if !model.has_roads() =>
        {
            return Err(usage_error("this map has no roads; only `--by air` is possible"));
        }
        None if !model.has_roads() => Travel::Air,
        asked => asked.unwrap_or_default(),
    };
    let can_be_done = |marker: &&&MapMarker| return marker.is_open() && !marker.is_shut();
    let (closed, open): (Vec<&MapMarker>, Vec<&MapMarker>) = shown
        .iter()
        .filter(can_be_done)
        .partition(|marker| return !arguments.through_closed && is_in_closed_area(model, marker));
    let ways = model.ways(travel);
    let stops = stops_through(&ways, start, open.iter().copied());
    let mut here = start;
    let legs: Vec<Leg> = stops
        .iter()
        .map(|stop| {
            let leg = ways.leg(here, stop.world);
            here = stop.world;
            return leg;
        })
        .collect();
    let (length, seconds) = length_and_time(&legs);
    if arguments.json
    {
        let rows: Vec<serde_json::Value> = stops
            .iter()
            .zip(&legs)
            .map(|(stop, leg)| {
                return serde_json::json!({
                    "world": stop.world,
                    "distance": leg.length,
                    "seconds": leg.seconds,
                    "markers": stop.markers,
                });
            })
            .collect();
        return print_json_report(&serde_json::json!({
            "package": model.package,
            "save": save,
            "start": start,
            "by": travel.id(),
            "length": length,
            "seconds": seconds,
            "in_closed_areas": closed.len(),
            "stops": rows,
        }));
    }
    println!("save: {save}");
    let without = open.iter().filter(|marker| return marker.world.is_none()).count();
    if without > 0
    {
        println!("{without} more can be done now and have no place on the map");
    }
    if !closed.is_empty()
    {
        println!("{} more lie where the police hunts you now; --through-closed takes them in", closed.len());
    }
    if stops.is_empty()
    {
        println!("nothing with a position is missing and can be done now");
        return Ok(());
    }
    let how = match travel
    {
        Travel::Road(Aim::Fastest) => "over the roads, the fastest way",
        Travel::Road(Aim::Shortest) => "over the roads, the shortest way",
        Travel::Air => "from one to the next in straight lines",
    };
    println!("{} stop(s), {length:.0} {how}{}", stops.len(), time_in_words(seconds));
    for (index, (stop, leg)) in stops.iter().zip(&legs).enumerate()
    {
        let [x, y] = stop.world;
        let names: Vec<String> = stop
            .markers
            .iter()
            .map(|marker| return format!("{} ({}:{})", marker.item_name, marker.category, marker.item_id))
            .collect();
        let area = stop.markers.first().and_then(|marker| return marker.area.as_deref());
        println!(
            "{:>4}. {:>6.0}  [{x:.1}, {y:.1}]{}  {}",
            index.saturating_add(1),
            leg.length,
            in_area(area),
            names.join(", ")
        );
    }
    return Ok(());
}

/// `, about 12 minutes of travel`; nothing when no speed is known.
fn time_in_words(seconds: Option<f64>) -> String
{
    return seconds.map_or_else(String::new, |seconds| return format!(", about {:.0} minute(s) of travel", (seconds / 60.0).ceil()));
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn a_way_is_named_by_how_it_is_travelled()
    {
        for name in ["fastest", "shortest", "air"]
        {
            assert_eq!(travel_from(name).expect("a known way").id(), name);
        }
        assert!(travel_from("boat").is_err());
        assert_eq!(time_in_words(Some(61.0)), ", about 2 minute(s) of travel");
        assert_eq!(time_in_words(None), "");
    }
}
