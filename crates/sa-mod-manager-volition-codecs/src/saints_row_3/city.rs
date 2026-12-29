//! Steelport as the map needs it: where everything of the checklist is, and the
//! ground of its hoods and blocks (`docs/formats/saints-row-3-city.md`).
//!
//! Nothing here knows the checklist. A place goes by the number that the save
//! has for the same thing: the low half of its handle, or the hash of its name.

use crate::prelude::*;
use crate::saints_row_2::{NamedOutline, is_inside, middle};
use super::hood_tree::ground_pieces;
use super::string_table::shown_text;
use super::zone_objects::{ZoneObject, name_hash, zone_objects};

/// What stands at a place of its own and is counted by the save.
const COUNTED: [u32; 8] = [
    name_hash("scripted_mission_start"),
    name_hash("activity_start"),
    name_hash("flashpoint"),
    name_hash("survival"),
    name_hash("crib"),
    name_hash("script_item"),
    name_hash("photo_op"),
    name_hash("trigger_volume"),
];
const ACTIVITY: u32 = name_hash("activity_start");
const BLOCK: u32 = name_hash("city_takeover_region");
const HOOD: u32 = name_hash("hood");
const DISTRICT: u32 = name_hash("district");
const NAVPOINT: u32 = name_hash("navpoint");
const SHOP: u32 = name_hash("shop_object");

const NAME: u32 = name_hash("ctg_object_name");
const SHOP_ROOM: u32 = name_hash("shop_interior_zone");
const BLOCK_BORDER: u32 = name_hash("city_takeover_points");
const BLOCK_IS_FOR: u32 = name_hash("city_takeover_gameplay");
const HOOD_TREE: u32 = name_hash("hood_bsp_tree");
const HOOD_TEXT: u32 = name_hash("hood_display_tag");
const DISTRICT_TEXT: u32 = name_hash("district_display_tag");

/// A place by the number the save has for what is there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CityPlace
{
    pub number: u32,
    pub spot: Spot,
}

/// Where something is. The middle of a hood or of a block has no height.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot
{
    pub position: [f64; 2],
    pub height: Option<f64>,
}

impl Spot
{
    const fn middle(position: [f64; 2]) -> Self
    {
        return Self { position, height: None };
    }
}

/// A block of the city that somebody has, and what it is had by doing.
#[derive(Debug)]
struct Block
{
    hood: u64,
    border: Vec<[f64; 2]>,
    /// The shop, the crib, the activity or the gang operation of the block.
    is_for: Option<u64>,
}

#[derive(Debug)]
struct Hood
{
    district: u64,
    text: Option<String>,
    /// Its ground by its tree, which only a hood without blocks needs.
    tree: Vec<Vec<[f64; 2]>>,
}

#[derive(Debug)]
struct District
{
    text: Option<String>,
}

/// What the zone files say of the city, gathered one after the other.
#[derive(Debug, Default)]
pub struct City
{
    /// Where every object stands that stands somewhere.
    stands: BTreeMap<u64, Spot>,
    /// What the save counts, with the hash of the name of an activity.
    counted: BTreeMap<u64, Option<u32>>,
    /// Where the points and shops are that the tables of the game name, by the hash of the name.
    named: BTreeMap<u32, Spot>,
    blocks: BTreeMap<u64, Block>,
    hoods: BTreeMap<u64, Hood>,
    districts: BTreeMap<u64, District>,
}

impl City
{
    /// Takes in one zone. A thing that stands in several has the place of the first.
    ///
    /// # Errors
    ///
    /// When the file is cut off or in another form.
    pub fn add_zone(&mut self, zone: &[u8]) -> Result<(), String>
    {
        for object in zone_objects(zone)?
        {
            self.add(&object);
        }
        return Ok(());
    }

