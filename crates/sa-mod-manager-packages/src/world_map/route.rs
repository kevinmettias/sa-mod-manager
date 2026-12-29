//! The way through what is still open on the map: by air in straight lines, or
//! over the roads, the shortest or the fastest.

mod order;

use self::order::{Costs, cheapest_order, order_kind_by_kind};
use super::MapMarker;
use sa_mod_manager_foundation::at_once::each_of;
use crate::progress::ItemStanding;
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

impl<'m> Stop<'m>
{
    /// The category that is done here; the first, where there are several.
    #[must_use]
    pub fn kind(&self) -> &'m str
    {
        return self.markers.first().map_or("", |marker| return marker.category.as_str());
    }
}

/// What decides which stop comes after which.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StopOrder
{
    /// Only the way: whatever lies next to each other is done together.
    #[default]
    Mixed,
    /// Every stop of a category before the first of the next. The way is longer,
    /// and one kind of thing is done at a time.
    KindByKind,
}

impl StopOrder
{
    pub const ALL: [Self; 2] = [Self::Mixed, Self::KindByKind];

    #[must_use]
    pub fn id(self) -> &'static str
    {
        return match self
        {
            Self::Mixed => "mixed",
            Self::KindByKind => "by-kind",
        };
    }

    #[must_use]
    pub fn from_id(id: &str) -> Option<Self>
    {
        return Self::ALL.into_iter().find(|order| return order.id() == id);
    }
}

/// The markers of a route: of all that is missing and can be done at this point of
/// the story, what it leads to and what it leaves out.
#[derive(Default)]
pub struct RouteChoice<'m>
{
    pub open: Vec<&'m MapMarker>,
    /// They lie where the player is not to go now.
    pub closed: Vec<&'m MapMarker>,
    /// They need more money or skill than the save has. A route leads to them where
    /// there is nothing else to go to.
    pub beyond: Vec<&'m MapMarker>,
    /// The story takes back what is done there now. A route leads to them where there is
    /// nothing else at all.
    pub in_vain: Vec<&'m MapMarker>,
    /// How many have no place on the map.
    pub unplaced: usize,
}

impl<'m> RouteChoice<'m>
{
    pub fn among(markers: impl Iterator<Item = &'m MapMarker>, is_closed: impl Fn(&MapMarker) -> bool) -> Self
    {
        let mut choice = Self::default();
        let mut closed_beyond = Vec::new();
        for marker in markers.filter(|marker| return marker.is_open() && !marker.is_shut())
        {
            if marker.world.is_some() && !is_closed(marker) && marker.standing.as_ref().is_some_and(ItemStanding::is_in_vain)
            {
                choice.in_vain.push(marker);
                continue;
            }
            let is_within_reach = marker.standing.as_ref().is_none_or(ItemStanding::is_within_reach);
            match (marker.world.is_some(), is_closed(marker), is_within_reach)
            {
                (false, _, _) => choice.unplaced = choice.unplaced.saturating_add(1),
                (true, false, true) => choice.open.push(marker),
                (true, false, false) => choice.beyond.push(marker),
                (true, true, true) => choice.closed.push(marker),
                (true, true, false) => closed_beyond.push(marker),
            }
        }
        if choice.open.is_empty()
        {
            choice.open = std::mem::take(&mut choice.beyond);
            choice.closed.append(&mut closed_beyond);
        }
        if choice.open.is_empty()
        {
            choice.open = std::mem::take(&mut choice.in_vain);
        }
        choice.beyond.append(&mut closed_beyond);
        return choice;
    }
}

/// The places of `markers` where something is missing that can be done at this
/// point of the story. Markers at one place are one stop.
pub fn open_stops<'m>(markers: impl Iterator<Item = &'m MapMarker>) -> Vec<Stop<'m>>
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
    return stops;
}

/// What it costs to go between a start and some places, each of a kind. Finding
/// that out takes most of the time, so each order is asked of the same one.
pub struct Itinerary
{
    table: Vec<Vec<f64>>,
    kinds: Vec<usize>,
}

impl Itinerary
{
    /// The kinds are only compared: the same text is the same kind.
    #[must_use]
    pub fn new(ways: &Ways<'_>, start: [f64; 2], places: &[([f64; 2], &str)]) -> Self
    {
        let all: Vec<[f64; 2]> = std::iter::once(start).chain(places.iter().map(|(place, _)| return *place)).collect();
        let mut names: Vec<&str> = Vec::new();
        let mut number_of = |kind| {
            return names.iter().position(|name| return *name == kind).unwrap_or_else(|| {
                names.push(kind);
                return names.len().saturating_sub(1);
            });
        };
        let kinds = std::iter::once(0).chain(places.iter().map(|(_, kind)| return number_of(kind))).collect();
        return Self { table: ways.costs_between(&all), kinds };
    }

    /// The places by their number, in the order in which to visit them. The way
    /// ends at the last one and does not lead back.
    #[must_use]
    pub fn in_order(&self, order: StopOrder) -> Vec<usize>
    {
        let costs = Costs::new(self.table.clone(), self.kinds.clone());
        let way = match order
        {
            StopOrder::Mixed => cheapest_order(&costs),
            StopOrder::KindByKind => order_kind_by_kind(costs),
        };
        return way.into_iter().filter_map(|place| return place.checked_sub(1)).collect();
    }

    /// The same for each of the orders, all looked for at once.
    #[must_use]
    pub fn in_each_order(&self) -> Vec<(StopOrder, Vec<usize>)>
    {
        return each_of(&StopOrder::ALL, |order| return (*order, self.in_order(*order)));
    }
}

/// The way from `start` through the stops that are open among `markers`.
pub fn stops_through<'m>(
    ways: &Ways<'_>,
    start: [f64; 2],
    order: StopOrder,
    markers: impl Iterator<Item = &'m MapMarker>,
) -> Vec<Stop<'m>>
{
    let stops = open_stops(markers);
    let places: Vec<([f64; 2], &str)> = stops.iter().map(|stop| return (stop.world, stop.kind())).collect();
    let way = Itinerary::new(ways, start, &places).in_order(order);
    return way.into_iter().filter_map(|place| return stops.get(place).cloned()).collect();
}

/// What a whole way is like with its stops in one order.
#[derive(Clone, Debug, PartialEq)]
pub struct OrderFigures
{
    pub order: StopOrder,
    pub length: f64,
    pub seconds: Option<f64>,
    /// How often the next stop is of another kind.
    pub changes: usize,
}

impl OrderFigures
{
    /// The figures of these legs, which lead to stops of these kinds.
    pub fn of<'l>(order: StopOrder, legs: impl IntoIterator<Item = &'l Leg>, kinds: &[&str]) -> Self
    {
        let (length, seconds) = length_and_time(legs);
        let changes = kinds.iter().zip(kinds.iter().skip(1)).filter(|(one, other)| return one != other).count();
        return Self { order, length, seconds, changes };
    }

    /// `1 change of activity`.
    #[must_use]
    pub fn changes_in_words(&self) -> String
    {
        return match self.changes
        {
            1 => "1 change of activity".to_string(),
            changes => format!("{changes} changes of activity"),
        };
    }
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
