//! Where each character lives now.
//!
//! The scripts keep two bits for every house the player can save in: it is open,
//! and the map shows its icon. A house that has both is a home. The save does not
//! say where a house is, but it holds every door of the game with its place, under
//! the hash of the door's name. So the place of a home is that of its front door.
//! The layout of the package cannot look a record up by a hash, which is why the
//! names stand here; `docs/formats/gta-v-save.md` says where they come from.

use super::Instance;
use super::characters::CHARACTERS;
use crate::jooat::{member_hash, stat_hash};
use crate::pso::{Container, KIND_INT, KIND_VECTOR};
use crate::read_u32_be;

/// The two bits of a house that is open and on the map.
const IS_HOME: i32 = 0b11;
const DOOR: &str = "CSaveDoors__DoorState";
/// The game's own spelling.
const DOOR_PLACE: &str = "postion";

struct House
{
    /// Its number in `SAVEHOUSE`.
    number: usize,
    front_door: &'static str,
}

const fn house(number: usize, front_door: &'static str) -> House
{
    return House { number, front_door };
}

/// The houses of Michael, Franklin and Trevor. The one that opens latest in the
/// story comes first, because Trevor's trailer stays open beside the later two.
const HOUSES: [&[House]; CHARACTERS] = [
    &[
        house(0, "doorhash_m_mansion_f_l"),
        // At Trevor's, while he is kept out of the city.
        house(1, "doorhash_t_trailer_cs"),
    ],
    &[house(6, "doorhash_f_house_vh_f"), house(5, "doorhash_f_house_sc_f")],
    &[
        house(4, "doorhash_stripclub_f"),
        house(3, "doorhash_t_apartment_vb"),
        house(2, "doorhash_t_trailer_cs"),
    ],
];

/// How far east and north the home of each character is. One without a home yet,
/// or whose door the save does not hold, has `None`.
pub(crate) type Homes = [Option<[f32; 2]>; CHARACTERS];

pub(super) fn read(container: &Container<'_>, script: Option<&Instance<'_, '_>>) -> Homes
{
    let states = script
        .and_then(|script| return script.structure("RESPAWN_LOCATION_DATA"))
        .and_then(|places| return places.structure("SAVEHOUSE"));
    let Some(states) = states else
    {
        return Homes::default();
    };
    return HOUSES.map(|houses| {
        return houses
            .iter()
            .filter(|house| {
                let state = states.int(&format!("SAVEHOUSE{}", house.number));
                return state.is_some_and(|state| return state & IS_HOME == IS_HOME);
            })
            .find_map(|house| return door_place(container, house.front_door));
    });
}

/// Where the door of this name is.
fn door_place(container: &Container<'_>, name: &str) -> Option<[f32; 2]>
{
    let doors = container.block(member_hash(DOOR))?;
    let size = container.size(doors.type_hash)?;
    let key = container.member(doors.type_hash, member_hash("doorEnumHash"))?;
    let place = container.member(doors.type_hash, member_hash(DOOR_PLACE))?;
    if key.kind != KIND_INT || place.kind != KIND_VECTOR
    {
        return None;
    }
    let wanted = stat_hash(name);
    for index in 0..doors.length.checked_div(size)?
    {
        let door = doors.offset.checked_add(index.checked_mul(size)?)?;
        if read_u32_be(container.body(), door.checked_add(key.offset)?)? != wanted
        {
            continue;
        }
        let east = door.checked_add(place.offset)?;
        let north = east.checked_add(4)?;
        let read = |at: usize| return read_u32_be(container.body(), at).map(f32::from_bits);
        return Some([read(east)?, read(north)?]);
    }
    return None;
}
