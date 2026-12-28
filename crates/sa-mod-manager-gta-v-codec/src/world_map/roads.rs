//! The roads of San Andreas, from the path files the game's traffic drives by. They are
//! resources, found like the meshes of the radar and in the same archive, a little after
//! those. The map is cut into 32 by 32 squares with a file for each that has a road. The
//! format is in `docs/formats/gta-v-save.md`, "Roads".

use std::collections::BTreeMap;
use std::ops::ControlFlow;

use miniz_oxide::inflate::decompress_to_vec_with_limit;
use sa_mod_manager_road_network::{NodeLink, Road, RoadKind, roads_between};

use super::Archive;
use super::resource::{RESOURCE_HEADER, inflate_prefix, system_offset};
use super::vector_tiles::DRAWING_ARCHIVE;
use crate::{CodecError, read_u16_le, read_u32_le};

/// The first path file is not farther from the start of the archive than this, and each
/// other one not farther from the one before.
const FIRST_WITHIN: u64 = 64 * 1024 * 1024;
const NEXT_WITHIN: u64 = 1024 * 1024;
/// The largest file of the game takes 144 KB, and 54 KB packed.
const MAX_FILE_BYTES: usize = 1024 * 1024;
const MAX_PACKED_BYTES: usize = 128 * 1024;
/// Enough to tell a path file from other data, packed and inflated.
const HEAD_INPUT: usize = 512;
const HEAD_BYTES: usize = 0x38;

/// Offsets in a path file. The nodes for vehicles come before those for people.
const NODES: usize = 0x10;
const NODE_COUNT: usize = 0x18;
const VEHICLE_NODE_COUNT: usize = 0x1c;
const PEOPLE_NODE_COUNT: usize = 0x20;
const LINKS: usize = 0x28;
const LINK_COUNT: usize = 0x30;
const NODE_BYTES: usize = 40;
const LINK_BYTES: usize = 8;

/// A place is stored in quarters of a metre.
const PLACE_PARTS: f64 = 4.0;

/// Flags of a node, from the bytes at 0x20, 0x21 and 0x24.
const IS_OFF_ROAD: u32 = 0x08;
const IS_WITHOUT_TRAFFIC: u32 = 0x10 << 16;
const FOR_BOATS: u32 = 0x20 << 16;
const IS_FREEWAY: u32 = 0x40 << 16;
/// What stands in the high bits of the second byte for the nodes that people cross a
/// street by.
const CROSSINGS: [u32; 3] = [10, 14, 18];

/// A link by which a car changes to the lanes beside its own. The road goes on without.
const IS_CHANGE_OF_LANE: u8 = 0x02;

/// Every road a vehicle can drive on. `read` returns the asked bytes of
/// [`DRAWING_ARCHIVE`], which is `archive_size` bytes long.
///
/// # Errors
///
/// When the archive cannot be read, has no path files near its start, or has one that is
/// cut off, or none of them has a road.
pub fn read_roads(archive_size: u64, read: &mut dyn FnMut(u64, usize) -> Option<Vec<u8>>) -> Result<Vec<Road>, CodecError>
{
    let mut archive = Archive { name: DRAWING_ARCHIVE, size: archive_size, read };
    let mut nodes = Vec::new();
    let mut firsts = BTreeMap::new();
    let mut last_end = FIRST_WITHIN;
    archive.visit_resources(&mut |archive, block_at| {
        if block_at > last_end
        {
            return Ok(ControlFlow::Break(()));
        }
        let Some(file) = read_path_file(archive, block_at)? else
        {
            return Ok(ControlFlow::Continue(()));
        };
        let found = nodes_of(&file).ok_or_else(|| {
            return CodecError::usage(format!("a path file in `{DRAWING_ARCHIVE}` at {block_at:#x} is not as the game has them"));
        })?;
        if let Some(first) = found.first()
        {
            firsts.entry(first.square).or_insert(nodes.len());
            nodes.extend(found);
        }
        last_end = block_at.saturating_add(NEXT_WITHIN);
        return Ok(ControlFlow::Continue(()));
    })?;
    let places: Vec<[f64; 2]> = nodes.iter().map(|node| return node.place).collect();
    let roads = roads_between(&places, links_between(&nodes, &firsts));
    if roads.is_empty()
    {
        return Err(CodecError::usage(format!("`{DRAWING_ARCHIVE}` has no roads where the game keeps them")));
    }
    return Ok(roads);
}

struct Node
{
    /// The square of the map it is in, which its file is for.
    square: u16,
    place: [f64; 2],
    flags: u32,
    links: Vec<Link>,
}

struct Link
{
    /// The square of the node it leads to, and the node's number there.
    to: (u16, u16),
    /// How many lanes lead there, and back.
    lanes: [u32; 2],
    is_change_of_lane: bool,
}

