//! Collectible positions, in the order the game numbers them, read from the
//! install's own mission script and map files. Sources and proof:
//! `docs/formats/gta-sa-progress.md`, "Positions".

use crate::{CodecError, read_u32};

const SCRIPT_FILE: &str = "data/script/main.scm";
const LEVEL_FILE: &str = "data/gta.dat";
/// Script argument types: a global variable, a 32-bit float, and the three
/// widths of a literal integer.
const GLOBAL_ARGUMENT: &[u8] = &[2];
const FLOAT_ARGUMENT: u8 = 6;
const INTEGER_ARGUMENT: &[u8] = &[1, 4, 5];
const FLOAT_ARGUMENT_BYTES: usize = 5;
/// The object-definition flag of a sprayable gang tag.
const TAG_FLAG: u32 = 0x0010_0000;
const TAG_CODEC: &str = "gta-sa.tag-positions";

/// A script command that creates one collectible at the place its first two
/// float arguments give.
struct ScriptCall
{
    codec_id: &'static str,
    items: &'static str,
    opcode: u16,
    floats: usize,
    /// The types the argument after the floats can have.
    next_argument: &'static [u8],
}

const SCRIPT_CALLS: [ScriptCall; 4] = [
    // CREATE_SNAPSHOT_PICKUP x y z -> handle
    ScriptCall {
        codec_id: "gta-sa.snapshot-positions",
        items: "snapshots",
        opcode: 0x0958,
        floats: 3,
        next_argument: GLOBAL_ARGUMENT,
    },
    // CREATE_HORSESHOE_PICKUP x y z -> handle
    ScriptCall {
        codec_id: "gta-sa.horseshoe-positions",
        items: "horseshoes",
        opcode: 0x0959,
        floats: 3,
        next_argument: GLOBAL_ARGUMENT,
    },
    // CREATE_OYSTER_PICKUP x y z -> handle
    ScriptCall {
        codec_id: "gta-sa.oyster-positions",
        items: "oysters",
        opcode: 0x095A,
        floats: 3,
        next_argument: GLOBAL_ARGUMENT,
    },
    // ADD_STUNT_JUMP: centre and half size of the start box and of the end box,
    // the camera position, then the reward.
    ScriptCall {
        codec_id: "gta-sa.stunt-jump-positions",
        items: "stunt jumps",
        opcode: 0x0814,
        floats: 15,
        next_argument: INTEGER_ARGUMENT,
    },
];

/// Reads a whole install file by its path from the game folder; `None` when it
/// is missing or unreadable.
type ReadFile<'a> = &'a dyn Fn(&str) -> Option<Vec<u8>>;

