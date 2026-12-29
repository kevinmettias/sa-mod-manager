//! The made-up result records of a synthetic save, as the nested groups of
//! named numbers the script save block keeps them in.

use super::super::items;
use crate::jooat::member_hash;
use crate::pso::{KIND_FLOAT, KIND_INT, KIND_STRUCTURE};

/// Hashes of the generated structures, apart from the fixture's own.
const FIRST_STRUCTURE: u32 = 0xb100_0000;
/// The game leaves a word free after each number.
const NUMBER_SIZE: usize = 8;

const SCRAP_WORDS: [&str; 2] = ["GLOBAL_SCRAP_DATA_iScrap0to31", "GLOBAL_SCRAP_DATA_iScrap32to63"];

const STOCK_CARS_WON: [&str; 5] = [
    "COUNTRY_RACE_bStallionUnlocked",
    "COUNTRY_RACE_bGauntletUnlocked",
    "COUNTRY_RACE_bDominatorUnlocked",
    "COUNTRY_RACE_bBuffaloUnlocked",
    "COUNTRY_RACE_bMarshallUnlocked",
];

/// One saved value: a number, or a group of named values.
enum Saved
{
    Int(i32),
    Float(f32),
    Group(Vec<(String, Saved)>),
}

/// A structure of the schema: its hash, its size and its members.
pub(super) type Definition = (u32, usize, Vec<(u32, u8, usize, u32)>);

