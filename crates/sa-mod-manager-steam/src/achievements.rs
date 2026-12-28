//! The achievements and statistics of a game: `UserGameStatsSchema_<app>.bin`
//! says which there are, `UserGameStats_<account>_<app>.bin` what the account
//! has of them and since when.

mod schema;
#[cfg(test)]
mod tests;

use sa_mod_manager_foundation::app_error::AppError;
use serde::Serialize;
use sha1::{Digest, Sha1};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use crate::client_files;
use crate::key_values::{Keys, Table, Value, read_binary};
use self::schema::{Schema, StatKind};

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Achievement
{
    /// Steam's own name for it, the same in every language.
    pub id: String,
    pub name: String,
    pub description: String,
    /// Steam does not tell what it is about before it is unlocked.
    pub hidden: bool,
    pub unlocked: bool,
    /// Seconds since the Unix epoch.
    pub unlocked_unix: Option<u64>,
    /// The picture of it unlocked, where Steam has fetched it.
    pub icon: Option<PathBuf>,
    /// The picture while it is locked.
    pub icon_locked: Option<PathBuf>,
    /// How much of all players have it.
    pub global_percent: Option<f64>,
    /// How far Steam says it is, where the game reports that.
    pub reported: Option<ReportedProgress>,
}

/// How far an achievement is by the statistic of the game that counts for it.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ReportedProgress
{
    pub reached: f64,
    pub needed: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Stat
{
    pub id: String,
    pub name: String,
    pub value: f64,
    /// The highest it can be, when the game says.
    pub most: Option<f64>,
}

/// What Steam knows of one game's achievements and statistics.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Standing
{
    /// What the achievement list calls the game.
    pub(crate) game: Option<String>,
    pub(crate) achievements: Vec<Achievement>,
    pub(crate) stats: Vec<Stat>,
    /// Whether the account has any record; without one nothing is unlocked as
    /// far as this computer knows.
    pub(crate) has_record: bool,
}

/// The standing of `account` in one app, or nothing when the app has no list of
/// achievements on this computer.
pub(crate) fn read_standing(client: &Path, app_id: &str, account: Option<&str>) -> Result<Option<Standing>, AppError>
{
    let folder = client.join("appcache").join("stats");
    let Some(bytes) = client_files::read_bytes(&folder.join(format!("UserGameStatsSchema_{app_id}.bin")))? else
    {
        return Ok(None);
    };
    let schema = Schema::of(&read_binary(&bytes, Keys::InPlace)?, app_id)?;
    let record = match account
    {
        Some(account) => client_files::read_bytes(&folder.join(format!("UserGameStats_{account}_{app_id}.bin")))?,
        None => None,
    };
    let record = record.map(|bytes| return read_binary(&bytes, Keys::InPlace)).transpose()?;
    let pictures = client.join("appcache").join("achievementscache").join(app_id);
    return Ok(Some(standing_of(&schema, record.as_ref(), &pictures)));
}

fn standing_of(schema: &Schema, record: Option<&Table>, pictures: &Path) -> Standing
{
    let cache = record.and_then(|record| return record.table("cache"));
    let of_stat = |key: &str| return cache.and_then(|cache| return cache.table(key));
    let stats: Vec<Stat> = schema
        .stats
        .iter()
        .map(|stat| {
            let value = of_stat(&stat.key).and_then(|kept| return number_of(stat.kind, kept.get("data")?));
            return Stat {
                id: stat.id.clone(),
                name: stat.name.clone(),
                value: value.unwrap_or(stat.default),
                most: stat.most,
            };
        })
        .collect();
    let values: BTreeMap<&str, f64> = stats.iter().map(|stat| return (stat.id.as_str(), stat.value)).collect();
    let achievements = schema
        .achievements
        .iter()
        .map(|defined| {
            let kept = of_stat(&defined.key);
            let bits = kept.and_then(|kept| return kept.number("data")).unwrap_or_default();
            let unlocked = 1u64.checked_shl(defined.bit).is_some_and(|bit| return bits & bit != 0);
            let times = kept.and_then(|kept| return kept.table("AchievementTimes"));
            let unlocked_unix = times.and_then(|times| return times.number(&defined.bit.to_string()));
            let reported = defined.counts.as_ref().and_then(|counts| {
                return Some(ReportedProgress { reached: *values.get(counts.stat.as_str())?, needed: counts.most });
            });
            return Achievement {
                id: defined.id.clone(),
                name: defined.name.clone(),
                description: defined.description.clone(),
                hidden: defined.hidden,
                unlocked,
                unlocked_unix: unlocked_unix.filter(|unix| return unlocked && *unix != 0),
                icon: defined.icon.as_deref().and_then(|name| return cached_picture(pictures, name)),
                icon_locked: defined.icon_locked.as_deref().and_then(|name| return cached_picture(pictures, name)),
                global_percent: None,
                reported: reported.filter(|_| return cache.is_some()),
            };
        })
        .collect();
    return Standing { game: schema.game.clone(), achievements, stats, has_record: cache.is_some() };
}

fn number_of(kind: StatKind, kept: &Value) -> Option<f64>
{
    return match (kind, kept)
    {
        (StatKind::Real, Value::Bits(bits)) => Some(f64::from(f32::from_bits(*bits))),
        // The binary form has no sign of its own: these are the same bits.
        // cast: allow the 32 bits read as the signed number they were written as
        (StatKind::Whole, Value::Bits(bits)) => Some(f64::from(*bits as i32)),
        (_, Value::Real(real)) => Some(*real),
        _ => None,
    }
    .filter(|value| return value.is_finite());
}

/// Steam keeps each picture under the SHA-1 of the name it has on its servers.
fn cached_picture(folder: &Path, name: &str) -> Option<PathBuf>
{
    let digest = Sha1::digest(name.as_bytes());
    let kept: String = digest.iter().map(|byte| return format!("{byte:02x}")).collect();
    return Some(folder.join(kept)).filter(|path| return path.is_file());
}
