//! Synthetic files in the game's real framing, with made-up content.

use std::cell::Cell;
use std::collections::BTreeMap;
use std::ops::Range;

use aes::cipher::generic_array::GenericArray;
use aes::cipher::{BlockEncrypt, KeyInit};
use aes::{Aes256, Block};
use miniz_oxide::deflate::compress_to_vec_zlib;
use sha2::{Digest, Sha256};

use crate::archive_cipher::PASSES;
use crate::{FileSource, image_archive, resource, script, texture_dictionary};

/// A made-up key; no game uses it.
pub(crate) const TEST_KEY: [u8; 32] = *b"a made-up key for synthetic data";

/// Install files held in memory, counting the bytes read from them.
#[derive(Default)]
pub(crate) struct MemoryFiles
{
    files: BTreeMap<String, Vec<u8>>,
    pub(crate) largest_read: Cell<usize>,
}

impl MemoryFiles
{
    pub(crate) fn with(mut self, path: &str, bytes: Vec<u8>) -> Self
    {
        self.files.insert(path.to_string(), bytes);
        return self;
    }

    fn range(&self, path: &str, offset: u64, length: usize) -> Option<&[u8]>
    {
        let start = usize::try_from(offset).ok()?;
        return self.files.get(path)?.get(start..start.checked_add(length)?);
    }
}

impl FileSource for MemoryFiles
{
    fn file_len(&self, path: &str) -> Result<Option<u64>, String>
    {
        return Ok(self.files.get(path).map(|bytes| bytes.len() as u64));
    }

    fn read_range(&self, path: &str, offset: u64, length: usize) -> Result<Vec<u8>, String>
    {
        self.largest_read.set(self.largest_read.get().max(length));
        return self
            .range(path, offset, length)
            .map(<[u8]>::to_vec)
            .ok_or_else(|| format!("read past the end of `{path}`"));
    }

    fn find_sha256_window(
        &self,
        path: &str,
        range: Range<u64>,
        fingerprint: &[u8; 32],
        step: u32,
    ) -> Result<Option<u64>, String>
    {
        let mut offset = range.start;
        while let Some(end) = offset.checked_add(32).filter(|end| *end <= range.end)
        {
            let window = self.range(path, offset, 32).ok_or("window past the end")?;
            if Sha256::digest(window).as_slice() == fingerprint.as_slice()
            {
                return Ok(Some(offset));
            }
            offset = offset.saturating_add(u64::from(step)).min(end);
        }
        return Ok(None);
    }
}

pub(crate) fn encrypt(bytes: &mut [u8])
{
    let cipher = Aes256::new(GenericArray::from_slice(&TEST_KEY));
    for chunk in bytes.chunks_exact_mut(16)
    {
        for _ in 0..PASSES
        {
            cipher.encrypt_block(Block::from_mut_slice(chunk));
        }
    }
}

/// A Windows executable header with one `.data` section holding `key` at a
/// four-byte offset inside it.
pub(crate) fn executable(key: &[u8; 32]) -> Vec<u8>
{
    const DATA_START: usize = 0x400;
    let mut bytes = vec![0u8; 0x600];
    put(&mut bytes, 0x3c, &0x80u32.to_le_bytes());
    put(&mut bytes, 0x80, b"PE\0\0");
    put(&mut bytes, 0x86, &1u16.to_le_bytes());
    put(&mut bytes, 0x94, &0xE0u16.to_le_bytes());
    let section = 0x80 + 24 + 0xE0;
    put(&mut bytes, section, b".data\0\0\0");
    put(&mut bytes, section + 16, &0x200u32.to_le_bytes());
    put(&mut bytes, section + 20, &(DATA_START as u32).to_le_bytes());
    put(&mut bytes, DATA_START + 0x24, key);
    return bytes;
}

fn put(bytes: &mut [u8], offset: usize, value: &[u8])
{
    let end = offset.checked_add(value.len()).expect("offset fits");
    bytes.get_mut(offset..end).expect("inside the file").copy_from_slice(value);
}

