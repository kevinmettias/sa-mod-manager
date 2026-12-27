//! Where a diversion can be begun: the places where the game itself puts the
//! vehicle or the thing that the diversion needs, and nothing it only drives by
//! at random (`docs/formats/saints-row-2-packfiles.md`).

use super::cts::{Navpoint, parse_navpoints};
use super::start_places::element;

pub const DIVERSION_CODEC: &str = "saints-row-2.diversion-positions";

/// Parked cars: where, which vehicle, and how likely.
const PARKING_FILE: &str = "parking_spots.cts";
/// The rooms for ho-ing, and where they are.
const ROOM_TABLE: &str = "whoring.xtbl";
const ROOM_FILE: &str = "hoing.cts";
/// What each chain of shops sells, the shops of each chain, and where they are.
const STOCK_TABLE: &str = "customization_stores.xtbl";
const SHOP_TABLE: &str = "shops_sr2_city.xtbl";
const SHOP_FILE: &str = "shops_sr2_city.cts";

/// The files [`diversion_places`] reads.
pub const DIVERSION_FILES: [&str; 6] = [PARKING_FILE, ROOM_TABLE, ROOM_FILE, STOCK_TABLE, SHOP_TABLE, SHOP_FILE];

/// A diversion of the checklist and the vehicle it is done in.
const VEHICLES: [(&str, &str); 4] = [
    ("ambulance", "sp_ambulance01"),
    ("fire-truck", "truck_2dr_fire01"),
    ("taxi", "car_4dr_taxi01"),
    ("tow-truck", "truck_2dr_tow01"),
];

const ROOMS: &str = "ho-ing";
const FLASHING: &str = "flashing";
const FLASHING_COAT: &str = "flasher coat";

/// How likely one of the cars of a place has to be there for the place to count.
const ALMOST_SURE: f64 = 0.9;

/// Parking spots this close, in metres, are one place: from one all are in sight.
const ONE_PLACE: f64 = 50.0;

/// So many places are enough for one diversion.
const MOST_PLACES: usize = 12;

/// The places by diversion, the best of each first. `read` answers with the
/// bytes of a file of [`DIVERSION_FILES`].
#[must_use]
pub fn diversion_places(read: impl Fn(&str) -> Vec<u8>) -> Vec<Navpoint>
{
    let spots = forced_spots(&read(PARKING_FILE));
    let mut places: Vec<Navpoint> =
        VEHICLES.iter().flat_map(|(id, vehicle)| return named(id, vehicle_places(&spots, vehicle))).collect();
    places.extend(named(ROOMS, rooms(&read(ROOM_TABLE), &read(ROOM_FILE))));
    places.extend(named(FLASHING, shops_with(FLASHING_COAT, &read(STOCK_TABLE), &read(SHOP_TABLE), &read(SHOP_FILE))));
    return places;
}

fn named(id: &str, places: Vec<Navpoint>) -> impl Iterator<Item = Navpoint>
{
    return places
        .into_iter()
        .take(MOST_PLACES)
        .map(move |place| return Navpoint { name: id.to_string(), ..place });
}

/// A parking spot that is for one kind of vehicle only.
struct Spot
{
    vehicle: String,
    /// How likely no car stands there, from 0 to 1.
    stays_empty: f64,
    position: [f64; 2],
    height: f64,
}

/// Every `$Parking` entry with a `+Force vehicle` line. A navpoint of the same
/// name says where it is. The game parks a car when a random number from 0 to 99
/// is below `$Spawn Chance`.
fn forced_spots(bytes: &[u8]) -> Vec<Spot>
{
    let points = parse_navpoints(bytes, "");
    let text = String::from_utf8_lossy(bytes);
    return text
        .split("$Parking:")
        .skip(1)
        .filter_map(|entry| {
            let name = entry.split('"').nth(1)?;
            let vehicle = value(entry, "+Force vehicle:")?.trim_matches('"').to_string();
            let chance: f64 = value(entry, "$Spawn Chance:")?.parse().ok()?;
            let point = points.iter().find(|point| return point.name == name)?;
            return Some(Spot {
                vehicle,
                stays_empty: 1.0 - (chance / 100.0).clamp(0.0, 1.0),
                position: point.position,
                height: point.height,
            });
        })
        .collect();
}

