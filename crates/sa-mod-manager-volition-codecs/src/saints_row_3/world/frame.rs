//! What zones and models have around their shapes: names, materials, and which of the materials
//! a part uses.

use super::mesh::Part;
use crate::prelude::*;

/// The numbers of a file, by where they are.
#[derive(Clone, Copy)]
pub(super) struct Numbers<'a>(pub(super) &'a [u8]);

impl Numbers<'_>
{
    pub(super) fn count(self, at: usize) -> Option<usize>
    {
        return usize::try_from(read_u32(self.0, at)?).ok();
    }

    /// `N` numbers with a point; none when one of them is no number.
    pub(super) fn floats<const N: usize>(self, at: usize) -> Option<[f32; N]>
    {
        let numbers = self.0.get(at..)?.as_chunks::<4>().0.first_chunk::<N>()?.map(f32::from_le_bytes);
        return numbers.iter().all(|number| return number.is_finite()).then_some(numbers);
    }

    /// Where something begins behind names from `at` on, whose length is at `length`.
    pub(super) fn after_names(self, at: usize, length: usize) -> Option<usize>
    {
        return at.checked_add(self.count(length)?)?.checked_next_multiple_of(16);
    }

    /// Which materials a part uses, and where the next such list begins.
    pub(super) fn list(self, at: usize) -> Option<(Vec<u32>, usize)>
    {
        let count = self.count(at.checked_add(8)?).filter(|_| return read_u32(self.0, at.saturating_add(12)) == Some(0))?;
        let start = at.checked_add(16)?;
        let end = start.checked_add(count.checked_mul(4)?)?;
        let list = self.0.get(start..end)?.as_chunks::<4>().0.iter().map(|number| return u32::from_le_bytes(*number)).collect();
        return Some((list, end.checked_next_multiple_of(16)?));
    }

    /// The same for a part whose list stands before it, with nothing that says where it begins:
    /// it is the shortest one that ends there. None of its numbers is as large as `materials`,
    /// but a place in it can be empty.
    pub(super) fn list_before(self, part: usize, materials: usize) -> Option<Vec<u32>>
    {
        return (1..=materials).find_map(|count| {
            let length = count.checked_mul(4)?.checked_add(16)?.checked_next_multiple_of(16)?;
            let (list, end) = self.list(part.checked_sub(length)?)?;
            let is_one = end == part && list.len() == count && list.iter().all(|number| return *number == u32::MAX || usize::try_from(*number).is_ok_and(|number| return number < materials));
            return is_one.then_some(list);
        });
    }
}

/// What a surface looks like: the name of its picture, and the colour that is over it.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Material
{
    pub(super) picture: Option<String>,
    pub(super) color: [f32; 3],
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Materials(Vec<Material>);

/// Pictures of surfaces that tell the game something and are not seen in it: where its waves
/// are to lie down.
const UNSEEN_PICTURES: [&str; 1] = ["wave_killer"];

/// The name of a picture, unless its surface is not seen.
pub(super) fn seen_picture(name: String) -> Option<String>
{
    return Some(name).filter(|name| return !UNSEEN_PICTURES.iter().any(|unseen| return name.starts_with(unseen)));
}

/// What a texture of a material is for, by its hash: the picture itself.
const IS_PICTURE: u32 = 0x69b4_8f91;
/// Where the textures of a material are said to begin, and each of them.
const TEXTURES: usize = 0x40;
const TEXTURE_BYTES: usize = 12;
/// The hash of the value of a material that is its colour.
const IS_COLOR: u32 = 0x03e0_b860;
const VALUE_BYTES: usize = 16;

impl Materials
{
    /// The materials whose count stands at `at`, and where they end.
    pub(super) fn at(file: &[u8], at: usize) -> Option<(Self, usize)>
    {
        // The names begin behind a byte of nothing.
        return Self::read(file, Numbers(file).count(at)?, at.checked_add(0x10)?, at.checked_add(0x21)?);
    }

    /// So many materials, whose textures' names have their length at `length` and begin at
    /// `names`. Gives where they end as well.
    pub(super) fn read(file: &[u8], count: usize, length: usize, names: usize) -> Option<(Self, usize)>
    {
        let numbers = Numbers(file);
        let mut at = numbers.after_names(names, length)?.checked_add(count.checked_mul(8)?)?.checked_next_multiple_of(16)?;
        let mut materials = Vec::new();
        for _ in 0..count
        {
            let size = numbers.count(at).filter(|size| return *size >= TEXTURES && size.is_multiple_of(16))?;
            let textures = usize::from(*file.get(at.checked_add(0x14)?)?);
            let picture = (0..textures).find_map(|number| {
                let row = at.checked_add(TEXTURES)?.checked_add(number.checked_mul(TEXTURE_BYTES)?)?;
                let name = file.get(names.checked_add(numbers.count(row)?)?..)?;
                let end = name.iter().position(|byte| return *byte == 0)?;
                let is_picture = read_u32(file, row.checked_add(4)?) == Some(IS_PICTURE);
                return is_picture.then(|| return String::from_utf8_lossy(name.get(..end).unwrap_or_default()).to_ascii_lowercase());
            });
            // The hashes of its values stand behind the textures, and behind them the values.
            let hashes = at.checked_add(TEXTURES)?.checked_add(textures.checked_mul(TEXTURE_BYTES)?)?.checked_next_multiple_of(16)?;
            let count = usize::from(*file.get(at.checked_add(0x16)?)?);
            let values = hashes.checked_add(count.checked_mul(4)?)?.checked_next_multiple_of(16)?;
            let color = (0..count).find_map(|number| {
                let is_color = read_u32(file, hashes.checked_add(number.checked_mul(4)?)?) == Some(IS_COLOR);
                return is_color.then(|| return numbers.floats(values.checked_add(number.checked_mul(VALUE_BYTES)?)?)).flatten();
            });
            materials.push(Material { picture: picture.and_then(seen_picture), color: color.unwrap_or([1.0; 3]) });
            at = at.checked_add(size)?;
        }
        return Some((Self(materials), at));
    }

    pub(super) fn of(&self, material: u32) -> Option<&Material>
    {
        return self.0.get(usize::try_from(material).ok()?);
    }
}

/// The materials that a part uses, in the order in which its pieces count them.
pub(super) fn material_list<'a>(list: &[u32], materials: &'a Materials) -> Vec<Option<&'a Material>>
{
    return list.iter().map(|material| return materials.of(*material)).collect();
}

