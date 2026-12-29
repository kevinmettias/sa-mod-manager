//! Putting a vehicle into one of the places of a garage.
//!
//! A place holds more than the model: where the vehicle stands and which way, its parts, its
//! paint and the flags of its handling. They all belong to one vehicle, so a new model takes
//! the ones along that the game itself writes for a vehicle fresh from the street.

use super::address::resolve;
use super::layout::{SaSaveFile, read_f32};
use super::schema::address_index;
use crate::prelude::*;

const GARAGE_BLOCK: usize = 3;
const GARAGES: usize = 50;
const HOUSES: usize = 20;
const PLACES: usize = 4;

/// The kind of garage that each of the twenty groups of places belongs to. *Verified* for the
/// groups 0, 10 and 12, whose vehicles stand in the garages of these kinds; the kinds follow
/// each other as the groups do.
const KIND_OF_HOUSE: [&str; HOUSES] = [
    "16", "17", "18", "24", "25", "26", "27", "28", "29", "30", "31", "32", "33", "34", "35", "39", "40", "41", "42", "45",
];
/// The hangar in the desert, the only one that takes aircraft.
const HANGAR: usize = 19;

/// Vehicles that stand in no garage: trains, trams, boats, trailers, the toys that are flown
/// and driven by remote control, and the two largest aircraft.
const NOT_KEPT: [u16; 33] = [
    430, 435, 441, 446, 449, 450, 452, 453, 454, 464, 465, 472, 473, 484, 493, 501, 537, 538, 564, 569, 570,
    577, 584, 590, 591, 592, 594, 595, 606, 607, 608, 610, 611,
];
const FIRST_VEHICLE: u16 = 400;
const LAST_VEHICLE: u16 = 611;
const AIRCRAFT: [u16; 19] = [
    417, 425, 447, 460, 469, 476, 487, 488, 497, 511, 512, 513, 519, 520, 539, 548, 553, 563, 593,
];

/// `handlingFlags` of `handling.cfg` for the models that have any. *Verified*: a vehicle that
/// the game put into a garage has these in its record, with those of its own parts added.
const HANDLING: [(u16, u32); 144] = [
    (400, 0x0050_0002), (401, 0x1), (402, 0x1020_0000), (403, 0x200), (405, 0x0040_0000),
    (406, 0x0134_0201), (408, 0x200), (409, 0x1040_0001), (411, 0x00C0_4000), (412, 0x0241_0008),
    (413, 0x1), (415, 0x0020_8000), (416, 0x4), (417, 0x0040_0000), (419, 0x1000_0000), (420, 0x0020_0000),
    (421, 0x1040_0000), (422, 0x0010_4004), (423, 0x2), (424, 0x0030_8200), (425, 0x0040_0000),
    (426, 0x1020_0008), (428, 0x4), (429, 0x0020_0000), (432, 0x0030_8840), (433, 0x0010_0000),
    (434, 0x8000), (437, 0x0020_0000), (439, 0x4), (443, 0x0044_0000), (444, 0x0130_0045),
    (445, 0x0040_0000), (447, 0x0040_0000), (451, 0x00C0_8401), (456, 0x1), (457, 0x8804), (459, 0x1),
    (466, 0x1080_0002), (467, 0x1080_0000), (469, 0x0040_0000), (470, 0x0030_0000), (471, 0x205),
    (474, 0x1), (475, 0x1000_0006), (476, 0x0040_0020), (477, 0x00C0_0000), (478, 0x1000_0006), (479, 0x1),
    (482, 0x0040_0000), (483, 0x0040_0000), (485, 0x4), (486, 0x0034_0220), (487, 0x0040_0000),
    (488, 0x0040_0000), (489, 0x0010_0004), (490, 0x0050_0000), (491, 0x1000_0000), (492, 0x1000_0001),
    (494, 0x00C0_0000), (495, 0x0031_8800), (496, 0x00C0_0000), (497, 0x0040_0000), (498, 0x201),
    (499, 0x1), (502, 0x00C0_0000), (503, 0x00C0_0000), (504, 0x1080_0200), (505, 0x0010_0004),
    (506, 0x0020_8000), (507, 0x1040_0000), (508, 0x1), (510, 0x2), (511, 0x0040_0000), (512, 0x0040_0020),
    (513, 0x0040_0020), (514, 0x0100_0001), (515, 0x200), (516, 0x0040_0000), (517, 0x1040_0000),
    (518, 0x4), (519, 0x0040_0000), (520, 0x0040_0000), (522, 0x2), (524, 0x0004_0200), (525, 0x0114_8200),
    (526, 0x4), (527, 0x2), (530, 0x0104_0024), (531, 0x0134_0005), (532, 0x20), (534, 0x0241_0000),
    (535, 0x0201_0000), (536, 0x1201_0000), (539, 0x0040_0040), (540, 0x2), (541, 0x0020_4000),
    (542, 0x1000_8004), (543, 0x0010_4004), (545, 0x0080_0000), (546, 0x2), (548, 0x0040_0000), (549, 0x4),
    (550, 0x1), (551, 0x0040_0001), (553, 0x0040_0020), (554, 0x0050_4400), (556, 0x0130_0045),
    (557, 0x0130_0045), (558, 0x0400_0001), (559, 0x0400_0000), (560, 0x0400_0002), (561, 0x0400_0000),
    (562, 0x0400_0001), (563, 0x0040_0000), (565, 0x0400_0001), (566, 0x1201_0000), (567, 0x0201_0000),
    (568, 0x0030_8400), (571, 0x0030_8201), (572, 0x0130_8001), (573, 0x0130_0005), (574, 0x0130_8201),
    (575, 0x0201_2100), (576, 0x0201_0000), (578, 0x200), (579, 0x4404), (580, 0x0040_0000), (582, 0x2),
    (583, 0x0030_8200), (585, 0x0040_0000), (588, 0x201), (589, 0x00C0_0000), (593, 0x0040_0000),
    (596, 0x1020_0008), (597, 0x1020_0008), (598, 0x1020_0008), (599, 0x0030_8800), (600, 0x0010_4004),
    (601, 0x0100_0000), (602, 0x0020_0000), (603, 0x0020_0000), (604, 0x1080_0002), (605, 0x0010_4004),
    (609, 0x201),
];

