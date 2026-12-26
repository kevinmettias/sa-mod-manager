//! What a player can change about each of the three characters: cash, the eight
//! skills of the pause menu, and armour.
//!
//! The game works seven of the skills out again every few seconds of play: a
//! start value, what the character has done so far, and points the scripts gave
//! him (`STAT_UPDATES`). It then overwrites the stored skill with the result.
//! A skill is therefore written together with the points that make the game
//! arrive at the same number. The members and the scripts that prove it are
//! listed in `docs/formats/gta-v-save.md`.

use super::results::{FLIGHT_SCHOOL_OWNERS, RANGE_OWNERS, RANGE_ROUNDS, RAIL_GUN_ROUNDS};
use super::{Instance, ScriptBlock, float_stat, int_stat, int_stat_offset, items, wide_stat};
use crate::pso::{Container, KIND_INT};
use crate::read_u32_be;

/// Michael, Franklin and Trevor, in the game's own order.
pub(crate) const CHARACTERS: usize = 3;
/// The values of one character, in table order.
const VALUES: [Value; 10] = [
    Value::Cash,
    Value::SpecialAbility,
    Value::Skill(Skill::Stamina),
    Value::Skill(Skill::Strength),
    Value::Skill(Skill::LungCapacity),
    Value::Skill(Skill::Driving),
    Value::Skill(Skill::Flying),
    Value::Skill(Skill::Shooting),
    Value::Skill(Skill::Stealth),
    Value::Armour,
];
pub(crate) const VALUE_COUNT: usize = CHARACTERS * VALUES.len();

/// The game keeps every skill and the armour between 0 and this.
const FULL: i32 = 100;
const MILLISECONDS_A_MINUTE: u64 = 60_000;
const MILLISECONDS_A_SECOND: u64 = 1000;

/// Points for a bronze, silver and gold medal.
type Medals = [f32; 3];
const LESSON_MEDALS: Medals = [7.0, 9.0, 12.0];
/// Trevor is a pilot already, so the first two lessons teach him less.
const EASY_LESSON_MEDALS: Medals = [5.0, 7.0, 10.0];
const SHORT_LESSON_MEDALS: Medals = [2.0, 3.0, 5.0];
const RANGE_MEDALS: Medals = [1.0, 2.0, 3.0];
const EASY_LESSONS: [usize; 2] = [0, 1];
const SHORT_LESSON: usize = 4;
/// The two lessons that give no flying points: the helicopter speed run and
/// the first parachute jump.
const LESSONS_WITHOUT_POINTS: [usize; 2] = [9, 10];
const TREVOR: usize = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Value
{
    Cash,
    SpecialAbility,
    Skill(Skill),
    Armour,
}

/// The skills the game works out again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Skill
{
    Stamina,
    Strength,
    LungCapacity,
    Driving,
    Flying,
    Shooting,
    Stealth,
}

/// Where a skill is stored and what each character starts with.
struct SkillFacts
{
    /// The stat, without the character's prefix.
    stat: &'static str,
    /// The group of `STAT_UPDATES` that holds the points for this skill.
    points: &'static str,
    start: [f32; CHARACTERS],
}

impl Skill
{
    fn facts(self) -> SkillFacts
    {
        let (stat, points, initial) = match self
        {
            Self::Stamina => ("STAMINA", "STATS1", [47.0, 51.0, 23.0]),
            Self::Strength => ("STRENGTH", "STATS2", [21.0, 49.0, 79.0]),
            Self::LungCapacity => ("LUNG_CAPACITY", "STATS3", [22.0, 46.0, 28.0]),
            Self::Driving => ("WHEELIE_ABILITY", "STATS4", [54.0, 71.0, 31.0]),
            Self::Flying => ("FLYING_ABILITY", "STATS5", [31.0, 19.0, 82.0]),
            Self::Shooting => ("SHOOTING_ABILITY", "STATS6", [79.0, 24.0, 69.0]),
            Self::Stealth => ("STEALTH_ABILITY", "STATS7", [81.0, 21.0, 49.0]),
        };
        return SkillFacts { stat, points, start: initial };
    }
}

/// One 32-bit word to write into the decrypted body.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Write
{
    pub(crate) at: usize,
    pub(crate) word: u32,
}

impl Write
{
    fn int(at: usize, value: i32) -> Self
    {
        return Self { at, word: value.cast_unsigned() };
    }
}

/// The three characters of one save.
pub(crate) struct Characters<'c, 'a>
{
    container: &'c Container<'a>,
    script: Instance<'c, 'a>,
    /// `PP_INFO_STRUCT`, what the scripts keep for each character.
    players: Instance<'c, 'a>,
}

