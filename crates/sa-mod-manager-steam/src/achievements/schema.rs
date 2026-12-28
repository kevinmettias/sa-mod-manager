//! Which achievements and statistics a game has. They stand in one list: an
//! entry is a number of the game, or thirty-two achievements, one to a bit.

use sa_mod_manager_foundation::app_error::AppError;
use crate::key_values::{Table, Value};

/// The program speaks English, so it takes the names in that language.
const LANGUAGE: &str = "english";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum StatKind
{
    Whole,
    Real,
}

pub(super) struct Schema
{
    pub(super) game: Option<String>,
    pub(super) achievements: Vec<DefinedAchievement>,
    pub(super) stats: Vec<DefinedStat>,
}

pub(super) struct DefinedAchievement
{
    /// The entry of the list, and the bit of it.
    pub(super) key: String,
    pub(super) bit: u32,
    pub(super) id: String,
    pub(super) name: String,
    pub(super) description: String,
    pub(super) hidden: bool,
    pub(super) icon: Option<String>,
    pub(super) icon_locked: Option<String>,
    pub(super) counts: Option<Counts>,
}

/// The statistic that says how far an achievement is.
pub(super) struct Counts
{
    pub(super) stat: String,
    pub(super) most: f64,
}

pub(super) struct DefinedStat
{
    pub(super) key: String,
    pub(super) kind: StatKind,
    pub(super) id: String,
    pub(super) name: String,
    pub(super) default: f64,
    pub(super) most: Option<f64>,
}

impl Schema
{
    pub(super) fn of(file: &Table, app_id: &str) -> Result<Self, AppError>
    {
        let app = file
            .table(app_id)
            .ok_or_else(|| return AppError::Usage("the list of achievements is of another app".to_string()))?;
        let mut schema = Self { game: app.text("gamename").map(str::to_string), achievements: Vec::new(), stats: Vec::new() };
        for (key, entry) in app.table("stats").into_iter().flat_map(Table::tables)
        {
            if let Some(bits) = entry.table("bits")
            {
                schema.achievements.extend(bits.tables().filter_map(|(bit, defined)| return achievement(key, bit, defined)));
            }
            else if let Some(stat) = stat(key, entry)
            {
                schema.stats.push(stat);
            }
        }
        return Ok(schema);
    }
}

fn achievement(key: &str, bit: &str, defined: &Table) -> Option<DefinedAchievement>
{
    let id = defined.text("name")?.to_string();
    let display = defined.table("display");
    let shown = |field: &str| return display.and_then(|display| return in_english(display.get(field)?));
    let picture = |field: &str| return display.and_then(|display| return display.text(field)).map(str::to_string);
    let progress = defined.table("progress");
    let counts = progress.and_then(|progress| {
        let value = progress.table("value")?;
        // Other operations than taking one statistic are not used by any game seen.
        let is_one_stat = value.text("operation").is_some_and(|operation| return operation == "statvalue");
        return Some(Counts {
            stat: value.text("operand1").filter(|_| return is_one_stat)?.to_string(),
            most: real(progress.get("max_val")?).filter(|most| return *most > 0.0)?,
        });
    });
    return Some(DefinedAchievement {
        key: key.to_string(),
        bit: bit.parse().ok()?,
        name: shown("name").unwrap_or_else(|| return id.clone()),
        description: shown("desc").unwrap_or_default(),
        hidden: display.and_then(|display| return display.number("hidden")).is_some_and(|hidden| return hidden != 0),
        icon: picture("icon"),
        icon_locked: picture("icon_gray"),
        counts,
        id,
    });
}

fn stat(key: &str, entry: &Table) -> Option<DefinedStat>
{
    // A word in the lists of newer games, its number in older ones.
    let kind = match entry.text("type").or_else(|| return entry.text("type_int"))?
    {
        "INT" | "1" => StatKind::Whole,
        "FLOAT" | "AVGRATE" | "2" | "3" => StatKind::Real,
        _ => return None,
    };
    let id = entry.text("name")?.to_string();
    let shown = entry.table("display").and_then(|display| return in_english(display.get("name")?));
    return Some(DefinedStat {
        key: key.to_string(),
        kind,
        name: shown.unwrap_or_else(|| return id.clone()),
        default: entry.get("default").and_then(real).unwrap_or_default(),
        most: entry.get("max").and_then(real),
        id,
    });
}

/// A text that stands there once, or in several languages.
fn in_english(value: &Value) -> Option<String>
{
    let text = match value
    {
        Value::Text(text) => Some(text.as_str()),
        Value::Table(languages) => languages.text(LANGUAGE),
        _ => None,
    };
    return text.map(|text| return text.trim().to_string()).filter(|text| return !text.is_empty());
}

fn real(value: &Value) -> Option<f64>
{
    return match value
    {
        Value::Text(text) => text.trim().parse().ok(),
        // cast: allow the 32 bits read as the signed number they were written as
        Value::Bits(bits) => Some(f64::from(*bits as i32)),
        Value::Real(real) => Some(*real),
        Value::Wide(_) | Value::Table(_) => None,
    }
    .filter(|real: &f64| return real.is_finite());
}