impl Node
{
    fn is_for_cars(&self) -> bool
    {
        return self.flags & FOR_BOATS == 0 && !CROSSINGS.contains(&(self.flags >> 11 & 0x1f));
    }
}

/// The path file at `block_at`; none for other data.
fn read_path_file(archive: &mut Archive<'_>, block_at: u64) -> Result<Option<Vec<u8>>, CodecError>
{
    let stream_at = block_at.saturating_add(RESOURCE_HEADER as u64);
    let head = inflate_prefix(&archive.read_up_to(stream_at, HEAD_INPUT)?, HEAD_BYTES);
    let count = |at: usize| return read_u32_le(&head, at);
    let is_path_file = system_offset(&head, NODES).is_some()
        && system_offset(&head, LINKS).is_some()
        && count(NODE_COUNT).is_some_and(|nodes| {
            return nodes > 0 && count(VEHICLE_NODE_COUNT).zip(count(PEOPLE_NODE_COUNT)).and_then(|(cars, people)| return cars.checked_add(people)) == Some(nodes);
        });
    if !is_path_file
    {
        return Ok(None);
    }
    let packed = archive.read_up_to(stream_at, MAX_PACKED_BYTES)?;
    return Ok(decompress_to_vec_with_limit(&packed, MAX_FILE_BYTES).ok());
}

/// The nodes for vehicles of one file, in their order.
fn nodes_of(file: &[u8]) -> Option<Vec<Node>>
{
    let count = |at: usize| return usize::try_from(read_u32_le(file, at)?).ok();
    let part = |at: usize, count: usize, each: usize| {
        let start = system_offset(file, at)?;
        return file.get(start..start.checked_add(count.checked_mul(each)?)?);
    };
    let links = part(LINKS, count(LINK_COUNT)?, LINK_BYTES)?;
    return part(NODES, count(VEHICLE_NODE_COUNT)?, NODE_BYTES)?.chunks_exact(NODE_BYTES).map(|node| return node_from(node, links)).collect();
}

fn node_from(node: &[u8], links: &[u8]) -> Option<Node>
{
    let start = usize::from(read_u16_le(node, 0x1a)?).checked_mul(LINK_BYTES)?;
    let length = usize::from(*node.get(0x25)? >> 3).checked_mul(LINK_BYTES)?;
    let own_links = links.get(start..start.checked_add(length)?)?.chunks_exact(LINK_BYTES);
    let links = own_links.map(link_from).collect::<Option<Vec<Link>>>()?;
    let [first, second, _, _, third] = *node.get(0x20..)?.first_chunk::<5>()?;
    return Some(Node {
        square: read_u16_le(node, 0x10)?,
        place: [place_part(read_u16_le(node, 0x1c)?), place_part(read_u16_le(node, 0x1e)?)],
        flags: u32::from_le_bytes([first, second, third, 0]),
        links,
    });
}

fn link_from(link: &[u8]) -> Option<Link>
{
    let flags = *link.get(6)?;
    return Some(Link {
        to: (read_u16_le(link, 0)?, read_u16_le(link, 2)?),
        lanes: [u32::from(flags >> 5), u32::from(flags >> 2 & 0x07)],
        is_change_of_lane: flags & IS_CHANGE_OF_LANE != 0,
    });
}

fn place_part(stored: u16) -> f64
{
    return f64::from(stored.cast_signed()) / PLACE_PARTS;
}

/// The links between nodes for cars, each once, though both of its nodes list it.
fn links_between(nodes: &[Node], firsts: &BTreeMap<u16, usize>) -> Vec<NodeLink>
{
    let mut links = Vec::new();
    for (number, node) in nodes.iter().enumerate().filter(|(_, node)| return node.is_for_cars())
    {
        for link in node.links.iter().filter(|link| return !link.is_change_of_lane)
        {
            let (square, place) = link.to;
            let other = firsts.get(&square).and_then(|first| return first.checked_add(usize::from(place)));
            // A square without a file, or a number past the end of its file.
            let known = other.and_then(|other| return Some((other, nodes.get(other)?))).filter(|(_, to)| return to.square == square && to.is_for_cars());
            if let Some((other, to)) = known
            {
                let [there, back] = link.lanes;
                let (ends, lanes) = if number < other { ([number, other], [there, back]) } else { ([other, number], [back, there]) };
                links.push(NodeLink::with_lanes(ends, kind_between(node.flags, to.flags), lanes));
            }
        }
    }
    links.sort_by_key(|link| return link.ends);
    links.dedup_by_key(|link| return link.ends);
    return links;
}

fn kind_between(one: u32, other: u32) -> RoadKind
{
    if one & other & IS_FREEWAY != 0
    {
        return RoadKind::Highway;
    }
    return if (one | other) & (IS_OFF_ROAD | IS_WITHOUT_TRAFFIC) == 0 { RoadKind::Street } else { RoadKind::Lane };
}

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
mod tests;
