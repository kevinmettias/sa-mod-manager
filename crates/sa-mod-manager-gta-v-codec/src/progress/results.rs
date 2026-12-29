//! What the game's own 100% list leaves out: the best result of every mission,
//! stranger, rampage, lesson, range round and race, the strangers the list does
//! not name, who owns each property, and three more collections.
//!
//! The members, their meaning and the scripts that prove it are listed in
//! `docs/formats/gta-v-save.md`.

use super::items::{self, Approach};
use super::{Instance, word_bit};

/// The bit of `RC_FLAGS` the game sets when a stranger's mission is passed.
pub(super) const STRANGER_PASSED_BIT: u32 = 2;
/// Every character keeps his own flight school and shooting range results.
pub(super) const FLIGHT_SCHOOL_OWNERS: [&str; 3] =
    ["structPilotSchool_p0", "structPilotSchool_p1", "structPilotSchool_p2"];
pub(super) const RANGE_OWNERS: [&str; 3] =
    ["RANGE_SAVED_MICHAEL", "RANGE_SAVED_FRANKLIN", "RANGE_SAVED_TREVOR"];
const RAMPAGES: u32 = 5;
/// Range rounds every game has; the rail gun rounds follow them.
pub(super) const RANGE_ROUNDS: u32 = 18;
pub(super) const RAIL_GUN_ROUNDS: u32 = 4;
pub(super) const TRIATHLONS: u32 = 3;
pub(super) const OFF_ROAD_RACES: u32 = 6;

/// Set by the ending as it is chosen. Replaying another ending leaves them.
const KILLED_FLAGS: [&str; 2] = ["FLAG_MICHAEL_KILLED", "FLAG_TREVOR_KILLED"];

/// One mission, stranger or event with the best result the save keeps.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ResultRecord
{
    /// Empty when this save cannot reach the record.
    pub(crate) label: String,
    pub(crate) done: bool,
    pub(crate) result: i32,
}

/// Everything read beside the completion list. A part the save does not hold
/// whole is `None`.
#[derive(Default)]
pub(crate) struct Results
{
    /// Best result in percent; 100 is a gold medal.
    pub(crate) missions: Option<Vec<ResultRecord>>,
    pub(crate) strangers: Option<Vec<ResultRecord>>,
    /// Best medal: 1 bronze, 2 silver, 3 gold.
    pub(crate) medals: Option<Vec<ResultRecord>>,
    /// Best place in a race; 1 is first.
    pub(crate) places: Option<Vec<ResultRecord>>,
    /// Per property: 0 nobody, 1 Michael, 2 Franklin, 3 Trevor.
    pub(crate) property_owners: Option<Vec<u8>>,
    peyotes: Option<[u32; 3]>,
    murder_mystery: Option<u32>,
    sale_signs: Option<u32>,
    /// The game's own count of gold medals in missions and strangers.
    pub(crate) mission_golds: Option<i32>,
    /// 1 when the ending took Michael, and when it took Trevor.
    pub(crate) killed: [Option<i32>; 2],
}

impl Results
{
    pub(super) fn read(script: &Instance<'_, '_>) -> Self
    {
        let word = |name: &str| return script.int(name).map(i32::cast_unsigned);
        return Self {
            missions: read_missions(script),
            strangers: read_strangers(script),
            medals: read_medals(script),
            places: read_places(script),
            property_owners: read_property_owners(script),
            peyotes: read_peyotes(script),
            murder_mystery: word("MURDER_MYSTERY_PROGRESS"),
            sale_signs: word("FOR_SALE_SIGN_DESTROYED_FLAGS"),
            mission_golds: script
                .structure("FLOW_CUSTOM_STRUCT")
                .and_then(|flow| return flow.int("iMissionGolds")),
            killed: KILLED_FLAGS.map(|flag| return story_flag(script, flag)),
        };
    }

    /// Whether this save can play a mission of the story again, by its number in the
    /// game's own list. One that the list does not name counts as playable.
    pub(super) fn can_be_played(&self, mission: u32) -> bool
    {
        let place = items::MISSION_RESULTS.iter().position(|result| return result.index == mission);
        let record = place.and_then(|place| return self.missions.as_ref()?.get(place));
        return record.is_none_or(|record| return !record.label.is_empty());
    }

