//! Where the map has an object of a certain model: outside, and in the interiors.
//! The text map files name the model, those in the archives number it.

use super::archived_placements::{OBJECT_BYTES, OBJECTS, archived_records_in};
use super::level::{LevelFile, section_rows};
use super::{ReadFile, required};
use crate::archive::{INTERIOR_ARCHIVE, MAIN_ARCHIVE, ReadArchives};
use crate::{CodecError, read_f32, read_i32};
use std::collections::BTreeMap;

/// The interiors whose objects stand in the world outside: that of the world, and
/// the one that is part of every other.
const OUTSIDE: [i32; 2] = [0, 13];
/// An object keeps more than its interior in that number.
const INTERIOR_BITS: i32 = 0xFF;

#[derive(Clone, Debug, PartialEq)]
pub(super) struct PlacedObject
{
    pub(super) model: &'static str,
    pub(super) place: [f64; 3],
    pub(super) interior: i32,
}

impl PlacedObject
{
    pub(super) fn is_outside(&self) -> bool
    {
        return OUTSIDE.contains(&self.interior);
    }
}

/// Every object with one of these models, whose names are in small letters.
pub(super) fn placed_objects(
    read: ReadFile<'_>,
    read_archives: ReadArchives<'_>,
    models: &[&'static str],
) -> Result<Vec<PlacedObject>, CodecError>
{
    let level = LevelFile::read(read)?;
    let mut objects = Vec::new();
    for path in &level.placements
    {
        let rows = section_rows(&required(read, path)?, "inst");
        objects.extend(rows.iter().filter_map(|row| return written(row, models)));
    }
    let numbers = numbered(read, &level, models)?;
    for archive in [MAIN_ARCHIVE, INTERIOR_ARCHIVE]
    {
        let read_archive = |offset, length| return read_archives(archive, offset, length);
        let records = archived_records_in(archive, &read_archive, &OBJECTS)?;
        let (records, _) = records.as_chunks::<OBJECT_BYTES>();
        objects.extend(records.iter().filter_map(|record| return recorded(record, &numbers)));
    }
    return Ok(objects);
}

/// An `inst` row: number, model, interior, `x`, `y`, `z`, rotation (4), lod.
fn written(row: &[String], models: &[&'static str]) -> Option<PlacedObject>
{
    let name = row.get(1)?;
    let model = *models.iter().find(|model| return model.eq_ignore_ascii_case(name))?;
    let number = |column: usize| return row.get(column)?.parse::<f64>().ok();
    let interior: i32 = row.get(2)?.parse().ok()?;
    return Some(PlacedObject { model, place: [number(3)?, number(4)?, number(5)?], interior: interior & INTERIOR_BITS });
}

fn recorded(record: &[u8], numbers: &BTreeMap<i32, &'static str>) -> Option<PlacedObject>
{
    let model = *numbers.get(&read_i32(record, 28)?)?;
    return Some(PlacedObject {
        model,
        place: [read_f32(record, 0)?, read_f32(record, 4)?, read_f32(record, 8)?],
        interior: read_i32(record, 32)? & INTERIOR_BITS,
    });
}

/// The number of each of these models.
fn numbered(read: ReadFile<'_>, level: &LevelFile, models: &[&'static str]) -> Result<BTreeMap<i32, &'static str>, CodecError>
{
    let mut numbers = BTreeMap::new();
    for path in &level.definitions
    {
        for row in section_rows(&required(read, path)?, "objs")
        {
            let known = row.get(1).and_then(|name| return models.iter().find(|model| return model.eq_ignore_ascii_case(name)));
            if let (Some(model), Some(Ok(number))) = (known, row.first().map(|cell| return cell.parse()))
            {
                numbers.insert(number, *model);
            }
        }
    }
    return Ok(numbers);
}
