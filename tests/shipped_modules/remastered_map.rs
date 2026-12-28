//! The Saints Row: The Third Remastered map: a compressed archive with 64-bit
//! fields inside the interface archive, holding a DXT5 texture.

use crate::install::{Install, noise, put, shipped_codec};
use crate::map_images::TEXTURE;
use sa_mod_manager_plugin_host::{MapImage, PluginError};
use sa_mod_manager_volition_codecs::volition_texture::decode_dxt5;

const ALIGN: usize = 0x1000;
const ROW_BYTES: usize = 48;
/// Header field: the packed size of the data section.
const COMPRESSED_SIZE: usize = 0x180;
/// Row field of the first entry: its packed size.
const FIRST_ROW_COMPRESSED_LENGTH: usize = ALIGN + 32;

fn map(install: &Install) -> Result<Option<MapImage>, PluginError>
{
    return shipped_codec("saints-row-3-saves.vbm-pc").of(install).map_image(None, Some(TEXTURE));
}

fn put_u64(bytes: &mut [u8], offset: usize, value: usize)
{
    let value = u64::try_from(value).expect("value fits");
    put(bytes, offset, &value.to_le_bytes());
}

/// An LZ4 block of literals only.
fn lz4_literals(bytes: &[u8]) -> Vec<u8>
{
    let Some(more) = bytes.len().checked_sub(15)
    else
    {
        let token = u8::try_from(bytes.len() << 4).expect("short run");
        return [&[token], bytes].concat();
    };
    let mut block = vec![0xf0];
    block.resize((more / 255).saturating_add(1), 255);
    block.push(u8::try_from(more % 255).expect("remainder fits"));
    block.extend_from_slice(bytes);
    return block;
}

/// An entry as a compressed archive stores it.
fn pack_entry(bytes: &[u8]) -> Vec<u8>
{
    let block = lz4_literals(bytes);
    let mut stored = Vec::new();
    for word in [0x0FEE_DBEE, 0x00BA_DBEE, u32::try_from(block.len()).expect("size fits")]
    {
        stored.extend_from_slice(&word.to_le_bytes());
    }
    stored.extend_from_slice(&u32::try_from(bytes.len()).expect("size fits").to_le_bytes());
    stored.extend_from_slice(&block);
    return stored;
}

/// Archive bytes in the Remastered's VPP_PC version 6 framing.
pub(crate) fn pack_archive(entries: &[(&str, &[u8])], is_compressed: bool) -> Vec<u8>
{
    let mut names = Vec::new();
    let mut data = Vec::new();
    let mut unpacked = 0usize;
    let mut rows = vec![0u8; entries.len().saturating_mul(ROW_BYTES)];
    for ((name, body), row) in entries.iter().zip(rows.chunks_exact_mut(ROW_BYTES))
    {
        put_u64(row, 0, names.len());
        put_u64(row, 16, if is_compressed { unpacked } else { data.len() });
        put_u64(row, 24, body.len());
        put_u64(row, 32, usize::MAX);
        names.extend_from_slice(name.as_bytes());
        names.push(0);
        unpacked = unpacked.saturating_add(body.len());
        if is_compressed
        {
            let stored = pack_entry(body);
            put_u64(row, 32, stored.len());
            data.extend_from_slice(&stored);
        }
        else
        {
            data.extend_from_slice(body);
            data.resize(data.len().next_multiple_of(ALIGN), 0);
        }
    }
    let mut archive = vec![0u8; ALIGN];
    put(&mut archive, 0, &0x5189_0ACEu32.to_le_bytes());
    put(&mut archive, 4, &6u32.to_le_bytes());
    // Packed files follow each other without a gap.
    put(&mut archive, 0x14c, &(if is_compressed { 0x4803u32 } else { 0 }).to_le_bytes());
    put_u64(&mut archive, 0x158, entries.len());
    put_u64(&mut archive, 0x168, rows.len());
    put_u64(&mut archive, 0x170, names.len());
    put_u64(&mut archive, 0x178, if is_compressed { unpacked } else { data.len() });
    put_u64(
        &mut archive,
        COMPRESSED_SIZE,
        if is_compressed { data.len() } else { usize::MAX },
    );
    for section in [&rows, &names]
    {
        archive.extend_from_slice(section);
        archive.resize(archive.len().next_multiple_of(ALIGN), 0);
    }
    archive.extend_from_slice(&data);
    let size = archive.len();
    put_u64(&mut archive, 0x160, size);
    return archive;
}