/// The records a test sets; everything else is "not done".
#[derive(Clone, Default)]
pub(super) struct SavedResults
{
    /// Mission number, completed, best result in percent.
    pub(super) missions: Vec<(u32, i32, f32)>,
    pub(super) choices: Vec<(&'static str, i32)>,
    /// Member name, `RC_FLAGS`, best result in percent.
    pub(super) strangers: Vec<(&'static str, i32, f32)>,
    pub(super) rampages: [i32; 5],
    /// Character, lesson member, medal.
    pub(super) lessons: Vec<(usize, &'static str, i32)>,
    /// Character, round, medal.
    pub(super) rounds: Vec<(usize, u32, i32)>,
    pub(super) triathlons: [i32; 3],
    pub(super) races: [i32; 7],
    pub(super) owners: Vec<(&'static str, i32)>,
    pub(super) peyotes: [i32; 4],
    pub(super) murder_mystery: i32,
    pub(super) sale_signs: i32,
    pub(super) golds: i32,
    /// Best time in seconds in each stunt plane time trial.
    pub(super) trial_times: [f32; 5],
    pub(super) armour: [i32; 3],
    /// Skill number in `STAT_UPDATES`, character, points.
    pub(super) points: Vec<(usize, usize, i32)>,
    /// Numbers of the collections, activities and story flags that are not 0,
    /// by the name of the member.
    pub(super) kept: Vec<(&'static str, i32)>,
    /// Where each character was last seen.
    pub(super) places: [[f32; 3]; 3],
    /// What the characters carry; `None` for a save without the record.
    pub(super) carried: Option<Carried>,
    /// The states of the first houses the player can save in.
    pub(super) houses: Vec<i32>,
    /// The noted actors of the Director Mode: place, number and model.
    pub(super) actors: Vec<(usize, i32, i32)>,
    /// A top-level member this save does not hold.
    pub(super) without: Option<&'static str>,
}

/// The filled slots of the characters' weapons; every other slot is empty.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Carried
{
    /// Character, slot, and its weapon, ammunition, parts, tint and livery.
    pub(super) slots: Vec<(usize, usize, [i32; 5])>,
    /// The same of the list of later weapons.
    pub(super) later: Vec<(usize, usize, [i32; 5])>,
    /// The slots of an older version of the game keep no livery.
    pub(super) without_livery: bool,
}

const SLOT_NUMBERS: [&str; 5] = ["WEAPON", "AMMO", "MOD", "TINT", "CAMO"];

impl Carried
{
    /// The slots of one character, by the names of the script.
    fn of(&self, character: usize) -> Saved
    {
        let names = if self.without_livery { &SLOT_NUMBERS[..4] } else { &SLOT_NUMBERS[..] };
        let list = |filled: &[(usize, usize, [i32; 5])], count: usize| {
            return group((0..count).flat_map(|slot| {
                let held = filled.iter().find(|(who, place, _)| return (*who, *place) == (character, slot));
                let numbers = held.map_or([0; 5], |(.., numbers)| return *numbers);
                return names.iter().zip(numbers).map(move |(name, number)| {
                    return (format!("{name}_IN_SLOT_{slot}"), Saved::Int(number));
                });
            }));
        };
        return group([("WEAPON_INFO", list(&self.slots, 44)), ("DLC_INFO", list(&self.later, 51))]);
    }
}

fn group<Name: Into<String>>(values: impl IntoIterator<Item = (Name, Saved)>) -> Saved
{
    return Saved::Group(values.into_iter().map(|(name, value)| return (name.into(), value)).collect());
}

fn numbered(prefix: &str, first: usize, values: &[i32]) -> Saved
{
    return group(values.iter().enumerate().map(|(index, value)| {
        return (format!("{prefix}{}", first + index), Saved::Int(*value));
    }));
}

impl SavedResults
{
    /// The top-level members of the script block these records live in, each
    /// with its bytes, and the structures they are made of. `start` is where
    /// the first one is placed.
    pub(super) fn members(
        &self,
        start: usize,
    ) -> (Vec<u8>, Vec<(u32, u8, usize, u32)>, Vec<Definition>)
    {
        let mut bytes = Vec::new();
        let mut definitions = Vec::new();
        let mut members = Vec::new();
        for (name, value) in self.top_level()
        {
            if Some(name) != self.without
            {
                let at = start + bytes.len();
                let (kind, reference) = write(&value, &mut bytes, &mut definitions);
                members.push((member_hash(name), kind, at, reference));
            }
        }
        return (bytes, members, definitions);
    }

    fn top_level(&self) -> Vec<(&'static str, Saved)>
    {
        return vec![
            ("FLOW_STRUCT", self.flow()),
            ("FLOW_CUSTOM_STRUCT", group([("iMissionGolds", Saved::Int(self.golds)), ("spInitBitset", self.number("spInitBitset"))])),
            ("SAVED_RANDOM_CHARACTERS", self.strangers()),
            ("RAMPAGE_SAVED_ARRAY", group([("structRampagePlayerData", self.rampages())])),
            ("PILOT_SCHOOL_SAVED_ARRAY", self.flight_school()),
            ("SHOOTING_RANGE_SAVED_ARRAY", self.shooting_range()),
            (
                "TRIATHLON_SAVED_STRUCT",
                group([
                    ("TRI_RANKS", numbered("TRI_RANKS_BestRank_", 0, &self.triathlons)),
                    ("TRIATHLON_eCurrentUnlock", self.number("TRIATHLON_eCurrentUnlock")),
                ]),
            ),
            (
                "OFFROAD_SAVED_STRUCT",
                group([
                    ("OFFROAD_RANKS", numbered("OFFROAD_RANKS_BestRank_", 0, &self.races)),
                    ("OFFROAD_eCurrentRace", self.number("OFFROAD_eCurrentRace")),
                ]),
            ),
            (
                "STREET_RACE_SAVED_STRUCT",
                self.numbers(&["eStreetRaceToUnlock", "iStreetRaceUnlocked", "iStreetRaceWon"]),
            ),
            ("SEA_RACE_SAVED_STRUCT", self.numbers(&["iSeaRaceWon"])),
            ("TENNIS_SAVE_DATA", self.numbers(&["TENNIS_iSavedFlags"])),
            ("DIRECTOR_SAVED_STRUCT", self.director()),
            ("BASEJUMP_SAVED_STRUCT", self.numbers(&["BJ_iCompletedFlags"])),
            ("BAIL_BOND_SAVED_STRUCT", self.numbers(&["Launcher_Bit_Flags"])),
            ("VEHICLE_GEN_SAVED_DATA_STRUCT", group([("VEHICLE_GEN_PROPERTIES", self.counted("VEHGEN_", 24))])),
            ("SHOPROBBERIES_SAVED_STRUCT", group([("ShopRob_NumTimesRobbed_Array", self.counted("ShopRob_NumTimesRobbed", 19))])),
            (
                "RANDOM_EVENTS_SAVED",
                group([
                    ("RE_VAR_COMPLETE", numbered("RAND_EVENT_Var", 0, &[0; 34])),
                    ("RE_NUMBER_OF_PEDS_DELIVERED", self.number("RE_NUMBER_OF_PEDS_DELIVERED")),
                ]),
            ),
            ("FINANCE_SAVED_ARRAY", self.numbers(&["Profloss"])),
            ("COUNTRY_RACE_SAVED_STRUCT", self.numbers(&STOCK_CARS_WON)),
            (
                "SPTT_DATA_SAVED_STRUCT",
                group([(
                    "SPTT_TIMES",
                    group(self.trial_times.iter().enumerate().map(|(trial, time)| {
                        return (format!("SPTT_TIMES_BestTime_{trial}"), Saved::Float(*time));
                    })),
                )]),
            ),
            ("LETTER_SCRAPS_SAVED_STRUCT", self.numbers(&SCRAP_WORDS)),
            ("SPACESHIP_PARTS_SAVED_STRUCT", self.numbers(&SCRAP_WORDS)),
            ("STUNT_JUMPS_SAVED_STRUCT", self.numbers(&["STUNT_JUMPS_iStuntJumpsCompleted"])),
            ("PEYOTE_ANIMAL_SEEN", self.number("PEYOTE_ANIMAL_SEEN")),
            ("PEYOTE_PROGRESSION_COMPLETE", self.number("PEYOTE_PROGRESSION_COMPLETE")),
            ("PROPERTIES_SAVED_DATA", group([("OwnershipData", self.properties())])),
            (
                "PEYOTE_PICKUP_OF_TYPE_FOUND",
                numbered("PEYOTE_PICKUP_OF_TYPE_FOUND_", 0, &self.peyotes),
            ),
            ("MURDER_MYSTERY_PROGRESS", Saved::Int(self.murder_mystery)),
            ("FOR_SALE_SIGN_DESTROYED_FLAGS", Saved::Int(self.sale_signs)),
            ("PP_INFO_STRUCT", self.players()),
            ("RESPAWN_LOCATION_DATA", group([("SAVEHOUSE", numbered("SAVEHOUSE", 0, &self.houses))])),
        ];
    }

    fn number(&self, name: &str) -> Saved
    {
        let kept = self.kept.iter().find(|(member, _)| return *member == name);
        return Saved::Int(kept.map_or(0, |(_, value)| return *value));
    }

    fn numbers(&self, names: &[&'static str]) -> Saved
    {
        return group(names.iter().map(|name| return (*name, self.number(name))));
    }

    /// Members that are told apart by the number behind their name.
    fn counted(&self, prefix: &str, count: usize) -> Saved
    {
        return group((0..count).map(|number| {
            let name = format!("{prefix}{number}");
            let value = self.number(&name);
            return (name, value);
        }));
    }

    /// Armour, skill points and the parts of the stats that do not count.
    fn players(&self) -> Saved
    {
        let own = |name: &str, value: &dyn Fn(usize) -> Saved| {
            return group((0..3).map(|character| return (format!("SP{character}_{name}"), value(character))));
        };
        let points = |skill: usize, character: usize| {
            let found = self.points.iter().find(|(number, who, _)| {
                return (*number, *who) == (skill, character);
            });
            return Saved::Int(found.map_or(0, |(.., points)| return *points));
        };
        let mut groups = vec![
            ("ARMOUR".to_owned(), own("ARMOUR", &|character| return Saved::Int(self.armour[character]))),
            ("STAT_UPDATES".to_owned(), group((0..8).map(|skill| {
                return (format!("STATS{skill}"), own("_STATS", &|character| return points(skill, character)));
            }))),
            ("PP_CURRENT_PED".to_owned(), self.number("PP_CURRENT_PED")),
            ("LAST_KNOWN_XCOORD".to_owned(), group(self.places.iter().enumerate().flat_map(
                |(character, place)| {
                    return ["X", "Y", "Z"].into_iter().zip(place).map(move |(axis, coordinate)| {
                        let name = format!("SP{character}_LAST_KNOWN_{axis}COORD");
                        return (name, Saved::Float(*coordinate));
                    });
                },
            ))),
        ];
        if let Some(carried) = &self.carried
        {
            groups.push(("WEAPONS".to_owned(), own("WEAPONS", &|character| return carried.of(character))));
            // What a mission keeps for a while: no change may touch it.
            let kept = Carried { slots: vec![(0, 8, [1, 55, 2, 0, -1])], ..carried.clone() };
            groups.push(("SNAP_WEAP".to_owned(), kept.of(0)));
        }
        for number in 1..=7
        {
            let name = format!("STAT_OFFSET_{number}");
            // The first and the fourth are distances.
            let offset = |_: usize| {
                return if matches!(number, 1 | 4) { Saved::Float(0.0) } else { Saved::Int(0) };
            };
            groups.push((name.clone(), own(&name, &offset)));
        }
        return Saved::Group(groups);
    }

    fn flow(&self) -> Saved
    {
        let missions = (0..100u32).map(|index| {
            let (done, best) = self
                .missions
                .iter()
                .find(|(mission, ..)| return *mission == index)
                .map_or((0, 0.0), |(_, done, best)| return (*done, *best));
            let record = group([
                ("completed", Saved::Int(done)),
                ("fStatCompletion", Saved::Float(best)),
            ]);
            return (format!("MF_MISSION_STRUCT_{index}"), record);
        });
        let names = [
            "INT_HEIST_CHOICE_JEWEL", "INT_HEIST_CHOICE_DOCKS", "INT_HEIST_CHOICE_AGENCY",
            "INT_HEIST_CHOICE_FINALE",
        ];
        let choices = names.map(|name| {
            let chosen = self.choices.iter().find(|(choice, _)| return *choice == name);
            return (name, Saved::Int(chosen.map_or(0, |(_, value)| return *value)));
        });
        return group([
            ("MF_MISSION_ARRAY", group(missions)),
            (
                "MF_CONTROLS_STRUCT",
                group([
                    ("MF_CONTROL_INTIDS", group(choices)),
                    (
                        "MF_CONTROL_FLAGIDS",
                        self.numbers(&[
                            "FLAG_EPSILON_UNLOCKED_TRACT",
                            "FLAG_FOR_SALE_SIGNS_DESTROYED",
                            "FLAG_EXTREME4_BJUMPS_FINISHED",
                            "FLAG_MICHAEL_KILLED",
                            "FLAG_TREVOR_KILLED",
                        ]),
                    ),
                ]),
            ),
        ]);
    }

    /// What was unlocked in the Director Mode, and the noted actors: ten of the
    /// player's own choice, the ten that were played last, and one place more.
    fn director(&self) -> Saved
    {
        let noted = |list: &str| {
            let actors = (0..21usize).map(|place| {
                let noted = self.actors.iter().find(|(at, ..)| return *at == place);
                let (actor, model) = noted.map_or((0, 0), |(_, actor, model)| return (*actor, *model));
                return (format!("{list}{place}"), Saved::Int(if list.ends_with("model") { model } else { actor }));
            });
            return group(actors);
        };
        return group(
            [
                "BitsetCharacterStoryUnlock",
                "BitsetCharacterHeistUnlock",
                "BitsetCharacterSpecialUnlock",
                "BitsetCharacterAnimalUnlock",
                "BitsetTravelLocationRevealed",
                "DirMode_LaunchCount",
            ]
            .map(|name| return (name, self.number(name)))
            .into_iter()
            .chain(["DirMode_bookmarkcat", "DirMode_bookmarkmodel"].map(|list| return (list, noted(list)))),
        );
    }

    fn strangers(&self) -> Saved
    {
        return group(items::STRANGER_RESULTS.map(|name| {
            let (flags, best) = self
                .strangers
                .iter()
                .find(|(stranger, ..)| return *stranger == name)
                .map_or((0, 0.0), |(_, flags, best)| return (*flags, *best));
            let record = group([
                ("RC_FLAGS", Saved::Int(flags)),
                ("fStatCompletion", Saved::Float(best)),
            ]);
            return (name, record);
        }));
    }

    fn rampages(&self) -> Saved
    {
        return group(self.rampages.iter().enumerate().map(|(index, medal)| {
            let record = group([("MedalIndex", Saved::Int(*medal))]);
            return (format!("Rampage{}", index + 1), record);
        }));
    }

    fn flight_school(&self) -> Saved
    {
        return group((0..3usize).map(|character| {
            let lessons = items::FLIGHT_LESSONS.map(|(lesson, _)| {
                let medal = self
                    .lessons
                    .iter()
                    .find(|(who, name, _)| return *who == character && *name == lesson)
                    .map_or(0, |(.., medal)| return *medal);
                return (lesson, group([("eMedal", Saved::Int(medal))]));
            });
            return (format!("structPilotSchool_p{character}"), group(lessons));
        }));
    }

    fn shooting_range(&self) -> Saved
    {
        let names = ["RANGE_SAVED_MICHAEL", "RANGE_SAVED_FRANKLIN", "RANGE_SAVED_TREVOR"];
        return group(names.into_iter().enumerate().map(|(character, name)| {
            let rounds = (0..22u32).map(|round| {
                let medal = self
                    .rounds
                    .iter()
                    .find(|(who, number, _)| return *who == character && *number == round)
                    .map_or(0, |(.., medal)| return *medal);
                return (format!("SRANGE_ROUND{round}_MEDAL"), Saved::Int(medal));
            });
            return (name, group([("SRANGE_ROUND_ARRAY", group(rounds))]));
        }));
    }

    fn properties(&self) -> Saved
    {
        return group(items::PROPERTIES.map(|name| {
            let owner = self
                .owners
                .iter()
                .find(|(property, _)| return *property == name)
                .map_or(145, |(_, owner)| return *owner);
            return (name, group([("propertyOwner", Saved::Int(owner))]));
        }));
    }
}

/// Append a value; the kind and the structure it refers to go in its member.
fn write(value: &Saved, bytes: &mut Vec<u8>, definitions: &mut Vec<Definition>) -> (u8, u32)
{
    match value
    {
        Saved::Int(number) =>
        {
            bytes.extend_from_slice(&number.to_be_bytes());
            bytes.resize(bytes.len() + NUMBER_SIZE - 4, 0);
            return (KIND_INT, 0);
        }
        Saved::Float(number) =>
        {
            bytes.extend_from_slice(&number.to_be_bytes());
            bytes.resize(bytes.len() + NUMBER_SIZE - 4, 0);
            return (KIND_FLOAT, 0);
        }
        Saved::Group(values) =>
        {
            let start = bytes.len();
            let mut members = Vec::with_capacity(values.len());
            for (name, value) in values
            {
                let at = bytes.len() - start;
                let (kind, reference) = write(value, bytes, definitions);
                members.push((member_hash(name), kind, at, reference));
            }
            let number = u32::try_from(definitions.len()).expect("structure count");
            let hash = FIRST_STRUCTURE + number;
            definitions.push((hash, bytes.len() - start, members));
            return (KIND_STRUCTURE, hash);
        }
    }
}
