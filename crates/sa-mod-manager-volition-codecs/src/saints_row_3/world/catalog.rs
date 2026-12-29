//! Where each file of the city is. They are in containers inside two archives, and a model or
//! a texture that several squares need is in the container of each.

use std::collections::HashMap;

use super::super::city_files::CityFiles;
use super::super::vpp::{Entry, Packing, each_nested_place};
use crate::prelude::*;
use crate::saints_row_2::FileSource;

pub(in crate::saints_row_3) const CITY_FROM_AFAR: &str = "sr3_city_0.vpp_pc";
pub(super) const CITY_FROM_NEAR: &str = "sr3_city_1.vpp_pc";
/// The container with the city as it is seen from afar, and the name of its textures.
pub(in crate::saints_row_3) const ALWAYS_THERE: &str = "awld_compact";
const SHARED_PICTURES: &str = "sr3_city_awld";
/// How the names of the zones begin, and what those that are seen from afar have behind it.
const ZONE_NAME: &str = "sr3_city~";
pub(super) const FROM_AFAR: &str = "~al";

pub(super) const ZONE: &str = "czn_pc";
pub(super) const ZONE_HEAD: &str = "czh_pc";
pub(super) const ZONE_RAW: &str = "gzn_pc";
const MODEL: [&str; 2] = ["clmesh_pc", "glmesh_pc"];
/// A file with one texture, in its two kinds, and one with many.
const PICTURES: [[&str; 2]; 3] = [["cvbm_pc", "gvbm_pc"], ["cvbl_pc", "gvbl_pc"], ["cpeg_pc", "gpeg_pc"]];

/// Bytes before each packed block, which say how large it is, packed and unpacked. A file has
/// one block for every 32 megabytes.
const BLOCK_HEAD: u64 = 16;
const BLOCK_BYTES: u64 = 32 * 1024 * 1024;

/// Where a file lies, in which of the two archives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Place
{
    archive: usize,
    entry: Entry,
}

impl Place
{
    /// As text without a blank or a colon.
    pub(super) fn to_text(self) -> String
    {
        let Entry { offset, stored_length, packing } = self.entry;
        let unpacked = match packing
        {
            Packing::None => String::new(),
            Packing::Blocks(length) | Packing::Stream { length, .. } => format!("{length:x}"),
        };
        return format!("{}.{offset:x}.{stored_length:x}.{unpacked}", self.archive);
    }

    pub(super) fn from_text(text: &str) -> Option<Self>
    {
        let mut parts = text.split('.');
        let mut number = || return u64::from_str_radix(parts.next()?, 16).ok();
        let (archive, offset, stored_length) = (usize::try_from(number()?).ok()?, number()?, number()?);
        return Some(Self { archive, entry: Entry { offset, stored_length, packing: number().map_or(Packing::None, Packing::Blocks) } });
    }

    fn length(self) -> u64
    {
        return match self.entry.packing
        {
            Packing::None => self.entry.stored_length,
            Packing::Blocks(length) | Packing::Stream { length, .. } => length,
        };
    }

    pub(super) fn read<S: FileSource>(self, source: &S, catalog: &Catalog) -> Result<Vec<u8>, String>
    {
        let length = usize::try_from(self.length()).map_err(|_| return "a file is too large".to_string())?;
        let bytes = self.read_part(source, catalog, 0, length)?;
        return if bytes.len() == length { Ok(bytes) } else { Err("a file ends too early".to_string()) };
    }

    /// So many bytes of the file from `skip` on, or fewer when it ends before.
    pub(super) fn read_part<S: FileSource>(self, source: &S, catalog: &Catalog, skip: u64, length: usize) -> Result<Vec<u8>, String>
    {
        let archive = catalog.archives.get(self.archive).ok_or_else(|| return "there is no such archive".to_string())?;
        let Entry { offset, stored_length, packing } = self.entry;
        if let Packing::Blocks(unpacked) = packing
        {
            let mut left = usize::try_from(unpacked.saturating_sub(skip)).unwrap_or(usize::MAX).min(length);
            let mut read = Vec::new();
            let (mut at, mut before) = (0_u64, 0_u64);
            while left > 0 && at < stored_length
            {
                let start = offset.saturating_add(at).saturating_add(BLOCK_HEAD);
                let packed = match unpacked <= BLOCK_BYTES
                {
                    true => stored_length.saturating_sub(BLOCK_HEAD),
                    false => u64::from(read_u32(&source.read_archive_range(archive, offset.saturating_add(at), BLOCK_HEAD)?, 8).unwrap_or(0)),
                };
                let next = skip.saturating_add(u64::try_from(read.len()).unwrap_or(u64::MAX));
                let behind = before.saturating_add(BLOCK_BYTES);
                if next < behind
                {
                    let count = left.min(usize::try_from(behind.saturating_sub(next)).unwrap_or(usize::MAX));
                    let part = source.read_lz4(archive, (start, packed), next.saturating_sub(before), count)?;
                    if part.len() < count
                    {
                        return Err("a packed file ends too early".to_string());
                    }
                    left = left.saturating_sub(part.len());
                    read.extend(part);
                }
                before = behind;
                at = at.saturating_add(packed).saturating_add(BLOCK_HEAD);
            }
            return Ok(read);
        }
        let length = u64::try_from(length).unwrap_or(u64::MAX).min(stored_length.saturating_sub(skip));
        return source.read_archive_range(archive, offset.saturating_add(skip), length);
    }
}