/// A GEKV version 13 texture header.
fn vbm_header(side: u16, data_len: usize, pixel_format: u16) -> Vec<u8>
{
    let mut header = vec![0u8; 0x76];
    put(&mut header, 0, b"GEKV");
    put(&mut header, 4, &13u32.to_le_bytes());
    put(&mut header, 8, &0x76u32.to_le_bytes());
    put(&mut header, 0xc, &u32::try_from(data_len).expect("data length fits").to_le_bytes());
    put(&mut header, 0x10, &1u16.to_le_bytes());
    put(&mut header, 0x20, &side.to_le_bytes());
    put(&mut header, 0x22, &side.to_le_bytes());
    put(&mut header, 0x24, &pixel_format.to_le_bytes());
    return header;
}

/// The archive the interface archive holds for the map texture.
fn texture_archive(header: &[u8], pixels: &[u8]) -> Vec<u8>
{
    let header_name = format!("{TEXTURE}.cvbm_pc");
    let pixel_name = format!("{TEXTURE}.gvbm_pc");
    return pack_archive(&[(&header_name, header), (&pixel_name, pixels)], true);
}

fn write_interface(install: &Install, container: &str, nested: &[u8])
{
    let archive = pack_archive(&[("game.vint_proj", b"other"), (container, nested)], false);
    install.write("cache/interface.vpp_pc", &archive);
}

#[test]
fn a_full_size_remastered_map_decodes_through_the_shipped_module()
{
    let install = Install::new("remastered-2048");
    let pixels = noise(2048 * 2048);
    let nested = texture_archive(&vbm_header(2048, pixels.len(), 402), &pixels);
    write_interface(&install, "UI_Map_World_City.str2_pc", &nested);
    let image = map(&install)
        .expect("a 2048x2048 texture fits the sandbox")
        .expect("image present");
    assert_eq!((image.width, image.height), (2048, 2048));
    let expected = decode_dxt5(&pixels, 2048, 2048).expect("decode on the host");
    assert!(image.rgba == expected, "the module's pixels differ from the host decoder's");
}

#[test]
fn a_remastered_archive_that_cannot_give_the_map_is_refused_with_the_reason()
{
    let install = Install::new("remastered-refusals");
    let header = vbm_header(4, 16, 402);
    let good = texture_archive(&header, &noise(16));
    let refusal = |container: &str, nested: &[u8]| {
        write_interface(&install, container, nested);
        return map(&install).expect_err("refused").to_string();
    };
    let container = format!("{TEXTURE}.str2_pc");
    let error = map(&install).expect_err("no archive").to_string();
    assert!(error.contains("cache/interface.vpp_pc"), "{error}");
    let error = refusal("another.str2_pc", &good);
    assert!(error.contains("`ui_map_world_city.cvbm_pc` is not in"), "{error}");
    let error = refusal(&container, b"no archive");
    assert!(error.contains("ui_map_world_city.str2_pc"), "{error}");

    // A file that is not packed takes its own size, and the next is looked for behind it.
    let mut mixed = good.clone();
    put_u64(&mut mixed, FIRST_ROW_COMPRESSED_LENGTH, usize::MAX);
    let mut long = good.clone();
    put_u64(&mut long, FIRST_ROW_COMPRESSED_LENGTH, 1 << 40);
    let mut unmarked = good.clone();
    let data = unmarked.len() - pack_entry(&header).len() - pack_entry(&noise(16)).len();
    put(&mut unmarked, data, &[0]);
    let mut wrong_index = good.clone();
    put_u64(&mut wrong_index, 0x170, 1 << 40);
    for (nested, reason) in [
        (mixed, "not one LZ4 block"),
        (long, "past the end of the file"),
        (unmarked, "not one LZ4 block"),
        (wrong_index, "index lies past the end"),
        (texture_archive(&vbm_header(4, 16, 413), &noise(16)), "pixel format 413"),
        (texture_archive(&header, &noise(8)), "truncated DXT5"),
    ]
    {
        let error = refusal(&container, &nested);
        assert!(error.contains(reason), "{reason}: {error}");
    }
    write_interface(&install, &container, &good);
    let image = map(&install).expect("decode").expect("image present");
    assert_eq!((image.width, image.height), (4, 4));
}
