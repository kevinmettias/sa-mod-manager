//! The textures of the city. Most are in files of their own. Those for the city as it is seen
//! from afar are in one file, whose pixels are packed in blocks of 32 megabytes that can only
//! be read from their beginnings, so what is wanted of it is read in as few goes as possible.

use std::collections::{BTreeSet, HashMap};

use sa_mod_manager_world_scene::{PackedTexture, PixelForm};

use super::catalog::{Catalog, Place};
use super::MOST_BYTES;
use crate::prelude::*;
use crate::saints_row_2::FileSource;

const MAGIC: &[u8] = b"GEKV";
const VERSION: u32 = 13;
const HEAD_BYTES: usize = 0x18;
const ROW_BYTES: usize = 72;
const DXT1: u16 = 400;
const DXT5: u16 = 402;
/// A texture is handed over no larger than this along a side.
const LONGEST_SIDE: u32 = 256;
/// So much of the large file is unpacked at once.
const WINDOW: u64 = 24 * 1024 * 1024;

/// Where the pixels of a texture lie in a file, and in which form.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Listed
{
    name: String,
    start: u64,
    width: u32,
    height: u32,
    is_dxt5: bool,
    sizes: u32,
}

/// The textures that a head lists. One in another form than the city's pictures is left out.
fn listed(head: &[u8]) -> Option<Vec<Listed>>
{
    if !head.starts_with(MAGIC) || read_u32(head, 4) != Some(VERSION)
    {
        return None;
    }
    let count = usize::from(read_u16(head, 0x10)?);
    let names_at = HEAD_BYTES.checked_add(count.checked_mul(ROW_BYTES)?)?;
    let names = head.get(names_at..)?.split(|byte| return *byte == 0);
    let rows = head.get(HEAD_BYTES..names_at)?.as_chunks::<ROW_BYTES>().0;
    let listed = rows.iter().zip(names).filter_map(|(row, name)| {
        let form = read_u16(row, 12)?;
        return Some(Listed {
            name: String::from_utf8_lossy(name).to_ascii_lowercase(),
            start: u64::from(read_u32(row, 0)?),
            width: u32::from(read_u16(row, 8)?),
            height: u32::from(read_u16(row, 10)?),
            is_dxt5: form == DXT5,
            sizes: u32::from(*row.get(0x23)?).max(1),
        })
        .filter(|texture| return (form == DXT1 || form == DXT5) && texture.width > 0 && texture.height > 0);
    });
    return Some(listed.collect());
}

impl Listed
{
    fn form(&self) -> PixelForm
    {
        return if self.is_dxt5 { PixelForm::Dxt5 } else { PixelForm::Dxt1 };
    }

    fn side(side: u32, halvings: u32) -> u32
    {
        return side.checked_shr(halvings).unwrap_or(0).max(1);
    }

    /// How often it is halved before it is handed over.
    fn halvings(&self) -> u32
    {
        let longest = self.width.max(self.height);
        return (0..self.sizes).find(|halvings| return Self::side(longest, *halvings) <= LONGEST_SIDE).unwrap_or_else(|| return self.sizes.saturating_sub(1));
    }

    fn bytes_of(&self, halvings: u32) -> usize
    {
        return self.form().bytes_of(Self::side(self.width, halvings), Self::side(self.height, halvings));
    }

    /// Where the bytes that are handed over begin and end.
    fn wanted(&self) -> (u64, u64)
    {
        let sum = |sizes: std::ops::Range<u32>| return sizes.fold(0_u64, |sum, size| return sum.saturating_add(u64::try_from(self.bytes_of(size)).unwrap_or(u64::MAX)));
        let start = self.start.saturating_add(sum(0..self.halvings()));
        return (start, start.saturating_add(sum(self.halvings()..self.sizes)));
    }

    /// `bytes` are the ones [`Self::wanted`] names.
    fn packed(&self, bytes: &[u8]) -> PackedTexture
    {
        let (mut sizes, mut rest) = (Vec::new(), bytes);
        for halvings in self.halvings()..self.sizes
        {
            let Some((size, behind)) = rest.split_at_checked(self.bytes_of(halvings)) else
            {
                break;
            };
            sizes.push(size.to_vec());
            rest = behind;
        }
        let [width, height] = [self.width, self.height].map(|side| return Self::side(side, self.halvings()));
        // Whether something is seen through it is up to the surface it is on.
        return PackedTexture { name: self.name.clone(), width, height, form: self.form(), is_open: true, sizes };
    }

    /// As text without a blank.
    fn to_text(&self) -> String
    {
        return format!("{:x}.{:x}.{:x}.{}.{:x}.{}", self.start, self.width, self.height, u8::from(self.is_dxt5), self.sizes, self.name);
    }

    fn from_text(text: &str) -> Option<Self>
    {
        let mut parts = text.splitn(6, '.');
        let mut number = || return u64::from_str_radix(parts.next()?, 16).ok();
        let start = number()?;
        let [width, height, form, sizes] = [number()?, number()?, number()?, number()?].map(|number| return u32::try_from(number).unwrap_or(0));
        return Some(Self { name: parts.next()?.to_string(), start, width, height, is_dxt5: form == 1, sizes });
    }
}

