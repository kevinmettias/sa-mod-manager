//! The lists that a game is known to have, such as all people and all vehicles that are there now: where the list
//! begins, which of its places are in use, and what is kept of each thing.
//!
//! What is kept of a thing is an entry like those of the table, but for one word: its place is counted from [`IT`], the
//! thing that is looked at.

use crate::place::{Names, Place};
use crate::space::Space;
use crate::table::{Entry, Reading};

/// In the place of a column this stands for where the thing begins.
pub const IT: &str = "it";

/// A game that says it has more is not read right.
const MOST_THINGS: u64 = 20_000;

/// How many places the list has.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Count
{
    Always(u64),
    /// The number stands there, in four bytes.
    At(String),
}

/// One byte for each place of the list says whether something is in it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Used
{
    /// Where the byte of the first is.
    pub at: String,
    pub mask: u8,
    /// What the masked byte is while the place is in use.
    pub is: u8,
}

/// What says how far a thing is from the person who plays.
#[derive(Clone, Debug, PartialEq)]
pub struct Near
{
    /// Where the person is, one entry for each direction.
    pub to: Vec<Entry>,
    /// The ids of the columns with the place of the thing, in the same order.
    pub by: Vec<String>,
}

/// A list of things of one kind.
#[derive(Clone, Debug, PartialEq)]
pub struct Things
{
    pub id: String,
    pub name: String,
    pub note: Option<String>,
    /// Where the first thing begins.
    pub first: String,
    pub count: Count,
    /// How many bytes a thing has.
    pub length: u64,
    /// Without it every place is in use.
    pub used: Option<Used>,
    pub columns: Vec<Entry>,
    /// The ids of the columns that are only shown: a car that is there does not become another by its number.
    pub only_shown: Vec<String>,
    pub near: Option<Near>,
}

/// One thing that is there now.
#[derive(Clone, Debug, PartialEq)]
pub struct Thing
{
    /// Its place in the list, where 0 is the first. It keeps it for as long as it is there.
    pub slot: u64,
    pub at: u64,
    /// What stands in each of the columns.
    pub cells: Vec<Reading>,
    /// How far it is from the person who plays, when both have a place.
    pub away: Option<f64>,
}

/// The names by which the columns of a thing are found.
#[must_use]
pub fn names_of(at: u64) -> Names
{
    return Names::from([(IT.to_string(), at)]);
}

impl Things
{
    /// # Errors
    /// When a place cannot be read, or a column is none.
    pub fn check(&self) -> Result<(), String>
    {
        let count = if let Count::At(at) = &self.count { Some(at) } else { None };
        for place in [Some(&self.first), count, self.used.as_ref().map(|used| return &used.at)].into_iter().flatten()
        {
            Place::parse(place).map_err(|why| return format!("`{}`: {why}", self.id))?;
        }
        if self.length == 0 || self.columns.is_empty()
        {
            return Err(format!("`{}` needs the length of a thing, and at least one column", self.id));
        }
        if let Some(unknown) = self.only_shown.iter().find(|id| return self.columns.iter().all(|column| return column.id != **id))
        {
            return Err(format!("`{}` has no column `{unknown}`", self.id));
        }
        if let Some(near) = &self.near
        {
            let has_all = near.by.iter().all(|id| return self.columns.iter().any(|column| return column.id == *id));
            if near.by.is_empty() || near.by.len() != near.to.len() || !has_all
            {
                return Err(format!("`near` of `{}` needs a value and a column for each direction", self.id));
            }
        }
        for column in &self.columns
        {
            column.check()?;
            if column.script.is_some()
            {
                return Err(format!("`{}` of `{}` is a script, and no value", column.id, self.id));
            }
        }
        return Ok(());
    }

    #[must_use]
    pub fn is_only_shown(&self, column: &Entry) -> bool
    {
        return self.only_shown.contains(&column.id);
    }

    /// The column that has this id or name.
    #[must_use]
    pub fn column(&self, name: &str) -> Option<&Entry>
    {
        return self.columns.iter().find(|column| return column.id.eq_ignore_ascii_case(name) || column.name.eq_ignore_ascii_case(name));
    }

