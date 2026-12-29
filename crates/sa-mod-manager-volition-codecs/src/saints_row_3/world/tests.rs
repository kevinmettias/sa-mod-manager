use std::collections::BTreeMap;

use super::frame::seen_picture;
use super::super::test_archives::container_archive;
use super::*;

const PICTURE: u32 = 0x69b4_8f91;
const BUMPS: u32 = 0x2808_eb90;
const COLOR: u32 = 0x03e0_b860;
const NONE: u32 = u32::MAX;

/// A file as it grows.
#[derive(Default)]
struct Bytes(Vec<u8>);

impl Bytes
{
    fn put(&mut self, bytes: &[u8]) -> &mut Self
    {
        self.0.extend_from_slice(bytes);
        return self;
    }

    fn numbers(&mut self, numbers: &[u32]) -> &mut Self
    {
        return self.put(&numbers.iter().flat_map(|number| return number.to_le_bytes()).collect::<Vec<u8>>());
    }

    fn floats(&mut self, floats: &[f32]) -> &mut Self
    {
        return self.put(&floats.iter().flat_map(|number| return number.to_le_bytes()).collect::<Vec<u8>>());
    }

    fn nothing(&mut self, count: usize) -> &mut Self
    {
        return self.put(&vec![0; count]);
    }

    fn to(&mut self, multiple: usize) -> &mut Self
    {
        self.0.resize(self.0.len().next_multiple_of(multiple), 0);
        return self;
    }
}

/// A square of `side` metres at a height, whose second group of pieces is larger and must not
/// be seen: the head of the part, and its bytes in the other file.
fn part(sum: u32, side: f32, height: f32, (form, are_long): (u8, bool)) -> (Vec<u8>, Vec<u8>)
{
    let more = match form
    {
        2 => 12,
        0x19 => 12,
        _ => 8,
    };
    let corner_bytes = 12 + more;
    let mut raw = Bytes::default();
    raw.numbers(&[sum]).nothing(60);
    // Two triangles, a third that has a corner twice, and one of the other group.
    let strip = [0_u16, 1, 2, 3, 3, 0, 1, 2];
    match are_long
    {
        true => raw.numbers(&strip.map(u32::from)),
        false => raw.put(&strip.iter().flat_map(|number| return number.to_le_bytes()).collect::<Vec<u8>>()),
    };
    raw.to(64);
    let corners_at = raw.0.len() as u32;
    for [x, z] in [[0.0, 0.0], [side, 0.0], [0.0, side], [side, side]]
    {
        raw.floats(&[x, height, z]);
        let across = |part: f32| return ((part / side * 1024.0) as i16).to_le_bytes();
        match form
        {
            0x19 => raw.numbers(&[0]).put(&[200, 100, 50, 7]).nothing(4),
            _ => raw.nothing(more - 4).put(&[across(x), across(z)].concat()),
        };
    }
    raw.to(64);
    let mut head = Bytes::default();
    head.numbers(&[9, sum, 0x120, 0, raw.0.len() as u32, 0, 0, 0, 1, 2, 0xB0, 0, 1, 0, 0x90, 0, 8, 0, 0x40, 0]);
    head.numbers(&[if are_long { 4 } else { 2 } | 2 << 16]).nothing(0x3C);
    head.numbers(&[4]).put(&[corner_bytes as u8, form, 1, 0]).nothing(8).numbers(&[corners_at, 0]).to(16);
    head.numbers(&[1]).floats(&[0.0, height, 0.0, side, height, side]).nothing(20);
    // The box of a group without anything is endless.
    head.numbers(&[1]).floats(&[f32::INFINITY, f32::INFINITY, f32::INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY]).nothing(20);
    head.numbers(&[0, 0, 5, 0, 3]).numbers(&[0, 5, 3, 0, 2]);
    head.0.resize(0x120, 0);
    return (head.0, raw.0);
}