/// What stands behind `key` on the first line that begins with it.
fn value<'text>(entry: &'text str, key: &str) -> Option<&'text str>
{
    return entry.lines().find_map(|line| return Some(line.trim().strip_prefix(key)?.trim()));
}

/// Where a vehicle is parked almost for sure, the surest place first and of
/// equally sure ones the one with more spots.
fn vehicle_places(spots: &[Spot], vehicle: &str) -> Vec<Navpoint>
{
    let mut groups: Vec<Vec<&Spot>> = Vec::new();
    for spot in spots.iter().filter(|spot| return spot.vehicle.eq_ignore_ascii_case(vehicle))
    {
        let (near, apart): (Vec<_>, Vec<_>) = groups.into_iter().partition(|group| {
            return group.iter().any(|other| return distance(other.position, spot.position) <= ONE_PLACE);
        });
        groups = apart;
        groups.push(near.into_iter().flatten().chain([spot]).collect());
    }
    let mut sure: Vec<(f64, Vec<&Spot>)> = groups
        .into_iter()
        .map(|group| return (group.iter().map(|spot| return spot.stays_empty).product::<f64>(), group))
        .filter(|(no_car, _)| return *no_car <= 1.0 - ALMOST_SURE)
        .collect();
    sure.sort_by(|(left, left_group), (right, right_group)| {
        return left.total_cmp(right).then(right_group.len().cmp(&left_group.len()));
    });
    return sure.iter().filter_map(|(_, group)| return middle_spot(group)).collect();
}

/// The spot nearest to the middle of a group: the middle itself may be in a wall.
fn middle_spot(group: &[&Spot]) -> Option<Navpoint>
{
    let share = 1.0 / f64::from(u32::try_from(group.len()).ok()?);
    let middle = group.iter().fold([0.0, 0.0], |[x, z], spot| {
        let [spot_x, spot_z] = spot.position;
        return [x + spot_x * share, z + spot_z * share];
    });
    let spot = group
        .iter()
        .min_by(|left, right| return distance(left.position, middle).total_cmp(&distance(right.position, middle)))?;
    return Some(Navpoint { name: spot.vehicle.clone(), position: spot.position, height: spot.height });
}

fn distance([left_x, left_z]: [f64; 2], [right_x, right_z]: [f64; 2]) -> f64
{
    return (left_x - right_x).hypot(left_z - right_z);
}

/// The start point of every room in the table's order.
fn rooms(table: &[u8], navpoints: &[u8]) -> Vec<Navpoint>
{
    return points_of(rows(table, "Location").iter().filter_map(|row| return element(row, "Start_Navpoint")), navpoints);
}

/// The front door of every shop whose chain has `item` for sale.
fn shops_with(item: &str, stock: &[u8], shops: &[u8], navpoints: &[u8]) -> Vec<Navpoint>
{
    let wanted = format!("<item>{item}</item>");
    let chains: Vec<String> = rows(stock, "Store")
        .iter()
        .filter(|row| return row.to_ascii_lowercase().contains(&wanted))
        .filter_map(|row| return element(row, "Name"))
        .collect();
    let doors = rows(shops, "Shop").into_iter().filter_map(|row| {
        let chain = element(&row, "Chain")?;
        let is_wanted = chains.iter().any(|wanted| return wanted.eq_ignore_ascii_case(&chain));
        return element(&row, "Front_Door_Trigger").filter(|_| return is_wanted);
    });
    return points_of(doors, navpoints);
}