    /// Everything that is there now.
    ///
    /// # Errors
    /// When the game has no such list at the moment, as before a save is loaded.
    pub fn look(&self, space: &dyn Space) -> Result<Vec<Thing>, String>
    {
        let nowhere = || return format!("the game has no {} at the moment", self.name.to_lowercase());
        let place = |text: &str| return Place::parse(text)?.find(space, &Names::new()).ok_or_else(nowhere);
        let first = place(&self.first)?;
        let count = match &self.count
        {
            Count::Always(count) => *count,
            Count::At(at) =>
            {
                let mut number = [0; 4];
                space.read(place(at)?, &mut number).then(|| return u64::from(u32::from_le_bytes(number))).ok_or_else(nowhere)?
            }
        };
        if count > MOST_THINGS
        {
            return Err(format!("the game says that it has {count} {}, which cannot be", self.name.to_lowercase()));
        }
        let marks = match &self.used
        {
            Some(used) => Some((used, space.bytes(place(&used.at)?, usize::try_from(count).unwrap_or(0)).ok_or_else(nowhere)?)),
            None => None,
        };
        let is_used = |slot: u64| return marks.as_ref().is_none_or(|(used, marks)| {
            return usize::try_from(slot).ok().and_then(|slot| return marks.get(slot)).is_some_and(|mark| return mark & used.mask == used.is);
        });
        let here = self.here(space);
        return Ok((0..count).filter(|slot| return is_used(*slot)).map(|slot| {
            let at = first.saturating_add(slot.saturating_mul(self.length));
            let names = names_of(at);
            let cells: Vec<Reading> = self.columns.iter().map(|column| return column.read(space, &names)).collect();
            let away = here.as_ref().and_then(|here| {
                let there = self.place_of(&cells)?;
                return Some(here.iter().zip(there).map(|(here, there)| return (here - there) * (here - there)).sum::<f64>().sqrt());
            });
            return Thing { slot, at, cells, away };
        }).collect());
    }

    /// Where the person who plays is.
    fn here(&self, space: &dyn Space) -> Option<Vec<f64>>
    {
        let near = self.near.as_ref()?;
        return near.to.iter().map(|entry| return entry.read(space, &Names::new()).text?.parse().ok()).collect();
    }

    /// Where a thing is, of which these are the cells.
    fn place_of(&self, cells: &[Reading]) -> Option<Vec<f64>>
    {
        let near = self.near.as_ref()?;
        return near.by.iter().map(|id| {
            let column = self.columns.iter().position(|column| return column.id == *id)?;
            return cells.get(column)?.text.as_ref()?.parse().ok();
        }).collect();
    }

    /// Put the person who plays beside a thing: `beside` further along the first direction, and as much higher as they
    /// need not to stand in the ground.
    ///
    /// # Errors
    /// When it is gone, or one of them has no place at the moment.
    pub fn go_to(&self, space: &dyn Space, slot: u64, beside: f64) -> Result<(), String>
    {
        const HIGHER: f64 = 1.0;
        let near = self.near.as_ref().ok_or_else(|| return format!("it is not known where {} are", self.name.to_lowercase()))?;
        let things = self.look(space)?;
        let thing = things.iter().find(|thing| return thing.slot == slot).ok_or_else(|| return "it is not there any more".to_string())?;
        let place = self.place_of(&thing.cells).filter(|_| return self.here(space).is_some()).ok_or_else(|| return "one of you has no place at the moment".to_string())?;
        let last = place.len().saturating_sub(1);
        for (direction, (entry, there)) in near.to.iter().zip(place).enumerate()
        {
            let more = if direction == 0 { beside } else if direction == last { HIGHER } else { 0.0 };
            entry.write(space, &Names::new(), &format!("{:.3}", there + more))?;
        }
        return Ok(());
    }

    /// Let a column of these things say `text`. A thing that has gone since, or another in its place, is left alone.
    /// Returns how many were written to.
    ///
    /// # Errors
    /// When `text` is no value for the column, or the column is only shown.
    pub fn write(&self, space: &dyn Space, column: &Entry, things: &[(u64, u64)], text: &str) -> Result<usize, String>
    {
        if self.is_only_shown(column)
        {
            return Err(format!("`{}` is only shown; the game would not go by another value, or would stop", column.name));
        }
        let there: Vec<(u64, u64)> = self.look(space)?.iter().map(|thing| return (thing.slot, thing.at)).collect();
        let mut written = 0_usize;
        for (_, at) in things.iter().filter(|thing| return there.contains(thing))
        {
            let names = names_of(*at);
            // What a thing does not have, such as a place while it is only being made, cannot be changed.
            if column.read(space, &names).text.is_some()
            {
                column.write(space, &names, text)?;
                written = written.saturating_add(1);
            }
        }
        return Ok(written);
    }
}

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
mod tests
{
    use super::*;
    use crate::made_up::MadeUp;
    use crate::space::Width;
    use crate::table::Choice;

    const HEAP: u64 = 0x100_0000;

    /// Five places for people of 0x20 bytes, of which the second and the last are empty. The first two people have a
    /// place in the world.
    fn game() -> MadeUp
    {
        let game = MadeUp::game(Width::Bits32);
        let four = |number: u64| return u32::try_from(number).expect("small").to_le_bytes();
        game.put(0x40_0100, &four(HEAP));
        game.put(HEAP, &[four(HEAP + 0x100), four(HEAP + 0x40), four(5)].concat());
        game.put(HEAP + 0x40, &[1, 0x80, 2, 3, 0x81]);
        for (slot, health, gang) in [(0, 100.0_f32, 8_u32), (1, 55.0, 9), (2, 80.0, 7), (3, 60.0, 8), (4, 1.0, 8)]
        {
            let at = HEAP + 0x100 + slot * 0x20;
            game.put(at + 4, &health.to_le_bytes());
            game.put(at + 8, &gang.to_le_bytes());
            if slot < 3
            {
                game.put(at + 12, &four(HEAP + 0x400 + slot * 16));
                game.put(HEAP + 0x400 + slot * 16 + 4, &(2400.5_f32 + slot as f32).to_le_bytes());
            }
        }
        return game;
    }

