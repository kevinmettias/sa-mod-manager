//! The tables every edition's `main.sco` fills when the game starts: where
//! contacts wait, which mission starts where, and the places the map shows an
//! icon for.
//!
//! A table is filled row by row, each row by a call of the same function with
//! constants. The table is the function called with that shape most often. The
//! missions have two such functions, and their rows look like nothing else.

use std::collections::BTreeMap;

use crate::{CodecError, FileSource};
use crate::script::{Action, Element, Operand, Root};

use super::script_places::{Point, constant_point, stored_point};
use super::scripts::{Script, Scripts};

const MAIN_SCRIPT: &str = "main.sco";
/// The word of a random character's record its place starts at, and the word
/// that holds the name of its script.
const CHARACTER_POSITION: i32 = 10;
const CHARACTER_SCRIPT: i32 = 15;

/// Which icon the map shows at a place, by the number of the picture. The
/// numbers of the kinds of places differ between the editions, these do not.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum MapIcon
{
    Bar,
    Bowling,
    CageFight,
    Club,
    Darts,
    AirHockey,
    ArmWrestling,
    Diner,
    BurgerShot,
    CluckinBell,
    Garage,
    Golf,
    Pool,
    Cabaret,
    Comedy,
    StripClub,
    Triathlon,
}

impl MapIcon
{
    fn picture(self) -> i32
    {
        return match self
        {
            Self::BurgerShot => 21,
            Self::CluckinBell => 22,
            Self::Pool => 46,
            Self::Bar => 47,
            Self::Bowling => 49,
            Self::Club => 51,
            Self::Darts => 52,
            Self::Diner => 57,
            Self::Triathlon => 65,
            Self::StripClub => 66,
            Self::Cabaret => 70,
            Self::Comedy => 71,
            Self::Garage => 79,
            Self::Golf => 109,
            Self::ArmWrestling => 110,
            Self::AirHockey => 113,
            Self::CageFight => 120,
        };
    }
}

/// How a mission is started, as far as it tells where.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Mission
{
    pub(super) number: i32,
    /// The contact it starts at. Others start by themselves or by phone.
    pub(super) contact: Option<i32>,
    /// The script that runs it.
    pub(super) script: String,
}

pub(super) struct WorldTables
{
    pub(super) contacts: BTreeMap<i32, Point>,
    pub(super) missions: Vec<Mission>,
    /// The icon and place of every row, by its number.
    map_places: BTreeMap<i32, (i32, Point)>,
    /// Where the random characters of an episode wait, by script.
    pub(super) characters: BTreeMap<String, Point>,
}

impl WorldTables
{
    pub(super) fn read<S: FileSource>(scripts: &Scripts<'_, S>) -> Result<Self, CodecError>
    {
        let main = scripts.script(MAIN_SCRIPT)?;
        return Ok(Self {
            contacts: table(&main, contact).into_iter().collect(),
            missions: calls(&main).filter_map(|(_, row)| return mission(row)).collect(),
            map_places: table(&main, map_place).into_iter().collect(),
            characters: characters(&main),
        });
    }

    /// The place in the row with this number.
    pub(super) fn map_place(&self, number: i32) -> Option<Point>
    {
        return self.map_places.get(&number).map(|(_, point)| return *point);
    }

    /// Every place with the icon, in the order of the rows.
    pub(super) fn all_with(&self, icon: MapIcon) -> Vec<Point>
    {
        return self
            .map_places
            .values()
            .filter(|(picture, _)| return icon.picture() == *picture)
            .map(|(_, point)| return *point)
            .collect();
    }

    /// The first place with one of the icons, which is one that is open early
    /// in the game: the rows follow the story.
    pub(super) fn first_with(&self, icons: &[MapIcon]) -> Option<Point>
    {
        return self
            .map_places
            .values()
            .find(|(picture, _)| return icons.iter().any(|icon| return icon.picture() == *picture))
            .map(|(_, point)| return *point);
    }
}

/// The script's own functions it calls, with the arguments.
fn calls(main: &Script) -> impl Iterator<Item = (usize, &[Operand])>
{
    return main.events.iter().filter_map(|event| match &event.action
    {
        Action::Call { function, arguments } => Some((*function, arguments.as_slice())),
        _ => None,
    });
}

/// The rows of the function called most often with arguments of one shape.
fn table<Row>(main: &Script, row: impl Fn(&[Operand]) -> Option<Row>) -> Vec<Row>
{
    let mut tables: BTreeMap<usize, Vec<Row>> = BTreeMap::new();
    for (function, arguments) in calls(main)
    {
        if let Some(row) = row(arguments)
        {
            tables.entry(function).or_default().push(row);
        }
    }
    return tables.into_values().max_by_key(Vec::len).unwrap_or_default();
}

/// A contact: its number, its place, two numbers and its icon.
fn contact(arguments: &[Operand]) -> Option<(i32, Point)>
{
    let [Operand::Integer(number), position @ .., Operand::Integer(_), Operand::Integer(_), _] =
        arguments
    else
    {
        return None;
    };
    return Some((*number, constant_point(position)?)).filter(|_| return position.len() == 3);
}

/// A mission: the strand it is in, its place there, how it starts, its
/// contact, the key of its name, its number, two more numbers, its weight and
/// the script. Some have times of the day after that.
fn mission(arguments: &[Operand]) -> Option<Mission>
{
    /// Started by going to the contact.
    const AT_CONTACT: i32 = 0;
    let [
        Operand::Integer(_),
        Operand::Integer(_),
        Operand::Integer(start),
        Operand::Integer(contact),
        Operand::Text(_),
        Operand::Integer(number),
        Operand::Integer(_),
        Operand::Integer(_),
        Operand::Text(script),
        ..,
    ] = arguments
    else
    {
        return None;
    };
    return Some(Mission {
        number: *number,
        contact: (*start == AT_CONTACT).then_some(*contact),
        script: script.to_string(),
    });
}

/// A place on the map: its number, its position, the kind of place, the shop
/// in it, its icon, a number and its part of the city.
fn map_place(arguments: &[Operand]) -> Option<(i32, (i32, Point))>
{
    let [
        Operand::Integer(number),
        x,
        y,
        z,
        Operand::Integer(_),
        Operand::Integer(_),
        Operand::Integer(picture),
        Operand::Integer(_),
        Operand::Integer(_),
    ] = arguments
    else
    {
        return None;
    };
    return Some((*number, (*picture, constant_point(&[x.clone(), y.clone(), z.clone()])?)));
}

/// The episodes write a record for each random character: its place and, after
/// that, the script that runs it.
fn characters(main: &Script) -> BTreeMap<String, Point>
{
    let mut characters = BTreeMap::new();
    let mut last: Option<(Root, Point)> = None;
    for event in &main.events
    {
        if let Some((place, point)) = stored_point(event)
            && place.element == Element::Computed
            && place.word == CHARACTER_POSITION
        {
            last = Some((place.root, point));
        }
        if let Action::Store { place, words } = &event.action
            && place.element == Element::Computed
            && place.word == CHARACTER_SCRIPT
            && let [Operand::Text(name)] = words.as_slice()
            && let Some((_, point)) = last.take_if(|(root, _)| return *root == place.root)
        {
            characters.entry(name.to_ascii_lowercase()).or_insert(point);
        }
    }
    return characters;
}