    fn add(&mut self, object: &ZoneObject<'_>)
    {
        if let Some(place) = object.place()
        {
            self.stands.entry(object.handle).or_insert(place);
        }
        let text = |name| return object.text(name).map(str::to_string);
        let called = match object.kind
        {
            NAVPOINT => object.text(NAME),
            SHOP => object.text(SHOP_ROOM),
            _ => None,
        };
        if let Some((name, place)) = called.zip(object.place())
        {
            self.named.entry(name_hash(name)).or_insert(place);
        }
        match object.kind
        {
            BLOCK =>
            {
                let block = || return Block { hood: object.parent, border: object.corners(BLOCK_BORDER), is_for: object.link(BLOCK_IS_FOR) };
                self.blocks.entry(object.handle).or_insert_with(block);
            }
            HOOD =>
            {
                let tree = || return object.property(HOOD_TREE).map(ground_pieces).unwrap_or_default();
                let hood = || return Hood { district: object.parent, text: text(HOOD_TEXT), tree: tree() };
                self.hoods.entry(object.handle).or_insert_with(hood);
            }
            DISTRICT =>
            {
                self.districts.entry(object.handle).or_insert_with(|| return District { text: text(DISTRICT_TEXT) });
            }
            kind if COUNTED.contains(&kind) =>
            {
                let name = object.text(NAME).filter(|_| return kind == ACTIVITY).map(name_hash);
                self.counted.entry(object.handle).or_insert(name);
            }
            _ => (),
        }
    }

    /// Every place, by the numbers of the save. A block is at the door of its
    /// shop or where its activity starts, and a hood in the middle of its ground.
    #[must_use]
    pub fn places(&self) -> Vec<CityPlace>
    {
        let mut places = BTreeMap::new();
        for (handle, name) in &self.counted
        {
            if let Some(spot) = self.stands.get(handle)
            {
                for number in [Some(number_of(*handle)), *name].into_iter().flatten()
                {
                    places.entry(number).or_insert(*spot);
                }
            }
        }
        for (handle, block) in &self.blocks
        {
            let door = block.is_for.and_then(|handle| return self.stands.get(&handle).copied());
            if let Some(spot) = door.or_else(|| return middle(&block.border).map(Spot::middle))
            {
                places.entry(number_of(*handle)).or_insert(spot);
            }
        }
        for (handle, hood) in &self.hoods
        {
            if let Some(position) = middle_of_all(&self.ground_of(*handle, hood))
            {
                places.entry(number_of(*handle)).or_insert(Spot::middle(position));
            }
        }
        return places.into_iter().map(|(number, spot)| return CityPlace { number, spot }).collect();
    }

    /// Where something is that the tables of the game call by a name: a point of the
    /// city, a shop by its room, or a hood by the id of its text, which is in its middle.
    #[must_use]
    pub fn place_called(&self, name: &str) -> Option<Spot>
    {
        let is_called = |hood: &Hood| return hood.text.as_ref().is_some_and(|text| return text.eq_ignore_ascii_case(name));
        let hood = || return self.hoods.iter().find(|(_, hood)| return is_called(hood));
        let in_hood = || return hood().and_then(|(handle, hood)| return middle_of_all(&self.ground_of(*handle, hood))).map(Spot::middle);
        return self.named.get(&name_hash(name)).copied().or_else(in_hood);
    }

    /// The hoods by the names the game shows, each in its district. `texts` are
    /// those of [`HOOD_TEXTS`](super::HOOD_TEXTS).
    #[must_use]
    pub fn areas(&self, texts: &[u8]) -> Vec<NamedOutline>
    {
        let mut areas = Vec::new();
        for (handle, hood) in &self.hoods
        {
            let Some(name) = shown_name(&hood.text, texts) else
            {
                continue;
            };
            let region = self.district_of(hood, texts);
            let named = |outline| return NamedOutline { name: name.clone(), region: region.clone(), outline };
            areas.extend(self.ground_of(*handle, hood).into_iter().map(named));
        }
        return areas;
    }

    /// The ground of every hood and every block, by the numbers of the save and each in
    /// its district. A block has the number of what it is had by doing as well.
    #[must_use]
    pub fn outlines(&self, texts: &[u8]) -> Vec<NamedOutline>
    {
        let mut outlines = Vec::new();
        for (handle, hood) in &self.hoods
        {
            let region = self.district_of(hood, texts);
            let mut add = |number: u32, outline: &Vec<[f64; 2]>| {
                outlines.push(NamedOutline { name: number.to_string(), region: region.clone(), outline: outline.clone() });
            };
            for ground in self.ground_of(*handle, hood)
            {
                add(number_of(*handle), &ground);
            }
            for (handle, block) in self.blocks_of(*handle)
            {
                let activity = block.is_for.and_then(|handle| return self.counted.get(&handle).copied().flatten());
                for number in [Some(number_of(*handle)), block.is_for.map(number_of), activity].into_iter().flatten()
                {
                    add(number, &block.border);
                }
            }
        }
        return outlines;
    }

    fn district_of(&self, hood: &Hood, texts: &[u8]) -> Option<String>
    {
        return shown_name(&self.districts.get(&hood.district)?.text, texts);
    }

    fn blocks_of(&self, hood: u64) -> impl Iterator<Item = (&u64, &Block)>
    {
        return self.blocks.iter().filter(move |(_, block)| return block.hood == hood && block.border.len() > 2);
    }

    /// The blocks of a hood, which cover it. One that nobody can take has none.
    fn ground_of(&self, handle: u64, hood: &Hood) -> Vec<Vec<[f64; 2]>>
    {
        let blocks: Vec<Vec<[f64; 2]>> = self.blocks_of(handle).map(|(_, block)| return block.border.clone()).collect();
        return if blocks.is_empty() { hood.tree.clone() } else { blocks };
    }
}

/// The number the save finds the record of an object by.
fn number_of(handle: u64) -> u32
{
    let [a, b, c, d, ..] = handle.to_le_bytes();
    return u32::from_le_bytes([a, b, c, d]);
}

/// The middle of several pieces together, or where that is in none of them the
/// middle of the largest.
fn middle_of_all(pieces: &[Vec<[f64; 2]>]) -> Option<[f64; 2]>
{
    let mut whole = 0.0;
    let mut sum = [0.0, 0.0];
    let mut largest = (0.0, None);
    for piece in pieces
    {
        let (Some(at), size) = (middle(piece), surface(piece)) else
        {
            continue;
        };
        whole += size;
        let [x, z] = at;
        let [sum_x, sum_z] = &mut sum;
        *sum_x += x * size;
        *sum_z += z * size;
        if size > largest.0
        {
            largest = (size, Some(at));
        }
    }
    let common = sum.map(|sum| return sum / whole);
    return if pieces.iter().any(|piece| return is_inside(piece, common)) { Some(common) } else { largest.1 };
}

fn surface(corners: &[[f64; 2]]) -> f64
{
    let next = corners.iter().cycle().skip(1);
    return corners.iter().zip(next).map(|([x, z], [next_x, next_z])| return x * next_z - next_x * z).sum::<f64>().abs() / 2.0;
}

fn shown_name(id: &Option<String>, texts: &[u8]) -> Option<String>
{
    return shown_text(texts, id.as_deref()?).map(|text| return as_a_name(&text));
}

/// The game writes these texts in capitals. A name has one for each word.
fn as_a_name(text: &str) -> String
{
    let mut is_first = true;
    let mut name = String::new();
    for letter in text.trim().chars()
    {
        if is_first
        {
            name.extend(letter.to_uppercase());
        }
        else
        {
            name.extend(letter.to_lowercase());
        }
        is_first = !letter.is_alphanumeric() && letter != '\'' && letter != '’';
    }
    return name;
}

#[cfg(test)]
mod tests
{
    use super::super::hood_tree::trees::box_tree;
    use super::super::string_table::tables::string_table;
    use super::super::zone_objects::zones::{Placed, floats, place, text, zone};
    use super::*;

