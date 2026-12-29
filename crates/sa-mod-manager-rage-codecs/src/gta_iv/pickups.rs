//! What lies about in the city and comes back after it was taken: weapons, first
//! aid and body armour. The script that starts a story creates all of them.
//! Sources and checks: `docs/formats/gta-iv-save.md`, "Pickups that come back".

use crate::script::{Action, Operand};
use crate::{CodecError, FileSource};

use super::item_places::{ItemPlaces, Told};
use super::script_places::{constant_height, constant_point};
use super::script_positions::{CREATE_PICKUP, PICKUP_SCRIPT};
use super::scripts::Scripts;

/// The hash of `cj_first_aid_pickup`.
const FIRST_AID_MODEL: i32 = 0x3FC6_2578;
/// The hash of `ec_bpjacket`.
const ARMOUR_MODEL: i32 = 0x972D_AA10_u32.cast_signed();

/// The weapons by their place in the game's list of weapons.
const WEAPONS: [(i32, &str); 16] = [
    (1, "Baseball bat"),
    (2, "Pool cue"),
    (3, "Knife"),
    (4, "Grenades"),
    (5, "Molotov cocktails"),
    (7, "Pistol"),
    (9, "Combat pistol"),
    (10, "Pump shotgun"),
    (11, "Combat shotgun"),
    (12, "Micro SMG"),
    (13, "SMG"),
    (14, "Assault rifle"),
    (15, "Carbine rifle"),
    (16, "Combat sniper"),
    (17, "Sniper rifle"),
    (18, "RPG"),
];

/// Every pickup that comes back, under its kind: `weapon`, `first-aid`, `armour`.
///
/// # Errors
///
/// When the story has no such script, or it creates none.
pub fn pickups<S: FileSource>(scripts: &Scripts<'_, S>) -> Result<ItemPlaces, CodecError>
{
    let mut told = Vec::new();
    // The script asks a function of its own for the model of a weapon, right before
    // it creates the pickup.
    let mut asked = None;
    for event in scripts.events(PICKUP_SCRIPT)?
    {
        let (weapon, arguments) = match event?.action
        {
            Action::Native { hash: CREATE_PICKUP, arguments } => (asked.take(), arguments),
            Action::Call { arguments, .. } =>
            {
                asked = match arguments.as_slice()
                {
                    [Operand::Integer(weapon)] => Some(*weapon),
                    _ => None,
                };
                continue;
            }
            _ => continue,
        };
        // Model, how it comes back, the rounds, then its position.
        let [model, _, rounds, position @ ..] = arguments.as_slice() else
        {
            continue;
        };
        let what = match model
        {
            Operand::Integer(FIRST_AID_MODEL) => Some(("first-aid", "First aid")),
            Operand::Integer(ARMOUR_MODEL) => Some(("armour", "Body armour")),
            Operand::Unknown => WEAPONS.iter().find(|(number, _)| return Some(*number) == weapon).map(|(_, name)| return ("weapon", *name)),
            _ => None,
        };
        if let (Some((kind, name)), Some(place)) = (what, constant_point(position))
        {
            let note = match rounds
            {
                Operand::Integer(rounds) if *rounds > 0 && kind == "weapon" => Some(format!("{rounds} rounds")),
                _ => None,
            };
            told.push(Told { kind, place, height: constant_height(position), name: name.into(), note });
        }
    }
    if told.is_empty()
    {
        return Err(CodecError::new(format!("`{PICKUP_SCRIPT}` creates no weapons, first aid or armour")));
    }
    return Ok(ItemPlaces::Told(told));
}
