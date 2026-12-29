//! A made-up game with one part of a city and its own map, which has land on the left
//! and sea on the right.

use std::collections::BTreeMap;

use super::*;
use super::own_map::SQUARES;
use super::super::texture_pack::tests::pack;
use crate::packfile_rewrite::tests::packfile;

/// The least side the game's own map can have here, and how many blocks that is.
const SIDE: u16 = 2048;
const BLOCKS: usize = 512;

const SEA: u16 = packed([4, 13, 9]);
const LAND: u16 = packed([9, 20, 7]);
const WHITE: u16 = u16::MAX;

/// Where the land of the map ends, and a place in the middle of the sea.
const COAST: f32 = 660.0;
const AT_SEA: f32 = -1000.0;

const fn packed([red, green, blue]: [u16; 3]) -> u16
{
    return red << 11 | green << 5 | blue;
}

/// A block with pixels of the first colour only, whatever the second one is.
fn block(color: u16, unused: u16) -> [u8; 8]
{
    let ([a, b], [c, d]) = (color.to_le_bytes(), unused.to_le_bytes());
    return [a, b, c, d, 0, 0, 0, 0];
}

/// The pixels of a map that has sea where `is_sea` says so, by the blocks to the right
/// and down.
fn map_pixels(is_sea: impl Fn(usize, usize) -> bool) -> Vec<u8>
{
    // The second colour of the sea is one that no pixel has, as some programs write it.
    let block_at = |place: usize| return if is_sea(place % BLOCKS, place / BLOCKS) { block(SEA, WHITE) } else { block(LAND, LAND) };
    return (0..BLOCKS * BLOCKS).flat_map(block_at).collect();
}

/// The bytes of a file, put together the way the game has them.
#[derive(Default)]
struct Bytes(Vec<u8>);

impl Bytes
{
    fn numbers(&mut self, numbers: &[u32]) -> &mut Self
    {
        self.0.extend(numbers.iter().flat_map(|number| return number.to_le_bytes()));
        return self;
    }

    fn halves(&mut self, numbers: &[u16]) -> &mut Self
    {
        self.0.extend(numbers.iter().flat_map(|number| return number.to_le_bytes()));
        return self;
    }

    fn places(&mut self, places: &[f32]) -> &mut Self
    {
        self.0.extend(places.iter().flat_map(|place| return place.to_le_bytes()));
        return self;
    }

    fn names(&mut self, names: &[&str]) -> &mut Self
    {
        names.iter().for_each(|name| self.0.extend(format!("{name}\0").bytes()));
        return self;
    }

    fn zeros(&mut self, count: usize) -> &mut Self
    {
        self.0.extend(std::iter::repeat_n(0, count));
        return self;
    }

    fn align(&mut self, each: usize) -> &mut Self
    {
        self.0.resize(self.0.len().next_multiple_of(each), 0);
        return self;
    }
}

