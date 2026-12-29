//! `map --route`: a way through the missing markers, over the roads or by air.

use super::{MapArguments, in_district};
use crate::capabilities::world_map::measures::{distance_in_words, travel_time_in_words};
use crate::capabilities::world_map::roads::{Aim, Leg};
use crate::capabilities::world_map::route::{Itinerary, OrderFigures, Stop, StopOrder, Travel, RouteChoice, open_stops};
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

/// Which stop comes after which, as `--order` names it.
pub(super) fn order_from(text: &str) -> Result<StopOrder, AppError>
{
    return StopOrder::from_id(text).ok_or_else(|| {
        return usage_error("--order needs mixed, which does what lies next to each other, or by-kind, which does one category at a time");
    });
}

/// Whether the police hunts the player where a marker is, or worse.
fn is_in_closed_area(model: &WorldMapModel, marker: &MapMarker) -> bool
{
    let area = marker.world.and_then(|world| return model.closed_at(world));
    return area.is_some_and(|area| return area.danger >= Danger::Police);
}

/// A start far from everything on the map is a slip of the keys, and would only add the
/// way back to it.
fn require_on_map(from: [f64; 2], reach: Option<[[f64; 2]; 2]>) -> Result<(), AppError>
{
    let Some([least, greatest]) = reach else
    {
        return Ok(());
    };
    let is_on_map = (least[0]..=greatest[0]).contains(&from[0]) && (least[1]..=greatest[1]).contains(&from[1]);
    if is_on_map
    {
        return Ok(());
    }
    return Err(usage_error(&format!(
        "{},{} is not on this map, which goes from {:.0},{:.0} to {:.0},{:.0}",
        from[0], from[1], least[0], least[1], greatest[0], greatest[1]
    )));
}

/// The way through the missing markers among `shown`, stop by stop.
pub(super) fn print_route(
    model: &WorldMapModel,
    save: &str,
    shown: &[&MapMarker],
    arguments: &MapArguments,
) -> Result<(), AppError>
{
    if let Some(from) = arguments.from
    {
        require_on_map(from, model.reach())?;
    }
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
    let is_closed = |marker: &MapMarker| return !arguments.through_closed && is_in_closed_area(model, marker);
    let RouteChoice { open, closed, beyond, in_vain, unplaced } = RouteChoice::among(shown.iter().copied(), is_closed);
    let ways = model.ways(travel);
    let unordered = open_stops(open.iter().copied());
    let places: Vec<([f64; 2], &str)> = unordered.iter().map(|stop| return (stop.world, stop.kind())).collect();
    let itinerary = Itinerary::new(&ways, start, &places);
    let way_in = |order: StopOrder| {
        let way = itinerary.in_order(order);
        let stops: Vec<&Stop<'_>> = way.into_iter().filter_map(|place| return unordered.get(place)).collect();
        let mut here = start;
        let legs: Vec<Leg> =
            stops.iter().map(|stop| return ways.leg(std::mem::replace(&mut here, stop.world), stop.world)).collect();
        let kinds: Vec<&str> = stops.iter().map(|stop| return stop.kind()).collect();
        let figures = OrderFigures::of(order, &legs, &kinds);
        return (stops, legs, figures);
    };
    let order = arguments.order.unwrap_or_default();
    let (stops, legs, figures) = way_in(order);
    let OrderFigures { length, seconds, .. } = figures;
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
            "order": order.id(),
            "changes_of_category": figures.changes,
            "length": length,
            "seconds": seconds,
            "in_closed_areas": closed.len(),
            "beyond_reach": beyond.len(),
            "in_vain": in_vain.len(),
            "stops": rows,
        }));
    }
    println!("save: {save}");
    if unplaced > 0
    {
        let have = if unplaced == 1 { "has" } else { "have" };
        println!("{unplaced} more can be done now and {have} no place on the map");
    }
    if !closed.is_empty()
    {
        let lie = if closed.len() == 1 { "lies" } else { "lie" };
        println!("{} more {lie} where the police hunts you now; --through-closed takes in what does", closed.len());
    }
    if !beyond.is_empty()
    {
        let need = if beyond.len() == 1 { "needs" } else { "need" };
        println!("without {} that {need} more money or skill than this save has", beyond.len());
    }
    if !in_vain.is_empty()
    {
        println!("without {} that the story takes back again", in_vain.len());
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
    // Where nobody says what the numbers of the world count, they stand alone.
    let length_in_words = |length: f64| {
        return distance_in_words(length, model.layout.routes.is_in_metres).unwrap_or_else(|| return format!("{length:.0}"));
    };
    println!("{} stop(s), {} {how}{}", stops.len(), length_in_words(length), time_in_words(seconds));
    // The other order is only worth a word where there is more than one kind.
    if let Some(other) = StopOrder::ALL.into_iter().find(|other| return *other != order)
        && figures.changes > 0
    {
        let (_, _, others) = way_in(other);
        let what = match other
        {
            StopOrder::Mixed => "in any order",
            StopOrder::KindByKind => "one kind at a time",
        };
        println!(
            "this order has {}; {what} (--order {}) it is {}{}, with {}",
            figures.changes_in_words(),
            other.id(),
            length_in_words(others.length),
            time_in_words(others.seconds),
            others.changes_in_words(),
        );
    }
    for (index, (stop, leg)) in stops.iter().zip(&legs).enumerate()
    {
        let [x, y] = stop.world;
        let names: Vec<String> = stop
            .markers
            .iter()
            .map(|marker| return format!("{} ({}:{})", marker.item_name, marker.category, marker.item_id))
            .collect();
        let district = stop.markers.first().map(|marker| return in_district(marker)).unwrap_or_default();
        println!(
            "{:>4}. {:>7}  [{x:.1}, {y:.1}]{}  {}",
            index.saturating_add(1),
            length_in_words(leg.length),
            district,
            names.join(", ")
        );
    }
    return Ok(());
}

/// `, about 12 min of travel`; nothing when no speed is known.
fn time_in_words(seconds: Option<f64>) -> String
{
    return seconds.map_or_else(String::new, |seconds| return format!(", about {} of travel", travel_time_in_words(seconds)));
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn a_way_starts_on_the_map()
    {
        let reach = Some([[-10.4, -20.0], [30.0, 40.0]]);
        assert!(require_on_map([30.0, -20.0], reach).is_ok(), "the edge is on it");
        assert!(require_on_map([99.0, 0.0], None).is_ok(), "nobody knows how far a map without a picture goes");
        for place in [[30.5, 0.0], [0.0, 41.0], [-11.0, 0.0]]
        {
            assert!(require_on_map(place, reach).is_err(), "{place:?}");
        }
        let reason = require_on_map([99999.0, 0.5], reach).expect_err("far away").to_string();
        assert!(reason.contains("99999,0.5 is not on this map, which goes from -10,-20 to 30,40"), "{reason}");
    }

    #[test]
    fn a_way_is_named_by_how_it_is_travelled()
    {
        for name in ["fastest", "shortest", "air"]
        {
            assert_eq!(travel_from(name).expect("a known way").id(), name);
        }
        assert!(travel_from("boat").is_err());
        assert_eq!(order_from("by-kind").expect("a known order"), StopOrder::KindByKind);
        assert!(order_from("random").is_err());
        assert_eq!(time_in_words(Some(61.0)), ", about 1 min of travel");
        assert_eq!(time_in_words(None), "");
    }
}