    fn people() -> Things
    {
        let column = |id: &str, name: &str, at: &str, kind: &str| return Entry { id: id.to_string(), name: name.to_string(), at: Some(at.to_string()), kind: Some(kind.to_string()), ..Entry::default() };
        let choice = |value: &str, name: &str| return Choice { value: value.to_string(), name: name.to_string() };
        return Things {
            id: "people".to_string(),
            name: "People".to_string(),
            note: None,
            first: "[[main+100]]".to_string(),
            count: Count::At("[main+100]+8".to_string()),
            length: 0x20,
            used: Some(Used { at: "[[main+100]+4]".to_string(), mask: 0x80, is: 0 }),
            columns: vec![
                column("health", "Health", "it+4", "f32"),
                Entry { choices: vec![choice("7", "Ballas"), choice("8", "Grove Street")], ..column("gang", "Who", "it+8", "i32") },
                column("east", "East", "[it+0xC]+4", "f32"),
            ],
            only_shown: vec!["gang".to_string()],
            near: Some(Near { to: vec![column("own-east", "East", "main+200", "f32")], by: vec!["east".to_string()] }),
        };
    }

    fn text(thing: &Thing, column: usize) -> Option<&str>
    {
        return thing.cells[column].text.as_deref();
    }

    #[test]
    fn those_that_are_there_are_listed_with_what_is_kept_of_them()
    {
        let (game, people) = (game(), people());
        people.check().expect("it is right");
        let seen = people.look(&game).expect("they are there");
        assert_eq!(seen.iter().map(|thing| return thing.slot).collect::<Vec<_>>(), [0, 2, 3]);
        assert_eq!((seen[1].at, text(&seen[1], 0), seen[1].cells[1].choice.as_deref()), (HEAP + 0x140, Some("80"), Some("Ballas")));
        assert_eq!((text(&seen[1], 2), text(&seen[2], 2)), (Some("2402.5"), None), "one has no place yet");
    }

    #[test]
    fn a_column_is_written_for_those_that_are_still_there()
    {
        let (game, people) = (game(), people());
        let seen: Vec<(u64, u64)> = people.look(&game).expect("they are there").iter().map(|thing| return (thing.slot, thing.at)).collect();
        // The third has gone meanwhile.
        game.put(HEAP + 0x43, &[0x83]);
        assert_eq!(people.write(&game, people.column("HEALTH").expect("a column"), &seen, "150"), Ok(2));
        let now = people.look(&game).expect("they are there");
        assert_eq!(now.iter().map(|thing| return text(thing, 0)).collect::<Vec<_>>(), [Some("150"), Some("150")]);
        assert_eq!(game.bytes(HEAP + 0x164, 4), Some(60.0_f32.to_le_bytes().to_vec()));
        assert!(people.write(&game, people.column("health").expect("a column"), &seen, "well").is_err());
        assert!(people.write(&game, people.column("who").expect("a column"), &seen, "7").expect_err("refused").contains("only shown"));
    }

    #[test]
    fn it_is_known_how_far_they_are_and_one_can_go_there()
    {
        let (game, people) = (game(), people());
        game.put(0x40_0200, &2390.0_f32.to_le_bytes());
        let away: Vec<Option<f64>> = people.look(&game).expect("they are there").iter().map(|thing| return thing.away).collect();
        assert_eq!(away, [Some(10.5), Some(12.5), None], "one has no place yet");
        people.go_to(&game, 2, 3.0).expect("gone there");
        assert_eq!(game.bytes(0x40_0200, 4), Some(2405.5_f32.to_le_bytes().to_vec()));
        assert!(people.go_to(&game, 3, 3.0).expect_err("nowhere").contains("no place"));
        assert!(people.go_to(&game, 1, 3.0).expect_err("empty").contains("not there"));
        let wrong = Things { near: Some(Near { to: Vec::new(), by: vec!["east".to_string()] }), ..people };
        assert!(wrong.check().is_err());
    }

    #[test]
    fn a_game_without_them_says_so()
    {
        let people = people();
        assert!(people.look(&MadeUp::game(Width::Bits32)).expect_err("nothing").contains("no people at the moment"));
        let game = game();
        game.put(HEAP + 8, &0x7FFF_FFFF_u32.to_le_bytes());
        assert!(people.look(&game).expect_err("too many").contains("cannot be"));
        assert!(Things { first: "[[main".to_string(), ..people.clone() }.check().is_err());
        assert!(Things { only_shown: vec!["money".to_string()], ..people }.check().is_err());
    }
}
