//! The objects of a zone file (`.czn_pc`): what is placed in one part of the
//! city, and what it says about itself ("The objects of a zone" in
//! `docs/formats/saints-row-3-city.md`).

use super::city::Spot;
use crate::prelude::*;

/// What differs between the zones of the Remastered and those of the original game.
#[derive(Clone, Copy)]
struct Layout
{
    section_head: usize,
    /// Where the handles are in the section of the objects.
    handles_at: usize,
    object_align: usize,
    /// How many bytes a count or a place in the file has.
    number_bytes: usize,
}

const REMASTERED: Layout = Layout { section_head: 0x20, handles_at: 0x30, object_align: 16, number_bytes: 8 };
const ORIGINAL: Layout = Layout { section_head: 0xC, handles_at: 0x20, object_align: 4, number_bytes: 4 };
/// Every section of the original has this bit in its id.
const ORIGINAL_SECTION: u32 = 0x8000_0000;
/// A section starts at a multiple of this.
const SECTION_ALIGN: usize = 4;
const OBJECT_SECTION: u32 = 0x2234;
const MAGIC: &[u8] = b"FBOW";
const VERSION: u32 = 5;
const COUNT_AT: usize = 0x8;
const HANDLE_BYTES: usize = 8;
const OBJECT_HEAD_BYTES: usize = 28;
const PROPERTY_HEAD_BYTES: usize = 8;
const PROPERTY_ALIGN: usize = 4;

/// The number the game keeps in place of a name: CRC-32 of it in lower case,
/// from 0 and without a last inversion.
pub(super) const fn name_hash(name: &str) -> u32
{
    const POLYNOMIAL: u32 = 0xEDB8_8320;
    let mut letters = name.as_bytes();
    let mut hash = 0_u32;
    while let Some((letter, rest)) = letters.split_first()
    {
        // The low byte of the number and the letter, which `as` cannot shorten.
        hash ^= letter.to_ascii_lowercase() as u32;
        let mut bit = 0;
        while bit < u8::BITS
        {
            hash = if hash & 1 == 1 { (hash >> 1) ^ POLYNOMIAL } else { hash >> 1 };
            bit = bit.saturating_add(1);
        }
        letters = rest;
    }
    return hash;
}

/// Where an object stands: three numbers, in some followed by how it is turned.
const PLACE: u32 = name_hash("object_smart_transform");

/// One object of the city.
#[derive(Clone, Copy, Debug)]
pub(super) struct ZoneObject<'zone>
{
    pub(super) handle: u64,
    /// The object it is a part of, or 0.
    pub(super) parent: u64,
    /// The hash of what it is.
    pub(super) kind: u32,
    properties: &'zone [u8],
}

impl<'zone> ZoneObject<'zone>
{
    /// The value of a property, by the hash of its name.
    pub(super) fn property(&self, name: u32) -> Option<&'zone [u8]>
    {
        let mut rest = self.properties;
        while let Some((stored, value, after)) = split_property(rest)
        {
            if stored == name
            {
                return Some(value);
            }
            rest = after;
        }
        return None;
    }

    pub(super) fn text(&self, name: u32) -> Option<&'zone str>
    {
        let value = self.property(name)?;
        let end = value.iter().position(|byte| return *byte == 0).unwrap_or(value.len());
        return std::str::from_utf8(value.get(..end)?).ok().filter(|text| return !text.is_empty());
    }

    /// The handle of another object.
    pub(super) fn link(&self, name: u32) -> Option<u64>
    {
        return read_u64(self.property(name)?, 0);
    }

    /// Where it stands on the ground. An object that has no place of its own,
    /// such as a hood, is stored at the very origin.
    pub(super) fn place(&self) -> Option<Spot>
    {
        let value = self.property(PLACE)?;
        let position = [read_f32(value, 0)?, read_f32(value, 8)?];
        let is_placed = position.iter().any(|number| return number.abs() > f64::EPSILON);
        return is_placed.then_some(Spot { position, height: read_f32(value, 4) });
    }

