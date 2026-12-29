use super::pickups::pickups;
use super::script_positions::{PIGEON_MODEL, most_wanted, pigeons, stunt_jumps};
use super::*;
use crate::test_files::{
    A8R8G8B8, MemoryFiles, TEST_KEY, TestScript, TestTexture, dictionary, image_archive,
};

const TILES: &str = "pc/models/cdimages/radar.img";
const QUARTERS: &str = "pc/textures/frontend_360.wtd";
const SCRIPTS: &str = "common/data/cdimages/script.img";
const RED: [u8; 3] = [200, 0, 0];
const GREEN: [u8; 3] = [0, 180, 0];
const BLUE: [u8; 3] = [0, 0, 160];

fn test_cipher() -> Result<ArchiveCipher, CodecError>
{
    return Ok(ArchiveCipher::from_key(&TEST_KEY));
}

fn no_cipher() -> Result<ArchiveCipher, CodecError>
{
    return Err(CodecError::new("no key"));
}

fn pixel(image: &crate::MapImage, x: usize, y: usize) -> [u8; 4]
{
    let start = (y * image.width as usize + x) * 4;
    return image
        .rgba
        .get(start..start + 4)
        .and_then(|bytes| bytes.try_into().ok())
        .expect("pixel inside the image");
}

fn opaque([red, green, blue]: [u8; 3]) -> [u8; 4]
{
    return [red, green, blue, 255];
}

fn quarters(side: u16) -> Vec<u8>
{
    // Stored out of order, like the shipped dictionary.
    return dictionary(&[
        TestTexture::solid("map3", side, BLUE),
        TestTexture::solid("mapcursor1", 4, RED),
        TestTexture::solid("map2", side, GREEN),
        TestTexture::solid("map4", side, [90, 90, 90]),
        TestTexture::solid("map1", side, RED),
    ]);
}

fn tiles(side: u16, encrypted: bool) -> Vec<u8>
{
    return image_archive(
        &[
            ("radar14.wtd", dictionary(&[TestTexture::solid("radar14", side, BLUE)])),
            ("fradar14.wtd", dictionary(&[TestTexture::solid("fradar14", side, RED)])),
            ("fradar100.wtd", dictionary(&[TestTexture::solid("fradar100", side, GREEN)])),
        ],
        encrypted,
    );
}

fn open(files: &MemoryFiles) -> PauseMap
{
    return PauseMap::open_with(files, test_cipher)
        .expect("the map textures read")
        .expect("the install has a map");
}

#[test]
fn close_zoom_tiles_land_in_their_grid_cells_and_open_sea_is_black()
{
    let files = MemoryFiles::default().with(TILES, tiles(8, true));

    let map = open(&files);
    let image = map.decode(&files, 4096).expect("decode");

    assert_eq!((map.path(), map.side()), (TILES, 96));
    assert_eq!((image.width, image.height), (96, 96));
    // Tile 14 is column 2 of row 1, tile 100 column 4 of row 8.
    assert_eq!(pixel(&image, 16, 8), opaque(RED));
    assert_eq!(pixel(&image, 23, 15), opaque(RED));
    assert_eq!(pixel(&image, 24, 15), [0, 0, 0, 255]);
    assert_eq!(pixel(&image, 32, 64), opaque(GREEN));
    assert_eq!(pixel(&image, 0, 0), [0, 0, 0, 255]);
}

#[test]
fn a_smaller_image_is_the_mean_of_the_full_one()
{
    let mut textured = TestTexture::solid("fradar0", 8, [0, 0, 0]);
    // The first pixel of every 2x2 group is white.
    for (index, pixel) in textured.data.chunks_exact_mut(4).enumerate()
    {
        if index % 2 == 0 && (index / 8) % 2 == 0
        {
            pixel.copy_from_slice(&[255, 255, 255, 255]);
        }
    }
    textured.name = "fradar00";
    let files = MemoryFiles::default()
        .with(TILES, image_archive(&[("fradar00.wtd", dictionary(&[textured]))], false));

    let image = open(&files).decode(&files, 50).expect("decode");

    assert_eq!(image.width, 48);
    assert_eq!(pixel(&image, 0, 0), [63, 63, 63, 255]);
    assert_eq!(pixel(&image, 3, 3), [63, 63, 63, 255]);
    assert_eq!(pixel(&image, 4, 0), [0, 0, 0, 255]);
}

