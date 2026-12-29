//! What lies about on the map and comes back after it was taken: weapons, body
//! armour, bribes for the police, parachutes and presents. The script creates each
//! with one command. Sources and checks: `docs/formats/gta-sa-progress.md`,
//! "Pickups that come back".

use super::entrances::{Entrance, entrances, flat, street_doors};
use super::level::placement_sources;
use super::script::{Argument, CREATE_PICKUP, CREATE_PICKUP_WITH_AMMO, Script};
use super::{MarkerPositions, ReadFile, SCRIPT_FILE, Spot, listed_spots, required};
use crate::CodecError;

/// The codec that answers with these places.
pub const PICKUP_CODEC: &str = "gta-sa.pickup-positions";

/// How the game treats a pickup that lies there again some minutes after it was
/// taken. The others are there once, or for a mission.
const COMES_BACK: i32 = 15;
/// The interiors stand this high above the world.
const INDOOR_HEIGHT: f64 = 900.0;

const WEAPON: &str = "weapon";
const PRESENT: &str = "present";
const TOOL: &str = "tool";
const PARACHUTE: &str = "parachute";
const ARMOUR: &str = "armour";
const BRIBE: &str = "bribe";

/// The scripts that create them, and what has to happen first. The missions
/// create others, which are gone when the mission ends.
const SCRIPTS: [(&str, Option<&str>); 5] = [
    ("INITIAL", None),
    ("INITIL2", None),
    ("COLLS", Some("A reward for a complete collection")),
    ("GFAGNT", Some("There once you date Helena")),
    ("MANSIO2", Some("There after the mission Vertical Bird")),
];

/// The models by the numbers of `data/default.ide`.
const MODELS: [(i32, &str, &str); 43] = [
    (321, PRESENT, "Purple dildo"),
    (322, PRESENT, "Dildo"),
    (323, PRESENT, "Vibrator"),
    (324, PRESENT, "Silver vibrator"),
    (325, PRESENT, "Flowers"),
    (326, PRESENT, "Cane"),
    (331, WEAPON, "Brass knuckles"),
    (333, WEAPON, "Golf club"),
    (334, WEAPON, "Nightstick"),
    (335, WEAPON, "Knife"),
    (336, WEAPON, "Baseball bat"),
    (337, WEAPON, "Shovel"),
    (338, WEAPON, "Pool cue"),
    (339, WEAPON, "Katana"),
    (341, WEAPON, "Chainsaw"),
    (342, WEAPON, "Grenades"),
    (343, WEAPON, "Tear gas"),
    (344, WEAPON, "Molotov cocktails"),
    (346, WEAPON, "Pistol"),
    (347, WEAPON, "Silenced pistol"),
    (348, WEAPON, "Desert Eagle"),
    (349, WEAPON, "Shotgun"),
    (350, WEAPON, "Sawn-off shotgun"),
    (351, WEAPON, "Combat shotgun"),
    (352, WEAPON, "Micro SMG"),
    (353, WEAPON, "SMG"),
    (355, WEAPON, "AK-47"),
    (356, WEAPON, "M4"),
    (357, WEAPON, "Rifle"),
    (358, WEAPON, "Sniper rifle"),
    (359, WEAPON, "Rocket launcher"),
    (360, WEAPON, "Heat-seeking rocket launcher"),
    (361, WEAPON, "Flamethrower"),
    (362, WEAPON, "Minigun"),
    (363, WEAPON, "Satchel charges"),
    (365, TOOL, "Spray can"),
    (366, TOOL, "Fire extinguisher"),
    (367, TOOL, "Camera"),
    (368, TOOL, "Night vision goggles"),
    (369, TOOL, "Thermal goggles"),
    (370, TOOL, "Jetpack"),
    (371, PARACHUTE, "Parachute"),
    (372, WEAPON, "Tec-9"),
];
/// The script numbers the models it uses beyond those of `default.ide` itself, and
/// keeps their names at its start.
const NAMED_MODELS: [(&str, &str, &str); 2] = [("BODYARMOUR", ARMOUR, "Body armour"), ("BRIBE", BRIBE, "Police bribe")];

/// The files [`pickup_positions`] reads.
///
/// # Errors
///
/// When the game's list of map files is missing.
pub(super) fn pickup_sources(read: ReadFile<'_>) -> Result<Vec<String>, CodecError>
{
    return Ok([vec![SCRIPT_FILE.to_string()], placement_sources(read)?].concat());
}

/// Every pickup that comes back, under its kind. One in an interior is at the
/// doors that lead there.
pub(super) fn pickup_positions(read: ReadFile<'_>) -> Result<MarkerPositions, CodecError>
{
    let script = Script::read(required(read, SCRIPT_FILE)?);
    let doors = entrances(read)?;
    let mut spots = Vec::new();
    for (name, condition) in SCRIPTS
    {
        for call in script.named(name, &[&CREATE_PICKUP, &CREATE_PICKUP_WITH_AMMO]).concat()
        {
            let (count, first) = if call.is(&CREATE_PICKUP_WITH_AMMO) { (call.arguments.get(2), 3) } else { (None, 2) };
            let [Argument::Integer(model), Argument::Integer(COMES_BACK), ..] = call.arguments.as_slice() else
            {
                continue;
            };
            if let (Some((kind, what)), Some(place)) = (known(&script, *model), script.point(&call, first))
            {
                let rounds = match count
                {
                    Some(Argument::Integer(count)) if kind == WEAPON => Some(format!("{count} rounds")),
                    _ => None,
                };
                spots.extend(spots_of(kind, what, place, [rounds, condition.map(str::to_string)], &doors));
            }
        }
    }
    return Ok(listed_spots(spots));
}

fn known(script: &Script, model: i32) -> Option<(&'static str, &'static str)>
{
    if model > 0
    {
        return MODELS.iter().find(|(number, ..)| return *number == model).map(|(_, kind, what)| return (*kind, *what));
    }
    let name = script.model_name(model)?;
    return NAMED_MODELS.iter().find(|(known, ..)| return known.eq_ignore_ascii_case(&name)).map(|(_, kind, what)| return (*kind, *what));
}

fn spots_of(kind: &'static str, what: &str, place: [f64; 3], notes: [Option<String>; 2], doors: &[Entrance]) -> Vec<Spot>
{
    let [_, _, height] = place;
    let is_inside = height >= INDOOR_HEIGHT;
    let places = if is_inside { street_doors(doors, place, None).into_iter().map(|door| return door.on_the_map()).collect() } else { vec![flat(place)] };
    let inside = is_inside.then(|| return "Inside the building".to_string());
    let high = (kind == PARACHUTE).then(|| return format!("{height:.0} m above the sea"));
    let note: Vec<String> = notes.into_iter().chain([inside, high]).flatten().collect();
    return places
        .into_iter()
        .map(|spot| {
            return Spot {
                name: Some(what.to_string()),
                note: (!note.is_empty()).then(|| return note.join(". ")),
                ..Spot::new(kind, spot)
            };
        })
        .collect();
}
