//! What Steam's own list of apps says of a game: who made it, when it came out,
//! what belongs to it, and which build is the newest.
//!
//! The list is `appcache/appinfo`, 256 files of the same form that share the
//! apps out among them. A file has a head, a record for each of its apps, the
//! names of all its keys, and then one binary table for each app.

#[cfg(test)]
mod tests;

use sa_mod_manager_foundation::app_error::AppError;
use serde::Serialize;
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use crate::client_files;
use crate::install::moment;
use crate::key_values::{Keys, Table, read_binary};

const MAGIC: u32 = 0x0756_442a;
const HEAD_BYTES: usize = 44;
const NUMBER_BYTES: usize = 4;
/// Before the table of an app stands the hash of it.
const HASH_BYTES: usize = 20;
/// More records than any part has.
const MOST_RECORD_BYTES: usize = 1024 * 1024;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct CatalogEntry
{
    pub name: Option<String>,
    pub developers: Vec<String>,
    pub publishers: Vec<String>,
    /// When it first came out, on Steam or before.
    pub released_unix: Option<u64>,
    pub review_percent: Option<u64>,
    /// Steam's words for that, such as `Very Positive`.
    pub reviews: Option<&'static str>,
    pub metacritic: Option<u64>,
    pub languages: Vec<String>,
    /// The newest public build, and when it was released.
    pub public_build_id: Option<u64>,
    pub public_build_unix: Option<u64>,
    /// The apps that are extra content of this one.
    pub dlc: Vec<String>,
    /// How much a player may keep in Steam Cloud; nothing for a game without it.
    pub cloud_quota_bytes: Option<u64>,
    /// When Steam last changed this entry.
    pub changed_unix: Option<u64>,
}

/// Where the entry of each app is.
pub(crate) struct Catalog
{
    apps: BTreeMap<u32, Place>,
}

struct Place
{
    file: PathBuf,
    offset: usize,
    size: usize,
    changed_unix: u32,
}

/// The numbers of a file's head that tell its sections apart.
struct Head
{
    apps: usize,
    records: usize,
    names: usize,
}

impl Head
{
    fn of(bytes: &[u8]) -> Option<Self>
    {
        const APPS: usize = 4;
        const RECORDS: usize = 5;
        const NAMES: usize = 7;
        let sized = |place: usize| return number_at(bytes, place.checked_mul(NUMBER_BYTES)?).and_then(|number| return usize::try_from(number).ok());
        return (number_at(bytes, 0)? == MAGIC).then_some(())
            .and_then(|()| return Some(Self { apps: sized(APPS)?, records: sized(RECORDS)?, names: sized(NAMES)? }));
    }
}

fn number_at(bytes: &[u8], at: usize) -> Option<u32>
{
    let end = at.checked_add(NUMBER_BYTES)?;
    return bytes.get(at..end)?.try_into().ok().map(u32::from_le_bytes);
}

impl Catalog
{
    /// Look through the heads of all the files.
    pub(crate) fn open(client: &Path) -> Result<Self, AppError>
    {
        let folder = client.join("appcache").join("appinfo");
        let files = fs::read_dir(&folder).map_err(|_| {
            return AppError::Usage("this Steam client has no appcache/appinfo folder; an older one keeps its list in another form".to_string());
        })?;
        let mut apps = BTreeMap::new();
        let mut is_known_form = false;
        for file in files.flatten().map(|entry| return entry.path())
        {
            if let Some(records) = records_of(&file)
            {
                is_known_form = true;
                apps.extend(records);
            }
        }
        if !is_known_form
        {
            return Err(AppError::Usage("Steam's list of apps has a form this does not know".to_string()));
        }
        return Ok(Self { apps });
    }

    pub(crate) fn entry(&self, app_id: &str) -> Result<Option<CatalogEntry>, AppError>
    {
        let Some(place) = app_id.parse().ok().and_then(|app: u32| return self.apps.get(&app)) else
        {
            return Ok(None);
        };
        let table = client_files::read_bytes(&place.file)?.and_then(|bytes| return table_of(&bytes, place)).transpose()?;
        let info = table.as_ref().and_then(|table| return table.table("appinfo"));
        let info = info.ok_or_else(|| return AppError::Usage("the entry in Steam's list of apps cannot be read".to_string()))?;
        return Ok(Some(entry_of(info, place.changed_unix)));
    }
}