    /// One peyote plant: land animals first, then birds, then sea animals.
    pub(crate) fn peyote_flag(&self, plant: u32) -> Option<bool>
    {
        let mut bit = plant;
        for (word, count) in self.peyotes?.into_iter().zip(items::PEYOTE_PLANTS)
        {
            if let Some(rest) = bit.checked_sub(count)
            {
                bit = rest;
                continue;
            }
            return word_bit(&[word], bit);
        }
        return None;
    }

    pub(crate) fn murder_mystery_flag(&self, step: u32) -> Option<bool>
    {
        return word_bit(&[self.murder_mystery?], step);
    }

    pub(crate) fn sale_sign_flag(&self, sign: u32) -> Option<bool>
    {
        return word_bit(&[self.sale_signs?], sign);
    }
}

fn story_flag(script: &Instance<'_, '_>, name: &str) -> Option<i32>
{
    return script
        .structure("FLOW_STRUCT")?
        .structure("MF_CONTROLS_STRUCT")?
        .structure("MF_CONTROL_FLAGIDS")?
        .int(name);
}

fn read_missions(script: &Instance<'_, '_>) -> Option<Vec<ResultRecord>>
{
    let flow = script.structure("FLOW_STRUCT")?;
    let missions = flow.structure("MF_MISSION_ARRAY")?;
    let choices = flow.structure("MF_CONTROLS_STRUCT")?.structure("MF_CONTROL_INTIDS")?;
    let records: Option<Vec<ResultRecord>> = items::MISSION_RESULTS
        .iter()
        .map(|mission| {
            let record = missions.structure(&format!("MF_MISSION_STRUCT_{}", mission.index))?;
            let done = record.int("completed")? == 1;
            let reachable = match mission.approach
            {
                Some(Approach { choice, value }) => done || choices.int(choice)? == value,
                None => true,
            };
            return Some(ResultRecord {
                label: if reachable { mission.label.to_owned() } else { String::new() },
                done,
                result: whole_percent(record.float("fStatCompletion")?),
            });
        })
        .collect();
    let mut records = records?;
    for versions in items::ONE_OF_THESE
    {
        leave_out_the_versions_not_played(&mut records, versions);
    }
    return Some(records);
}

/// Once one version of a mission is passed, the others have no name.
fn leave_out_the_versions_not_played(records: &mut [ResultRecord], versions: &[&str])
{
    let is_version = |record: &ResultRecord| return versions.contains(&record.label.as_str());
    if records.iter().any(|record| return is_version(record) && record.done)
    {
        for record in records.iter_mut().filter(|record| return is_version(record) && !record.done)
        {
            record.label.clear();
        }
    }
}

fn read_strangers(script: &Instance<'_, '_>) -> Option<Vec<ResultRecord>>
{
    let strangers = script.structure("SAVED_RANDOM_CHARACTERS")?;
    return items::STRANGER_RESULTS
        .iter()
        .map(|label| {
            let record = strangers.structure(label)?;
            let flags = record.int("RC_FLAGS")?.cast_unsigned();
            return Some(ResultRecord {
                label: (*label).to_owned(),
                done: word_bit(&[flags], STRANGER_PASSED_BIT)?,
                result: whole_percent(record.float("fStatCompletion")?),
            });
        })
        .collect();
}

fn read_medals(script: &Instance<'_, '_>) -> Option<Vec<ResultRecord>>
{
    let mut medals = read_rampages(script)?;
    medals.extend(read_flight_school(script)?);
    medals.extend(read_shooting_range(script)?);
    return Some(medals);
}

fn read_rampages(script: &Instance<'_, '_>) -> Option<Vec<ResultRecord>>
{
    let rampages = script
        .structure("RAMPAGE_SAVED_ARRAY")?
        .structure("structRampagePlayerData")?;
    return (1..=RAMPAGES)
        .map(|number| {
            let medal = rampages.structure(&format!("Rampage{number}"))?.int("MedalIndex")?;
            return Some(medal_record(format!("RAMPAGE_{number}"), medal));
        })
        .collect();
}

/// The best medal any of the three characters has in each lesson.
fn read_flight_school(script: &Instance<'_, '_>) -> Option<Vec<ResultRecord>>
{
    let school = script.structure("PILOT_SCHOOL_SAVED_ARRAY")?;
    let characters = structures(&school, &FLIGHT_SCHOOL_OWNERS)?;
    return items::FLIGHT_LESSONS
        .iter()
        .map(|(lesson, label)| {
            let medal = best(&characters, |character| {
                return character.structure(lesson)?.int("eMedal");
            })?;
            return Some(medal_record((*label).to_owned(), medal));
        })
        .collect();
}