/// The parts whose heads lie between two places, in their order.
pub(super) fn part_heads(file: &[u8], from: usize, to: usize) -> Vec<Part<'_>>
{
    let mut parts: Vec<Part<'_>> = Vec::new();
    let mut at = from;
    // The bytes of the parts before a section are not counted here: a part finds its own.
    while at < to
    {
        match Part::read(file, at, parts.last())
        {
            Some(part) =>
            {
                at = part.end();
                parts.push(part);
            }
            None => at = at.saturating_add(16),
        }
    }
    return parts;
}

/// A model of its own (`.clmesh_pc`).
pub(super) struct ModelFile<'a>
{
    pub(super) materials: Materials,
    pub(super) parts: Vec<(Part<'a>, Vec<u32>)>,
}

/// Read a model. Parts in front of the materials have none: they are for what is bumped into.
pub(super) fn model(file: &[u8]) -> Result<ModelFile<'_>, String>
{
    let read = || {
        let numbers = Numbers(file);
        let head = numbers.after_names(0x20, 4)?;
        let parts = part_heads(file, head, file.len());
        let count_at = (head..file.len()).step_by(16).find(|at| return begins_materials(file, *at))?;
        let (materials, behind) = Materials::at(file, count_at)?;
        let count = materials.0.len();
        let parts = parts.into_iter().filter_map(|part| {
            if part.at < behind
            {
                return None;
            }
            let list = numbers.list_before(part.at, count)?;
            return Some((part, list));
        });
        return Some(ModelFile { materials, parts: parts.collect() });
    };
    return read().ok_or_else(|| return "the model is not in the form that is known".to_string());
}

/// Whether the count of materials stands here: it and the length of the names have nothing
/// beside them, and the names begin behind a byte of nothing.
fn begins_materials(file: &[u8], at: usize) -> bool
{
    let row = |more: usize| return file.get(at.saturating_add(more)..)?.first_chunk::<16>();
    let alone = |more: usize, most: u32| {
        return row(more).and_then(|row| return row.split_first_chunk::<4>()).is_some_and(|(number, rest)| {
            return (1..=most).contains(&u32::from_le_bytes(*number)) && rest.iter().all(|byte| return *byte == 0);
        });
    };
    let begins_a_name = row(0x20).is_some_and(|row| return row.starts_with(&[0]) && row.iter().skip(1).all(|byte| return byte.is_ascii_graphic() || *byte == 0) && row.get(1).is_some_and(u8::is_ascii_graphic));
    return begins_a_name && alone(0, 512) && alone(0x10, 0xFFFF);
}
