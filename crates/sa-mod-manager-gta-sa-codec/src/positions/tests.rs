use super::*;

mod burglary;
mod other_places;
mod real_data;
mod real_places;
mod reward_vehicles;
mod script_places;
mod shops;
mod vehicle_jobs;

const OYSTER: &str = "gta-sa.oyster-positions";
const SNAPSHOT: &str = "gta-sa.snapshot-positions";
const STUNT_JUMP: &str = "gta-sa.stunt-jump-positions";
const TAG: &str = "gta-sa.tag-positions";
const GYM: &str = "gta-sa.gym-positions";
const TERRITORY: &str = "gta-sa.territory-positions";
const TAG_FLAG: u32 = 0x0010_0000;

/// A command with its arguments, as the compiler writes them.
fn call(opcode: u16, arguments: &[Vec<u8>]) -> Vec<u8>
{
    return [opcode.to_le_bytes().to_vec(), arguments.concat()].concat();
}

fn float(value: f32) -> Vec<u8>
{
    return [&[6], value.to_le_bytes().as_slice()].concat();
}

fn global(number: u16) -> Vec<u8>
{
    return [&[2], number.strict_mul(4).to_le_bytes().as_slice()].concat();
}

fn byte(value: i8) -> Vec<u8>
{
    return [&[4], value.to_le_bytes().as_slice()].concat();
}

fn short(value: i16) -> Vec<u8>
{
    return [&[5], value.to_le_bytes().as_slice()].concat();
}

fn floats(values: &[f32]) -> Vec<u8>
{
    return values.iter().flat_map(|value| return float(*value)).collect();
}

