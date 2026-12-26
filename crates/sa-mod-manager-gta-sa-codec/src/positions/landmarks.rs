//! Places the script gives without a start marker: properties for sale, the
//! export board and the girlfriends' homes.

use super::Marker;
use super::script::{
    Argument, CREATE_LOCKED_PROPERTY, CREATE_OBJECT, CREATE_PROPERTY_FOR_SALE, Call, SET_LOCAL_FLOAT,
    SWITCH, Script,
};

/// The global that keeps the first property's sale pickup. The checklist reads
/// the same globals from the save.
const FIRST_PROPERTY: u16 = 1685;
const PROPERTIES: [&str; 32] = [
    "wang-cars-showroom",
    "zeros-rc-shop",
    "verdant-meadows-airfield",
    "santa-maria-beach",
    "rockshore-west",
    "fort-carson",
    "prickle-pine",
    "whitewood-estates",
    "palomino-creek",
    "redsands-west",
    "verdant-bluffs",
    "calton-heights",
    "mulholland",
    "paradiso",
    "hashbury",
    "verona-beach",
    "pirates-in-mens-pants",
    "the-camels-toe",
    "chinatown",
    "whetstone",
    "doherty",
    "queens",
    "angel-pine",
    "el-quebrados",
    "tierra-robada",
    "dillimore",
    "jefferson",
    "old-venturas-strip",
    "the-clowns-pocket",
    "creek",
    "willowfield",
    "blueberry",
];

/// The sale pickup of every property.
pub(super) fn properties(script: &Script) -> Vec<Marker>
{
    let mut markers: Vec<Marker> = Vec::new();
    for call in script.calls(&[&CREATE_LOCKED_PROPERTY, &CREATE_PROPERTY_FOR_SALE])
    {
        let Some(Argument::Global(pickup)) = call.arguments.last() else
        {
            continue;
        };
        let property = pickup
            .checked_sub(FIRST_PROPERTY)
            .and_then(|index| return PROPERTIES.get(usize::from(index)));
        if let (Some(property), Some([x, y, _])) = (property, script.point(&call, 0))
            && !markers.iter().any(|marker| return marker.id == *property)
        {
            markers.push(Marker::new(*property, [x, y]));
        }
    }
    return markers;
}

/// The three export lists, on one board at the docks.
const EXPORT_LISTS: [&str; 3] = ["list-1", "list-2", "list-3"];
const EXPORT_SCRIPT: &str = "IMPEXPM";

/// The board is the first object the export script puts into the world. It
/// creates others at the origin, only to have something to replace.
pub(super) fn export_board(script: &Script) -> Vec<Marker>
{
    let board = script.named(EXPORT_SCRIPT, &[&CREATE_OBJECT]).iter().flatten().find_map(|call| {
        let point = script.point(call, 1)?;
        return point.iter().any(|part| return part.abs() > 0.0).then_some(point);
    });
    let Some([x, y, _]) = board else
    {
        return Vec::new();
    };
    return EXPORT_LISTS.map(|list| return Marker::new(list, [x, y])).into();
}

/// The girlfriends by the number the script gives them.
const GIRLFRIENDS: [&str; 6] = [
    "girlfriend-denise",
    "girlfriend-michelle",
    "girlfriend-helena",
    "girlfriend-barbara",
    "girlfriend-katie",
    "girlfriend-millie",
];
const GIRLFRIEND_SCRIPT: &str = "GFAGNT";
/// The arguments of a jump table before its pairs of value and address.
const JUMPS_START: usize = 4;

/// The place where each girlfriend is met for a date, in front of her home.
/// The script keeps the homes in a jump table with a case for each of the six,
/// and each case sets `x`, `y` and `z`.
pub(super) fn girlfriends(script: &Script) -> Vec<Marker>
{
    for table in script.named(GIRLFRIEND_SCRIPT, &[&SWITCH]).iter().flatten()
    {
        let homes: Option<Vec<Marker>> = GIRLFRIENDS
            .iter()
            .zip(0..)
            .map(|(girlfriend, number)| {
                let home = script.run(jump(table, number)?, &SET_LOCAL_FLOAT, 3)?;
                let [Argument::Float(x), Argument::Float(y), _] = home
                    .iter()
                    .filter_map(|call| return call.arguments.get(1))
                    .collect::<Vec<_>>()[..]
                else
                {
                    return None;
                };
                return Some(Marker::new(*girlfriend, [*x, *y]));
            })
            .collect();
        if let Some(homes) = homes
        {
            return homes;
        }
    }
    return Vec::new();
}

/// Where a jump table goes for a value.
fn jump(table: &Call, value: i32) -> Option<i32>
{
    let (pairs, _) = table.arguments.get(JUMPS_START..)?.as_chunks::<2>();
    return pairs.iter().find_map(|pair| {
        return match pair
        {
            [Argument::Integer(known), Argument::Integer(address)] if *known == value => Some(*address),
            _ => None,
        };
    });
}
