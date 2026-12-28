//! Burglary: the vans that start it, the garages that take the loot, and the houses
//! that can be broken into while it runs.
//! Sources and checks: `docs/formats/gta-sa-progress.md`, "Burglary".

use super::archived_placements::{OBJECT_BYTES, OBJECTS, archived_records};
use super::level::{break_in_doors, definition_sources, models_named, placement_rows, placement_sources};
use super::parked_cars::{COMMANDS, scripted};
use super::script::Script;
use super::{ArchivedSources, MarkerPositions, ReadFile, SCRIPT_FILE, required};
use crate::archive::ReadArchive;
use crate::{CodecError, read_f32, read_i32};

/// The codec that answers with the houses.
pub const BURGLARY_HOUSE_CODEC: &str = "gta-sa.burglary-house-positions";

/// The checklist item.
const ITEM: &str = "burglar";
/// The black Boxville. The job starts in no other.
const VAN: i32 = 609;
/// The garages the script asks for, one in each city.
const LOCK_UPS: [&str; 3] = ["burg_lk", "brgsfse", "vgelock"];

/// The models of buildings that have a door for this job in the model itself.
const HOUSES: [&str; 71] = [
    "barrio3b_lae", "bevbrkhus1", "bevman2_law2", "bevman3_law2", "bevman_law2", "box_hse_01_sfxrf",
    "box_hse_02_sfxrf", "box_hse_03_sfxrf", "box_hse_04_sfxrf", "box_hse_06_sfxrf", "box_hse_08_sfxrf",
    "box_hse_09_sfxrf", "box_hse_10_sfxrf", "box_hse_11_sfxrf", "box_hse_12_sfxrf", "box_hse_13_sfxrf",
    "box_hse_14_sfxrf", "cehillhse14", "compbigho2_lae", "compbigho3_lae", "compfukhouse2", "compfukhouse3",
    "compmedhos1_lae", "compmedhos2_lae", "compmedhos3_lae", "compmedhos4_lae", "compmedhos5_lae", "compproj01_la",
    "dingbat01aex_la", "dingbat02aex_la", "ganghous01_lax", "ganghous02_lax", "ganghous03_lax", "ganghous04_lax",
    "ganghous05_lax", "glenphouse01_lax", "glenphouse02_lax", "glenphouse03_lax", "hillhouse01_la", "hillhouse04_la",
    "hillhouse05_la", "hillhouse08_la", "hillhouse09_la", "hillhouse13_la", "lawnapartmnt", "lawnhousegreyls",
    "lawnhousereda", "midranhus2_las", "midranhus_las", "nwccumphus1_las", "nwccumphus2_las", "nwlaw2husjm3_law2",
    "nwlaw2husjm4_law2", "nwsnpedhus1_las", "project2lae2", "projects01_lax", "sanped_hse1_las", "shabbyhouse01_lvs",
    "shabbyhouse02_lvs", "shabbyhouse03_lvs", "vegashsenew1", "vegasxrexhse03", "vegasxrexhse04", "vegasxrexhse05",
    "vegasxrexhse06", "vegasxrexhse07", "vegasxrexhse08", "vegasxrexhse09", "vegasxrexhse1", "vegasxrexhse10",
    "vencanhou01_lax",
];

/// The interiors whose objects stand in the world outside: that of the world, and the
/// one that is part of every other.
const OUTSIDE: [i32; 2] = [0, 13];
/// An object keeps more than its interior in that number.
const INTERIOR_BITS: i32 = 0xFF;

/// The files that [`starts`] reads.
pub(super) fn start_sources(read: ReadFile<'_>) -> Result<Vec<String>, CodecError>
{
    let mut files = vec![SCRIPT_FILE.to_string()];
    files.extend(placement_sources(read)?);
    return Ok(files);
}

/// The vans, in the order the script makes them, each with the garage that is
/// nearest to it. Any of them will do.
pub(super) fn starts(read: ReadFile<'_>) -> Result<MarkerPositions, CodecError>
{
    let script = Script::read(required(read, SCRIPT_FILE)?);
    let cars = scripted(&script, &script.calls(&COMMANDS));
    let vans: Vec<[f64; 2]> = cars
        .iter()
        .filter(|car| return car.model == VAN)
        .map(|car| {
            let [x, y, _] = car.point;
            return [x, y];
        })
        .collect();
    let garages: Vec<[f64; 2]> = placement_rows(read, "grge")?.iter().filter_map(|row| return lock_up(row)).collect();
    return Ok(MarkerPositions {
        ids: vec![ITEM.to_string(); vans.len()],
        ends: vans.iter().map(|van| return nearest(&garages, *van)).collect(),
        positions: vans,
    });
}

/// The middle of one of the garages: a corner (3), the corner next to it on the one
/// side (2), that on the other side (3), door, use and name.
fn lock_up(row: &[String]) -> Option<[f64; 2]>
{
    let name = row.last()?;
    if !LOCK_UPS.iter().any(|known| return known.eq_ignore_ascii_case(name))
    {
        return None;
    }
    let number = |column: usize| return row.get(column)?.parse::<f64>().ok();
    return Some([f64::midpoint(number(3)?, number(5)?), f64::midpoint(number(4)?, number(6)?)]);
}

fn nearest(garages: &[[f64; 2]], [x, y]: [f64; 2]) -> Option<[f64; 2]>
{
    let away = |garage: &&[f64; 2]| {
        let [garage_x, garage_y] = **garage;
        return (garage_x - x).hypot(garage_y - y);
    };
    return garages.iter().min_by(|left, right| return away(left).total_cmp(&away(right))).copied();
}

/// The sources of [`burglary_house_positions`].
///
/// # Errors
///
/// When the archive or one of the game's lists of files is missing.
pub fn burglary_house_sources(read: ReadFile<'_>, read_archive: ReadArchive<'_>) -> Result<ArchivedSources, CodecError>
{
    let mut files = placement_sources(read)?;
    files.extend(definition_sources(read)?);
    let archived = houses(read, read_archive)?.iter().flatten().flat_map(|number| return number.to_le_bytes()).collect();
    return Ok(ArchivedSources { files, archived });
}

/// The houses that can be broken into: the buildings with such a door in their
/// model, and the doors that the placement files add.
///
/// # Errors
///
/// When a file is missing, or there is no such house.
pub fn burglary_house_positions(read: ReadFile<'_>, read_archive: ReadArchive<'_>) -> Result<MarkerPositions, CodecError>
{
    let positions = [houses(read, read_archive)?, break_in_doors(read)?].concat();
    if positions.is_empty()
    {
        return Err(CodecError::new(format!("codec `{BURGLARY_HOUSE_CODEC}` finds no house in the archive or the map files")));
    }
    return Ok(MarkerPositions { positions, ids: Vec::new(), ends: Vec::new() });
}

/// Where the archive's placement files put one of the houses. The door is at most
/// 19 units from there.
fn houses(read: ReadFile<'_>, read_archive: ReadArchive<'_>) -> Result<Vec<[f64; 2]>, CodecError>
{
    let models = models_named(read, &HOUSES)?;
    let records = archived_records(read_archive, &OBJECTS)?;
    let place = |record: &[u8]| {
        let is_house = models.contains(&read_i32(record, 28)?);
        let is_outside = OUTSIDE.contains(&(read_i32(record, 32)? & INTERIOR_BITS));
        return (is_house && is_outside).then_some([read_f32(record, 0)?, read_f32(record, 4)?]);
    };
    return Ok(records.as_chunks::<OBJECT_BYTES>().0.iter().filter_map(|record| return place(record)).collect());
}