/// The materials `name of the picture, colour`, whose names begin behind `gap` bytes.
fn materials(bytes: &mut Bytes, gap: usize, list: &[(&str, f32)])
{
    let mut names = vec![0_u8; 0];
    let places: Vec<u32> = list.iter().map(|(name, _)| {
        let at = names.len() as u32;
        names.extend(name.bytes().chain([0]));
        return at;
    }).collect();
    bytes.numbers(&[names.len() as u32]).nothing(gap).put(&names).to(16).nothing(8 * list.len()).to(16);
    for ((_, color), place) in list.iter().zip(places)
    {
        bytes.numbers(&[0xA0, 0, 7, 8, 0x40]).put(&[2, 0, 1, 0]).nothing(0x28);
        bytes.numbers(&[0, BUMPS, 0, place, PICTURE, 1]).to(16).numbers(&[COLOR]).to(16).floats(&[*color, 1.0, 1.0, 1.0]).nothing(0x20);
    }
}

fn section(zone: &mut Bytes, number: u32, contents: &[u8])
{
    zone.numbers(&[number, contents.len() as u32]).nothing(24).put(contents);
}

fn thing(bytes: &mut Bytes, place: [f32; 3], turn: [f32; 4])
{
    let start = bytes.0.len();
    bytes.nothing(0x18).floats(&place).floats(&turn);
    bytes.0.resize(start + 176, 0);
}

/// A zone with the ground: a part for each place, each with the material of its number.
fn ground_zone(places: &[[f32; 3]], list: &[(&str, f32)]) -> (Vec<u8>, Vec<u8>)
{
    let count = places.len() as u32;
    let mut ground = Bytes::default();
    ground.numbers(&[count, 0, list.len() as u32, count, 5, 0]).put(b"part\0").to(16).nothing(16 * places.len());
    materials(&mut ground, 0, list);
    ground.nothing(8 * places.len()).to(16);
    for number in 0..count
    {
        ground.nothing(8).numbers(&[1, 0, number]).to(16);
    }
    for place in places
    {
        thing(&mut ground, *place, [0.0, 0.0, 0.0, 1.0]);
    }
    let mut raw = Vec::new();
    for number in 0..count
    {
        let (head, bytes) = part(100 + number, 10.0, 4.0, (0, false));
        ground.put(&head);
        raw.extend(bytes);
    }
    let mut zone = Bytes::default();
    section(&mut zone, 0x2233, &[0; 64]);
    section(&mut zone, 0x2237, &ground.0);
    return (zone.0, raw);
}

/// A zone with things, by the names of their models, and with its buildings as one model when
/// it is of the city from afar. Gives its head as well.
fn standing_zone(things: &[(&str, [f32; 3], [f32; 4])], joined: Option<[f32; 3]>) -> (Vec<u8>, Vec<u8>, Vec<u8>)
{
    let mut rows = Bytes::default();
    rows.numbers(&[things.len() as u32, 0, 6]).nothing(4).put(b"thing\0").to(16).nothing(16 * things.len());
    let (mut names, mut table) = (Vec::new(), Vec::new());
    for (name, place, turn) in things
    {
        thing(&mut rows, *place, *turn);
        table.extend([0; 12]);
        table.extend((names.len() as u16).to_le_bytes());
        names.extend(name.bytes().chain([0]));
    }
    let mut head = Bytes::default();
    head.numbers(&[0x43854, names.len() as u32]).nothing(24).put(&names).to(16).put(b"SR3Z").nothing(0x54).put(&table);
    let mut zone = Bytes::default();
    section(&mut zone, 0x2233, &rows.0);
    let mut raw = Vec::new();
    if let Some(place) = joined
    {
        let mut bytes = Bytes::default();
        bytes.numbers(&[1, 2]).floats(&place).0.resize(0x50, 0);
        bytes.numbers(&[1]).0.resize(0xA0, 0);
        bytes.numbers(&[1]).nothing(12);
        materials(&mut bytes, 13, &[("windows_d.tga", 1.0)]);
        bytes.nothing(8).numbers(&[1, 0, 0]).to(16);
        let (part_head, part_raw) = part(200, 50.0, 30.0, (0x19, false));
        bytes.put(&part_head);
        raw = part_raw;
        section(&mut zone, 0x2252, &bytes.0);
    }
    return (zone.0, head.0, raw);
}