#[test]
fn the_sharper_texture_set_is_chosen()
{
    let both = |quarter_side: u16| {
        return MemoryFiles::default()
            .with(TILES, tiles(8, false))
            .with(QUARTERS, quarters(quarter_side));
    };

    assert_eq!(open(&both(16)).path(), TILES);
    let files = both(64);
    let map = open(&files);
    let image = map.decode(&files, 128).expect("decode");

    assert_eq!((map.path(), map.side()), (QUARTERS, 128));
    assert_eq!(pixel(&image, 0, 0), opaque(RED));
    assert_eq!(pixel(&image, 64, 0), opaque(GREEN));
    assert_eq!(pixel(&image, 0, 64), opaque(BLUE));
    assert_eq!(pixel(&image, 127, 127), opaque([90, 90, 90]));
}

#[test]
fn unreadable_tiles_fall_back_to_the_quarters_and_say_why()
{
    let files = MemoryFiles::default()
        .with(TILES, tiles(8, true))
        .with(QUARTERS, quarters(4));

    let map = PauseMap::open_with(&files, no_cipher)
        .expect("the quarters read")
        .expect("the install has a map");

    assert_eq!(map.path(), QUARTERS);
    assert_eq!(
        map.skipped().map(ToString::to_string).as_deref(),
        Some("read archive `pc/models/cdimages/radar.img`: no key")
    );
}

#[test]
fn an_install_without_map_textures_has_no_map()
{
    let map = PauseMap::open_with(&MemoryFiles::default(), test_cipher).expect("nothing to read");

    assert!(map.is_none());
}

#[test]
fn the_update_folder_replaces_the_base_file()
{
    let files = MemoryFiles::default()
        .with(QUARTERS, quarters(4))
        .with("update/pc/textures/frontend_360.wtd", quarters(8));

    let map = open(&files);

    assert_eq!((map.path(), map.side()), ("update/pc/textures/frontend_360.wtd", 16));
}

#[test]
fn a_large_texture_is_read_in_small_steps()
{
    // 1 MB of noise a quarter, so the file itself is large too.
    let mut state = 1u32;
    let mut noisy = TestTexture::solid("map1", 512, [0, 0, 0]);
    for byte in &mut noisy.data
    {
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        *byte = (state >> 24) as u8;
    }
    let expected = noisy.data.get(..4).map(<[u8]>::to_vec).expect("first pixel");
    noisy.format = A8R8G8B8;
    let textures = [
        noisy,
        TestTexture::solid("map2", 512, GREEN),
        TestTexture::solid("map3", 512, BLUE),
        TestTexture::solid("map4", 512, RED),
    ];
    let files = MemoryFiles::default().with(QUARTERS, dictionary(&textures));

    let image = open(&files).decode(&files, 1024).expect("decode");

    assert!(files.largest_read.get() <= 64 * 1024, "{}", files.largest_read.get());
    let alpha = u32::from(expected[3]);
    let shown = |channel: usize| (u32::from(expected[channel]) * alpha / 255) as u8;
    assert_eq!(pixel(&image, 2, 2), [shown(2), shown(1), shown(0), 255]);
    assert_eq!(pixel(&image, 1021, 1021), opaque(RED));
}

#[test]
fn quarters_move_inwards_over_their_black_seam()
{
    const BLACK: [u8; 3] = [0, 0, 0];
    // The shipped shape: the two rows and columns at the middle of the map are
    // black, and next to them lies the picture of the map's middle.
    let quarter = |name: &'static str, color: [u8; 3], [right, below]: [bool; 2]| {
        let mut texture = TestTexture::solid(name, 512, color);
        let outside = |place: usize, far: bool| if far { place < 2 } else { place >= 510 };
        for (index, pixel) in texture.data.chunks_exact_mut(4).enumerate()
        {
            if outside(index % 512, right) || outside(index / 512, below)
            {
                pixel.copy_from_slice(&[0, 0, 0, 255]);
            }
        }
        return texture;
    };
    let files = MemoryFiles::default().with(
        QUARTERS,
        dictionary(&[
            quarter("map1", RED, [false, false]),
            quarter("map2", GREEN, [true, false]),
            quarter("map3", BLUE, [false, true]),
            quarter("map4", RED, [true, true]),
        ]),
    );

    let image = open(&files).decode(&files, 1024).expect("decode");
    let half = open(&files).decode(&files, 512).expect("decode at half size");

    for (x, y, color) in [
        (511, 511, RED), (512, 511, GREEN), (511, 512, BLUE), (512, 512, RED),
        (2, 2, RED), (1021, 2, GREEN), (2, 1021, BLUE), (1021, 1021, RED),
        (1, 300, BLACK), (300, 1, BLACK), (1022, 300, BLACK), (300, 1022, BLACK),
    ]
    {
        assert_eq!(pixel(&image, x, y), opaque(color), "({x}, {y})");
        assert_eq!(pixel(&half, x / 2, y / 2), opaque(color), "half size ({x}, {y})");
    }
}

