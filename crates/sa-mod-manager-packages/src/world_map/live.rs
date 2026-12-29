//! Where the player is while the game runs, read out of the running program. The
//! package says for each version of the program where that keeps it. Nothing is ever
//! written there: the memory that is handed in can only be read.

mod counts;

use crate::prelude::*;
use self::counts::{Counted, ListSchema, NumberSchema};
pub use self::counts::LiveCounts;

/// The memory of a running program.
pub trait ProgramMemory
{
    /// Where the system put the program, which can be another place each time.
    fn base(&self) -> u64;

    /// Fill `into` with what stands from `at` on. `false` where nothing can be read.
    fn read(&self, at: u64, into: &mut [u8]) -> bool;
}

/// `[[live]]` of `world-map.toml`: one version of the program.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct LiveSchema
{
    /// What people call this version, for whoever reads the package.
    version: String,
    /// The place the program was built for. All fixed places below count from there.
    base: u64,
    /// What only this version holds.
    known_by: ValueSchema,
    /// The three numbers of the player's place.
    position: Vec<u64>,
    /// Which of the three go across the map and up it: `x` and `y` unless given.
    axes: Option<[String; 2]>,
    /// The three numbers of the direction the player faces, of any length.
    forward: Option<Vec<u64>>,
    /// Holds while the player is in the game, and not in its menu or a loading screen.
    playing: Option<ValueSchema>,
    /// Holds in the open. The place inside of a house can be anywhere.
    outdoors: Option<ValueSchema>,
    /// The lists of a save, where the running game keeps them.
    #[serde(default)]
    list: Vec<ListSchema>,
    /// The fields of a save that stand alone.
    #[serde(default)]
    number: Vec<NumberSchema>,
}

/// A whole number of four bytes, and what it has to be.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ValueSchema
{
    at: Vec<u64>,
    is: u32,
}