/// The best medal any of the three characters has in each round. The rail gun
/// is not in every game, so its rounds count once one of them has a medal.
fn read_shooting_range(script: &Instance<'_, '_>) -> Option<Vec<ResultRecord>>
{
    let range = script.structure("SHOOTING_RANGE_SAVED_ARRAY")?;
    let mut rounds = Vec::with_capacity(RANGE_OWNERS.len());
    for character in structures(&range, &RANGE_OWNERS)?
    {
        rounds.push(character.structure("SRANGE_ROUND_ARRAY")?);
    }
    let read = |first: u32, count: u32| -> Option<Vec<ResultRecord>> {
        return (0..count)
            .map(|place| {
                let round = first.checked_add(place)?;
                let member = format!("SRANGE_ROUND{round}_MEDAL");
                let medal = best(&rounds, |character| return character.int(&member))?;
                return Some(medal_record(format!("RANGE_{round}"), medal));
            })
            .collect();
    };
    let mut medals = read(0, RANGE_ROUNDS)?;
    let mut rail_gun = read(RANGE_ROUNDS, RAIL_GUN_ROUNDS)?;
    if !rail_gun.iter().any(|round| return round.done)
    {
        for round in &mut rail_gun
        {
            round.label.clear();
        }
    }
    medals.extend(rail_gun);
    return Some(medals);
}

fn read_places(script: &Instance<'_, '_>) -> Option<Vec<ResultRecord>>
{
    let triathlons = script.structure("TRIATHLON_SAVED_STRUCT")?.structure("TRI_RANKS")?;
    let races = script.structure("OFFROAD_SAVED_STRUCT")?.structure("OFFROAD_RANKS")?;
    let mut places = read_ranks(&triathlons, "TRI", TRIATHLONS)?;
    places.extend(read_ranks(&races, "OFFROAD", OFF_ROAD_RACES)?);
    return Some(places);
}

fn read_ranks(ranks: &Instance<'_, '_>, series: &str, count: u32) -> Option<Vec<ResultRecord>>
{
    return (0..count)
        .map(|race| {
            let place = ranks.int(&format!("{series}_RANKS_BestRank_{race}"))?;
            return Some(ResultRecord {
                label: format!("{series}_{}", race.checked_add(1)?),
                done: place > 0,
                result: place,
            });
        })
        .collect();
}

fn read_property_owners(script: &Instance<'_, '_>) -> Option<Vec<u8>>
{
    let properties = script.structure("PROPERTIES_SAVED_DATA")?.structure("OwnershipData")?;
    return items::PROPERTIES
        .iter()
        .map(|property| {
            let owner = properties.structure(property)?.int("propertyOwner")?;
            // The game numbers its characters from 0 and stores 145 for nobody.
            return Some(match owner
            {
                0 => 1,
                1 => 2,
                2 => 3,
                _ => 0,
            });
        })
        .collect();
}

fn read_peyotes(script: &Instance<'_, '_>) -> Option<[u32; 3]>
{
    let found = script.structure("PEYOTE_PICKUP_OF_TYPE_FOUND")?;
    let word = |kind: u32| -> Option<u32> {
        return found
            .int(&format!("PEYOTE_PICKUP_OF_TYPE_FOUND_{kind}"))
            .map(i32::cast_unsigned);
    };
    return Some([word(0)?, word(1)?, word(2)?]);
}

fn structures<'c, 'a>(
    parent: &Instance<'c, 'a>,
    names: &[&str],
) -> Option<Vec<Instance<'c, 'a>>>
{
    return names.iter().map(|name| return parent.structure(name)).collect();
}

/// The highest value any character has, when every character's can be read.
fn best<'c, 'a>(
    characters: &[Instance<'c, 'a>],
    value: impl Fn(&Instance<'c, 'a>) -> Option<i32>,
) -> Option<i32>
{
    let values: Option<Vec<i32>> = characters.iter().map(value).collect();
    return values?.into_iter().max();
}

fn medal_record(label: String, medal: i32) -> ResultRecord
{
    return ResultRecord { label, done: medal > 0, result: medal };
}

/// The game stores whole percentages in a float. Anything that is not one is
/// rounded down, so it can never become a gold medal.
fn whole_percent(value: f32) -> i32
{
    let steps = (1..=100i16).filter(|step| return value >= f32::from(*step)).count();
    return i32::try_from(steps).unwrap_or(0);
}