/// The rows of a table: what is between `<tag>` and `</tag>`.
fn rows(table: &[u8], tag: &str) -> Vec<String>
{
    let (start, end) = (format!("<{tag}>"), format!("</{tag}>"));
    return String::from_utf8_lossy(table)
        .split(&start)
        .skip(1)
        .filter_map(|row| return row.split(&end).next().map(str::to_string))
        .collect();
}

/// The navpoints of these names, in the order of the names. One a mod has taken
/// out of the file is left out here as well.
fn points_of(names: impl Iterator<Item = String>, navpoints: &[u8]) -> Vec<Navpoint>
{
    let points = parse_navpoints(navpoints, "");
    return names
        .filter_map(|name| {
            let point = points.iter().find(|point| return point.name.eq_ignore_ascii_case(&name))?;
            return Some(Navpoint { name, position: point.position, height: point.height });
        })
        .collect();
}

#[cfg(test)]
mod tests
{
    use super::*;

    fn navpoint(name: &str, x: f64, z: f64) -> String
    {
        return format!("$Navpoint:\t\"{name}\"\r\n$Type:\t\"ground\"\r\n$Pos:\t<{x:.1} 5.0 {z:.1}>\r\n\r\n");
    }

    fn parking(name: &str, chance: u32, vehicle: &str) -> String
    {
        let forced = if vehicle.is_empty() { String::new() } else { format!("+Force vehicle:\t\"{vehicle}\"\r\n") };
        return format!("$Parking:\t\"{name}\"\r\n$Spawn Chance:\t{chance}\r\n{forced}+HeadInOnly\r\n\r\n");
    }

    /// The places of made-up files: `files` by name, the others empty.
    fn places(files: &[(&str, String)]) -> Vec<(String, [f64; 2])>
    {
        return diversion_places(|name| {
            assert!(DIVERSION_FILES.contains(&name), "{name} is not among the files the source identity covers");
            return files
                .iter()
                .find(|(file, _)| return *file == name)
                .map(|(_, text)| return text.clone().into_bytes())
                .unwrap_or_default();
        })
        .into_iter()
        .map(|place| return (place.name, place.position))
        .collect();
    }

    fn at(id: &str, position: [f64; 2]) -> (String, [f64; 2])
    {
        return (id.to_string(), position);
    }

    #[test]
    fn a_vehicle_counts_where_one_of_the_parked_ones_is_almost_sure_to_be()
    {
        let text = [
            navpoint("lot (1)", 0.0, 0.0),
            navpoint("lot (2)", 30.0, 0.0),
            navpoint("lot (3)", 70.0, 0.0),
            navpoint("station_a", 1000.0, 0.0),
            navpoint("station_b", 1000.0, 40.0),
            navpoint("alone", -1000.0, 0.0),
            navpoint("ward", 0.0, 500.0),
            parking("lot (1)", 70, "car_4dr_taxi01"),
            parking("lot (2)", 70, "car_4dr_taxi01"),
            parking("lot (3)", 70, "car_4dr_taxi01"),
            parking("station_a", 80, "truck_2dr_fire01"),
            parking("station_b", 90, "truck_2dr_fire01"),
            parking("alone", 73, "truck_2dr_fire01"),
            parking("ward", 8, "sp_ambulance01"),
        ]
        .concat();
        // Three taxis at 70 are there with 97 of 100, two fire trucks with 98. One at 73 is a maybe.
        assert_eq!(places(&[(PARKING_FILE, text)]), [at("fire-truck", [1000.0, 0.0]), at("taxi", [30.0, 0.0])]);
    }