fn script_files(name: &str, script: TestScript) -> MemoryFiles
{
    let archive = image_archive(&[("other.sco", vec![0; 30]), (name, script.compiled(true))], true);
    return MemoryFiles::default().with(SCRIPTS, archive);
}

fn scripts(files: &MemoryFiles) -> Scripts<'_, MemoryFiles>
{
    return Scripts::open_with(files, Edition::Base, ArchiveCipher::from_key(&TEST_KEY))
        .expect("open the archive");
}

fn point_store(script: TestScript, [x, y]: [f32; 2], index: i8, array: i16) -> TestScript
{
    return script
        .coordinate(x)
        .coordinate(y)
        .coordinate(7.25)
        .small(3)
        .element(index, 3, array)
        .op(53, &[]);
}

/// The registering loop: five points and the reward of jump `LocalVar(8)`.
fn register_jumps(script: TestScript, arrays: [i16; 5]) -> TestScript
{
    let index = |script: TestScript| script.local(8).op(49, &[]);
    let looped = arrays.into_iter().fold(script, |script, array| {
        return index(script.small(3))
            .small(3)
            .local(array)
            .op(65, &[])
            .op(52, &[]);
    });
    return index(looped).native(16);
}

#[test]
fn a_stunt_jump_goes_from_the_middle_of_its_take_off_zone_to_that_of_its_landing_zone()
{
    let mut script = TestScript::default();
    script = point_store(script, [-20.5, 8.0], 1, 212);
    script = point_store(script, [100.0, -40.0], 0, 61);
    script = point_store(script, [-30.5, 4.0], 1, 61);
    script = point_store(script, [110.0, -50.0], 0, 212);
    for (index, x) in [(0, 200.0), (1, -80.0)]
    {
        script = point_store(script, [x, 10.0], index, 514);
        script = point_store(script, [x + 10.0, 30.0], index, 665);
        script = point_store(script, [900.0, 900.0], index, 363);
    }
    let files = script_files("stunt.sco", register_jumps(script, [61, 212, 514, 665, 363]));

    let jumps = stunt_jumps(&scripts(&files));

    let first = Span { start: [105.0, -45.0], end: [205.0, 20.0] };
    let second = Span { start: [-25.5, 6.0], end: [-75.0, 20.0] };
    assert_eq!(jumps, Ok(ItemPlaces::Spans(vec![first, second])));
}

#[test]
fn a_stunt_jump_without_a_landing_zone_is_refused()
{
    let mut script = TestScript::default();
    script = point_store(script, [1.0, 1.0], 0, 61);
    script = point_store(script, [2.0, 2.0], 0, 212);
    script = point_store(script, [3.0, 3.0], 0, 514);
    let files = script_files("stunt.sco", register_jumps(script, [61, 212, 514, 665, 363]));

    let error = stunt_jumps(&scripts(&files)).expect_err("half a zone is none");

    assert_eq!(error.to_string(), "`stunt.sco` has no landing zone for jump 0");
}

#[test]
fn stunt_jumps_with_a_gap_in_their_numbers_are_refused()
{
    let mut script = TestScript::default();
    script = point_store(script, [1.0, 1.0], 1, 61);
    script = point_store(script, [2.0, 2.0], 1, 212);
    let files = script_files("stunt.sco", register_jumps(script, [61, 212, 514, 665, 363]));

    let error = stunt_jumps(&scripts(&files))
        .expect_err("jump 0 is missing");

    assert_eq!(error.to_string(), "`stunt.sco` has no take-off zone for jump 0");
}

fn create_pickup(script: TestScript, model: i32, [x, y]: [f32; 2]) -> TestScript
{
    return script
        .op(41, &model.to_le_bytes())
        .small(3)
        .local(277)
        .op(76, &[])
        .coordinate(x)
        .coordinate(y)
        .coordinate(9.5)
        .coordinate(0.0)
        .coordinate(0.0)
        .coordinate(12.5)
        .element(0, 1, 278)
        .native(10);
}

#[test]
fn pigeons_are_the_pickups_with_the_pigeon_model_in_creation_order()
{
    let mut script = TestScript::default();
    script = create_pickup(script, PIGEON_MODEL, [746.5, -2096.0]);
    script = create_pickup(script, 1234, [1.0, 2.0]);
    script = create_pickup(script, PIGEON_MODEL, [-3.0, 4.25]);
    let files = script_files("initial.sco", script);

    let positions = pigeons(&scripts(&files));

    assert_eq!(positions, Ok(ItemPlaces::Raised(vec![([746.5, -2096.0], Some(9.5)), ([-3.0, 4.25], Some(9.5))])));
}

