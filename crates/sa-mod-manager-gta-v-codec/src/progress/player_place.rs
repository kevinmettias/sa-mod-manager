//! Where each character was last seen, who is played, and the time of day.
//!
//! The scripts note the place of a character whenever the player leaves him,
//! and of the one being played while he plays (`LAST_KNOWN_XCOORD`). A place
//! of 0, 0, 0 means the scripts know none. The clock is in the game's own
//! variables, a block of the save beside the scripts' one.

use super::Instance;
use crate::jooat::member_hash;
use crate::pso::{Container, KIND_UNSIGNED};
use crate::read_u32_be;

const PLACES: &str = "LAST_KNOWN_XCOORD";
const AXES: [&str; 3] = ["X", "Y", "Z"];
const SIMPLE_VARIABLES: &str = "CSimpleVariablesSaveStructure";
/// The two numbers of the clock the table holds, in its order, and how far each
/// of them counts.
pub(super) const CLOCK: [(&str, i32); 2] = [("GameClockHour", 23), ("GameClockMinute", 59)];

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Whereabouts
{
    /// Michael, Franklin and Trevor. A character whose place is not known has
    /// `None`, and so has a save that keeps no places at all.
    pub(crate) places: Option<[Option<[f32; 3]>; 3]>,
    /// The number of the character being played.
    pub(crate) character: Option<i32>,
    /// Hour and minute.
    pub(crate) clock: [Option<i32>; 2],
}

impl Whereabouts
{
    pub(super) fn read(container: &Container<'_>, script: Option<&Instance<'_, '_>>) -> Self
    {
        let players = script.and_then(|script| return script.structure("PP_INFO_STRUCT"));
        let places = players.as_ref().and_then(|players| return players.structure(PLACES));
        return Self {
            places: places.as_ref().and_then(read_places),
            character: players.as_ref().and_then(|players| return players.int("PP_CURRENT_PED")),
            clock: CLOCK.map(|(name, _)| {
                let at = clock_offset(container, name)?;
                return i32::try_from(read_u32_be(container.body(), at)?).ok();
            }),
        };
    }
}

fn read_places(places: &Instance<'_, '_>) -> Option<[Option<[f32; 3]>; 3]>
{
    let mut read = [None; 3];
    for (character, place) in read.iter_mut().enumerate()
    {
        let mut coordinates = [0.0; 3];
        for (coordinate, axis) in coordinates.iter_mut().zip(AXES)
        {
            *coordinate = places.float(&format!("SP{character}_LAST_KNOWN_{axis}COORD"))?;
        }
        let known = coordinates.iter().any(|coordinate| return coordinate.abs() > f32::EPSILON);
        *place = known.then_some(coordinates);
    }
    return Some(read);
}

/// Where a number of the clock is stored in the decrypted body.
pub(super) fn clock_offset(container: &Container<'_>, name: &str) -> Option<usize>
{
    let block = container.block(member_hash(SIMPLE_VARIABLES))?;
    let (_, at) = Instance::new(container, block.type_hash, block.offset)?.member(name, KIND_UNSIGNED)?;
    return Some(at);
}