/// The parts, each the number that stands for none.
const PARTS: usize = 15;
const NO_PART: &str = "65535";
const NONE: &str = "255";
const WHITE: &str = "1";
const RADIO_OFF: &str = "13";

/// Two vehicles nearer to each other than this stand in one another.
const LEAST_APART: f32 = 2.2;
/// Above the floor, as high as the vehicles that the game puts away stand at least.
const ABOVE_FLOOR: f32 = 0.8;
/// How far from the middle a vehicle stands, as a share of the side: two of them fit beside
/// each other in the smallest garage.
const BESIDE: f32 = 0.3;
/// A garage longer than this has room for one vehicle behind another.
const LONG_GARAGE: f32 = 12.0;

/// What has to be written along with these edits, before them: all that belongs to a vehicle
/// whose model changes.
pub(super) fn with_their_vehicles(save: &SaSaveFile, edits: &[(String, String)]) -> Result<Vec<(String, String)>, AppError>
{
    let mut along: Vec<(String, String)> = Vec::new();
    let mut others = Others::default();
    for (address, value) in edits
    {
        others.leaving.extend(place_of_model(address)?.filter(|_| return value.trim() == "0"));
    }
    for (address, value) in edits
    {
        let Some(place) = place_of_model(address)? else
        {
            continue;
        };
        let held = number(save, place, "model")?;
        let model: u16 = value.trim().parse().map_err(|_| return refused(&format!("`{value}` is no model of a vehicle")))?;
        if model == held || model == 0
        {
            continue;
        }
        let house = place.checked_rem(HOUSES).unwrap_or(0);
        require_fit(model, house)?;
        let mut set = |name: &str, value: &str| along.push((format!("stored_car.{place}.{name}"), value.to_string()));
        for part in 0..PARTS
        {
            set(&format!("mod.{part}"), NO_PART);
        }
        let flags = HANDLING.iter().find(|(of, _)| return *of == model).map_or(0, |(_, flags)| return *flags);
        set("handling_flags", &flags.to_string());
        for (name, value) in [("proof", "0"), ("part_flags", "0"), ("variation_1", NONE), ("variation_2", NONE), ("bomb_type", "0"), ("paintjob", NONE), ("nitrous_count", "0")]
        {
            set(name, value);
        }
        if held == 0
        {
            let Spot { at: [x, y, z], ahead } = free_spot(save, house, &others)?;
            others.coming.push((house, [x, y]));
            for (name, value) in [("x", x), ("y", y), ("z", z)]
            {
                set(name, &value.to_string());
            }
            for (name, value) in [("rotation_1", ahead[0]), ("rotation_2", ahead[1]), ("rotation_3", 0)]
            {
                set(name, &value.to_string());
            }
            for (name, value) in [("primary_color", WHITE), ("secondary_color", WHITE), ("tertiary_color", "0"), ("quaternary_color", "0"), ("radio_station", RADIO_OFF)]
            {
                set(name, value);
            }
        }
    }
    return Ok(along);
}

