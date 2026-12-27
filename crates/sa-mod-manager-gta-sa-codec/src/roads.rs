//! The roads of San Andreas, from the path files the game's traffic drives by
//! (`data/Paths/NODES0.DAT` to `NODES63.DAT`). Format and checks:
//! `docs/formats/gta-sa-progress.md`, "Roads".

use crate::positions::{ReadFile, required};
use crate::{CodecError, read_u16, read_u32};
use sa_mod_manager_road_network::{NodeLink, Road, RoadKind, roads_between};
use std::collections::BTreeMap;

/// The map is cut into 8 by 8 squares with a file for each.
const FILES: usize = 64;

const HEADER_BYTES: usize = 20;
const NODE_BYTES: usize = 28;
const LANES_BYTES: usize = 14;
const LINK_BYTES: usize = 4;
/// Lies between the links and the lanes they have, the same in every file.
const FILLER_BYTES: usize = 768;

/// A place is stored in eighths of a metre.
const PLACE_PARTS: f64 = 8.0;

const LINK_COUNT_MASK: u32 = 0x0f;
const FOR_BOATS: u32 = 1 << 7;
/// Traffic does not use the road: tracks, yards, drives and alleys.
const WITHOUT_TRAFFIC: u32 = 1 << 8;
const IS_HIGHWAY: u32 = 1 << 13;

/// The install files the roads come from.
#[must_use]
pub fn road_sources() -> Vec<String>
{
    return (0..FILES).map(|number| return format!("data/Paths/NODES{number}.DAT")).collect();
}