fn in_order(codec_id: &str, read: ReadFile<'_>) -> Vec<[f64; 2]>
{
    let found = marker_positions(codec_id, read).expect("positions");
    assert_eq!(found.ids, Vec::<String>::new(), "the game names none of these");
    assert_eq!(found.ends, Vec::<Option<[f64; 2]>>::new(), "these end nowhere else");
    return found.positions;
}

/// The item ids with their places.
fn named(codec_id: &str, read: ReadFile<'_>) -> Vec<(String, [f64; 2])>
{
    let found = marker_positions(codec_id, read).expect("positions");
    assert_eq!(found.ids.len(), found.positions.len());
    return found.ids.into_iter().zip(found.positions).collect();
}

fn at(id: &str, x: f64, y: f64) -> (String, [f64; 2])
{
    return (id.to_string(), [x, y]);
}

fn refusal(codec_id: &str, read: ReadFile<'_>) -> String
{
    return marker_positions(codec_id, read).expect_err("refused").to_string();
}

#[test]
fn collectibles_keep_the_script_order_and_other_calls_are_skipped()
{
    let handle = |number| return global(number);
    let script = [
        vec![0x58, 0x09, 0x00],
        call(0x095A, &[floats(&[10.0, -20.5, 3.0]), handle(9)]),
        call(0x0958, &[floats(&[7.0, 8.0, 9.0]), handle(8)]),
        // The same opcode with an integer after the floats: not a pickup.
        call(0x095A, &[floats(&[1.0, 1.0, 1.0]), byte(0)]),
        call(0x095A, &[floats(&[-5.25, 6.0, 0.0]), handle(10)]),
        // Cut short at the end of the file.
        call(0x095A, &[floats(&[1.0, 1.0])]),
    ]
    .concat();
    let read = |path: &str| return (path == SCRIPT_FILE).then(|| return script.clone());
    assert_eq!(in_order(OYSTER, &read), vec![[10.0, -20.5], [-5.25, 6.0]]);
    assert_eq!(marker_positions(OYSTER, &read).expect("two oysters").heights, [Some(3.0), Some(0.0)]);
    assert_eq!(in_order(SNAPSHOT, &read), vec![[7.0, 8.0]]);
    assert_eq!(position_sources(OYSTER, &read).expect("sources"), vec![SCRIPT_FILE]);
    let error = refusal("gta-sa.horseshoe-positions", &read);
    assert_eq!(error, "`data/script/main.scm` creates no horseshoes");
}

#[test]
fn a_stunt_jump_leads_from_the_middle_of_its_start_box_to_that_of_its_landing_box()
{
    let jump = |numbers: &[f32; 15]| return call(0x0814, &[floats(numbers), short(500)]);
    let script = [
        jump(&[10.0, 20.0, 5.0, 2.0, 3.0, 4.0, 60.0, -20.0, 9.0, 8.0, 7.0, 6.0, 0.5, 0.5, 0.5]),
        // Its landing box reaches over the start.
        jump(&[-10.0, 20.0, 5.0, 2.0, 2.0, 2.0, -12.0, 21.0, 5.0, 20.0, 2.0, 4.0, 0.5, 0.5, 0.5]),
        // This one only seen from above: the landing is on a roof.
        jump(&[-10.0, 20.0, 5.0, 2.0, 2.0, 2.0, -12.0, 21.0, 30.0, 20.0, 2.0, 4.0, 0.5, 0.5, 0.5]),
    ]
    .concat();
    let read = |path: &str| return (path == SCRIPT_FILE).then(|| return script.clone());
    let found = marker_positions(STUNT_JUMP, &read).expect("three jumps");
    assert_eq!(found.positions, [[10.0, 20.0], [-10.0, 20.0], [-10.0, 20.0]]);
    assert_eq!(found.ends, [Some([60.0, -20.0]), None, Some([-12.0, 21.0])]);
    assert_eq!(found.heights, Vec::<Option<f64>>::new());
    let empty = |_: &str| return Some(Vec::new());
    assert_eq!(refusal(STUNT_JUMP, &empty), "`data/script/main.scm` creates no stunt jumps");
}

/// A level with one definition file, two placement files and a zone file.
/// `flags` are the flags of the model `spray`.
fn level(path: &str, flags: u32) -> Option<Vec<u8>>
{
    let text = match path
    {
        "data/gta.dat" =>
        {
            "# level\nIDE DATA\\A.IDE\nIPL DATA\\TWO.IPL\nIPL DATA\\ONE.IPL\n".to_string()
        }
        "DATA/A.IDE" => format!("objs\n7, spray, txd, 50, {flags}\n8, wall, txd, 50, 4\nend\n"),
        "DATA/ONE.IPL" => "inst\n7, spray, 0, 1.5, 2.5, 3, 0, 0, 0, 1, -1\nend\ncull\n7, 9, 9, 9, 9\nend\n\
             enex\n30, 40, 5, 0, 1, 1, 8, 31, 41, 5, 0, 0, 4, \"GYM2\", 0, 2, 0, 24\n\
             300, -30, 1000, 0, 1, 1, 8, 1, 1, 5, 0, 1, 8, \"SHOP1\", 4, 2, 0, 24\n\
             300, -90, 1000, 0, 1, 1, 8, 1, 1, 5, 0, 4, 8, \"SHOP2\", 4, 2, 0, 24\nend\n"
            .to_string(),
        "DATA/TWO.IPL" => "inst\n8, wall, 0, 9, 9, 9, 0, 0, 0, 1, -1\n\
             7, spray, 0, -4, 6, 3, 0, 0, 0, 1, -1\nend\n\
             enex\n10, 20, 5, 0, 1, 1, 8, 11, 21, 5, 0, 0, 4, \"GYM1\", 0, 2, 0, 24\n\
             99, 99, 1000, 0, 1, 1, 8, 1, 1, 5, 0, 5, 1, \"GYM1\", 4, 2, 0, 24\n\
             50, 60, 5, 0, 1, 1, 8, 1, 1, 5, 0, 0, 4, \"GYM3\", 0, 2, 0, 24\n\
             51, 61, 5, 0, 1, 1, 8, 1, 1, 5, 0, 0, 4, \"GYM3\", 0, 2, 0, 24\n\
             70, 80, 5, 0, 1, 1, 8, 1, 1, 5, 0, 0, 4, \"SHOP2\", 0, 2, 0, 24\n\
             71, 81, 5, 0, 1, 1, 8, 1, 1, 5, 0, 0, 4, \"SHOP2\", 0, 2, 0, 24\nend\n"
            .to_string(),
        "data/info.zon" =>
        {
            "zone\nPARK1, 0, -100.5, 200, 0, 300.5, 400, 200, 1, PARK\nbroken, 0, 1\nend\n".to_string()
        }
        _ => return None,
    };
    return Some(text.into_bytes());
}

#[test]
fn tag_positions_follow_the_level_file_and_the_model_flag()
{
    let read = |path: &str| return level(path, TAG_FLAG | 4);
    assert_eq!(in_order(TAG, &read), vec![[-4.0, 6.0], [1.5, 2.5]]);
    assert_eq!(
        position_sources(TAG, &read).expect("sources"),
        vec!["data/gta.dat", "DATA/A.IDE", "DATA/TWO.IPL", "DATA/ONE.IPL"]
    );
}

#[test]
fn what_the_game_puts_on_the_ground_has_no_height()
{
    let script = [call(0x095A, &[floats(&[10.0, 20.0, -100.0]), global(9)]), call(0x095A, &[floats(&[1.0, 2.0, -60.5]), global(10)])].concat();
    let read = |path: &str| return (path == SCRIPT_FILE).then(|| return script.clone());
    assert_eq!(marker_positions(OYSTER, &read).expect("two oysters").heights, [None, Some(-60.5)]);
}

#[test]
fn a_gym_is_at_its_only_door_outside()
{
    let read = |path: &str| return level(path, 4);
    let expected = vec![at("gym-los-santos", 10.0, 20.0), at("gym-san-fierro", 30.0, 40.0)];
    assert_eq!(named(GYM, &read), expected, "two doors of GYM3 leave its place unknown");
    assert_eq!(
        position_sources(GYM, &read).expect("sources"),
        vec!["data/gta.dat", "DATA/TWO.IPL", "DATA/ONE.IPL"]
    );
}

#[test]
fn doors_are_numbered_in_the_order_the_level_file_loads_them()
{
    const DOOR: &str = "gta-sa.door-positions";
    let read = |path: &str| return level(path, 4);
    let doors = in_order(DOOR, &read);
    assert_eq!(doors.len(), 9);
    assert_eq!(doors.first(), Some(&[10.0, 20.0]), "TWO.IPL is listed first");
    assert_eq!(doors.get(6), Some(&[30.0, 40.0]));
    assert_eq!(
        position_sources(DOOR, &read).expect("sources"),
        vec!["data/gta.dat", "DATA/TWO.IPL", "DATA/ONE.IPL"]
    );
    let without = |path: &str| {
        return Some(if path == "data/gta.dat" { b"IPL DATA\\NO.IPL".to_vec() } else { Vec::new() });
    };
    assert!(refusal(DOOR, &without).contains("has a door"));
}

#[test]
fn the_shooting_range_is_at_a_door_of_a_shop_that_has_one()
{
    let array = |first: u16| {
        let bytes = [first.strict_mul(4).to_le_bytes(), 400u16.to_le_bytes()].concat();
        return [&[7], bytes.as_slice(), &[2, 0x80]].concat();
    };
    let set = |number, value| return call(0x0005, &[global(number), float(value)]);
    let script = [
        call(0x03A4, &[label("SHOOT")]),
        call(
            0x00FF,
            &[global(3), array(10), array(12), array(14), floats(&[20.0, 20.0, 10.0]), byte(0)],
        ),
        // The first range is in SHOP1, which no door outside leads to.
        [set(10, 302.0), set(12, -33.0), set(14, 1001.0)].concat(),
        [set(11, 302.0), set(13, -87.0), set(15, 1001.0)].concat(),
    ]
    .concat();
    let read = |path: &str| {
        return if path == SCRIPT_FILE { Some(script.clone()) } else { level(path, 4) };
    };
    let expected = ["pistol", "micro-smg", "shotgun", "ak-47"].map(|id| return at(id, 70.0, 80.0));
    assert_eq!(named("gta-sa.shooting-range-positions", &read), expected);
}

#[test]
fn a_territory_is_at_the_centre_of_its_zone()
{
    let read = |path: &str| return level(path, 4);
    assert_eq!(named(TERRITORY, &read), vec![at("park1", 100.0, 300.0)]);
    assert_eq!(position_sources(TERRITORY, &read).expect("sources"), vec!["data/info.zon"]);
}

#[test]
fn an_install_without_the_items_is_refused_with_the_reason()
{
    let nothing = |_: &str| return None;
    let error = refusal(TAG, &nothing);
    assert!(error.contains("no readable `data/gta.dat`"), "{error}");
    let error = refusal(OYSTER, &nothing);
    assert!(error.contains("no readable `data/script/main.scm`"), "{error}");
    let error = refusal(TAG, &|path| return level(path, 4));
    assert!(error.contains("is a gang tag"), "{error}");
    let error = refusal(TAG, &|path| {
        return level(path, TAG_FLAG).filter(|_| return path != "DATA/ONE.IPL");
    });
    assert!(error.contains("no readable `DATA/ONE.IPL`"), "{error}");
    let error = refusal("gta-sa.seventh-positions", &nothing);
    assert!(error.contains("names no collectible") && error.contains(TAG), "{error}");
    let empty = |_: &str| return Some(Vec::new());
    let error = refusal("gta-sa.asset-positions", &empty);
    assert_eq!(
        error,
        "codec `gta-sa.asset-positions` finds none of its places in `data/script/main.scm`, \
         `data/script/script.img`"
    );
}

/// A text key of up to seven characters.
fn label(text: &str) -> Vec<u8>
{
    let mut bytes = vec![0; 9];
    for (slot, byte) in bytes.iter_mut().zip([&[9], text.as_bytes()].concat())
    {
        *slot = byte;
    }
    return bytes;
}