/// A pickup whose model is on the stack already.
fn create_weapon(script: TestScript, rounds: i8, [x, y]: [f32; 2]) -> TestScript
{
    return script
        .small(15)
        .small(rounds)
        .coordinate(x)
        .coordinate(y)
        .coordinate(9.5)
        .coordinate(0.0)
        .coordinate(0.0)
        .coordinate(12.5)
        .element(0, 1, 278)
        .native_named(0x675E_5940, 10);
}

#[test]
fn a_pickup_has_the_weapon_that_the_script_asked_a_model_for()
{
    // The model of a weapon is what a function works out from its number.
    let (mut script, model_of) = TestScript::default().function(1, |body| return body);
    let weapon = |script: TestScript, number: i8| return script.small(number).call(model_of).local(5).op(76, &[]).small(1).op(1, &[]);
    script = create_weapon(weapon(script, 14), 30, [1.0, 2.0]);
    script = create_weapon(script.op(41, &0x3FC6_2578_i32.to_le_bytes()), 2, [3.0, 4.0]);
    script = create_weapon(script.op(41, &0x972D_AA10_u32.to_le_bytes()), 0, [5.0, 6.0]);
    script = create_weapon(script.op(41, &PIGEON_MODEL.to_le_bytes()), 3, [7.0, 8.0]);
    script = create_weapon(weapon(script, 3), 0, [9.0, 10.0]);
    let files = script_files("initial.sco", script);

    let found = pickups(&scripts(&files));

    let told = |kind, place, name: &'static str, note: Option<&str>| return Told { kind, place, height: Some(9.5), name: name.into(), note: note.map(str::to_string) };
    assert_eq!(
        found,
        Ok(ItemPlaces::Told(vec![
            told("weapon", [1.0, 2.0], "Assault rifle", Some("30 rounds")),
            told("first-aid", [3.0, 4.0], "First aid", None),
            told("armour", [5.0, 6.0], "Body armour", None),
            told("weapon", [9.0, 10.0], "Knife", None),
        ]))
    );
}

#[test]
fn a_script_that_creates_none_is_a_reason()
{
    let files = script_files("initial.sco", create_pickup(TestScript::default(), PIGEON_MODEL, [1.0, 2.0]));
    let reason = pickups(&scripts(&files)).expect_err("no weapons").to_string();
    assert_eq!(reason, "`initial.sco` creates no weapons, first aid or armour");
}

#[test]
fn a_computed_pigeon_position_is_refused_instead_of_guessed()
{
    let script = TestScript::default()
        .op(41, &PIGEON_MODEL.to_le_bytes())
        .small(3)
        .small(0)
        .local(5)
        .op(49, &[])
        .coordinate(1.0)
        .coordinate(1.0)
        .coordinate(0.0)
        .coordinate(0.0)
        .coordinate(0.0)
        .element(0, 1, 278)
        .native(10);
    let files = script_files("initial.sco", script);

    let error = pigeons(&scripts(&files))
        .expect_err("the position is not constant");

    assert_eq!(error.to_string(), "`initial.sco` computes the position of pigeon 0");
}

fn police_record(script: TestScript, record: i8, [x, y]: [f32; 2]) -> TestScript
{
    let address = |script: TestScript| {
        return script
            .text("PDB_ADDR_0")
            .coordinate(x)
            .coordinate(y)
            .coordinate(3.5);
    };
    let named = script.small(record).text("PD_SURNAME").text("PD_FIRST");
    return address(address(named))
        .short(1400)
        .small(24)
        .small(12)
        .op(46, &0x1db3u32.to_le_bytes());
}

#[test]
fn most_wanted_addresses_follow_the_police_records()
{
    // Record 0 is a contact; the most wanted are records 1 to 30.
    let script = (0i8..=31).rev().fold(TestScript::default(), |script, record| {
        return police_record(script, record, [f32::from(record), -10.5]);
    });
    let files = script_files("main.sco", script);

    let positions = most_wanted(&scripts(&files))
        .expect("every record has an address");
    let ItemPlaces::Listed(positions) = positions else
    {
        panic!("the police database has an order, not ids");
    };

    assert_eq!(positions.len(), 30);
    assert_eq!(positions.first(), Some(&[1.0, -10.5]));
    assert_eq!(positions.last(), Some(&[30.0, -10.5]));
}

#[test]
fn a_missing_police_record_is_reported()
{
    let files = script_files("main.sco", police_record(TestScript::default(), 1, [5.0, 5.0]));

    let error = most_wanted(&scripts(&files))
        .expect_err("record 2 is missing");

    assert_eq!(error.to_string(), "`main.sco` has no address for police record 2");
}