enum Collectible
{
    Script(&'static ScriptCall),
    GangTag,
}

fn collectible(codec_id: &str) -> Result<Collectible, CodecError>
{
    if codec_id == TAG_CODEC
    {
        return Ok(Collectible::GangTag);
    }
    if let Some(call) = SCRIPT_CALLS.iter().find(|call| return call.codec_id == codec_id)
    {
        return Ok(Collectible::Script(call));
    }
    let known: Vec<&str> = SCRIPT_CALLS
        .iter()
        .map(|call| return call.codec_id)
        .chain([TAG_CODEC])
        .collect();
    return Err(CodecError::new(format!(
        "codec `{codec_id}` names no collectible; the known ones are {}",
        known.join(", ")
    )));
}

/// The world positions behind one position codec, in checklist order. Finding
/// none is an error, because the checklist has items to place.
pub fn marker_positions(codec_id: &str, read: ReadFile<'_>) -> Result<Vec<[f64; 2]>, CodecError>
{
    return match collectible(codec_id)?
    {
        Collectible::GangTag => tag_positions(read),
        Collectible::Script(call) =>
        {
            let positions = script_positions(&required(read, SCRIPT_FILE)?, call);
            if positions.is_empty()
            {
                return Err(CodecError::new(format!(
                    "`{SCRIPT_FILE}` creates no {}",
                    call.items
                )));
            }
            Ok(positions)
        }
    };
}

/// The install files the positions behind one codec come from.
pub fn position_sources(codec_id: &str, read: ReadFile<'_>) -> Result<Vec<String>, CodecError>
{
    return match collectible(codec_id)?
    {
        Collectible::Script(_) => Ok(vec![SCRIPT_FILE.to_string()]),
        Collectible::GangTag =>
        {
            let level = LevelFile::read(read)?;
            let mut sources = vec![LEVEL_FILE.to_string()];
            sources.extend(level.definitions);
            sources.extend(level.placements);
            Ok(sources)
        }
    };
}

fn required(read: ReadFile<'_>, path: &str) -> Result<Vec<u8>, CodecError>
{
    return read(path)
        .ok_or_else(|| return CodecError::new(format!("the game folder has no readable `{path}`")));
}

/// The first two arguments of every such call in the script, in script order.
/// A call is recognised by its opcode, its float arguments and the type of the
/// argument after them, which no other data in the script repeats.
fn script_positions(script: &[u8], call: &ScriptCall) -> Vec<[f64; 2]>
{
    let mut positions = Vec::new();
    for (start, pair) in script.array_windows::<2>().enumerate()
    {
        if u16::from_le_bytes(*pair) != call.opcode
        {
            continue;
        }
        if let Some(position) = call_position(script, start.saturating_add(2), call)
        {
            positions.push(position);
        }
    }
    return positions;
}

fn call_position(script: &[u8], arguments: usize, call: &ScriptCall) -> Option<[f64; 2]>
{
    let mut values = Vec::with_capacity(call.floats);
    let mut offset = arguments;
    for _ in 0..call.floats
    {
        if *script.get(offset)? != FLOAT_ARGUMENT
        {
            return None;
        }
        let value = f32::from_bits(read_u32(script, offset.checked_add(1)?)?);
        if !value.is_finite()
        {
            return None;
        }
        values.push(f64::from(value));
        offset = offset.checked_add(FLOAT_ARGUMENT_BYTES)?;
    }
    if !call.next_argument.contains(script.get(offset)?)
    {
        return None;
    }
    return Some([*values.first()?, *values.get(1)?]);
}

/// The object definition (`.ide`) and placement (`.ipl`) files the game loads,
/// in load order.
struct LevelFile
{
    definitions: Vec<String>,
    placements: Vec<String>,
}

impl LevelFile
{
    fn read(read: ReadFile<'_>) -> Result<Self, CodecError>
    {
        let bytes = required(read, LEVEL_FILE)?;
        let text = String::from_utf8_lossy(&bytes);
        let listed = |keyword: &str| -> Vec<String> {
            return text
                .lines()
                .filter_map(|line| return line.trim().split_once(char::is_whitespace))
                .filter(|(word, _)| return word.eq_ignore_ascii_case(keyword))
                .map(|(_, path)| return path.trim().replace('\\', "/"))
                .collect();
        };
        return Ok(Self {
            definitions: listed("IDE"),
            placements: listed("IPL"),
        });
    }
}

/// Every object whose model is a gang tag, in the order the game loads them:
/// the level file's `IPL` lines, then each file's instances.
fn tag_positions(read: ReadFile<'_>) -> Result<Vec<[f64; 2]>, CodecError>
{
    let level = LevelFile::read(read)?;
    let mut models = Vec::new();
    for path in &level.definitions
    {
        let text = required(read, path)?;
        for row in section_rows(&String::from_utf8_lossy(&text), "objs")
        {
            let flags = row.last().and_then(|cell| return cell.parse::<u32>().ok());
            if flags.is_some_and(|flags| return flags & TAG_FLAG != 0)
                && let Some(model) = row.first()
            {
                models.push(model.clone());
            }
        }
    }
    if models.is_empty()
    {
        return Err(CodecError::new(format!(
            "no object definition listed in `{LEVEL_FILE}` is a gang tag"
        )));
    }
    let mut positions = Vec::new();
    for path in &level.placements
    {
        let text = required(read, path)?;
        for row in section_rows(&String::from_utf8_lossy(&text), "inst")
        {
            if row.first().is_some_and(|model| return models.contains(model))
            {
                positions.push(instance_position(&row).ok_or_else(|| {
                    return CodecError::new(format!("`{path}` places a gang tag without coordinates"));
                })?);
            }
        }
    }
    if positions.is_empty()
    {
        return Err(CodecError::new(format!(
            "no placement file listed in `{LEVEL_FILE}` places a gang tag"
        )));
    }
    return Ok(positions);
}

/// An `inst` row: id, model name, interior, x, y, z, rotation (4), lod.
fn instance_position(row: &[String]) -> Option<[f64; 2]>
{
    return Some([row.get(3)?.parse().ok()?, row.get(4)?.parse().ok()?]);
}

/// The comma-separated rows of one section of a definition or placement file.
/// A section runs from a line with its name to a line `end`.
fn section_rows(text: &str, section: &str) -> Vec<Vec<String>>
{
    let mut rows = Vec::new();
    let mut inside = false;
    for line in text.lines()
    {
        let line = line.split('#').next().unwrap_or("").trim();
        if !line.is_empty() && line.bytes().all(|byte| return byte.is_ascii_alphanumeric())
        {
            inside = line.eq_ignore_ascii_case(section);
            continue;
        }
        if inside && !line.is_empty()
        {
            rows.push(line.split(',').map(|cell| return cell.trim().to_string()).collect());
        }
    }
    return rows;
}

#[cfg(test)]
mod tests;