/// The apps of one file; nothing for a file of another form.
fn records_of(file: &Path) -> Option<Vec<(u32, Place)>>
{
    let mut open = File::open(file).ok()?;
    let mut bytes = vec![0; HEAD_BYTES];
    open.read_exact(&mut bytes).ok()?;
    let head = Head::of(&bytes)?;
    let size = head.records.checked_div(head.apps).unwrap_or_default();
    if head.records > MOST_RECORD_BYTES || size < HASH_BYTES
    {
        return (head.apps == 0).then(Vec::new);
    }
    let mut records = vec![0; head.records];
    open.read_exact(&mut records).ok()?;
    let places = records.chunks_exact(size).filter_map(|record| {
        const OFFSET: usize = 4;
        const SIZE: usize = 8;
        const CHANGED: usize = 20;
        let place = Place {
            file: file.to_path_buf(),
            offset: usize::try_from(number_at(record, OFFSET)?).ok()?,
            size: usize::try_from(number_at(record, SIZE)?).ok()?,
            changed_unix: number_at(record, CHANGED)?,
        };
        return Some((number_at(record, 0)?, place));
    });
    return Some(places.collect());
}

fn table_of(bytes: &[u8], place: &Place) -> Option<Result<Table, AppError>>
{
    let head = Head::of(bytes)?;
    let names_at = HEAD_BYTES.checked_add(head.records)?;
    let tables_at = names_at.checked_add(head.names)?;
    let names: Vec<String> = bytes
        .get(names_at..tables_at)?
        .split(|byte| return *byte == 0)
        .map(|name| return String::from_utf8_lossy(name).into_owned())
        .collect();
    let start = tables_at.checked_add(place.offset)?;
    let table = bytes.get(start.checked_add(HASH_BYTES)?..start.checked_add(place.size)?)?;
    return Some(read_binary(table, Keys::Listed(&names)));
}

fn entry_of(info: &Table, changed_unix: u32) -> CatalogEntry
{
    let common = info.table("common");
    let extended = info.table("extended");
    let of_common = |key: &str| return common.and_then(|common| return common.number(key));
    let public = info.at(&["depots", "branches", "public"]);
    let makers = |kind: &str, fallback: &str| {
        let linked = common.and_then(|common| return common.table("associations"));
        let mut names: Vec<String> = linked
            .into_iter()
            .flat_map(Table::tables)
            .filter(|(_, link)| return link.text("type") == Some(kind))
            .filter_map(|(_, link)| return link.text("name").map(str::to_string))
            .collect();
        if names.is_empty()
        {
            names.extend(extended.and_then(|extended| return extended.text(fallback)).map(str::to_string));
        }
        names.dedup();
        return names;
    };
    let of_moment = |key: &str| return common.and_then(|common| return moment(common, key));
    let languages = common.and_then(|common| return common.table("supported_languages").or_else(|| return common.table("languages")));
    return CatalogEntry {
        name: common.and_then(|common| return common.text("name")).map(str::to_string),
        developers: makers("developer", "developer"),
        publishers: makers("publisher", "publisher"),
        released_unix: of_moment("original_release_date").or_else(|| return of_moment("steam_release_date")),
        review_percent: of_common("review_percentage"),
        reviews: of_common("review_score").and_then(words_for_reviews),
        metacritic: of_common("metacritic_score"),
        languages: languages.into_iter().flat_map(Table::iter).map(|(language, _)| return language.to_string()).collect(),
        public_build_id: public.and_then(|public| return public.number("buildid")),
        public_build_unix: public.and_then(|public| {
            return moment(public, "timeupdated").or_else(|| return moment(public, "timebuildupdated"));
        }),
        dlc: dlc_of(info),
        cloud_quota_bytes: info.table("ufs").and_then(|cloud| return cloud.number("quota")).filter(|quota| return *quota != 0),
        changed_unix: Some(u64::from(changed_unix)).filter(|unix| return *unix != 0),
    };
}

/// The extra content that is listed, and that whose files are among the game's.
fn dlc_of(info: &Table) -> Vec<String>
{
    let listed = info.table("extended").and_then(|extended| return extended.text("listofdlc")).unwrap_or_default();
    let of_depots = info.table("depots").into_iter().flat_map(Table::tables).filter_map(|(_, depot)| return depot.number("dlcappid"));
    let mut dlc: Vec<u64> = listed.split(',').filter_map(|app| return app.trim().parse().ok()).chain(of_depots).collect();
    dlc.sort_unstable();
    dlc.dedup();
    return dlc.into_iter().map(|app| return app.to_string()).collect();
}

fn words_for_reviews(score: u64) -> Option<&'static str>
{
    const WORDS: [&str; 9] = [
        "Overwhelmingly Negative", "Very Negative", "Negative", "Mostly Negative", "Mixed", "Mostly Positive", "Positive",
        "Very Positive", "Overwhelmingly Positive",
    ];
    return WORDS.get(usize::try_from(score.checked_sub(1)?).ok()?).copied();
}