pub(super) struct Catalog
{
    archives: [String; 2],
    files: HashMap<String, Place>,
}

impl Catalog
{
    /// Only the archives, for somebody who knows the places already.
    pub(super) fn empty<S: FileSource>(source: &S) -> Result<Self, String>
    {
        let files = CityFiles::find(source)?;
        return Ok(Self { archives: [CITY_FROM_AFAR, CITY_FROM_NEAR].map(|name| return files.archive(name)), files: HashMap::new() });
    }

    pub(super) fn find<S: FileSource>(source: &S) -> Result<Self, String>
    {
        let mut catalog = Self::empty(source)?;
        let archives = catalog.archives.clone();
        for (archive, path) in archives.iter().enumerate()
        {
            let is_wanted = |container: &str| return archive == 0 || is_of_a_square(container);
            let is_there = each_nested_place(source, path, is_wanted, |container, name, entry| {
                // The first archive has some squares too. Its other containers are for missions.
                let is_wanted = is_of_a_square(container) || container == ALWAYS_THERE || name.starts_with(SHARED_PICTURES);
                if is_wanted && is_needed(&name)
                {
                    catalog.files.entry(name).or_insert(Place { archive, entry });
                }
            })?;
            if !is_there
            {
                return Err(format!("the game folder has no `{path}`"));
            }
        }
        if catalog.files.values().any(|place| return matches!(place.entry.packing, Packing::Stream { .. }))
        {
            return Err("the models of the original game are packed in a way that only the map reads so far".to_string());
        }
        return Ok(catalog);
    }

    fn file(&self, stem: &str, ending: &str) -> Option<Place>
    {
        return self.files.get(&format!("{stem}.{ending}")).copied();
    }

    /// The numbers of all squares of the city.
    pub(super) fn squares(&self) -> Vec<String>
    {
        let names = self.files.keys().filter_map(|name| return name.strip_prefix(ZONE_NAME)?.strip_suffix(ZONE)?.strip_suffix('.'));
        let squares: BTreeSet<&str> = names.filter_map(|name| return name.get(1..)).filter(|name| return is_a_number(name)).collect();
        return squares.into_iter().map(str::to_string).collect();
    }

    pub(super) fn zone(&self, name: &str, ending: &str) -> Option<Place>
    {
        return self.file(&format!("{ZONE_NAME}{name}"), ending);
    }

    /// Both files of a model.
    pub(super) fn model(&self, name: &str) -> Option<(Place, Place)>
    {
        let [file, raw] = MODEL;
        return Some((self.file(name, file)?, self.file(name, raw)?));
    }

    /// Both files with the texture of that name.
    pub(super) fn picture(&self, name: &str) -> Option<(Place, Place)>
    {
        return PICTURES.iter().find_map(|[file, raw]| return Some((self.file(name, file)?, self.file(name, raw)?)));
    }

    /// Every texture with files of its own, by its name.
    pub(super) fn pictures(&self) -> impl Iterator<Item = (String, (Place, Place))>
    {
        let stems = self.files.keys().filter_map(|name| return name.rsplit_once('.')).filter(|(_, ending)| return PICTURES.iter().any(|[file, _]| return file == ending));
        return stems.filter_map(|(stem, _)| return Some((stem.to_string(), self.picture(stem)?)));
    }

    /// Both files with the textures of the city as it is seen from afar.
    pub(super) fn shared_pictures(&self) -> Option<(Place, Place)>
    {
        return self.picture(SHARED_PICTURES);
    }
}

fn is_a_number(text: &str) -> bool
{
    return text.len() == 4 && text.bytes().all(|byte| return byte.is_ascii_digit());
}

/// Whether a container is of a square: `1216`, or `1216h3` with the details. One that has more
/// in its name is the same square after something happened in the story.
fn is_of_a_square(container: &str) -> bool
{
    let Some((square, rest)) = container.split_at_checked(4) else
    {
        return false;
    };
    let is_a_part = rest.strip_prefix('h').is_some_and(|part| return part.bytes().all(|byte| return byte.is_ascii_digit()));
    return is_a_number(square) && (rest.is_empty() || is_a_part);
}

fn is_needed(name: &str) -> bool
{
    let Some((stem, ending)) = name.rsplit_once('.') else
    {
        return false;
    };
    if [ZONE, ZONE_HEAD, ZONE_RAW].contains(&ending)
    {
        let zone = stem.strip_prefix(ZONE_NAME).and_then(|zone| return zone.get(1..));
        return zone.is_some_and(|zone| return is_a_number(zone.strip_suffix(FROM_AFAR).unwrap_or(zone)));
    }
    return MODEL.contains(&ending) || PICTURES.iter().flatten().any(|other| return *other == ending);
}
