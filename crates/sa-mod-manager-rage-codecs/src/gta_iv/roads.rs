//! The roads of Liberty City, from the path files the game's traffic drives by
//! (`nodes0.nod` to `nodes63.nod` in one archive). Format and checks:
//! `docs/formats/gta-iv-save.md`, "Roads".

use std::collections::{BTreeMap, BTreeSet};

use sa_mod_manager_road_network::{NodeLink, Road, RoadKind, roads_between};

use super::{cipher, effective_path};
use crate::image_archive::ImageArchive;
use crate::{CodecError, FileSource, read_u16, read_u32};

const PATHS: &str = "pc/data/cdimages/paths.img";
/// The map is cut into 8 by 8 squares with a file for each.
const FILES: u16 = 64;

const HEADER_BYTES: usize = 16;
const NODE_BYTES: usize = 32;
const LINK_BYTES: usize = 8;

/// A place is stored in eighths of a metre.
const PLACE_PARTS: f64 = 8.0;

const IS_EXPRESSWAY: u32 = 1 << 21;
/// Yards, alleys, parking lots and the airfield.
const IS_LANE: u32 = 1 << 23;
const FOR_BOATS: u32 = 1 << 25;

/// The install file the roads come from.
///
/// # Errors
///
/// When the install does not have it.
pub fn road_source<S: FileSource>(source: &S) -> Result<String, CodecError>
{
    return effective_path(source, PATHS)?.ok_or_else(|| return CodecError::new(format!("`{PATHS}` is missing")));
}

/// Every road a car can drive on.
///
/// # Errors
///
/// When the archive or one of its path files is missing or cut off, or none of
/// them has a road.
pub fn roads<S: FileSource>(source: &S) -> Result<Vec<Road>, CodecError>
{
    let path = road_source(source)?;
    let archive = ImageArchive::open(source, &path, || return cipher(source))?;
    let mut nodes = BTreeMap::new();
    let mut places = Vec::new();
    for file in 0..FILES
    {
        let name = format!("nodes{file}.nod");
        let bytes = archive.read_entry(source, &path, &name)?;
        let found = vehicle_nodes(&bytes).ok_or_else(|| return CodecError::new(format!("`{name}` in `{path}` is cut off")))?;
        for (index, node) in (0u16..).zip(found)
        {
            // A node without a link is a place to park or to stand.
            if node.flags & FOR_BOATS == 0 && !node.links.is_empty()
            {
                nodes.insert((file, index), (places.len(), node.flags, node.links));
                places.push(node.place);
            }
        }
    }
    let mut known = BTreeSet::new();
    let mut links = Vec::new();
    for (number, flags, leading) in nodes.values()
    {
        for link in leading
        {
            let Some((other, other_flags, _)) = nodes.get(&link.to) else
            {
                continue;
            };
            // Nearly every link is listed at both of its nodes; one is enough.
            if known.insert((*number.min(other), *number.max(other)))
            {
                links.push(NodeLink::with_lanes([*number, *other], kind_between(*flags, *other_flags), link.lanes));
            }
        }
    }
    let roads = roads_between(&places, links);
    if roads.is_empty()
    {
        return Err(CodecError::new("the path files of the game have no road"));
    }
    return Ok(roads);
}

struct Node
{
    place: [f64; 2],
    flags: u32,
    links: Vec<Link>,
}

struct Link
{
    /// The file of the node it leads to, and the node's number there.
    to: (u16, u16),
    /// How many lead there, and back.
    lanes: [u32; 2],
}

/// The nodes for vehicles of one file. They come before those for people.
fn vehicle_nodes(bytes: &[u8]) -> Option<Vec<Node>>
{
    let count = |index: usize| return usize::try_from(read_u32(bytes, index.checked_mul(4)?)?).ok();
    let (nodes, vehicle_nodes) = (count(0)?, count(1)?);
    let links_start = HEADER_BYTES.checked_add(nodes.checked_mul(NODE_BYTES)?)?;
    let link = |index: usize| {
        let start = links_start.checked_add(index.checked_mul(LINK_BYTES)?)?;
        let lanes = u32::from(*bytes.get(start.checked_add(5)?)?);
        return Some(Link { to: (read_u16(bytes, start)?, read_u16(bytes, start.checked_add(2)?)?), lanes: [lanes & 0x07, lanes >> 3 & 0x07] });
    };
    return (0..vehicle_nodes)
        .map(|index| {
            let start = HEADER_BYTES.checked_add(index.checked_mul(NODE_BYTES)?)?;
            let short = |offset: usize| return read_u16(bytes, start.checked_add(offset)?);
            let flags = read_u32(bytes, start.checked_add(28)?)?;
            let first = usize::from(short(18)?);
            let count = usize::try_from(flags >> 16 & 0x0f).ok()?;
            let links = (0..count).map(|place| return link(first.checked_add(place)?)).collect::<Option<Vec<Link>>>()?;
            return Some(Node { place: [place_part(short(20)?), place_part(short(22)?)], flags, links });
        })
        .collect();
}

fn place_part(stored: u16) -> f64
{
    return f64::from(i16::from_le_bytes(stored.to_le_bytes())) / PLACE_PARTS;
}

fn kind_between(one: u32, other: u32) -> RoadKind
{
    if one & other & IS_EXPRESSWAY != 0
    {
        return RoadKind::Highway;
    }
    return if (one | other) & IS_LANE == 0 { RoadKind::Street } else { RoadKind::Lane };
}