fn model(side: f32, are_long: bool) -> (Vec<u8>, Vec<u8>)
{
    let mut file = Bytes::default();
    file.numbers(&[0x43854, 9]).nothing(24).put(b"brick.tga").to(16).nothing(0x20);
    // A part without materials in front of them, which is only bumped into.
    let (bumped, bumped_raw) = part(300, 90.0, 0.0, (4, false));
    file.put(&bumped).to(16);
    file.numbers(&[2]).nothing(12);
    materials(&mut file, 13, &[("roof_d.tga", 0.5), ("fence_d.tga", 1.0)]);
    file.nothing(8).numbers(&[2, 0, NONE, 1]).to(16);
    let (first, first_raw) = part(301, side, 9.0, (2, are_long));
    file.put(&first).to(16).nothing(8).numbers(&[1, 0, 0]).to(16);
    let (second, second_raw) = part(302, side, 9.0, (2, are_long));
    file.put(&second);
    return (file.0, [bumped_raw, first_raw, second_raw].concat());
}

/// The head and the pixels of textures of one colour, in blocks of 8 bytes.
fn pictures(list: &[(&str, u16, u8)]) -> (Vec<u8>, Vec<u8>)
{
    let (mut head, mut names, mut pixels) = (Bytes::default(), Vec::new(), Vec::new());
    head.put(b"GEKV").numbers(&[13, 0, 0, list.len() as u32]).nothing(4);
    for (name, side, block) in list
    {
        let start = head.0.len();
        head.numbers(&[pixels.len() as u32, 0]).put(&[*side, *side, 400].map(u16::to_le_bytes).concat());
        head.0.resize(start + 0x23, 0);
        head.put(&[2]);
        head.0.resize(start + 72, 0);
        names.extend(name.bytes().chain([0]));
        for side in [usize::from(*side), usize::from(*side) / 2]
        {
            pixels.extend(vec![*block; side.div_ceil(4) * side.div_ceil(4) * 8]);
        }
    }
    return (head.put(&names).0.clone(), pixels);
}

struct Folder(BTreeMap<String, Vec<u8>>);

impl FileSource for Folder
{
    fn read_loose(&self, _: &str) -> Option<Result<Vec<u8>, String>>
    {
        return None;
    }

    fn list_root_archives(&self) -> Result<Vec<String>, String>
    {
        return Ok(Vec::new());
    }

    fn archive_len(&self, archive: &str) -> Result<Option<u64>, String>
    {
        return Ok(self.0.get(archive).map(|bytes| return bytes.len() as u64));
    }

    fn read_archive_range(&self, archive: &str, offset: u64, length: u64) -> Result<Vec<u8>, String>
    {
        let bytes = self.0.get(archive).and_then(|bytes| return bytes.get(offset as usize..(offset + length) as usize));
        return bytes.map(<[u8]>::to_vec).ok_or_else(|| return "truncated range".to_string());
    }
}

