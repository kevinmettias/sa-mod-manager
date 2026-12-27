//! The way through what is still open on the map: by air in straight lines, or
//! over the roads, the shortest or the fastest.

mod order;

use self::order::{Costs, cheapest_order};
use super::MapMarker;
use super::roads::{Aim, Leg, RoadWays};

/// How the way is travelled.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Travel
{
    /// In an aircraft: straight from one stop to the next.
    Air,
    /// In a land vehicle, over the roads.
    Road(Aim),
}

impl Travel
{
    /// The word for it on the command line and in files.
    pub fn id(self) -> &'static str
    {
        return match self
        {
            Self::Road(Aim::Fastest) => "fastest",
            Self::Road(Aim::Shortest) => "shortest",
            Self::Air => "air",
        };
    }

    pub fn from_id(id: &str) -> Option<Self>
    {
        let all = [Self::Road(Aim::Fastest), Self::Road(Aim::Shortest), Self::Air];
        return all.into_iter().find(|travel| return travel.id() == id);
    }
}

/// Over the roads, where the map has some.
impl Default for Travel
{
    fn default() -> Self
    {
        return Self::Road(Aim::default());
    }
}

/// Finds the way between places for one kind of travel.
pub enum Ways<'a>
{
    Air
    {
        /// How far an aircraft gets in a second, when the package says.
        speed: Option<f64>,
    },
    Road(RoadWays<'a>),
}

impl Ways<'_>
{
    /// The way from one place to another.
    #[must_use]
    pub fn leg(&self, from: [f64; 2], to: [f64; 2]) -> Leg
    {
        return match self
        {
            Self::Air { speed } => Leg::straight(from, to, *speed),
            Self::Road(ways) => ways.leg(from, to),
        };
    }

    fn costs_between(&self, places: &[[f64; 2]]) -> Vec<Vec<f64>>
    {
        return match self
        {
            Self::Air { .. } =>
            {
                let from = |place: &[f64; 2]| return places.iter().map(|to| return distance(*place, *to)).collect();
                places.iter().map(from).collect()
            }
            Self::Road(ways) => ways.costs_between(places),
        };
    }
}

/// A place to go to, with every missing marker there.
#[derive(Clone, Debug)]
pub struct Stop<'m>
{
    pub world: [f64; 2],
    pub markers: Vec<&'m MapMarker>,
}

/// The way from `start` through the places of `markers` where something is
/// missing that can be done at this point of the story. Markers at one place are
/// one stop. It ends at the last one and does not lead back.
pub fn stops_through<'m>(
    ways: &Ways<'_>,
    start: [f64; 2],
    markers: impl Iterator<Item = &'m MapMarker>,
) -> Vec<Stop<'m>>
{
    let mut stops: Vec<Stop<'m>> = Vec::new();
    for marker in markers.filter(|marker| return marker.is_open() && !marker.is_shut())
    {
        let Some(world) = marker.world else
        {
            continue;
        };
        match stops.iter_mut().find(|stop| return stop.world.map(f64::to_bits) == world.map(f64::to_bits))
        {
            Some(stop) => stop.markers.push(marker),
            None => stops.push(Stop { world, markers: vec![marker] }),
        }
    }
    let places: Vec<[f64; 2]> = stops.iter().map(|stop| return stop.world).collect();
    return order_to_visit(ways, start, &places).into_iter().filter_map(|place| return stops.get(place).cloned()).collect();
}

/// These places by their number, in the order in which to visit them from `start`.
#[must_use]
pub fn order_to_visit(ways: &Ways<'_>, start: [f64; 2], places: &[[f64; 2]]) -> Vec<usize>
{
    let all: Vec<[f64; 2]> = std::iter::once(start).chain(places.iter().copied()).collect();
    let order = cheapest_order(&Costs(ways.costs_between(&all)));
    return order.into_iter().filter_map(|place| return place.checked_sub(1)).collect();
}

/// How long a whole way is, and how long it takes when every part of it says.
#[must_use]
pub fn length_and_time<'l>(legs: impl IntoIterator<Item = &'l Leg>) -> (f64, Option<f64>)
{
    return legs.into_iter().fold((0.0, Some(0.0)), |(length, seconds), leg| {
        return (length + leg.length, seconds.zip(leg.seconds).map(|(all, more)| return all + more));
    });
}

/// How far two places are apart.
#[must_use]
pub fn distance([x, y]: [f64; 2], [to_x, to_y]: [f64; 2]) -> f64
{
    return (x - to_x).hypot(y - to_y);
}
