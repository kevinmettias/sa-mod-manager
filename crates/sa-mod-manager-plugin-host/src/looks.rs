//! What a module looked at in the folder opened for it.
//!
//! A module has no clock, no chance and no way out but the file calls. So the same
//! module gives the same answer to the same request as long as everything it looked at
//! is as it was: every path it asked for, also those where nothing was, and every folder
//! it had listed. A file is the same one while its place, its size and its times are the
//! same; reading it again to be sure would take as long as asking the module.

use crate::host_calls::{ReadFileError, entry_path, listing_of};
use crate::open_folder::OpenFolder;
use sa_mod_manager_content_identity::sha256_bytes;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct Looks
{
    paths: BTreeMap<String, Seen>,
    /// The digest of what each folder had in it, none for one that is not there.
    folders: BTreeMap<String, Option<String>>,
}

/// What was at a path.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
enum Seen
{
    Nothing,
    Refused,
    Folder,
    File
    {
        place: String,
        len: u64,
        changed: Option<(u64, u32)>,
        made: Option<(u64, u32)>,
    },
}

fn since_1970(time: std::io::Result<SystemTime>) -> Option<(u64, u32)>
{
    let passed = time.ok()?.duration_since(UNIX_EPOCH).ok()?;
    return Some((passed.as_secs(), passed.subsec_nanos()));
}

impl Seen
{
    fn at(place: &Result<PathBuf, ReadFileError>) -> Self
    {
        let place = match place
        {
            Ok(place) => place,
            Err(ReadFileError::NotFound) => return Self::Nothing,
            Err(ReadFileError::Denied | ReadFileError::TooLarge) => return Self::Refused,
        };
        return match fs::metadata(place)
        {
            Err(_) => Self::Nothing,
            Ok(file) if !file.is_file() => Self::Folder,
            Ok(file) => Self::File {
                place: place.to_string_lossy().into_owned(),
                len: file.len(),
                changed: since_1970(file.modified()),
                made: since_1970(file.created()),
            },
        };
    }

    /// Whether a change of what is there would be noticed.
    fn can_be_told_from_another(&self) -> bool
    {
        return !matches!(self, Self::File { changed: None, .. });
    }
}

impl Looks
{
    /// Note what is at a path before the module gets to see it. The first look counts:
    /// what changes while the module reads is then no longer what was noted.
    pub(crate) fn at(&mut self, relative: &str, place: &Result<PathBuf, ReadFileError>)
    {
        if !self.paths.contains_key(relative)
        {
            self.paths.insert(relative.to_string(), Seen::at(place));
        }
    }

    pub(crate) fn listed(&mut self, relative: &str, listing: Option<&[u8]>)
    {
        self.folders.entry(relative.to_string()).or_insert_with(|| return listing.map(sha256_bytes));
    }

    /// Whether the module would see all of that again in this folder.
    pub(crate) fn still_show(&self, folder: &OpenFolder) -> bool
    {
        let is_same = |(relative, seen): (&String, &Seen)| {
            return seen.can_be_told_from_another() && Seen::at(&entry_path(folder, relative, false)) == *seen;
        };
        let has_the_same = |(relative, digest): (&String, &Option<String>)| {
            return listing_of(folder, relative).ok().as_deref().map(sha256_bytes) == *digest;
        };
        return self.paths.iter().all(is_same) && self.folders.iter().all(has_the_same);
    }
}