/// A city of two squares. The second one is only in the smaller archive.
fn town() -> Folder
{
    let half = std::f32::consts::FRAC_1_SQRT_2;
    let upright = [0.0, 0.0, 0.0, 1.0];
    let near = ground_zone(&[[100.0, 0.0, 20.0], [110.0, 0.0, 20.0]], &[("street_d.tga", 1.0), ("own_d.tga", 1.0)]);
    let far = ground_zone(&[[100.0, 0.0, 20.0]], &[("street_d.tga", 1.0)]);
    let standing = standing_zone(&[("House.lmeshx", [105.0, 4.0, 25.0], [0.0, half, 0.0, half]), ("gone.lmeshx", [0.0; 3], upright), ("glow.effectx", [0.0; 3], upright)], None);
    let from_afar = standing_zone(&[("house.lmeshx", [105.0, 4.0, 25.0], upright)], Some([120.0, 0.0, 30.0]));
    let burning = ground_zone(&[[900.0, 0.0, 900.0]], &[("street_d.tga", 1.0)]);
    let other = ground_zone(&[[-300.0, 0.0, 0.0]], &[("street_d.tga", 1.0)]);
    let (detailed, simple) = (model(8.0, true), model(7.0, false));
    let shared = pictures(&[("street_d.tga", 8, 1), ("roof_d.tga", 512, 2), ("windows_d.tga", 8, 3)]);
    let (own, fence) = (pictures(&[("own_d.tga", 8, 4)]), pictures(&[("fence_d.tga", 8, 5)]));
    let first = container_archive(&[
        ("awld_compact", &[
            ("sr3_city~s0101~al.czn_pc", &far.0), ("sr3_city~s0101~al.gzn_pc", &far.1),
            ("sr3_city~f0101~al.czn_pc", &from_afar.0), ("sr3_city~f0101~al.czh_pc", &from_afar.1), ("sr3_city~f0101~al.gzn_pc", &from_afar.2),
            ("house~l2.clmesh_pc", &simple.0), ("house~l2.glmesh_pc", &simple.1),
        ]),
        ("sr3_city_awld", &[("sr3_city_awld.cpeg_pc", &shared.0), ("sr3_city_awld.gpeg_pc", &shared.1)]),
        ("0202", &[("sr3_city~s0202.czn_pc", &other.0), ("sr3_city~s0202.gzn_pc", &other.1)]),
        ("m01", &[("house.clmesh_pc", b"of a mission"), ("house.glmesh_pc", b"of a mission")]),
    ]);
    let second = container_archive(&[
        ("0101", &[
            ("sr3_city~s0101.czn_pc", &near.0), ("sr3_city~s0101.gzn_pc", &near.1), ("own_d.cvbm_pc", &own.0), ("own_d.gvbm_pc", &own.1),
            ("sr3_city~f0101.czn_pc", &standing.0), ("sr3_city~f0101.czh_pc", &standing.1), ("sr3_city~f0101.gzn_pc", b""),
        ]),
        ("0101h0", &[("house.clmesh_pc", &detailed.0), ("house.glmesh_pc", &detailed.1), ("fence_d.cvbl_pc", &fence.0), ("fence_d.gvbl_pc", &fence.1)]),
        ("0101^burn", &[("sr3_city~s0101^burn.czn_pc", &burning.0), ("sr3_city~s0101^burn.gzn_pc", &burning.1)]),
    ]);
    return Folder([("cache/sr3_city_0.vpp_pc".to_string(), first), ("cache/sr3_city_1.vpp_pc".to_string(), second)].into());
}

fn places(things: &[Placed]) -> Vec<[f32; 3]>
{
    return things.iter().map(|thing| return thing.place.map(|number| return number + 0.0)).collect();
}

#[test]
fn every_square_has_its_ground_and_what_stands_on_it()
{
    let world = city_world(&town()).expect("a town");
    // The first number grows to the right here and the second one to the top.
    assert_eq!(places(&world.placed), [[-100.0, -20.0, 0.0], [-110.0, -20.0, 0.0], [-105.0, -25.0, 4.0], [300.0, 0.0, 0.0]], "nothing that has no model, and nothing that burns");
    assert_eq!(places(&world.far), [[-100.0, -20.0, 0.0], [-120.0, -30.0, 0.0], [-105.0, -25.0, 4.0]], "the ground, all buildings as one, and the simplest house");
    assert_eq!(world.near_only as usize, world.placed.len());
    let house = world.placed[2];
    // A quarter turn about the height. What pointed right in the game points up or down the map.
    let turned = house.turned([0.0, -8.0, 0.0]);
    assert_eq!(turned.map(f32::round), [-8.0, 0.0, 0.0]);
    let ground = &world.models[world.placed[0].model as usize];
    assert_eq!((ground.middle, ground.reach.round()), ([-5.0, -5.0, 4.0], 7.0), "the endless box of the second group does not count");
    assert!(city_world(&Folder(BTreeMap::new())).is_err());
}