impl<'c, 'a> Characters<'c, 'a>
{
    pub(crate) fn find(container: &'c Container<'a>) -> Option<Self>
    {
        let script = ScriptBlock::find(container)?;
        let players = script.structure("PP_INFO_STRUCT")?;
        return Some(Self { container, script, players });
    }

    /// Every value of every character, `None` where the save does not hold it.
    pub(crate) fn values(&self) -> Vec<Option<i32>>
    {
        return (0..VALUE_COUNT)
            .map(|index| {
                let (character, value) = value_at(index)?;
                return self.read_int(self.place(character, value)?);
            })
            .collect();
    }

    /// What has to be written so the save, and the running game after it, holds
    /// `wanted` at `index` of [`Self::values`].
    pub(crate) fn change(&self, index: usize, wanted: i32) -> Result<Vec<Write>, String>
    {
        let missing = || return "this save does not record the value to change".to_owned();
        let (character, value) = value_at(index).ok_or_else(missing)?;
        let highest = if value == Value::Cash { i32::MAX } else { FULL };
        if !(0..=highest).contains(&wanted)
        {
            return Err(format!("{wanted} is not between 0 and {highest}"));
        }
        let at = self.place(character, value).ok_or_else(missing)?;
        let mut writes = vec![Write::int(at, wanted)];
        if let Value::Skill(skill) = value
        {
            let (points_at, points) = self
                .points_for(character, skill, wanted)
                .ok_or_else(|| return "this save does not record how the skill was earned".to_owned())?;
            writes.push(Write::int(points_at, points));
            writes.extend(self.maxed_time(character, skill, wanted));
        }
        return Ok(writes);
    }

    /// Where a value is stored in the decrypted body.
    fn place(&self, character: usize, value: Value) -> Option<usize>
    {
        let name = match value
        {
            Value::Cash => "TOTAL_CASH",
            Value::SpecialAbility => "SPECIAL_ABILITY_UNLOCKED",
            Value::Skill(skill) => skill.facts().stat,
            Value::Armour =>
            {
                let armour = self.players.structure("ARMOUR")?;
                let (_, at) = armour.member(&own_name(character, "ARMOUR"), KIND_INT)?;
                return Some(at);
            }
        };
        return int_stat_offset(self.container, &own_name(character, name));
    }

    /// The points that make the game work out `wanted`, and where they go.
    fn points_for(&self, character: usize, skill: Skill, wanted: i32) -> Option<(usize, i32)>
    {
        let facts = skill.facts();
        let start = facts.start.get(character)?;
        let earned = self.earned(character, skill)? + start;
        let group = self.players.structure("STAT_UPDATES")?.structure(facts.points)?;
        let (_, at) = group.member(&own_name(character, "_STATS"), KIND_INT)?;
        let points = wanted.checked_sub(whole(earned))?;
        // Adding the points can round a skill just below a whole number up to it.
        let points = [points, points.checked_sub(1)?]
            .into_iter()
            .find(|points| return whole(earned + float(*points)) == wanted)?;
        return Some((at, points));
    }

    /// What the character has done for a skill, summed the way
    /// `stats_controller.c` does it.
    fn earned(&self, character: usize, skill: Skill) -> Option<f32>
    {
        let int = |name: &str| return int_stat(self.container, &own_name(character, name));
        let since = |name: &str, offset: &str| -> Option<f32> {
            return Some(float(int(name)?.checked_sub(self.offsets(offset)?.int(&own_name(character, offset))?)?));
        };
        let distance = |name: &str, offset: &str| -> Option<f32> {
            let total = float_stat(self.container, &own_name(character, name))?;
            return Some(total - self.offsets(offset)?.float(&own_name(character, offset))?);
        };
        let time = |name: &str, unit: u64| -> Option<f32> {
            let total = wide_stat(self.container, &own_name(character, name))?;
            return Some(float(i32::try_from(total.checked_div(unit)?).ok()?));
        };
        let minutes = |name: &str| return time(name, MILLISECONDS_A_MINUTE);
        return match skill
        {
            Skill::Stamina => Some(
                distance("DIST_RUNNING", "STAT_OFFSET_1")? / 175.0
                    + minutes("TIME_SWIMMING")?
                    + minutes("TIME_DRIVING_BICYCLE")?,
            ),
            Skill::Strength => Some(since("UNARMED_HITS", "STAT_OFFSET_2")? / 20.0),
            Skill::LungCapacity => Some(time("TIME_UNDERWATER", MILLISECONDS_A_SECOND)? / 30.0),
            Skill::Driving => Some(since("NUMBER_NEAR_MISS", "STAT_OFFSET_3")? / 50.0),
            Skill::Flying => Some(
                minutes("TIME_DRIVING_PLANE")? / 10.0
                    + minutes("TIME_DRIVING_HELI")? / 10.0
                    + float(int("PLANE_LANDINGS")?)
                    + self.lesson_points(character)?,
            ),
            Skill::Shooting =>
            {
                let on_missions = int("HITS_MISSION")?;
                let off_missions = int("HITS_PEDS_VEHICLES")?
                    .checked_sub(on_missions)?
                    .checked_sub(self.offsets("STAT_OFFSET_7")?.int(&own_name(character, "STAT_OFFSET_7"))?)?;
                Some(
                    since("HITS_MISSION", "STAT_OFFSET_6")? / 40.0
                        + float(off_missions) / 80.0
                        + self.range_points(character)?,
                )
            }
            Skill::Stealth => Some(
                distance("DIST_WALK_ST", "STAT_OFFSET_4")? / 45.0
                    + since("KILLS_STEALTH", "STAT_OFFSET_5")? / 2.0 * 1.5,
            ),
        };
    }