    #[test]
    fn the_surest_place_comes_first_and_then_the_one_with_more_spots()
    {
        let text = [
            navpoint("one", 0.0, 0.0),
            navpoint("two_a", 500.0, 0.0),
            navpoint("two_b", 510.0, 0.0),
            navpoint("less", 900.0, 0.0),
            parking("less", 95, "TRUCK_2dr_fire01"),
            parking("one", 100, "truck_2dr_fire01"),
            parking("two_a", 100, "truck_2dr_fire01"),
            parking("two_b", 100, "truck_2dr_fire01"),
        ]
        .concat();
        let found: Vec<f64> = places(&[(PARKING_FILE, text)]).iter().map(|(_, [x, _])| return *x).collect();
        assert_eq!(found, [500.0, 0.0, 900.0]);
    }

    #[test]
    fn a_spot_for_any_car_and_one_without_a_place_say_nothing()
    {
        let text = [navpoint("any", 0.0, 0.0), parking("any", 100, ""), parking("lost", 100, "car_4dr_taxi01")].concat();
        assert_eq!(places(&[(PARKING_FILE, text)]), []);
    }

    #[test]
    fn the_rooms_for_hoing_come_in_the_order_of_the_table()
    {
        let table = "<Whoring><Locations><Location>\r\n<Start_Navpoint>hoing_$b</Start_Navpoint></Location>\r\n\
<Location><Start_Navpoint>hoing_gone</Start_Navpoint></Location>\
<Location><Start_Navpoint>hoing_A</Start_Navpoint></Location></Locations></Whoring>";
        let points = [navpoint("hoing_a", 1.0, 2.0), navpoint("hoing_$b", 3.0, 4.0), navpoint("hoing_other", 5.0, 6.0)];
        assert_eq!(
            places(&[(ROOM_TABLE, table.to_string()), (ROOM_FILE, points.concat())]),
            [at("ho-ing", [3.0, 4.0]), at("ho-ing", [1.0, 2.0])]
        );
    }

    #[test]
    fn flashing_begins_at_the_shop_that_sells_the_coat()
    {
        let stock = "<Store><Name>Hats</Name><Store_Item><Item>cowboy hat 1</Item></Store_Item></Store>\
<Store>\r\n<Name>Costumes</Name><Store_Item><Item>Flasher Coat</Item></Store_Item></Store>";
        let shops = "<Shop><Name>A</Name><Chain>Hats</Chain><Front_Door_Trigger>a_front</Front_Door_Trigger></Shop>\
<Shop><Name>B</Name><Chain>costumes</Chain><Interior><Front_Door_Trigger>b_front</Front_Door_Trigger></Interior></Shop>";
        let points = [navpoint("a_front", 1.0, 2.0), navpoint("b_front", 3.0, 4.0)];
        assert_eq!(
            places(&[
                (STOCK_TABLE, stock.to_string()),
                (SHOP_TABLE, shops.to_string()),
                (SHOP_FILE, points.concat())
            ]),
            [at("flashing", [3.0, 4.0])]
        );
    }

    /// Runs only where `SA_MOD_MANAGER_REAL_SAINTS_ROW_2_ROOT` names an install,
    /// which is only read. A mod may change how many places there are, so it
    /// tells the numbers and checks that none is gone.
    #[test]
    fn a_real_install_has_places_for_the_diversions_that_need_one()
    {
        let Some(root) = std::env::var_os("SA_MOD_MANAGER_REAL_SAINTS_ROW_2_ROOT").map(std::path::PathBuf::from) else
        {
            eprintln!("diversion places: skipped (SA_MOD_MANAGER_REAL_SAINTS_ROW_2_ROOT is not set)");
            return;
        };
        let places = diversion_places(|file| {
            return super::super::vpp::read_effective_file(&root, file).expect("readable game files").expect("game file");
        });
        let count = |id: &str| return places.iter().filter(|place| return place.name == id).count();
        for id in ["fire-truck", "taxi", ROOMS, FLASHING, "ambulance", "tow-truck"]
        {
            eprintln!("{id}: {}", count(id));
            assert!(count(id) > 0 || ["ambulance", "tow-truck"].contains(&id), "no place for {id}");
        }
    }
}