/// Every road a car can drive on.
///
/// # Errors
///
/// When a path file is missing or cut off, or none of them has a road.
pub fn roads(read: ReadFile<'_>) -> Result<Vec<Road>, CodecError>
{
    let mut files = Vec::new();
    for path in road_sources()
    {
        let bytes = required(read, &path)?;
        files.push(PathFile::read(bytes).ok_or_else(|| return CodecError::new(format!("`{path}` is cut off")))?);
    }
    let (places, links) = joined(&files);
    let roads = roads_between(&places, links);
    if roads.is_empty()
    {
        return Err(CodecError::new("the path files of the game have no road"));
    }
    return Ok(roads);
}

/// The file a node is in and its number there.
type NodeKey = (u16, u16);

/// One path file.
struct PathFile
{
    bytes: Vec<u8>,
    /// How many of its nodes are for vehicles. They come first.
    vehicle_nodes: usize,
    lanes_start: usize,
    links_start: usize,
    link_lanes_start: usize,
}

struct Node
{
    key: NodeKey,
    place: [f64; 2],
    first_link: usize,
    flags: u32,
}

/// The lanes of a link: how many lead to one of its two nodes, and away from it.
struct Lanes
{
    node: NodeKey,
    to: u32,
    from: u32,
}

impl PathFile
{
    fn read(bytes: Vec<u8>) -> Option<Self>
    {
        let count = |index: usize| return usize::try_from(read_u32(&bytes, index.checked_mul(4)?)?).ok();
        let (nodes, vehicle_nodes, lanes, links) = (count(0)?, count(1)?, count(3)?, count(4)?);
        let lanes_start = HEADER_BYTES.checked_add(nodes.checked_mul(NODE_BYTES)?)?;
        let links_start = lanes_start.checked_add(lanes.checked_mul(LANES_BYTES)?)?;
        let link_lanes_start = links_start.checked_add(links.checked_mul(LINK_BYTES)?)?.checked_add(FILLER_BYTES)?;
        let end = link_lanes_start.checked_add(links.checked_mul(2)?)?;
        if vehicle_nodes > nodes || (links > 0 && end > bytes.len())
        {
            return None;
        }
        return Some(Self { bytes, vehicle_nodes, lanes_start, links_start, link_lanes_start });
    }

    fn node(&self, index: usize) -> Option<Node>
    {
        let start = HEADER_BYTES.checked_add(index.checked_mul(NODE_BYTES)?)?;
        let short = |offset: usize| return read_u16(&self.bytes, start.checked_add(offset)?);
        return Some(Node {
            key: (short(18)?, short(20)?),
            place: [place_part(short(8)?), place_part(short(10)?)],
            first_link: usize::from(short(16)?),
            flags: read_u32(&self.bytes, start.checked_add(24)?)?,
        });
    }

    /// The node a link leads to, and the lanes it has.
    fn link(&self, index: usize) -> Option<(NodeKey, LanesKey)>
    {
        let start = self.links_start.checked_add(index.checked_mul(LINK_BYTES)?)?;
        let target = (read_u16(&self.bytes, start)?, read_u16(&self.bytes, start.checked_add(2)?)?);
        let lanes = read_u16(&self.bytes, self.link_lanes_start.checked_add(index.checked_mul(2)?)?)?;
        return Some((target, LanesKey { file: usize::from(lanes >> 10), index: usize::from(lanes & 0x03ff) }));
    }

    fn lanes(&self, index: usize) -> Option<Lanes>
    {
        let start = self.lanes_start.checked_add(index.checked_mul(LANES_BYTES)?)?;
        let flags = read_u32(&self.bytes, start.checked_add(10)?)?;
        return Some(Lanes {
            node: (read_u16(&self.bytes, start.checked_add(4)?)?, read_u16(&self.bytes, start.checked_add(6)?)?),
            to: flags >> 8 & 0x07,
            from: flags >> 11 & 0x07,
        });
    }
}

struct LanesKey
{
    file: usize,
    index: usize,
}

fn place_part(stored: u16) -> f64
{
    return f64::from(i16::from_le_bytes(stored.to_le_bytes())) / PLACE_PARTS;
}

/// Every way between two nodes for cars, and the places of those nodes.
fn joined(files: &[PathFile]) -> (Vec<[f64; 2]>, Vec<NodeLink>)
{
    let mut nodes = Vec::new();
    let mut numbers = BTreeMap::new();
    for file in files
    {
        let of_file = (0..file.vehicle_nodes).filter_map(|index| return file.node(index));
        for node in of_file.filter(|node| return node.flags & FOR_BOATS == 0)
        {
            numbers.insert(node.key, nodes.len());
            nodes.push((node, file));
        }
    }
    let mut links = Vec::new();
    for (number, (node, file)) in nodes.iter().enumerate()
    {
        let count = usize::try_from(node.flags & LINK_COUNT_MASK).unwrap_or(0);
        for (target, lanes) in (0..count).filter_map(|index| return file.link(node.first_link.checked_add(index)?))
        {
            // Every link is listed at both of its nodes; one is enough.
            let Some(other) = numbers.get(&target).copied().filter(|other| return *other > number) else
            {
                continue;
            };
            let flags = nodes.get(other).map_or(0, |(other, _)| return other.flags);
            let lanes = files.get(lanes.file).and_then(|file| return file.lanes(lanes.index));
            links.push(NodeLink::with_lanes([number, other], kind_between(node.flags, flags), lanes_from(lanes, node.key, target)));
        }
    }
    return (nodes.iter().map(|(node, _)| return node.place).collect(), links);
}

fn kind_between(one: u32, other: u32) -> RoadKind
{
    if one & other & IS_HIGHWAY != 0
    {
        return RoadKind::Highway;
    }
    return if (one | other) & WITHOUT_TRAFFIC == 0 { RoadKind::Street } else { RoadKind::Lane };
}

/// The lanes of a link that lead away from its first node, and back to it.
fn lanes_from(lanes: Option<Lanes>, from: NodeKey, to: NodeKey) -> [u32; 2]
{
    return match lanes
    {
        Some(lanes) if lanes.node == to => [lanes.to, lanes.from],
        Some(lanes) if lanes.node == from => [lanes.from, lanes.to],
        _ => [0, 0],
    };
}

#[cfg(test)]
mod tests;