/// An IMG v3 archive. Textures and models are stored as resources.
pub(crate) fn image_archive(entries: &[(&str, Vec<u8>)], encrypted: bool) -> Vec<u8>
{
    let sector = usize::try_from(image_archive::SECTOR_BYTES).expect("sector fits");
    let names: Vec<u8> = entries
        .iter()
        .flat_map(|(name, _)| name.bytes().chain(std::iter::once(0)))
        .collect();
    let table_bytes = entries.len() * image_archive::ENTRY_BYTES + names.len();
    let mut next_sector = (20 + table_bytes).div_ceil(sector);
    let mut table = Vec::new();
    let mut body = vec![0u8; next_sector * sector];
    for (name, bytes) in entries
    {
        let sectors = bytes.len().div_ceil(sector);
        let is_resource = [".wtd", ".wdr", ".wdd"].iter().any(|ending| return name.ends_with(ending));
        let first = if is_resource
        {
            bytes.get(8..12).expect("resource flags").to_vec()
        }
        else
        {
            (bytes.len() as u32).to_le_bytes().to_vec()
        };
        let padding = (sectors * sector - bytes.len()) as u16;
        let flags = if is_resource { image_archive::RESOURCE_ENTRY | padding } else { 0 };
        table.extend_from_slice(&first);
        table.extend_from_slice(&(if is_resource { 8u32 } else { 0 }).to_le_bytes());
        table.extend_from_slice(&(next_sector as u32).to_le_bytes());
        table.extend_from_slice(&(sectors as u16).to_le_bytes());
        table.extend_from_slice(&flags.to_le_bytes());
        body.extend_from_slice(bytes);
        body.resize((next_sector + sectors) * sector, 0);
        next_sector += sectors;
    }
    table.extend_from_slice(&names);
    let mut header = Vec::new();
    for value in [
        image_archive::MAGIC,
        image_archive::VERSION,
        entries.len() as u32,
        table_bytes as u32,
    ]
    {
        header.extend_from_slice(&value.to_le_bytes());
    }
    header.extend_from_slice(&(image_archive::ENTRY_BYTES as u16).to_le_bytes());
    header.extend_from_slice(&0xE9u16.to_le_bytes());
    if encrypted
    {
        encrypt(&mut header);
        encrypt(&mut table);
    }
    put(&mut body, 0, &header);
    put(&mut body, header.len(), &table);
    return body;
}

/// One texture for [`dictionary`].
pub(crate) struct TestTexture
{
    pub(crate) name: &'static str,
    pub(crate) side: u16,
    pub(crate) format: [u8; 4],
    pub(crate) stride: u16,
    pub(crate) data: Vec<u8>,
}

pub(crate) const A8R8G8B8: [u8; 4] = 21u32.to_le_bytes();

impl TestTexture
{
    /// A one-color A8R8G8B8 texture.
    pub(crate) fn solid(name: &'static str, side: u16, [red, green, blue]: [u8; 3]) -> Self
    {
        let pixels = usize::from(side) * usize::from(side);
        return Self {
            name,
            side,
            format: A8R8G8B8,
            stride: side * 4,
            data: [blue, green, red, 255].repeat(pixels),
        };
    }
}

/// An RSC5 texture dictionary.
pub(crate) fn dictionary(textures: &[TestTexture]) -> Vec<u8>
{
    const TABLE: usize = 0x20;
    const RECORD_BYTES: usize = 80;
    let records = TABLE + textures.len() * 4;
    let mut names = records + textures.len() * RECORD_BYTES;
    let name_bytes: usize = textures.iter().map(|texture| texture.name.len() + 11).sum();
    let virtual_pages = (names + name_bytes).div_ceil(256);
    let mut segment = vec![0u8; virtual_pages * 256];
    let mut physical = Vec::new();
    put(&mut segment, 0x18, &virtual_pointer(TABLE));
    put(&mut segment, 0x1C, &(textures.len() as u16).to_le_bytes());
    for (index, texture) in textures.iter().enumerate()
    {
        let record = records + index * RECORD_BYTES;
        put(&mut segment, TABLE + index * 4, &virtual_pointer(record));
        put(&mut segment, record + 0x14, &virtual_pointer(names));
        put(&mut segment, record + 0x1C, &texture.side.to_le_bytes());
        put(&mut segment, record + 0x1E, &texture.side.to_le_bytes());
        put(&mut segment, record + 0x20, &texture.format);
        put(&mut segment, record + 0x24, &texture.stride.to_le_bytes());
        put(&mut segment, record + 0x27, &[1]);
        put(&mut segment, record + 0x48, &(0x6000_0000 | physical.len() as u32).to_le_bytes());
        let name = format!("pack:/{}.dds\0", texture.name);
        put(&mut segment, names, name.as_bytes());
        names += name.len();
        physical.extend_from_slice(&texture.data);
    }
    return packed_resource(texture_dictionary::RESOURCE_KIND, segment, physical);
}

/// An RSC5 resource with these two parts.
pub(crate) fn packed_resource(kind: u32, mut segment: Vec<u8>, mut physical: Vec<u8>) -> Vec<u8>
{
    let virtual_pages = segment.len().div_ceil(256);
    segment.resize(virtual_pages * 256, 0);
    let physical_shift = (0..15u32)
        .find(|shift| physical.len().div_ceil(256 << shift) <= 0x7FF)
        .expect("the test data fits a segment");
    let physical_pages = physical.len().div_ceil(256 << physical_shift);
    physical.resize(physical_pages * (256 << physical_shift), 0);
    let flags = virtual_pages as u32
        | (physical_pages as u32) << 15
        | physical_shift << 26
        | 0xC000_0000;
    segment.extend_from_slice(&physical);
    let mut bytes = Vec::new();
    for value in [resource::MAGIC, kind, flags]
    {
        bytes.extend_from_slice(&value.to_le_bytes());
    }
    bytes.extend_from_slice(&compress_to_vec_zlib(&segment, 6));
    return bytes;
}

pub(crate) fn virtual_pointer(offset: usize) -> [u8; 4]
{
    return (0x5000_0000 | offset as u32).to_le_bytes();
}

/// Script bytecode, written instruction by instruction.
#[derive(Default)]
pub(crate) struct TestScript(Vec<u8>);

impl TestScript
{
    pub(crate) fn op(mut self, opcode: u8, operand: &[u8]) -> Self
    {
        self.0.push(opcode);
        self.0.extend_from_slice(operand);
        return self;
    }

