//! The roads of a game's world. Games store them as nodes a few steps apart and
//! links between them, for their traffic to drive by. A map wants whole roads,
//! from one crossing to the next.

use std::collections::BTreeMap;

/// How fast a road can be driven.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoadKind
{
    Highway,
    Street,
    Lane,
}

impl RoadKind
{
    #[must_use]
    pub fn id(self) -> &'static str
    {
        return match self
        {
            Self::Highway => "highway",
            Self::Street => "street",
            Self::Lane => "lane",
        };
    }
}

/// A piece of road from one crossing to the next.
#[derive(Clone, Debug, PartialEq)]
pub struct Road
{
    /// The numbers of the crossings at its ends. Roads that meet share one.
    pub ends: [usize; 2],
    pub kind: RoadKind,
    /// It is driven from its first end to its second only.
    pub one_way: bool,
    pub line: Vec<[f64; 2]>,
}

/// The straight way between two nodes that follow each other.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NodeLink
{
    /// The numbers of the nodes.
    pub ends: [usize; 2],
    pub kind: RoadKind,
    /// Whether it may be driven from its first end, and from its second.
    pub open: [bool; 2],
}

impl NodeLink
{
    /// A link with so many lanes that lead away from its first end and back to
    /// it. One without any is open both ways: nothing says that it is not.
    #[must_use]
    pub fn with_lanes(ends: [usize; 2], kind: RoadKind, [away, back]: [u32; 2]) -> Self
    {
        let open = if away == 0 && back == 0 { [true, true] } else { [away > 0, back > 0] };
        return Self { ends, kind, open };
    }

    fn other_end(&self, node: usize) -> usize
    {
        let [first, second] = self.ends;
        return if node == first { second } else { first };
    }

    /// Whether it may be driven away from the node, and towards it.
    fn from_node(&self, node: usize) -> [bool; 2]
    {
        let ([first, _], [away, back]) = (self.ends, self.open);
        return if node == first { [away, back] } else { [back, away] };
    }
}

/// The roads that the links between these places make. Each link is given once;
/// one to a node that has no place is passed over.
#[must_use]
pub fn roads_between(places: &[[f64; 2]], links: Vec<NodeLink>) -> Vec<Road>
{
    return Network::new(places, links).roads();
}

struct Network<'p>
{
    places: &'p [[f64; 2]],
    links: Vec<NodeLink>,
    /// The links of each node.
    at_node: Vec<Vec<usize>>,
}

impl<'p> Network<'p>
{
    fn new(places: &'p [[f64; 2]], mut links: Vec<NodeLink>) -> Self
    {
        links.retain(|link| return link.ends.iter().all(|end| return *end < places.len()));
        let mut at_node = vec![Vec::new(); places.len()];
        for (index, link) in links.iter().enumerate()
        {
            for end in link.ends
            {
                if let Some(links) = at_node.get_mut(end)
                {
                    links.push(index);
                }
            }
        }
        return Self { places, links, at_node };
    }

    fn link(&self, index: usize) -> Option<&NodeLink>
    {
        return self.links.get(index);
    }

    fn links_at(&self, node: usize) -> &[usize]
    {
        return self.at_node.get(node).map_or(&[], Vec::as_slice);
    }

    /// Whether the road goes on through the node as the same road.
    fn goes_on(&self, node: usize) -> bool
    {
        let [one, other] = self.links_at(node) else
        {
            return false;
        };
        let (Some(one), Some(other)) = (self.link(*one), self.link(*other)) else
        {
            return false;
        };
        let ([out, back], [on, against]) = (one.from_node(node), other.from_node(node));
        return one.kind == other.kind && back == on && out == against;
    }

    /// The links joined to roads that run from crossing to crossing.
    fn roads(&self) -> Vec<Road>
    {
        let mut roads = Vec::new();
        let mut is_used = vec![false; self.links.len()];
        let mut crossings = BTreeMap::new();
        let nodes = 0..self.places.len();
        // A ring without any crossing starts at one of its own nodes.
        let starts = nodes.clone().filter(|node| return !self.goes_on(*node)).chain(nodes);
        for start in starts
        {
            for first in self.links_at(start)
            {
                if let Some(road) = self.road_from(start, *first, &mut is_used, &mut crossings)
                {
                    roads.push(road);
                }
            }
        }
        return roads;
    }

    /// The road that leaves a node by one of its links; none when another road
    /// has that link already.
    fn road_from(
        &self,
        start: usize,
        first: usize,
        is_used: &mut [bool],
        crossings: &mut BTreeMap<usize, usize>,
    ) -> Option<Road>
    {
        let first_link = self.link(first)?;
        let mut line = vec![start];
        let (mut here, mut next) = (start, Some(first));
        while let Some(index) = next
        {
            let used = is_used.get_mut(index)?;
            if std::mem::replace(used, true)
            {
                break;
            }
            here = self.link(index)?.other_end(here);
            line.push(here);
            let ahead = self.links_at(here).iter().copied().find(|other| return *other != index);
            next = ahead.filter(|_| return self.goes_on(here));
        }
        if line.len() < 2
        {
            return None;
        }
        let [away, back] = first_link.from_node(start);
        if back && !away
        {
            line.reverse();
        }
        let mut crossing = |node: Option<&usize>| {
            let count = crossings.len();
            return Some(*crossings.entry(*node?).or_insert(count));
        };
        return Some(Road {
            ends: [crossing(line.first())?, crossing(line.last())?],
            kind: first_link.kind,
            one_way: away != back,
            line: line.iter().filter_map(|node| return self.places.get(*node).copied()).collect(),
        });
    }
}

#[cfg(test)]
mod tests;