    /// The corners of a border, x and z of each.
    pub(super) fn corners(&self, name: u32) -> Vec<[f64; 2]>
    {
        let numbers = self.property(name).unwrap_or_default().as_chunks::<8>().0;
        return numbers.iter().filter_map(|corner| return Some([read_f32(corner, 0)?, read_f32(corner, 4)?])).collect();
    }
}

/// The hash of a property's name, its value, and what comes after it.
fn split_property(bytes: &[u8]) -> Option<(u32, &[u8], &[u8])>
{
    let size = usize::from(read_u16(bytes, 2)?);
    let name = read_u32(bytes, 4)?;
    let end = PROPERTY_HEAD_BYTES.checked_add(size)?;
    let value = bytes.get(PROPERTY_HEAD_BYTES..end)?;
    let next = end.checked_next_multiple_of(PROPERTY_ALIGN)?;
    return Some((name, value, bytes.get(next..).unwrap_or_default()));
}

/// The sections of a zone file, each by its id with its contents.
fn sections(zone: &[u8]) -> (Layout, impl Iterator<Item = Result<(u32, &[u8]), String>>)
{
    let is_original = read_u32(zone, 0).is_some_and(|id| return id & ORIGINAL_SECTION != 0);
    let layout = if is_original { ORIGINAL } else { REMASTERED };
    let mut rest = zone;
    let sections = std::iter::from_fn(move || {
        let (id, size) = read_u32(rest, 0).zip(read_u32(rest, 4))?;
        let end = usize::try_from(size).ok().and_then(|size| return size.checked_add(layout.section_head));
        let Some(contents) = end.and_then(|end| return rest.get(layout.section_head..end)) else
        {
            rest = &[];
            return Some(Err("a section of the zone is cut off".to_string()));
        };
        let next = end.and_then(|end| return end.checked_next_multiple_of(SECTION_ALIGN));
        rest = next.and_then(|next| return rest.get(next..)).unwrap_or_default();
        return Some(Ok((id & !ORIGINAL_SECTION, contents)));
    });
    return (layout, sections);
}

/// The contents of the first section with this id, and how many bytes its numbers have that
/// say how many there are of something, or where something is.
pub(super) fn section_with_numbers(zone: &[u8], wanted: u32) -> Option<(&[u8], usize)>
{
    let (layout, mut sections) = sections(zone);
    let (_, contents) = sections.find_map(|section| return section.ok().filter(|(id, _)| return *id == wanted))?;
    return Some((contents, layout.number_bytes));
}

/// Every object of a zone file. Most files have none: they hold the models only.
pub(super) fn zone_objects(zone: &[u8]) -> Result<Vec<ZoneObject<'_>>, String>
{
    let mut objects = Vec::new();
    let (layout, sections) = sections(zone);
    for section in sections
    {
        let (id, contents) = section?;
        if id == OBJECT_SECTION
        {
            read_objects(contents, layout, &mut objects)?;
        }
    }
    return Ok(objects);
}

fn read_objects<'zone>(section: &'zone [u8], layout: Layout, objects: &mut Vec<ZoneObject<'zone>>) -> Result<(), String>
{
    if !section.starts_with(MAGIC) || read_u32(section, 4) != Some(VERSION)
    {
        return Err("the objects of the zone are in a form that is not known".to_string());
    }
    let cut_off = || return "the objects of the zone are cut off".to_string();
    let count = read_u32(section, COUNT_AT).and_then(|count| return usize::try_from(count).ok()).ok_or_else(cut_off)?;
    let handles = count.checked_mul(HANDLE_BYTES).and_then(|bytes| return bytes.checked_add(layout.handles_at));
    let mut at = handles.ok_or_else(cut_off)?;
    for _ in 0..count
    {
        at = at.checked_next_multiple_of(layout.object_align).ok_or_else(cut_off)?;
        let (object, end) = object_at(section, at).ok_or_else(cut_off)?;
        objects.push(object);
        at = end;
    }
    return Ok(());
}