#[test]
fn a_shape_is_its_first_group_with_the_materials_that_can_be_seen()
{
    let town = town();
    let world = city_world(&town).expect("a town");
    let name = |thing: &Placed| return world.models[thing.model as usize].shape.clone();
    let shapes = city_shapes(&town, &[name(&world.placed[1]), name(&world.placed[2]), name(&world.far[1])], 0.0).expect("shapes");
    let looks = |shape: &Shape| return shape.surfaces.iter().map(|surface| return (surface.texture.clone(), surface.color[0], surface.is_solid)).collect::<Vec<_>>();
    assert_eq!(looks(&shapes[0]), [("own_d.tga".to_string(), 174, true)], "the second part has the second material");
    assert_eq!((shapes[0].faces.len(), &shapes[0].places[..2]), (2, [[0.0, 0.0, 4.0], [-10.0, 0.0, 4.0]].as_slice()));
    assert_eq!(shapes[0].on_texture[..3], [[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]]);
    assert_eq!(looks(&shapes[1]), [("roof_d.tga".to_string(), 87, true)], "the first part has a material that is none");
    assert_eq!(shapes[1].places.iter().map(|[_, _, height]| return *height).fold(0.0, f32::max), 9.0);
    assert_eq!((looks(&shapes[2]), shapes[2].light[0]), (vec![(String::new(), 174, true)], [200, 100, 50, 255]), "from afar the corners have the colours");
    let coarse = city_shapes(&town, &[name(&world.placed[1])], 50.0).expect("a shape");
    assert_eq!(coarse[0], Shape::default(), "all of it is smaller");
    assert!(city_shapes(&town, &["g9:0.0.0.:0.0.0.".to_string()], 0.0).is_err());
}

#[test]
fn a_surface_that_only_tells_the_game_something_is_not_seen()
{
    assert_eq!(seen_picture("wave_killer.tga".to_string()), None);
    assert_eq!(seen_picture("roof_d.tga".to_string()).as_deref(), Some("roof_d.tga"));
}

#[test]
fn textures_come_from_the_large_file_and_from_their_own()
{
    let town = town();
    let world = city_world(&town).expect("a town");
    let of = |thing: &Placed| return world.models[thing.model as usize].textures.split(' ').map(str::to_string).collect::<Vec<_>>();
    let names = [of(&world.placed[0]), of(&world.placed[1]), of(&world.placed[2])].concat();
    assert_eq!(names.iter().map(|name| return &name[..2]).collect::<Vec<_>>(), ["s:", "o:", "s:"]);
    let textures = city_textures(&town, &names).expect("textures");
    let seen: Vec<(&str, u32, u8, usize)> = textures.iter().flatten().map(|texture| return (texture.name.as_str(), texture.width, texture.sizes[0][0], texture.sizes.len())).collect();
    assert_eq!(seen, [("street_d.tga", 8, 1, 2), ("own_d.tga", 8, 4, 2), ("roof_d.tga", 256, 2, 1)], "none is handed over larger than needed");
    assert!(city_textures(&town, &["nowhere".to_string()]).is_err());
}

#[test]
fn the_identity_changes_with_the_archives()
{
    let mut town = town();
    let before = world_identity(&town).expect("an identity");
    assert_eq!(world_identity(&town).as_ref(), Ok(&before));
    town.0.get_mut("cache/sr3_city_1.vpp_pc").expect("it is there").push(0);
    assert_ne!(world_identity(&town), Ok(before));
}
