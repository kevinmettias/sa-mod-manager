//! What one archive of GTA V holds of the world: what its map files place, what the game knows
//! of each kind of thing, and where its models and textures lie. The index of an archive is
//! encrypted, so all of it is looked through once, a block of 512 bytes after the other. That
//! takes long, so each archive has a survey of its own that can be kept.

mod packing;

use super::drawables::{self, Drawable, drawables_in};
use super::map_files::{MapFile, ThingKind, read_map_file, read_thing_kinds};
use super::resource::{BLOCK_BYTES, RESOURCE_HEADER, SYSTEM_PAGE, inflate_prefix, starts_deflate_stream};
use super::world_textures::{self, DICTIONARY_LIMIT, bytes_of_list, listed_textures};
use crate::{read_u16_le, read_u32_le};

/// Another text when the same archive gives another survey. Whoever changes what is read here
/// or in the files above changes it: surveys are kept for longer than the program that made
/// them.
pub const SURVEY_FORM: &str = "gta-v 2";

/// How much of an archive is looked at in one go, a multiple of a block, and how much more is
/// read for the lists of textures that reach over its end.
const CHUNK: usize = 4 * 1024 * 1024;
const OVERLAP: usize = 512 * 1024;
/// The first number of an unpacked map file, and of a list of kinds of things.
const MAP_RESOURCE: u32 = 0x4069_b018;
/// Water is drawn in its own round, and its material has maps of the current in place of a
/// picture.
const WATER_ROUND: u8 = 6;

/// An archive that can be read in parts.
pub trait ArchiveReader
{
    /// How many bytes it has.
    fn size(&self) -> u64;
    /// So many bytes from a place on, fewer at its end. `None` when it cannot be read.
    fn read(&mut self, offset: u64, length: usize) -> Option<Vec<u8>>;
    /// The resource on a block, unpacked to at most so many bytes.
    fn unpack(&mut self, block: u64, limit: usize) -> Option<&[u8]>;
}

/// What a part of a model wears: the picture its material names, and all that it names.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PartLook
{
    pub diffuse: Option<String>,
    pub textures: Vec<String>,
    pub round: u8,
}

/// A model, and where in the archive it lies.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ModelAt
{
    pub model: u32,
    pub name: String,
    pub block: u64,
    pub inner: usize,
    pub middle: [f32; 3],
    pub reach: f32,
    pub corners: u32,
    pub parts: Vec<PartLook>,
    /// The textures that say how its ground is mixed.
    pub masks: Vec<String>,
    /// Its faces of water, in its own metres.
    pub water: Vec<[[f32; 3]; 3]>,
}