/// Which of the eighty places the address names the model of.
fn place_of_model(address: &str) -> Result<Option<usize>, AppError>
{
    let parts: Vec<&str> = address.split('.').collect();
    return match parts.as_slice()
    {
        ["stored_car", _, "model"] => address_index(&parts, 1).map(Some),
        ["garage", _, "car", _, "model"] =>
        {
            let (house, slot) = (address_index(&parts, 1)?, address_index(&parts, 3)?);
            Ok(slot.checked_mul(HOUSES).and_then(|first| return first.checked_add(house)))
        }
        _ => Ok(None),
    };
}

fn require_fit(model: u16, house: usize) -> Result<(), AppError>
{
    if !(FIRST_VEHICLE..=LAST_VEHICLE).contains(&model)
    {
        return Err(refused(&format!("{model} is no model of a vehicle; they go from {FIRST_VEHICLE} to {LAST_VEHICLE}")));
    }
    if NOT_KEPT.contains(&model)
    {
        return Err(refused(&format!("the vehicle {model} does not go into a garage")));
    }
    if AIRCRAFT.contains(&model) && house != HANGAR
    {
        return Err(refused(&format!("the vehicle {model} flies, and only the hangar at Verdant Meadows takes aircraft")));
    }
    return Ok(());
}

/// What the same edits do to the other places.
#[derive(Default)]
struct Others
{
    /// The places that get empty.
    leaving: Vec<usize>,
    /// Where vehicles are put, each with the group of its garage.
    coming: Vec<(usize, [f32; 2])>,
}

/// Where a vehicle can stand, and which way it faces, in hundredths.
struct Spot
{
    at: [f32; 3],
    ahead: [u8; 2],
}

/// The part of the garage that is farthest from all that stands there: its left side at first.
fn free_spot(save: &SaSaveFile, house: usize, others: &Others) -> Result<Spot, AppError>
{
    let kind = KIND_OF_HOUSE.get(house).copied().unwrap_or_default();
    let is_it = |garage: &usize| return resolve(save, &format!("garage.{garage}.type")).ok().and_then(|field| return field.read(&save.bytes)).as_deref() == Some(kind);
    let garage = (0..GARAGES).find(is_it).ok_or_else(|| return refused("this save has no garage for that place"))?;
    let side = |name: &str| return decimal(save, &format!("garage.{garage}.{name}"));
    let (low, high) = ([side("min_x")?, side("min_y")?], [side("max_x")?, side("max_y")?]);
    let middle = [f32::midpoint(low[0], high[0]), f32::midpoint(low[1], high[1])];
    let size = [high[0] - low[0], high[1] - low[1]];
    let is_along_x = size[0] > size[1];
    let mut taken: Vec<[f32; 2]> = others.coming.iter().filter(|(of, _)| return *of == house).map(|(_, at)| return *at).collect();
    for slot in 0..PLACES
    {
        let place = slot.saturating_mul(HOUSES).saturating_add(house);
        if !others.leaving.contains(&place) && number(save, place, "model")? != 0
        {
            taken.push([decimal(save, &format!("stored_car.{place}.x"))?, decimal(save, &format!("stored_car.{place}.y"))?]);
        }
    }
    let shares = |is_long: bool| return if is_long { [-BESIDE, BESIDE, 0.0].as_slice() } else { [0.0].as_slice() };
    let length = size[0].max(size[1]);
    let mut best: Option<(f32, [f32; 2])> = None;
    for along in shares(length > LONG_GARAGE)
    {
        for across in shares(true)
        {
            let share = if is_along_x { [*along, *across] } else { [*across, *along] };
            let spot = [middle[0] + share[0] * size[0], middle[1] + share[1] * size[1]];
            let nearest = taken.iter().map(|other| return (other[0] - spot[0]).hypot(other[1] - spot[1])).fold(f32::MAX, f32::min);
            if best.is_none_or(|(farthest, _)| return nearest > farthest)
            {
                best = Some((nearest, spot));
            }
        }
    }
    let Some((_, [x, y])) = best.filter(|(nearest, _)| return *nearest >= LEAST_APART) else
    {
        return Err(refused("there is no room for another vehicle in this garage; change one that stands there, or empty its place first"));
    };
    return Ok(Spot { at: [x, y, side("z")? + ABOVE_FLOOR], ahead: if is_along_x { [100, 0] } else { [0, 100] } });
}