    pub(crate) fn small(self, value: i8) -> Self
    {
        return self.op((i16::from(value) + 96) as u8, &[]);
    }

    pub(crate) fn short(self, value: i16) -> Self
    {
        return self.op(40, &value.to_le_bytes());
    }

    /// A coordinate the way the compiler writes it: whole numbers are pushed as
    /// integers and converted, negative ones are negated afterwards.
    pub(crate) fn coordinate(self, value: f32) -> Self
    {
        let magnitude = value.abs();
        let pushed = if magnitude.fract() > 0.0
        {
            self.op(42, &magnitude.to_le_bytes())
        }
        else
        {
            self.short(magnitude as i16).op(37, &[])
        };
        return if value < 0.0 { pushed.op(19, &[]) } else { pushed };
    }

    pub(crate) fn text(self, text: &str) -> Self
    {
        let mut operand = vec![(text.len() + 1) as u8];
        operand.extend_from_slice(text.as_bytes());
        operand.push(0);
        return self.op(67, &operand);
    }

    pub(crate) fn local(self, index: i16) -> Self
    {
        return self.short(index).op(63, &[]);
    }

    /// The address of element `index` of the local array at `array`.
    pub(crate) fn element(self, index: i8, words: i8, array: i16) -> Self
    {
        return self.small(index).small(words).local(array).op(65, &[]);
    }

    /// The address of element `index` of an array that all scripts share.
    pub(crate) fn global_element(self, index: i8, words: i8, array: i16) -> Self
    {
        return self.small(index).small(words).short(array).op(64, &[]).op(65, &[]);
    }

    pub(crate) fn native(self, arguments: u8) -> Self
    {
        return self.op(45, &[arguments, 0, 1, 2, 3, 4]);
    }

    /// Call the game function with this number.
    pub(crate) fn native_named(self, hash: u32, arguments: u8) -> Self
    {
        let mut operand = vec![arguments, 0];
        operand.extend_from_slice(&hash.to_le_bytes());
        return self.op(45, &operand);
    }

    /// The value of the word `words` after the local variable at `index`, the
    /// way the compiler reads one part of a point.
    pub(crate) fn local_word(self, index: i16, words: i8) -> Self
    {
        return self.local(index).small(words * 4).op(1, &[]).op(49, &[]);
    }

    pub(crate) fn point(self, [x, y]: [f32; 2]) -> Self
    {
        return self.coordinate(x).coordinate(y).coordinate(7.25);
    }

    /// Store the point on the stack at the address `address` pushes.
    pub(crate) fn store_point(self, address: impl FnOnce(Self) -> Self) -> Self
    {
        return address(self.small(3)).op(53, &[]);
    }

    /// A function in the middle of the code, which jumps over it. Gives the
    /// address it is called at.
    pub(crate) fn function(self, parameters: u8, body: impl FnOnce(Self) -> Self) -> (Self, u32)
    {
        const JUMP_BYTES: usize = 5;
        let jump = self.0.len();
        let entry = jump + JUMP_BYTES;
        let inside = self.op(34, &[0; 4]).op(47, &[parameters, parameters + 2, 0]);
        let mut script = body(inside).op(48, &[parameters, 0]);
        let end = (script.0.len() as u32).to_le_bytes();
        put(&mut script.0, jump + 1, &end);
        return (script, entry as u32);
    }

    pub(crate) fn call(self, function: u32) -> Self
    {
        return self.op(46, &function.to_le_bytes());
    }

    /// A choice by the number on the stack: the code of each case, in the order
    /// it is written, with the value it is for.
    pub(crate) fn switch(self, cases: impl IntoIterator<Item = (i32, Self)>) -> Self
    {
        let cases: Vec<(i32, Self)> = cases.into_iter().collect();
        let mut start = self.0.len() + 2 + cases.len() * 8;
        let mut operand = vec![cases.len() as u8];
        for (value, code) in &cases
        {
            operand.extend_from_slice(&value.to_le_bytes());
            operand.extend_from_slice(&(start as u32).to_le_bytes());
            start += code.0.len();
        }
        let mut script = self.op(66, &operand);
        for (_, code) in cases
        {
            script.0.extend_from_slice(&code.0);
        }
        return script;
    }

    pub(crate) fn compiled(self, encrypted: bool) -> Vec<u8>
    {
        let magic = if encrypted { script::ENCRYPTED_MAGIC } else { script::PLAIN_MAGIC };
        let mut code = self.0;
        let mut bytes = Vec::with_capacity(script::HEADER_BYTES + code.len());
        for value in [magic, code.len() as u32, 0, 0, 0, 0x7E20_4400]
        {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
        if encrypted
        {
            encrypt(&mut code);
        }
        bytes.extend_from_slice(&code);
        return bytes;
    }
}