/// The object that starts here, and where the next one does.
fn object_at(section: &[u8], at: usize) -> Option<(ZoneObject<'_>, usize)>
{
    let head = section.get(at..)?;
    let size = usize::from(read_u16(head, 22)?);
    let end = OBJECT_HEAD_BYTES.checked_add(size)?;
    let object = ZoneObject {
        handle: read_u64(head, 0)?,
        parent: read_u64(head, 8)?,
        kind: read_u32(head, 16)?,
        properties: head.get(OBJECT_HEAD_BYTES..end)?,
    };
    return Some((object, at.checked_add(end)?));
}

pub(super) fn read_u64(bytes: &[u8], at: usize) -> Option<u64>
{
    return Some(u64::from_le_bytes(*bytes.get(at..)?.first_chunk()?));
}

pub(super) fn read_f32(bytes: &[u8], at: usize) -> Option<f64>
{
    let number = f64::from(f32::from_le_bytes(*bytes.get(at..)?.first_chunk()?));
    return number.is_finite().then_some(number);
}

/// Zone files as the game has them, for the tests of what reads one.
#[cfg(test)]
pub(super) mod zones
{
    use super::*;

    /// An object to put in a zone.
    pub(crate) struct Placed<'a>
    {
        pub(crate) handle: u64,
        pub(crate) parent: u64,
        pub(crate) kind: &'a str,
        pub(crate) properties: Vec<(&'a str, Vec<u8>)>,
    }

    pub(crate) fn place(x: f32, z: f32) -> (&'static str, Vec<u8>)
    {
        return ("object_smart_transform", floats(&[x, 7.0, z]));
    }

    pub(crate) fn text(name: &'static str, text: &str) -> (&'static str, Vec<u8>)
    {
        return (name, text.bytes().chain([0]).collect());
    }

    pub(crate) fn floats(numbers: &[f32]) -> Vec<u8>
    {
        return numbers.iter().flat_map(|number| return number.to_le_bytes()).collect();
    }

    fn pad(bytes: &mut Vec<u8>, to: usize)
    {
        bytes.resize(bytes.len().next_multiple_of(to), 0);
    }

    fn short(number: usize) -> [u8; 2]
    {
        return u16::try_from(number).expect("a small zone").to_le_bytes();
    }

    fn long(number: usize) -> [u8; 4]
    {
        return u32::try_from(number).expect("a small zone").to_le_bytes();
    }

    /// A zone of the Remastered: a section that is of no use here, and one with the objects.
    pub(crate) fn zone(objects: &[Placed<'_>]) -> Vec<u8>
    {
        return zone_in(REMASTERED, objects);
    }

    /// The same in the original game.
    pub(crate) fn original_zone(objects: &[Placed<'_>]) -> Vec<u8>
    {
        return zone_in(ORIGINAL, objects);
    }

    fn zone_in(layout: Layout, objects: &[Placed<'_>]) -> Vec<u8>
    {
        let marked = |id: usize| return if layout.section_head == ORIGINAL.section_head { id | 0x8000_0000 } else { id };
        let mut body = [MAGIC, &long(5), &long(objects.len()), &long(objects.len())].concat();
        body.resize(layout.handles_at, 0);
        body.extend(objects.iter().flat_map(|object| return object.handle.to_le_bytes()));
        for object in objects
        {
            pad(&mut body, layout.object_align);
            let mut properties = Vec::new();
            for (name, value) in &object.properties
            {
                pad(&mut properties, PROPERTY_ALIGN);
                properties.extend([[1, 0], short(value.len())].concat());
                properties.extend(name_hash(name).to_le_bytes());
                properties.extend(value);
            }
            body.extend([object.handle.to_le_bytes(), object.parent.to_le_bytes()].concat());
            body.extend(name_hash(object.kind).to_le_bytes());
            body.extend([short(object.properties.len()), short(properties.len())].concat());
            body.extend([0; 4]);
            body.extend(properties);
        }
        let mut zone = [long(marked(0x2233)), long(4)].concat();
        zone.resize(layout.section_head, 0);
        zone.extend([1, 2, 3, 4]);
        let start = zone.len();
        zone.extend([long(marked(0x2234)), long(body.len())].concat());
        zone.resize(start.saturating_add(layout.section_head), 0);
        zone.extend(body);
        return zone;
    }
}

#[cfg(test)]
mod tests
{
    use super::zones::{Placed, floats, original_zone, place, text, zone};
    use super::*;

    fn two_objects() -> Vec<u8>
    {
        return zone(&[
            Placed { handle: 7, parent: 0, kind: "crib", properties: vec![text("ctg_object_name", "Dock"), place(3.5, -2.0)] },
            Placed {
                handle: 0x1_0000_0008,
                parent: 7,
                kind: "hood",
                properties: vec![place(0.0, 0.0), ("city_takeover_points", floats(&[1.0, 2.0, 3.0, 4.0])), ("owner", 9_u64.to_le_bytes().to_vec())],
            },
        ]);
    }

    #[test]
    fn an_object_says_what_it_is_and_where()
    {
        let file = two_objects();
        let objects = zone_objects(&file).expect("a whole zone");
        let [crib, hood] = objects.as_slice() else { panic!("two objects: {objects:?}") };
        assert_eq!((crib.handle, crib.parent, crib.kind), (7, 0, name_hash("Crib")));
        assert_eq!(crib.text(name_hash("ctg_object_name")), Some("Dock"));
        assert_eq!(crib.place(), Some(Spot { position: [3.5, -2.0], height: Some(7.0) }));
        assert_eq!((hood.handle, hood.parent), (0x1_0000_0008, 7));
        assert_eq!(hood.corners(name_hash("city_takeover_points")), [[1.0, 2.0], [3.0, 4.0]]);
        assert_eq!(hood.link(name_hash("owner")), Some(9));
    }

    #[test]
    fn a_zone_of_the_original_game_says_the_same()
    {
        let crib = || return Placed { handle: 7, parent: 0, kind: "crib", properties: vec![text("ctg_object_name", "Pier"), place(3.5, -2.0)] };
        let file = original_zone(&[crib(), crib()]);
        let objects = zone_objects(&file).expect("a whole zone");
        assert_eq!(objects.len(), 2);
        for object in objects
        {
            assert_eq!((object.handle, object.text(name_hash("ctg_object_name")), object.place().map(|spot| return spot.position)), (7, Some("Pier"), Some([3.5, -2.0])));
        }
        assert!(zone_objects(file.get(..file.len().saturating_sub(4)).expect("a part of it")).is_err());
    }

    #[test]
    fn an_object_at_the_origin_has_no_place_and_a_missing_property_is_none()
    {
        let file = two_objects();
        let objects = zone_objects(&file).expect("a whole zone");
        let hood = objects.last().expect("the hood");
        assert_eq!(hood.place(), None);
        assert_eq!(hood.text(name_hash("ctg_object_name")), None);
        assert_eq!(hood.corners(name_hash("nothing")), Vec::<[f64; 2]>::new());
    }

    #[test]
    fn a_zone_that_is_cut_off_is_told_at_every_length()
    {
        let file = two_objects();
        // The first section ends at 0x24. A file that ends between two sections is whole.
        let is_whole = |length: usize| return length == 0x24 || length == file.len();
        for length in 0x28..file.len()
        {
            let cut = file.get(..length).expect("a part of it");
            assert!(is_whole(length) || length < 0x2C || zone_objects(cut).is_err(), "{length} bytes");
        }
        assert!(zone_objects(&[]).expect("nothing in it").is_empty());
    }

    #[test]
    fn objects_in_another_form_are_not_guessed_at()
    {
        let mut file = two_objects();
        let version = file.windows(4).position(|window| return window == MAGIC).expect("the objects").saturating_add(4);
        *file.get_mut(version).expect("the version") = 6;
        assert!(zone_objects(&file).expect_err("another version").contains("not known"));
    }

    #[test]
    fn a_name_has_the_hash_the_game_has_for_it_in_any_case()
    {
        assert_eq!(name_hash("city_takeover_region"), 0xDBED_BF51);
        assert_eq!(name_hash("Trigger_Volume"), 0xF300_989F);
    }
}
