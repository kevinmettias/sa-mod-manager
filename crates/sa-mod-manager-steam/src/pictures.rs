//! The pictures of a game that Steam's library shows.

use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum PictureKind
{
    /// Wide, with the name of the game.
    Header,
    /// Upright, with the name.
    Capsule,
    /// Very wide, without a name.
    Hero,
    /// The name alone, on nothing.
    Logo,
    Icon,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Picture
{
    pub kind: PictureKind,
    pub file: PathBuf,
}

/// The pictures in Steam's cache. Newer ones lie a folder deeper than older
/// ones, under the hash of their content, and are looked at first.
pub(crate) fn read_pictures(client: &Path, app_id: &str) -> Vec<Picture>
{
    let folder = client.join("appcache").join("librarycache").join(app_id);
    let outside = entries_of(&folder);
    let inside: Vec<PathBuf> = outside.iter().filter(|path| return path.is_dir()).flat_map(|path| return entries_of(path)).collect();
    let mut pictures: Vec<Picture> = Vec::new();
    for file in inside.into_iter().chain(outside).filter(|path| return path.is_file())
    {
        if let Some(kind) = kind_of(&file)
            && !pictures.iter().any(|picture| return picture.kind == kind)
        {
            pictures.push(Picture { kind, file });
        }
    }
    pictures.sort_by_key(|picture| return picture.kind);
    return pictures;
}

fn entries_of(folder: &Path) -> Vec<PathBuf>
{
    let entries = fs::read_dir(folder).into_iter().flatten().flatten();
    let mut paths: Vec<PathBuf> = entries.map(|entry| return entry.path()).collect();
    paths.sort();
    return paths;
}

fn kind_of(file: &Path) -> Option<PictureKind>
{
    const HASH_LENGTH: usize = 40;
    let stem = file.file_stem()?.to_str()?;
    return match stem
    {
        "header" | "library_header" => Some(PictureKind::Header),
        "library_600x900" | "library_capsule" => Some(PictureKind::Capsule),
        "library_hero" => Some(PictureKind::Hero),
        "logo" => Some(PictureKind::Logo),
        hash if hash.len() == HASH_LENGTH && hash.chars().all(|digit| return digit.is_ascii_hexdigit()) => Some(PictureKind::Icon),
        _ => None,
    };
}