    /// The part of a stat that came from a replayed mission and does not count.
    fn offsets(&self, name: &str) -> Option<Instance<'c, 'a>>
    {
        return self.players.structure(name);
    }

    fn lesson_points(&self, character: usize) -> Option<f32>
    {
        let school = self
            .script
            .structure("PILOT_SCHOOL_SAVED_ARRAY")?
            .structure(FLIGHT_SCHOOL_OWNERS.get(character)?)?;
        let mut points = 0.0;
        for (number, (lesson, _)) in items::FLIGHT_LESSONS.iter().enumerate()
        {
            if LESSONS_WITHOUT_POINTS.contains(&number)
            {
                continue;
            }
            let medals = if number == SHORT_LESSON
            {
                SHORT_LESSON_MEDALS
            }
            else if character == TREVOR && EASY_LESSONS.contains(&number)
            {
                EASY_LESSON_MEDALS
            }
            else
            {
                LESSON_MEDALS
            };
            points += medal_points(school.structure(lesson)?.int("eMedal")?, medals);
        }
        return Some(points);
    }

    fn range_points(&self, character: usize) -> Option<f32>
    {
        let rounds = self
            .script
            .structure("SHOOTING_RANGE_SAVED_ARRAY")?
            .structure(RANGE_OWNERS.get(character)?)?
            .structure("SRANGE_ROUND_ARRAY")?;
        let mut points = 0.0;
        for round in 0..RANGE_ROUNDS.checked_add(RAIL_GUN_ROUNDS)?
        {
            let medal = rounds.int(&format!("SRANGE_ROUND{round}_MEDAL"))?;
            points += medal_points(medal, RANGE_MEDALS);
        }
        return Some(points);
    }

    /// The game notes the play time at which a skill became full. It does so
    /// only when it raises the skill itself, which it no longer has to.
    fn maxed_time(&self, character: usize, skill: Skill, wanted: i32) -> Option<Write>
    {
        if wanted < FULL
        {
            return None;
        }
        let name = own_name(character, &format!("{}_MAXED", skill.facts().stat));
        let at = int_stat_offset(self.container, &name)?;
        if self.read_int(at)? != 0
        {
            return None;
        }
        let played = wide_stat(self.container, &own_name(character, "TOTAL_PLAYING_TIME"))?;
        return Some(Write::int(at, i32::try_from(played).ok()?));
    }

    fn read_int(&self, at: usize) -> Option<i32>
    {
        return read_u32_be(self.container.body(), at).map(u32::cast_signed);
    }
}

fn value_at(index: usize) -> Option<(usize, Value)>
{
    let character = index.checked_div(VALUES.len())?;
    if character >= CHARACTERS
    {
        return None;
    }
    let value = VALUES.get(index.checked_rem(VALUES.len())?).copied()?;
    return Some((character, value));
}

/// The game prefixes what belongs to one character with his number.
fn own_name(character: usize, name: &str) -> String
{
    return format!("SP{character}_{name}");
}

/// The points for a medal, 1 bronze to 3 gold, and none for any other number.
fn medal_points(medal: i32, medals: Medals) -> f32
{
    let place = medal.checked_sub(1).and_then(|place| return usize::try_from(place).ok());
    return place.and_then(|place| return medals.get(place).copied()).unwrap_or(0.0);
}

/// The scripts count in 32-bit floats, so this does too.
#[allow(clippy::cast_precision_loss)]
fn float(value: i32) -> f32
{
    return value as f32;
}

/// Rounded down, as the scripts do before they keep a skill.
#[allow(clippy::cast_possible_truncation)]
fn whole(value: f32) -> i32
{
    return value.floor() as i32;
}