/// The way to a value: a fixed place, and for each further number the pointer that
/// stands there, that many bytes on.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Path
{
    /// From the base of the program.
    first: u64,
    then: Vec<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Condition
{
    at: Path,
    is: u32,
}

/// One of the three numbers of a place, or what it is the other way round.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Axis
{
    number: usize,
    is_turned: bool,
}

/// One version of the program, and where it keeps the player.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LiveProgram
{
    pub version: String,
    known_by: Condition,
    position: Path,
    axes: [Axis; 2],
    forward: Option<Path>,
    playing: Option<Condition>,
    outdoors: Option<Condition>,
    counted: Counted,
}

/// Where the player is at this moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LivePlayer
{
    pub world: [f64; 2],
    /// How high they are, in the heights of the world.
    pub height: Option<f64>,
    /// The direction they face, one unit long.
    pub forward: Option<[f64; 2]>,
    /// Else they are in a house, and `world` is no place of the map.
    pub is_outdoors: bool,
}

/// Below this no program keeps anything: a pointer that is not set yet.
const FIRST_PLACE: u64 = 0x1_0000;

/// No map reaches further. What does is not the player.
const FARTHEST: f64 = 100_000.0;

impl Path
{
    fn parse(places: &[u64], base: u64) -> Result<Self, String>
    {
        let (first, then) = places.split_first().ok_or("an address is empty")?;
        let first = first.checked_sub(base).ok_or_else(|| return format!("the address {first:#x} lies before the `base`"))?;
        return Ok(Self { first, then: then.to_vec() });
    }

    fn find(&self, memory: &dyn ProgramMemory) -> Option<u64>
    {
        return follow(memory, memory.base().checked_add(self.first)?, &self.then);
    }

    /// The three numbers that stand there.
    fn numbers(&self, memory: &dyn ProgramMemory) -> Option<[f64; 3]>
    {
        let [a0, a1, a2, a3, b0, b1, b2, b3, c0, c1, c2, c3] = read(memory, self.find(memory)?)?;
        let numbers = [[a0, a1, a2, a3], [b0, b1, b2, b3], [c0, c1, c2, c3]].map(|bytes| return f64::from(f32::from_le_bytes(bytes)));
        return Some(numbers).filter(|numbers| return numbers.iter().all(|number| return number.is_finite()));
    }
}

/// Go on from a place: by the pointer that stands there, so many bytes on, and again.
fn follow(memory: &dyn ProgramMemory, from: u64, then: &[u64]) -> Option<u64>
{
    let mut at = from;
    for step in then
    {
        let pointer = u64::from(u32::from_le_bytes(read(memory, at)?));
        at = Some(pointer).filter(|pointer| return *pointer >= FIRST_PLACE)?.checked_add(*step)?;
    }
    return Some(at);
}

fn read<const LENGTH: usize>(memory: &dyn ProgramMemory, at: u64) -> Option<[u8; LENGTH]>
{
    let mut bytes = [0; LENGTH];
    return memory.read(at, &mut bytes).then_some(bytes);
}

impl Condition
{
    fn parse(value: &ValueSchema, base: u64) -> Result<Self, String>
    {
        return Ok(Self { at: Path::parse(&value.at, base)?, is: value.is });
    }

    fn holds(&self, memory: &dyn ProgramMemory) -> bool
    {
        let found = self.at.find(memory).and_then(|at| return read(memory, at));
        return found.map(u32::from_le_bytes) == Some(self.is);
    }
}

impl Axis
{
    fn parse(name: &str) -> Result<Self, String>
    {
        let (is_turned, letter) = name.strip_prefix('-').map_or((false, name), |letter| return (true, letter));
        let number = ["x", "y", "z"].iter().position(|known| return *known == letter);
        let number = number.ok_or_else(|| return format!("`{name}` is none of the axes x, y and z"))?;
        return Ok(Self { number, is_turned });
    }

    fn of(self, numbers: [f64; 3]) -> f64
    {
        let number = numbers.get(self.number).copied().unwrap_or_default();
        return if self.is_turned { -number } else { number };
    }
}

impl LiveProgram
{
    pub(super) fn parse(schema: &LiveSchema) -> Result<Self, AppError>
    {
        let refused = |why: String| return AppError::Usage(format!("world-map.toml live `{}`: {why}", schema.version));
        let base = schema.base;
        let condition = |value: &ValueSchema| return Condition::parse(value, base).map_err(refused);
        let path = |places: &[u64]| return Path::parse(places, base).map_err(refused);
        let axes = schema.axes.as_ref().map_or(["x", "y"], |[across, along]| return [across.as_str(), along.as_str()]);
        let [across, along] = axes.map(|name| return Axis::parse(name).map_err(refused));
        return Ok(Self {
            version: schema.version.clone(),
            known_by: condition(&schema.known_by)?,
            position: path(&schema.position)?,
            axes: [across?, along?],
            forward: schema.forward.as_deref().map(path).transpose()?,
            playing: schema.playing.as_ref().map(condition).transpose()?,
            outdoors: schema.outdoors.as_ref().map(condition).transpose()?,
            counted: Counted::parse(&schema.list, &schema.number, base).map_err(refused)?,
        });
    }

    /// Ask the running game only for what has one of these names in the save, which are those
    /// that a checklist reads.
    pub(super) fn count_only(&mut self, names: &BTreeSet<&str>)
    {
        self.counted.read_only(names);
    }

    /// Whether the running program is this version.
    #[must_use]
    pub fn is_it(&self, memory: &dyn ProgramMemory) -> bool
    {
        return self.known_by.holds(memory);
    }

    /// What the game has counted by now, while there is a player in it. Nothing where the
    /// package does not say how to read it.
    #[must_use]
    pub fn counts(&self, memory: &dyn ProgramMemory) -> Option<LiveCounts>
    {
        let _ = self.player(memory)?;
        return self.counted.read(memory);
    }

    /// The player, while there is one in the game.
    #[must_use]
    pub fn player(&self, memory: &dyn ProgramMemory) -> Option<LivePlayer>
    {
        if self.playing.as_ref().is_some_and(|playing| return !playing.holds(memory))
        {
            return None;
        }
        let on_map = |numbers: [f64; 3]| return self.axes.map(|axis| return axis.of(numbers));
        let place = self.position.numbers(memory)?;
        let world = on_map(place);
        // Three times nothing is a player whom the game has not put anywhere yet.
        let is_nowhere = place.iter().all(|number| return number.abs() < f64::EPSILON);
        if is_nowhere || world.iter().any(|number| return number.abs() > FARTHEST)
        {
            return None;
        }
        let forward = self.forward.as_ref().and_then(|forward| return forward.numbers(memory)).map(on_map);
        let forward = forward.and_then(|[across, along]| {
            let length = across.hypot(along);
            return (length > f64::EPSILON).then(|| return [across / length, along / length]);
        });
        let is_outdoors = self.outdoors.as_ref().is_none_or(|outdoors| return outdoors.holds(memory));
        // Of the three numbers it is the one that no axis of the map takes.
        let height = (0..).zip(place).find(|(number, _)| return self.axes.iter().all(|axis| return axis.number != *number)).map(|(_, height)| return height);
        return Some(LivePlayer { world, height, forward, is_outdoors });
    }
}

#[cfg(test)]
mod tests
{
    use super::*;

    /// A program at another place than it was built for: the marks of its version, the
    /// state of the game, whether the player is inside, and a pointer to the player.
    struct Memory
    {
        parts: Vec<(u64, Vec<u8>)>,
    }

    impl ProgramMemory for Memory
    {
        fn base(&self) -> u64
        {
            return 0x70_0000;
        }

        fn read(&self, at: u64, into: &mut [u8]) -> bool
        {
            let part = self.parts.iter().find_map(|(from, bytes)| {
                let from = usize::try_from(at.checked_sub(*from)?).ok()?;
                return bytes.get(from..from.checked_add(into.len())?);
            });
            if let Some(part) = part
            {
                into.copy_from_slice(part);
            }
            return part.is_some();
        }
    }

    fn numbers(numbers: [f32; 3]) -> Vec<u8>
    {
        return numbers.iter().flat_map(|number| return number.to_le_bytes()).collect();
    }

    fn running(state: u32, inside: u32, at: [f32; 3]) -> Memory
    {
        return Memory {
            parts: vec![
                (0x70_1000, 0x94BF_u32.to_le_bytes().to_vec()),
                (0x70_2000, state.to_le_bytes().to_vec()),
                (0x70_3000, inside.to_le_bytes().to_vec()),
                (0x70_4000, 0x90_0000_u32.to_le_bytes().to_vec()),
                (0x90_0014, 0x91_0000_u32.to_le_bytes().to_vec()),
                (0x91_0010, numbers([0.0, -3.0, 4.0])),
                (0x91_0030, numbers(at)),
            ],
        };
    }

    const LIVE: &str = r#"
version = "1.0"
base = 0x400000
known_by = { at = [0x401000], is = 0x94BF }
playing = { at = [0x402000], is = 9 }
outdoors = { at = [0x403000], is = 0 }
position = [0x404000, 0x14, 0x30]
forward = [0x404000, 0x14, 0x10]
"#;

    fn program(more: &str) -> Result<LiveProgram, AppError>
    {
        let schema: LiveSchema = toml::from_str(&format!("{LIVE}{more}")).expect("the table is valid");
        return LiveProgram::parse(&schema);
    }

    #[test]
    fn the_player_is_found_wherever_the_program_lies()
    {
        let program = program("").expect("the addresses are valid");
        let memory = running(9, 0, [2571.0, -2117.5, 13.75]);
        assert!(program.is_it(&memory));
        let player = LivePlayer { world: [2571.0, -2117.5], height: Some(13.75), forward: Some([0.0, -1.0]), is_outdoors: true };
        assert_eq!(program.player(&memory), Some(player));
        let inside = program.player(&running(9, 3, [2571.0, -2117.5, 1013.0]));
        assert_eq!(inside.map(|player| return player.is_outdoors), Some(false));
    }

    #[test]
    fn a_menu_another_version_and_numbers_that_are_no_place_give_no_player()
    {
        let program = program("").expect("the addresses are valid");
        assert_eq!(program.player(&running(7, 0, [1.0, 2.0, 3.0])), None, "it is loading");
        assert_eq!(program.player(&running(9, 0, [f32::NAN, 2.0, 3.0])), None);
        assert_eq!(program.player(&running(9, 0, [1.0e9, 2.0, 3.0])), None);
        assert_eq!(program.player(&running(9, 0, [0.0; 3])), None, "nobody was put there");
        let mut memory = running(9, 0, [1.0, 2.0, 3.0]);
        memory.parts.retain(|(at, _)| return *at != 0x70_4000 && *at != 0x70_1000);
        assert!(!program.is_it(&memory));
        memory.parts.push((0x70_4000, vec![0; 4]));
        assert_eq!(program.player(&memory), None, "there is no player yet");
    }

    #[test]
    fn a_game_can_count_height_in_the_middle_and_the_other_way_round()
    {
        let program = program("axes = [\"-x\", \"z\"]").expect("the axes are valid");
        let player = program.player(&running(9, 0, [10.0, 50.0, 30.0])).expect("a player");
        assert_eq!((player.world, player.forward), ([-10.0, 30.0], Some([0.0, 1.0])));
        assert_eq!(player.height, Some(50.0));
    }

    #[test]
    fn a_mistake_in_the_table_names_the_version()
    {
        let refused = |text: String| {
            let schema: LiveSchema = toml::from_str(&text).expect("the table is valid");
            return LiveProgram::parse(&schema).expect_err("refused").to_string();
        };
        let before = refused(LIVE.replace("[0x404000, 0x14, 0x30]", "[0x4000, 0x14]"));
        assert!(before.contains("`1.0`") && before.contains("0x4000"), "{before}");
        assert!(refused(LIVE.replace("[0x404000, 0x14, 0x30]", "[]")).contains("empty"));
        assert!(refused(format!("{LIVE}axes = [\"x\", \"up\"]")).contains("`up`"));
    }
}