/// Where each texture of the city is.
pub(super) struct Pictures
{
    /// The file for the city from afar, and what is in it.
    shared: Option<(Place, HashMap<String, Listed>)>,
    /// The textures with files of their own, as they are asked for.
    own: HashMap<String, String>,
}

impl Pictures
{
    pub(super) fn of<S: FileSource>(source: &S, catalog: &Catalog) -> Result<Self, String>
    {
        let shared = match catalog.shared_pictures()
        {
            Some((head, raw)) =>
            {
                let listed = listed(&head.read(source, catalog)?).ok_or_else(|| return "the textures of the city are not in the form that is known".to_string())?;
                Some((raw, listed.into_iter().map(|texture| return (texture.name.clone(), texture)).collect()))
            }
            None => None,
        };
        let own = catalog.pictures().map(|(name, (head, raw))| return (name, format!("o:{}:{}", head.to_text(), raw.to_text()))).collect();
        return Ok(Self { shared, own });
    }

    /// Where these are, each once, set apart by blanks. One that is nowhere is left out.
    pub(super) fn places<'a>(&self, names: impl Iterator<Item = &'a str>) -> String
    {
        let names: BTreeSet<&str> = names.collect();
        let places = names.into_iter().filter_map(|name| {
            let own = || return self.own.get(name.rsplit_once('.').map_or(name, |(stem, _)| return stem)).cloned();
            let shared = || {
                let (raw, listed) = self.shared.as_ref()?;
                return Some(format!("s:{}:{}", raw.to_text(), listed.get(name)?.to_text()));
            };
            return shared().or_else(own);
        });
        return places.filter(|place| return !place.contains(' ')).collect::<Vec<_>>().join(" ");
    }
}

/// The textures at these places, in their order, or of the first ones when all are too much.
pub(super) fn read<S: FileSource>(source: &S, catalog: &Catalog, names: &[String]) -> Result<Vec<Vec<PackedTexture>>, String>
{
    let mut all: Vec<Vec<PackedTexture>> = Vec::new();
    let mut shared: Vec<(usize, Place, Listed)> = Vec::new();
    let mut bytes = 0_u64;
    for (number, name) in names.iter().enumerate()
    {
        let unknown = || return format!("`{name}` is no place of a texture");
        let mut parts = name.splitn(3, ':');
        let (kind, first, second) = (parts.next(), parts.next().and_then(Place::from_text).ok_or_else(unknown)?, parts.next().ok_or_else(unknown)?);
        match kind
        {
            Some("s") =>
            {
                let listed = Listed::from_text(second).ok_or_else(unknown)?;
                let (start, end) = listed.wanted();
                bytes = bytes.saturating_add(end.saturating_sub(start));
                shared.push((number, first, listed));
                all.push(Vec::new());
            }
            Some("o") =>
            {
                let raw = Place::from_text(second).ok_or_else(unknown)?;
                let own = own_textures(source, catalog, (first, raw)).unwrap_or_default();
                bytes = own.iter().flat_map(|texture| return &texture.sizes).fold(bytes, |sum, size| return sum.saturating_add(u64::try_from(size.len()).unwrap_or(u64::MAX)));
                all.push(own);
            }
            _ => return Err(unknown()),
        }
        if bytes >= u64::try_from(MOST_BYTES).unwrap_or(u64::MAX)
        {
            break;
        }
    }
    shared.sort_by_key(|(_, _, listed)| return listed.start);
    let mut rest = shared.as_slice();
    while let Some((_, raw, first)) = rest.first()
    {
        let (start, _) = first.wanted();
        let count = rest.iter().take_while(|(_, place, listed)| return place == raw && listed.wanted().1.saturating_sub(start) <= WINDOW).count().max(1);
        let (some, behind) = rest.split_at_checked(count).unwrap_or((rest, &[]));
        rest = behind;
        let end = some.iter().map(|(_, _, listed)| return listed.wanted().1).max().unwrap_or(start);
        let window = raw.read_part(source, catalog, start, usize::try_from(end.saturating_sub(start)).unwrap_or(0))?;
        for (number, _, listed) in some
        {
            let (from, to) = listed.wanted();
            let place = usize::try_from(from.saturating_sub(start)).unwrap_or(usize::MAX)..usize::try_from(to.saturating_sub(start)).unwrap_or(usize::MAX);
            if let (Some(textures), Some(bytes)) = (all.get_mut(*number), window.get(place))
            {
                textures.push(listed.packed(bytes));
            }
        }
    }
    return Ok(all);
}

fn own_textures<S: FileSource>(source: &S, catalog: &Catalog, (head, raw): (Place, Place)) -> Result<Vec<PackedTexture>, String>
{
    let listed = listed(&head.read(source, catalog)?).unwrap_or_default();
    let mut textures = Vec::new();
    for texture in listed
    {
        let (start, end) = texture.wanted();
        let bytes = raw.read_part(source, catalog, start, usize::try_from(end.saturating_sub(start)).unwrap_or(0))?;
        textures.push(texture.packed(&bytes));
    }
    return Ok(textures);
}