    const NOWHERE: (f32, f32) = (0.0, 0.0);

    fn square(x: f32, z: f32) -> (&'static str, Vec<u8>)
    {
        return ("city_takeover_points", floats(&[x, z, x + 10.0, z, x + 10.0, z + 10.0, x, z + 10.0]));
    }

    fn link(to: u64) -> (&'static str, Vec<u8>)
    {
        return ("city_takeover_gameplay", to.to_le_bytes().to_vec());
    }

    /// Two hoods in one district: one of two blocks, one that nobody can take.
    fn city() -> City
    {
        let (x, z) = NOWHERE;
        let mut city = City::default();
        let streets = zone(&[
            Placed { handle: 0xA_0000_0001, parent: 0, kind: "district", properties: vec![place(1.0, 1.0), text("district_display_tag", "DISTRICT_ONE")] },
            Placed { handle: 0xA_0000_0002, parent: 0xA_0000_0001, kind: "hood", properties: vec![place(x, z), text("hood_display_tag", "HOOD_ONE")] },
            Placed {
                handle: 0xA_0000_0003,
                parent: 0xA_0000_0001,
                kind: "hood",
                properties: vec![place(x, z), text("hood_display_tag", "HOOD_TWO"), ("hood_bsp_tree", box_tree([100.0, 100.0], [140.0, 120.0]))],
            },
            Placed { handle: 0xA_0000_0004, parent: 0xA_0000_0002, kind: "city_takeover_region", properties: vec![place(x, z), square(0.0, 0.0), link(0xB_0000_0001)] },
            Placed { handle: 0xA_0000_0005, parent: 0xA_0000_0002, kind: "city_takeover_region", properties: vec![place(x, z), square(10.0, 0.0), link(0xB_0000_0002)] },
        ]);
        let things = zone(&[
            Placed { handle: 0xB_0000_0001, parent: 0, kind: "shop_object", properties: vec![place(3.0, 4.0)] },
            Placed { handle: 0xB_0000_0002, parent: 0, kind: "activity_start", properties: vec![place(5.0, 6.0), text("ctg_object_name", "_A_ES_01")] },
            Placed { handle: 0xB_0000_0003, parent: 0, kind: "crib", properties: vec![place(7.0, 8.0), text("ctg_object_name", "Dock")] },
            Placed { handle: 0xB_0000_0004, parent: 0, kind: "level_light", properties: vec![place(9.0, 9.0), text("ctg_object_name", "lamp")] },
            Placed { handle: 0xB_0000_0005, parent: 0, kind: "navpoint", properties: vec![place(11.0, 12.0), text("ctg_object_name", "Chop01_Spawn")] },
            Placed { handle: 0xB_0000_0006, parent: 0, kind: "shop_object", properties: vec![place(13.0, 14.0), text("shop_interior_zone", "ne_leather")] },
        ]);
        for file in [streets, things]
        {
            city.add_zone(&file).expect("a whole zone");
        }
        return city;
    }

    fn at(places: &[CityPlace], number: u32) -> Option<String>
    {
        let place = places.iter().find(|place| return place.number == number)?;
        return Some(place.spot.position.map(|number| return format!("{number:.1}")).join(" "));
    }

    #[test]
    fn what_the_save_counts_is_found_by_the_number_the_save_has()
    {
        let places = city().places();
        assert_eq!(at(&places, 3).as_deref(), Some("7.0 8.0"), "the crib");
        assert_eq!(at(&places, 2).as_deref(), Some("5.0 6.0"), "the activity by its handle");
        assert_eq!(at(&places, name_hash("_a_es_01")).as_deref(), Some("5.0 6.0"), "and by its name");
        assert_eq!(at(&places, name_hash("dock")), None, "only an activity goes by its name");
    }

    #[test]
    fn what_a_table_of_the_game_names_is_found_by_that_name()
    {
        let city = city();
        let place = |name: &str| return city.place_called(name).map(|place| return place.position.map(|number| return format!("{number:.1}")).join(" "));
        assert_eq!(place("chop01_spawn").as_deref(), Some("11.0 12.0"), "a point, in whatever case");
        assert_eq!(place("ne_leather").as_deref(), Some("13.0 14.0"), "a shop");
        assert_eq!(place("hood_two").as_deref(), Some("120.0 110.0"), "the middle of a hood");
        assert_eq!([place("lamp"), place("dock"), place("nothing")], [None, None, None], "only points, shops and hoods have a name");
        assert!(city.places().iter().all(|place| return place.number != 6), "the save does not count a shop");
    }

    #[test]
    fn a_block_is_at_its_door_and_without_one_in_its_middle()
    {
        let places = city().places();
        assert_eq!(at(&places, 4).as_deref(), Some("3.0 4.0"));
        let mut without_doors = city();
        without_doors.stands.clear();
        assert_eq!(at(&without_doors.places(), 5).as_deref(), Some("15.0 5.0"));
    }

    #[test]
    fn a_hood_is_in_the_middle_of_its_blocks_or_of_its_tree()
    {
        let mut only_hoods = city();
        only_hoods.counted.clear();
        let places = only_hoods.places();
        assert_eq!(at(&places, 2).as_deref(), Some("10.0 5.0"));
        assert_eq!(at(&places, 3).as_deref(), Some("120.0 110.0"));
    }

    #[test]
    fn a_hood_has_the_name_the_game_shows_and_its_district()
    {
        let texts = string_table(&[("HOOD_ONE", "HENRY STEEL MILLS"), ("HOOD_TWO", "RONDINI'S DOCK"), ("DISTRICT_ONE", "DOWNTOWN")]);
        let areas = city().areas(&texts);
        let names: Vec<(&str, Option<&str>, usize)> =
            areas.iter().map(|area| return (area.name.as_str(), area.region.as_deref(), area.outline.len())).collect();
        assert_eq!(
            names,
            [("Henry Steel Mills", Some("Downtown"), 4), ("Henry Steel Mills", Some("Downtown"), 4), ("Rondini's Dock", Some("Downtown"), 4)]
        );
        assert!(city().areas(&string_table(&[("OTHER", "NOTHING")])).is_empty());
    }

    #[test]
    fn the_ground_goes_by_the_numbers_too()
    {
        let outlines = city().outlines(&string_table(&[("DISTRICT_ONE", "DOWNTOWN")]));
        assert!(outlines.iter().all(|area| return area.region.as_deref() == Some("Downtown")));
        let mut names: Vec<String> = outlines.into_iter().map(|area| return area.name).collect();
        names.sort();
        // The hoods 2 and 3, the blocks 4 and 5, and what those are had by: the shop 1 and
        // the activity 2, which goes by its name too.
        let activity = name_hash("_a_es_01").to_string();
        let mut expected = ["2", "2", "3", "4", "1", "5", "2", &activity].map(str::to_string);
        expected.sort();
        assert_eq!(names, expected);
    }
}