/// A texture by its name in small letters, and the dictionary that it lies in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextureAt
{
    pub name: String,
    pub block: u64,
    pub pixels: u32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Survey
{
    pub maps: Vec<MapFile>,
    pub kinds: Vec<ThingKind>,
    pub models: Vec<ModelAt>,
    pub textures: Vec<TextureAt>,
}

impl Survey
{
    /// Look through an archive.
    ///
    /// # Errors
    ///
    /// When a part of it cannot be read.
    pub fn of_archive(archive: &mut dyn ArchiveReader) -> Result<Self, String>
    {
        let mut survey = Self::default();
        let mut base = 0_u64;
        while base < archive.size()
        {
            let chunk = archive.read(base, CHUNK.saturating_add(OVERLAP)).ok_or_else(|| return format!("it cannot be read at {base}"))?;
            for (number, block) in chunk.get(..CHUNK.min(chunk.len())).unwrap_or_default().chunks(BLOCK_BYTES).enumerate()
            {
                if let Some(kind) = kind_of(block)
                {
                    let within = number.saturating_mul(BLOCK_BYTES);
                    let at = base.saturating_add(u64::try_from(within).unwrap_or(u64::MAX));
                    survey.take(kind, at, chunk.get(within..).unwrap_or_default(), archive);
                }
            }
            base = base.saturating_add(u64::try_from(CHUNK).unwrap_or(u64::MAX));
        }
        return Ok(survey);
    }

    /// Note what the resource on a block is. What does not read as what it says is left out.
    fn take(&mut self, kind: u32, block: u64, packed: &[u8], archive: &mut dyn ArchiveReader)
    {
        if kind == world_textures::DICTIONARY
        {
            let listed = list_of(packed).map(|list| return listed_textures(&list)).unwrap_or_default();
            self.textures.extend(listed.into_iter().map(|(name, pixels)| return TextureAt { name, block, pixels }));
            return;
        }
        let Some(bytes) = archive.unpack(block, DICTIONARY_LIMIT) else
        {
            return;
        };
        if kind != MAP_RESOURCE
        {
            self.models.extend(drawables_in(bytes).into_iter().map(|named| return ModelAt::of(named.model, (block, named.inner), named.drawable)));
            return;
        }
        match read_map_file(bytes)
        {
            // Others have the same name and something else in them, as where far lights are.
            Some(map) if map.things.is_empty() => {}
            Some(map) => self.maps.push(map),
            None => self.kinds.extend(read_thing_kinds(bytes)),
        }
    }
}

/// The part of a texture dictionary that says what is in it, out of its packed beginning.
fn list_of(packed: &[u8]) -> Option<Vec<u8>>
{
    let packed = packed.get(RESOURCE_HEADER..)?;
    let mut list = inflate_prefix(packed, SYSTEM_PAGE);
    loop
    {
        let length = bytes_of_list(&list)?;
        if length <= list.len()
        {
            return Some(list);
        }
        let longer = inflate_prefix(packed, length);
        if longer.len() <= list.len()
        {
            // It ends before all of its list.
            return None;
        }
        list = longer;
    }
}

impl ModelAt
{
    fn of(model: u32, (block, inner): (u64, usize), drawable: Drawable) -> Self
    {
        let corners = drawable.meshes.iter().map(|mesh| return mesh.corners.len()).sum::<usize>();
        let water = drawable.meshes.iter().filter(|mesh| return mesh.render_bucket == WATER_ROUND && mesh.diffuse.is_none());
        let faces = water.flat_map(|mesh| {
            let place = |corner: u16| return mesh.corners.get(usize::from(corner)).map(|corner| return corner.place);
            return mesh.triangles.iter().filter_map(move |[one, two, three]| return Some([place(*one)?, place(*two)?, place(*three)?]));
        });
        let water = faces.collect();
        let small = |name: String| return name.to_ascii_lowercase();
        let look = |mesh: drawables::DrawableMesh| return PartLook { diffuse: mesh.diffuse.map(small), textures: mesh.textures.into_iter().map(small).collect(), round: mesh.render_bucket };
        return Self {
            model,
            name: small(drawable.name),
            block,
            inner,
            middle: drawable.middle,
            reach: drawable.reach,
            corners: u32::try_from(corners).unwrap_or(u32::MAX),
            water,
            parts: drawable.meshes.into_iter().map(look).collect(),
            masks: drawable.masks.into_iter().map(small).collect(),
        };
    }
}

/// What kind of resource begins on a block, if it is one of those that matter here.
fn kind_of(block: &[u8]) -> Option<u32>
{
    const KINDS: [u32; 5] = [world_textures::DICTIONARY, MAP_RESOURCE, drawables::DRAWABLE, drawables::DICTIONARY, drawables::FRAGMENT];
    let raw = block.get(RESOURCE_HEADER..)?;
    if !could_begin(raw, &KINDS) || (raw.first()? >> 1 & 3 == 2 && !starts_deflate_stream(block))
    {
        return None;
    }
    let head = inflate_prefix(raw, 8);
    return read_u32_le(&head, 0).filter(|kind| return KINDS.contains(kind) && read_u32_le(&head, 4) == Some(1));
}

/// Whether a stream that is packed in one of the three ways could begin with one of these
/// numbers. That is asked for every block of an archive, so it has to be told at a glance.
fn could_begin(raw: &[u8], kinds: &[u32]) -> bool
{
    let Some(bits) = read_u16_le(raw, 0) else
    {
        return false;
    };
    return match bits >> 1 & 3
    {
        // Stored as it is, with its length twice.
        0 => read_u16_le(raw, 1).zip(read_u16_le(raw, 3)).is_some_and(|(length, again)| return length == !again),
        // The fixed code has eight bits for a byte below 144 and nine for the others.
        1 =>
        {
            let prefix = (bits >> 3).reverse_bits();
            return kinds.iter().any(|kind| {
                let [byte, ..] = kind.to_le_bytes();
                return if byte < 144 { prefix >> 8 == u16::from(byte).saturating_add(48) } else { prefix >> 7 == u16::from(byte).saturating_add(256) };
            });
        }
        2 => true,
        _ => false,
    };
}

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
pub(super) mod tests
{
    use super::*;
    use super::super::drawables::tests::candidate_at;
    use super::super::map_files::tests::map_of;
    use super::super::world_textures::tests::dictionary;
    use crate::jooat::stat_hash;

    /// An archive in memory.
    pub(super) struct Held
    {
        bytes: Vec<u8>,
        unpacked: Vec<u8>,
    }

    impl Held
    {
        /// Each resource begins on a block of its own, packed as hard as this.
        fn of(resources: &[Vec<u8>], level: u8) -> Self
        {
            let mut bytes = vec![0xAA; BLOCK_BYTES];
            for resource in resources
            {
                bytes.extend([0x55; RESOURCE_HEADER]);
                bytes.extend(miniz_oxide::deflate::compress_to_vec(resource, level));
                bytes.resize(bytes.len().next_multiple_of(BLOCK_BYTES), 0);
            }
            return Self { bytes, unpacked: Vec::new() };
        }
    }

    impl ArchiveReader for Held
    {
        fn size(&self) -> u64
        {
            return self.bytes.len() as u64;
        }

        fn read(&mut self, offset: u64, length: usize) -> Option<Vec<u8>>
        {
            let start = usize::try_from(offset).ok()?;
            return Some(self.bytes.get(start..start.checked_add(length)?.min(self.bytes.len()))?.to_vec());
        }

        fn unpack(&mut self, block: u64, limit: usize) -> Option<&[u8]>
        {
            let start = usize::try_from(block).ok()?.checked_add(RESOURCE_HEADER)?;
            self.unpacked = miniz_oxide::inflate::decompress_to_vec_with_limit(self.bytes.get(start..)?, limit).ok()?;
            return Some(&self.unpacked);
        }
    }

    #[test]
    fn an_archive_is_looked_through_for_all_that_belongs_to_the_world()
    {
        let resources = [map_of(1, 2, &[(stat_hash("prop"), 0, 90.0, Some(0))]), candidate_at(0), vec![7; 900], dictionary("Wall"), map_of(3, 0, &[])];
        for level in [0, 1, 6]
        {
            let survey = Survey::of_archive(&mut Held::of(&resources, level)).expect("it can be read");
            assert_eq!(survey.maps.iter().map(|map| return (map.name, map.things.len())).collect::<Vec<_>>(), [(1, 1)], "one without things is as good as none");
            assert_eq!(survey.models.iter().map(|model| return (model.model, model.name.as_str(), model.corners)).collect::<Vec<_>>(), [(stat_hash("prop"), "prop", 3)]);
            assert_eq!(survey.textures.iter().map(|texture| return (texture.name.as_str(), texture.pixels)).collect::<Vec<_>>(), [("wall", 16)]);
            assert!(survey.textures[0].block > survey.models[0].block);
            assert_eq!(Survey::from_bytes(&survey.to_bytes()).as_ref(), Some(&survey));
        }
    }

    #[test]
    fn a_list_of_textures_can_go_on_behind_its_first_page()
    {
        // The count of the pages and the name lie on the second one, as in a large dictionary.
        let small = dictionary("Runway");
        let (list, pixels) = small.split_at(SYSTEM_PAGE);
        let mut large = [list, &vec![0; SYSTEM_PAGE], pixels].concat();
        let (count, name) = (0x2100_usize, 0x2200_usize);
        large[0x08..0x0c].copy_from_slice(&(0x5000_0000 | count as u32).to_le_bytes());
        large[count + 8] = 2;
        large[0x80 + 0x28..0x80 + 0x2c].copy_from_slice(&(0x5000_0000 | name as u32).to_le_bytes());
        large[name..name + 6].copy_from_slice(b"Runway");
        let survey = Survey::of_archive(&mut Held::of(&[large.clone()], 6)).expect("it can be read");
        assert_eq!(survey.textures.iter().map(|texture| return texture.name.as_str()).collect::<Vec<_>>(), ["runway"]);
        let found = world_textures::tests::packed_textures_in_bytes(&large, &mut |_| return true, None);
        assert_eq!(found[0].sizes, [pixels], "and its pixels come behind both");
        let cut = Held::of(&[large[..SYSTEM_PAGE].to_vec()], 6);
        assert!(Survey::of_archive(&mut { cut }).expect("it can be read").textures.is_empty());
    }

    #[test]
    fn an_archive_that_cannot_be_read_says_so()
    {
        struct Torn;
        impl ArchiveReader for Torn
        {
            fn size(&self) -> u64
            {
                return 1024;
            }

            fn read(&mut self, _: u64, _: usize) -> Option<Vec<u8>>
            {
                return None;
            }

            fn unpack(&mut self, _: u64, _: usize) -> Option<&[u8]>
            {
                return None;
            }
        }
        assert!(Survey::of_archive(&mut Torn).expect_err("torn").contains("at 0"));
    }
}