/// One thing in the made-up city: its name, how long its longer side is, where it
/// stands, and the number of its model.
struct Thing(&'static str, f32, [f32; 3], u32);

const TEXTURES: &[&str] = &["ct_sr2pavement_01.tga", "su_grass_d.tga", "ds_shadow.tga"];

/// A square of 40 metres that lies flat, and one that falls from 3.5 metres to 16.5
/// below the ground. Between them comes one corner that belongs to neither.
const CORNERS: &[[f32; 3]] = &[
    [0.0, 0.0, 0.0], [40.0, 0.0, 0.0], [0.0, 0.0, 40.0], [40.0, 0.0, 40.0],
    [9.0, 9.0, 9.0],
    [0.0, -16.5, 0.0], [40.0, 3.5, 0.0], [0.0, -16.5, 40.0], [40.0, 3.5, 40.0],
];

/// A corner without directions and with one place on a texture.
const ONE_TEXTURE: u16 = 0x0100;

/// The pair of files of a part, with the models: a flat street, a slope of grass and a
/// shadow that lies flat.
fn part_of(things: &[Thing]) -> [Vec<u8>; 2]
{
    let count = |length: usize| return u32::try_from(length).expect("a small number");
    let mut file = Bytes::default();
    file.numbers(&[0xbbca_ca12]).zeros(0x90).numbers(&[count(things.len())]).zeros(104);
    file.numbers(&[count(TEXTURES.len())]).numbers(&[0; TEXTURES.len()]).names(TEXTURES).align(16);
    let models = 3;
    file.numbers(&[models, count(things.len()), 2, 1, 1]).align(16).zeros(3 * 24).align(16);
    for Thing(name, _, place, model) in things
    {
        // The street that is a highway is turned: what goes to the right goes down.
        let axes = if name.starts_with("hwy") { [0.0, 0.0, 1.0, 0.0, 1.0, 0.0, -1.0, 0.0, 0.0] } else { [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0] };
        file.places(place).places(&axes).zeros(40).numbers(&[*model, 0]);
    }
    file.align(16).zeros(100).align(16).zeros(52).align(16);
    for each in [12, 3, 4, 12]
    {
        file.numbers(&[1]).zeros(each);
    }
    file.align(16).numbers(&[5]).align(16).zeros(5).align(4).zeros(24).align(16);
    // What things bump into, and then what is seen.
    file.halves(&[7, 1]).numbers(&[3, 0, 0, 0]).halves(&[0, 1]).numbers(&[8, 0, 0, 0]);
    file.halves(&[0, 12]).numbers(&[2, 0, 0]).halves(&[ONE_TEXTURE, 16]).numbers(&[count(CORNERS.len()), 0, 0]).align(16);
    file.zeros(2 * 12).align(16).zeros(3 * 2).align(16);
    file.numbers(&[3]).align(16).numbers(&[2, 0, 0, 1, 0]);
    for constants in [1, 0, 2]
    {
        file.zeros(12).halves(&[constants]).zeros(10);
    }
    file.zeros(6).align(4).zeros(12).align(4).zeros(3 * 16).align(16).zeros(2 * 4);
    for texture in 0..3
    {
        file.halves(&[texture, 0]);
        (1..16).for_each(|_| {
            file.halves(&[u16::MAX, 0]);
        });
    }
    file.zeros(8).halves(&[1, 0, 0, 0]).zeros(4);
    for (first_index, first_corner, material) in [(0, 0, 0), (4, 5, 1), (0, 0, 2)]
    {
        file.zeros(32).numbers(&[1, 1]).align(16).halves(&[0, 1]).zeros(12).halves(&[0, 1]).zeros(12);
        file.numbers(&[0, first_index, first_corner]).halves(&[4, material]).zeros(16);
    }
    for (Thing(_, side, [x, y, z], _), placing) in things.iter().zip(0..)
    {
        file.places(&[*x, *y, *z, 0.0, x + side, y + 1.0, *z]).zeros(36).numbers(&[placing, 0, 0, 0]);
    }
    file.names(&things.iter().map(|thing| return thing.0).collect::<Vec<_>>());
    let mut corners = Bytes::default();
    for corner in CORNERS
    {
        // The whole texture lies on forty metres.
        // cast: allow the corners are some metres from each other
        let [across, along] = [corner[0], corner[2]].map(|side| return (side / 40.0 * 1024.0) as u16);
        corners.places(corner).halves(&[across, along]);
    }
    corners.align(16).halves(&[0, 1, 2, 3, 0, 1, 2, 3]);
    return [file.0, corners.0];
}

/// The archives of a game, and what lies loose over them.
#[derive(Default)]
struct Game
{
    archives: BTreeMap<String, Vec<u8>>,
    loose: BTreeMap<String, Vec<u8>>,
}

impl Game
{
    /// One with this part of a city and this map.
    fn with(part: &[Vec<u8>; 2], pixels: &[u8]) -> Self
    {
        let mut header = b"GEKV".to_vec();
        header.extend([10u32, 0x5e].iter().flat_map(|number| return number.to_le_bytes()));
        header.resize(0x1c, 0);
        header.extend([SIDE, SIDE, 400].iter().flat_map(|number| return number.to_le_bytes()));
        header.resize(0x5e, 0);
        let [model, corners] = part;
        let files: [(&str, &str, &[u8]); 6] = [
            ("sr2_chunk042", "chunk_pc", model),
            ("sr2_chunk042", "g_chunk_pc", corners),
            // What a mission changes, and one without its corners.
            ("sr2_chunk042_ms07", "chunk_pc", model),
            ("sr2_chunk043", "chunk_pc", model),
            ("ui_map_world_city", "peg_pc", &header),
            ("ui_map_world_city", "g_peg_pc", pixels),
        ];
        let archives = BTreeMap::from([("chunks1.vpp_pc".to_string(), packfile(4, &files))]);
        return Self { archives, loose: BTreeMap::new() };
    }
}

impl FileSource for Game
{
    fn read_loose(&self, file_name: &str) -> Option<Result<Vec<u8>, String>>
    {
        return self.loose.get(file_name).cloned().map(Ok);
    }

    fn list_root_archives(&self) -> Result<Vec<String>, String>
    {
        return Ok(self.archives.keys().cloned().collect());
    }

    fn archive_len(&self, archive: &str) -> Result<Option<u64>, String>
    {
        return Ok(self.archives.get(archive).and_then(|bytes| return u64::try_from(bytes.len()).ok()));
    }

    fn read_archive_range(&self, archive: &str, offset: u64, length: u64) -> Result<Vec<u8>, String>
    {
        let [from, length] = [offset, length].map(|number| return usize::try_from(number).expect("a small number"));
        let bytes = self.archives.get(archive).and_then(|bytes| return bytes.get(from..)?.get(..length));
        return bytes.map(<[u8]>::to_vec).ok_or_else(|| return "not in the archive".to_string());
    }
}

fn half_a_sea(column: usize, _: usize) -> bool
{
    return column >= BLOCKS / 2;
}

/// The colours of a drawing's corners in this part of the world, from left to right.
fn colors_in(drawing: &MapDrawing, [from, to]: [f32; 2]) -> Vec<[u8; 3]>
{
    let mut found: Vec<&Corner> = drawing.corners.iter().filter(|corner| return (from..=to).contains(&corner.place[0])).collect();
    found.sort_by(|one, other| return other.place[0].total_cmp(&one.place[0]));
    let mut colors: Vec<[u8; 3]> = found.into_iter().map(|corner| return corner.color).collect();
    colors.dedup();
    return colors;
}

#[test]
fn a_part_of_the_city_is_drawn_from_what_stands_in_it()
{
    let things = [
        Thing("sr_road_a01", 40.0, [1000.0, 0.0, 0.0], 0),
        Thing("hwy_b02", 40.0, [2000.0, 5.0, 0.0], 0),
        Thing("shdTree", 40.0, [2500.0, 0.0, 0.0], 0),
        Thing("bottle", 0.3, [2600.0, 0.0, 0.0], 0),
        Thing("shade_of_a_house", 40.0, [2700.0, 0.0, 0.0], 2),
    ];
    let game = Game::with(&part_of(&things), &map_pixels(half_a_sea));
    let part = city_part(&game, 1).expect("it is there");
    assert_eq!((part.parts, part.finest), (2, Some(FINEST)), "the sea and the only whole part");
    let drawing = part.drawing;
    assert_eq!(drawing.triangles.len(), 4, "a street and a highway with two triangles each");
    assert_eq!(colors_in(&drawing, [1000.0, 1040.0]), [[16, 16, 18]]);
    // It is turned, and lies to the other side of its place.
    assert_eq!(colors_in(&drawing, [1960.0, 2000.0]), [[66, 65, 66]]);
    let highest = drawing.heights.iter().copied().fold(f32::MIN, f32::max);
    assert!((highest - 5.0).abs() < f32::EPSILON);
    assert_eq!(drawing.corners.len(), drawing.heights.len());
}

#[test]
fn ground_ends_at_the_sea_and_not_in_a_hollow_on_land()
{
    let things = [Thing("beach", 40.0, [AT_SEA, 0.0, 0.0], 1), Thing("hollow", 40.0, [COAST + 1000.0, 0.0, 0.0], 1)];
    let game = Game::with(&part_of(&things), &map_pixels(half_a_sea));
    let drawing = city_part(&game, 1).expect("it is there").drawing;
    let at_sea_level = drawing.heights.iter().filter(|height| return (**height - SEA_LEVEL).abs() < 0.001).count();
    assert!(at_sea_level >= 4, "the beach is cut at the water");
    let hollow = colors_in(&drawing, [COAST + 1000.0, COAST + 1040.0]);
    assert_eq!(hollow.len(), 1, "the hollow is of one colour: {hollow:?}");
    let beach = colors_in(&drawing, [AT_SEA, AT_SEA + 40.0]);
    let blueness = |color: &[u8; 3]| return i32::from(color[2]) - i32::from(color[0]);
    let (dry, deep) = (beach.first().expect("land"), beach.last().expect("the ground of the sea"));
    assert!(blueness(dry) < 0 && blueness(deep) > 30, "from {dry:?} to {deep:?}");
}

#[test]
fn the_sea_is_drawn_around_the_land_and_over_what_is_written_on_it()
{
    // An inscription in the corner, which has the size of a word.
    let is_sea = |column: usize, row: usize| return half_a_sea(column, row) && !((420..460).contains(&column) && (480..500).contains(&row));
    let game = Game::with(&part_of(&[]), &map_pixels(is_sea));
    let part = city_part(&game, 0).expect("the sea");
    assert_eq!((part.parts, part.finest), (2, None));
    let sea = part.drawing;
    assert!(sea.heights.iter().all(|height| return *height < -100.0), "it lies below everything");
    // The colour of its pixels, not of the white that none of them has.
    assert!(sea.corners.iter().all(|corner| return corner.color == [32, 52, 74]), "{:?}", sea.corners.first());
    let twice_the_area: f32 = sea.triangles.iter().map(|corners| {
        let [first, second, third] = corners.map(|corner| return usize::try_from(corner).ok().and_then(|corner| return sea.corners.get(corner)).expect("a corner").place);
        return ((second[0] - first[0]) * (third[1] - first[1]) - (third[0] - first[0]) * (second[1] - first[1])).abs();
    }).sum();
    let squares = twice_the_area / 2.0 / (5808.0 * 5642.0) * (SQUARES * SQUARES) as f32;
    // It goes on for three squares below the land.
    assert!((squares - (BLOCKS * (BLOCKS / 2 + 3)) as f32).abs() < 10.0, "{squares} squares");
}

#[test]
fn a_part_that_ends_too_early_is_refused_and_so_is_one_that_is_not_there()
{
    let things = [Thing("sr_road_a01", 40.0, [1000.0, 0.0, 0.0], 0)];
    let [model, corners] = part_of(&things);
    assert!(CityModel::read(&model).is_ok());
    for length in 0..model.len()
    {
        assert!(model.get(..length).is_some_and(|start| return CityModel::read(start).is_err()), "{length} of {} bytes", model.len());
    }
    let pixels = map_pixels(half_a_sea);
    // Without some of its corners a strip is not drawn.
    let mut fewer = corners.clone();
    fewer.truncate(corners.len().saturating_sub(16));
    let game = Game::with(&[model.clone(), fewer], &pixels);
    assert_eq!(city_part(&game, 1).expect("the rest").drawing, MapDrawing::default());
    let game = Game::with(&[model, corners], &pixels);
    assert_eq!(city_part(&game, 2), Err("the city has 1 parts and no part 2".to_string()));
    assert!(city_part(&Game::default(), 0).is_err());
}

#[test]
fn a_patch_and_a_loose_file_come_before_the_other_archives()
{
    let street = |x: f32| return part_of(&[Thing("sr_road_a01", 40.0, [x, 0.0, 0.0], 0)]);
    let pixels = map_pixels(half_a_sea);
    let mut game = Game::with(&street(1000.0), &pixels);
    let left_of = |game: &Game| {
        let drawing = city_part(game, 1).expect("it is there").drawing;
        return drawing.corners.iter().map(|corner| return corner.place[0]).fold(f32::MAX, f32::min);
    };
    let first = city_identity(&game).expect("it has a city");
    assert_eq!(city_identity(&game), Ok(first.clone()));
    let [model, _] = street(1500.0);
    game.archives.insert("a_patch.vpp_pc".to_string(), packfile(4, &[("SR2_chunk042", "chunk_pc", &model)]));
    let patched = city_identity(&game).expect("it has a city");
    assert_ne!(patched, first);
    assert!((left_of(&game) - 1500.0).abs() < 0.01);
    let [model, _] = street(1800.0);
    game.loose.insert("sr2_chunk042.chunk_pc".to_string(), model);
    assert_ne!(city_identity(&game).expect("it has a city"), patched);
    assert!((left_of(&game) - 1800.0).abs() < 0.01);
}

/// A game with a street, a slope of grass, a shadow and the textures of the first two.
fn game_with_textures() -> Game
{
    let things = [
        Thing("sr_road_a01", 40.0, [1000.0, 0.0, 300.0], 0),
        Thing("house_SDW", 40.0, [1000.0, 0.0, 300.0], 0),
        Thing("slope", 40.0, [2000.0, 5.0, 300.0], 1),
    ];
    let mut game = Game::with(&part_of(&things), &map_pixels(half_a_sea));
    let own = pack(&[("CT_sr2pavement_01", [8, 8], 400, &[1; 40]), ("ds_shadow", [4, 4], 400, &[2; 8]), ("unused", [4, 4], 400, &[3; 8])]);
    let shared = pack(&[("su_grass_d", [4, 4], 402, &[4; 16])]);
    for (stem, (header, pixels)) in [("sr2_chunk042", own), ("sr2_alwaysload_user", shared)]
    {
        game.archives.insert(format!("{stem}.vpp_pc"), packfile(4, &[(stem, "peg_pc", &header), (stem, "g_peg_pc", &pixels)]));
    }
    return game;
}

#[test]
fn the_world_has_everything_in_its_place_seen_from_above()
{
    let world = city_world(&game_with_textures()).expect("it has a city");
    let names: Vec<(&str, &str)> = world.models.iter().map(|model| return (model.shape.as_str(), model.textures.as_str())).collect();
    assert_eq!(names, [("042.0", "042"), ("042.2", "042")], "without the shadow");
    // The first number grows to the right here and to the left in the game, and the second
    // one to the top.
    let street = world.models.first().expect("the street");
    assert!(street.middle.iter().zip([-1020.0, -300.0, 0.5]).all(|(own, wanted)| return (own - wanted).abs() < 0.01), "{:?}", street.middle);
    assert!((20.0..21.0).contains(&street.reach));
    assert_eq!(world.placed.len(), 2);
    assert!(world.water.iter().flat_map(|face| return face.corners).all(|corner| return (corner[2] - SEA_LEVEL).abs() < 0.001));
}

#[test]
fn a_shape_has_its_corners_once_and_lies_right_on_its_texture()
{
    let game = game_with_textures();
    let names = ["042.0", "042.2", "043.1"].map(str::to_string);
    let shapes = city_shapes(&game, &names, 0.0).expect("they are there");
    assert_eq!(shapes.len(), 2, "those of one part at a time");
    let street = shapes.first().expect("the street");
    assert_eq!(street.places, [[-1000.0, -300.0, 0.0], [-1040.0, -300.0, 0.0], [-1000.0, -340.0, 0.0], [-1040.0, -340.0, 0.0]]);
    assert_eq!(street.on_texture, [[0.0, 0.0], [1.0, 0.0], [0.0, 1.0], [1.0, 1.0]]);
    assert_eq!(street.faces.iter().map(|face| return face.corners).collect::<Vec<_>>(), [[0, 1, 2], [1, 2, 3]]);
    assert_eq!(street.surfaces.first().map(|surface| return surface.texture.as_str()), Some("ct_sr2pavement_01"));
    // Each half of the square is forty metres wide and long.
    let from_afar = |least: f32| return city_shapes(&game, &names, least).expect("they are there").first().map(|street| return (street.faces.len(), street.places.len()));
    assert_eq!([from_afar(50.0), from_afar(60.0)], [Some((2, 4)), Some((0, 0))]);
    assert!(city_shapes(&game, &["042.7".to_string()], 0.0).is_err());
    assert_eq!(city_shapes(&game, &[], 0.0), Ok(Vec::new()));
}

#[test]
fn a_part_brings_the_textures_that_are_seen_in_it_also_those_all_parts_share()
{
    let game = game_with_textures();
    let parts = city_textures(&game, &["042".to_string()]).expect("they are there");
    let textures = parts.first().expect("one part");
    let about: Vec<(&str, u32, usize, bool)> = textures.iter().map(|texture| return (texture.name.as_str(), texture.width, texture.sizes.len(), texture.is_open)).collect();
    assert_eq!(about, [("ct_sr2pavement_01", 8, 2, false), ("su_grass_d", 4, 1, true)]);
    assert!(city_textures(&game, &["777".to_string()]).is_err());
    let first = world_identity(&game).expect("it has a city");
    let mut other = game;
    other.loose.insert("sr2_chunk042.peg_pc".to_string(), Vec::new());
    assert_ne!(world_identity(&other).expect("it has a city"), first);
}

#[test]
fn names_say_what_a_surface_is()
{
    let of = |texture: &str, object: &str| return Surface::of_texture(texture).zip(ObjectKind::of(object)).map(|(surface, kind)| return surface.on(&kind));
    assert_eq!(of("DT_blacktop_D.tga", "parking01"), Some(Surface::Lot));
    assert_eq!(of("DT_blacktop_D.tga", "HWY_ramp"), Some(Surface::Highway));
    assert_eq!(of("asphalt_old.tga", "air_runway_02"), Some(Surface::Runway));
    assert_eq!(of("ter_conc_a.tga", "EL_track_12"), Some(Surface::Viaduct));
    assert_eq!(of("roof_red.tga", "house3SHDRM01"), Some(Surface::Building), "a shed is no shadow");
    assert_eq!(of("roof_red.tga", "CT_GateChinatownSDW"), None);
    assert_eq!(of("ds_water_wave.tga", "pond"), Some(Surface::Water));
    assert_eq!(of("ivy_wall.tga", "house"), None);
    assert!(is_drawn_from("sr2_chunk001.chunk_pc") && is_drawn_from("ui_map_world_city.g_peg_pc"));
    assert!(!is_drawn_from("sr2_chunk001_alt.chunk_pc") && !is_drawn_from("sr2_mp_lobby02.chunk_pc"));
}