fn number(save: &SaSaveFile, place: usize, name: &str) -> Result<u16, AppError>
{
    let field = resolve(save, &format!("stored_car.{place}.{name}"))?;
    return field.read(&save.bytes).and_then(|text| return text.parse().ok()).ok_or_else(|| return refused("the garages of this save cannot be read"));
}

fn decimal(save: &SaSaveFile, address: &str) -> Result<f32, AppError>
{
    let field = resolve(save, address)?;
    return read_f32(&save.bytes, field.offset).ok_or_else(|| return refused("the garages of this save cannot be read"));
}

fn refused(why: &str) -> AppError
{
    return AppError::Usage(why.to_string());
}

#[cfg(test)]
mod tests
{
    use super::*;
    use super::super::edit::apply_edits;
    use super::super::fixture::sample_save_for_editing;

    fn set(save: &mut SaSaveFile, edits: &[(&str, &str)]) -> Result<(), AppError>
    {
        let edits: Vec<(String, String)> = edits.iter().map(|(address, value)| return ((*address).to_string(), (*value).to_string())).collect();
        return apply_edits(save, &edits).map(|_| return ());
    }

    fn told(save: &SaSaveFile, address: &str) -> String
    {
        return resolve(save, address).expect("a field").read(&save.bytes).expect("a value");
    }

    /// A save with the garage in Ganton, 6 by 8 metres, and the hangar.
    fn with_garages() -> SaSaveFile
    {
        let mut save = SaSaveFile::parse(sample_save_for_editing()).expect("the sample");
        let box_of = |garage: usize, kind: &str, [low_x, high_x, low_y, high_y]: [&str; 4]| {
            return [("type", kind), ("min_x", low_x), ("max_x", high_x), ("min_y", low_y), ("max_y", high_y), ("z", "12")]
                .map(|(name, value)| return (format!("garage.{garage}.{name}"), value.to_string()));
        };
        let edits = [box_of(9, "16", ["100", "106", "200", "208"]), box_of(45, "45", ["300", "342", "400", "442"])].concat();
        apply_edits(&mut save, &edits).expect("the garages");
        return save;
    }

    #[test]
    fn a_vehicle_in_an_empty_place_stands_in_the_garage_and_is_whole()
    {
        let mut save = with_garages();
        set(&mut save, &[("stored_car.0.primary_color", "3"), ("stored_car.0.model", "411")]).expect("an Infernus");
        let car = |name: &str| return told(&save, &format!("stored_car.0.{name}"));
        assert_eq!([car("x"), car("y"), car("z")], ["101.2", "204", "12.8"], "to the left of the middle");
        assert_eq!([car("rotation_1"), car("rotation_2")], ["0", "100"], "it faces along the longer side");
        assert_eq!([car("mod.0"), car("mod.14"), car("paintjob"), car("variation_1")], ["65535", "65535", "255", "255"]);
        assert_eq!([car("primary_color"), car("secondary_color")], ["3", "1"], "what was asked for has the last word");
    }

    #[test]
    fn vehicles_stand_beside_each_other_until_there_is_no_room()
    {
        let mut save = with_garages();
        set(&mut save, &[("garage.0.car.0.model", "411"), ("garage.0.car.1.model", "522")]).expect("two");
        let across = [0, 20].map(|place| return told(&save, &format!("stored_car.{place}.x")).parse::<f32>().expect("a number"));
        assert_eq!(across, [101.2, 104.8]);
        let error = set(&mut save, &[("garage.0.car.2.model", "411")]).expect_err("a third").to_string();
        assert!(error.contains("no room"), "{error}");
        set(&mut save, &[("garage.0.car.2.model", "411"), ("garage.0.car.0.model", "0")]).expect("one leaves and another comes");
        assert_eq!(told(&save, "stored_car.40.x"), "101.2", "where the one that left has stood");
    }

    #[test]
    fn another_model_loses_the_parts_of_the_one_before_and_keeps_its_place()
    {
        let mut save = with_garages();
        set(&mut save, &[("stored_car.0.model", "567")]).expect("a Savanna");
        assert_eq!(told(&save, "stored_car.0.handling_flags"), 0x0201_0000.to_string());
        set(&mut save, &[("stored_car.0.mod.0", "1087"), ("stored_car.0.x", "104.5"), ("stored_car.0.paintjob", "1"), ("stored_car.0.primary_color", "86")]).expect("parts");
        set(&mut save, &[("stored_car.0.model", "567")]).expect("the same again");
        assert_eq!(told(&save, "stored_car.0.mod.0"), "1087", "nothing changes with the same model");
        set(&mut save, &[("stored_car.0.model", "411")]).expect("an Infernus");
        let car = |name: &str| return told(&save, &format!("stored_car.0.{name}"));
        assert_eq!([car("mod.0"), car("paintjob"), car("handling_flags")], ["65535", "255", "12599296"]);
        assert_eq!([car("x"), car("primary_color")], ["104.5", "86"], "where it stood, in the same colour");
        set(&mut save, &[("stored_car.0.model", "0")]).expect("taken out");
        assert_eq!(told(&save, "stored_car.0.model"), "0");
    }

    #[test]
    fn a_vehicle_is_made_proof_without_losing_what_else_its_byte_says()
    {
        let mut save = with_garages();
        set(&mut save, &[("stored_car.0.model", "567"), ("stored_car.0.part_flags", "3")]).expect("a Savanna with its parts");
        assert_eq!(told(&save, "stored_car.0.proof"), "0");
        set(&mut save, &[("stored_car.0.proof", "31")]).expect("against everything");
        let both = |save: &SaSaveFile| return [told(save, "stored_car.0.proof"), told(save, "stored_car.0.part_flags")];
        assert_eq!(both(&save), ["31", "3"]);
        set(&mut save, &[("stored_car.0.proof", "4")]).expect("against explosions");
        assert_eq!(both(&save), ["4", "3"]);
        assert!(set(&mut save, &[("stored_car.0.proof", "32")]).expect_err("refused").to_string().contains("from 0 to 31"));
        set(&mut save, &[("stored_car.0.model", "411"), ("stored_car.0.proof", "31")]).expect("another one, proof as well");
        assert_eq!(both(&save), ["31", "0"], "the bits of the parts go with them");
    }

    #[test]
    fn what_no_garage_takes_is_refused()
    {
        let mut save = with_garages();
        let mut why = |address: &str, model: &str| return set(&mut save, &[(address, model)]).expect_err("refused").to_string();
        assert!(why("stored_car.0.model", "520").contains("only the hangar"), "a Hydra in Ganton");
        assert!(why("stored_car.0.model", "537").contains("does not go into a garage"), "a train");
        assert!(why("stored_car.0.model", "300").contains("no model"));
        assert!(why("stored_car.1.model", "411").contains("no garage"), "this save has none in Santa Maria");
        set(&mut save, &[("stored_car.19.model", "520")]).expect("the hangar takes it");
    }
}
