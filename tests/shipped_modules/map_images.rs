//! The Saints Row 2 map picture, at the size the game ships it. The fixtures use
//! the real file framing with made-up pixels.

use crate::install::{Install, noise, pack_vpp, put, shipped_codec};
use sa_mod_manager_plugin_host::{MapImage, PluginError};
use sa_mod_manager_volition_codecs::volition_texture::decode_dxt1;

pub(super) const TEXTURE: &str = "ui_map_world_city";

fn saints_row_2_map(install: &Install) -> Result<Option<MapImage>, PluginError>
{
    return sa_mod_manager_plugin_host::map_image(
        &shipped_codec("saints-row-2.peg-pc"),
        install.root(),
        None,
        Some(TEXTURE),
    );
}

/// A GEKV version 10 texture header.
fn peg_header(side: u16, data_len: usize, pixel_format: u16) -> Vec<u8>
{
    let mut header = vec![0u8; 0x5e];
    put(&mut header, 0, b"GEKV");
    put(&mut header, 4, &10u32.to_le_bytes());
    put(&mut header, 8, &0x5eu32.to_le_bytes());
    put(&mut header, 0xc, &u32::try_from(data_len).expect("data length fits").to_le_bytes());
    put(&mut header, 0x10, &1u16.to_le_bytes());
    put(&mut header, 0x1c, &side.to_le_bytes());
    put(&mut header, 0x1e, &side.to_le_bytes());
    put(&mut header, 0x20, &pixel_format.to_le_bytes());
    return header;
}

fn write_header(install: &Install, header: &[u8])
{
    let name = format!("{TEXTURE}.peg_pc");
    install.write("pegs.vpp_pc", &pack_vpp(&[(name.as_str(), header)]));
}

/// An install with one square DXT1 map texture split over two archives, as the
/// game ships it. Returns the packed pixels.
fn write_saints_row_2_map(install: &Install, side: u16) -> Vec<u8>
{
    let pixels = noise(usize::from(side).saturating_mul(usize::from(side)) / 2);
    write_header(install, &peg_header(side, pixels.len(), 400));
    let name = format!("{TEXTURE}.g_peg_pc");
    install.write("chunks4.vpp_pc", &pack_vpp(&[(name.as_str(), pixels.as_slice())]));
    return pixels;
}

#[test]
fn a_full_size_map_texture_decodes_through_the_shipped_module()
{
    let install = Install::new("2048");
    let pixels = write_saints_row_2_map(&install, 2048);
    let image = saints_row_2_map(&install)
        .expect("a 2048x2048 texture fits the sandbox")
        .expect("image present");
    assert_eq!((image.width, image.height), (2048, 2048));
    let expected = decode_dxt1(&pixels, 2048, 2048).expect("decode on the host");
    assert!(image.rgba == expected, "the module's pixels differ from the host decoder's");
}

/// Map mods ship textures up to 6144x6144, 144 MB of pixels.
#[test]
fn the_largest_known_map_size_fits_the_image_limits()
{
    const ROW_BLOCKS: usize = 6144 / 4 * 8;
    let install = Install::new("6144");
    let pixels = write_saints_row_2_map(&install, 6144);
    let image = saints_row_2_map(&install)
        .expect("a 6144x6144 texture fits the sandbox")
        .expect("image present");
    assert_eq!((image.width, image.height), (6144, 6144));
    assert_eq!(image.rgba.len(), 6144 * 6144 * 4);
    // The last four rows, decoded on their own, are the last row of blocks.
    let packed = pixels.last_chunk::<ROW_BLOCKS>().expect("a row of blocks");
    let last = decode_dxt1(packed, 6144, 4).expect("last rows");
    assert!(image.rgba.ends_with(&last), "the last rows differ");
}

#[test]
fn a_missing_or_unsupported_map_texture_is_refused_with_its_reason()
{
    let install = Install::new("refusals");
    let refusal = || saints_row_2_map(&install).expect_err("refused").to_string();
    assert!(refusal().contains("`ui_map_world_city.peg_pc` is not in Mods"), "{}", refusal());
    write_saints_row_2_map(&install, 8);
    write_header(&install, &peg_header(8, 32, 401));
    assert!(refusal().contains("pixel format 401"), "{}", refusal());
    write_header(&install, &peg_header(8192, 32, 400));
    assert!(refusal().contains("truncated DXT1"), "{}", refusal());
    write_header(&install, &peg_header(u16::MAX, 32, 400));
    assert!(refusal().contains("dimensions overflow"), "{}", refusal());
}

#[test]
fn a_map_texture_is_read_from_loose_files_and_from_archives()
{
    let mut header = vec![0u8; 0x5e];
    put(&mut header, 0, b"GEKV");
    put(&mut header, 4, &10u32.to_le_bytes());
    put(&mut header, 8, &0x5eu32.to_le_bytes());
    put(&mut header, 0x1c, &2u16.to_le_bytes());
    put(&mut header, 0x1e, &2u16.to_le_bytes());
    put(&mut header, 0x20, &400u16.to_le_bytes());
    let mut pixels = vec![0u8; 8];
    put(&mut pixels, 0, &0xf800u16.to_le_bytes());
    let loose = Install::new("map-loose");
    loose.write("Mods/ui_map_world_city.peg_pc", &header);
    loose.write("Mods/ui_map_world_city.g_peg_pc", &pixels);
    let archived = Install::new("map-archived");
    archived.write("pegs.vpp_pc", &pack_vpp(&[("ui_map_world_city.peg_pc", &header)]));
    archived.write("chunks4.vpp_pc", &pack_vpp(&[("ui_map_world_city.g_peg_pc", &pixels)]));
    let codec = shipped_codec("saints-row-2.peg-pc");

    for install in [&loose, &archived]
    {
        let image = saints_row_2_map(install).expect("the module runs").expect("a picture");
        assert_eq!((image.width, image.height), (2, 2));
        assert_eq!(image.rgba, [0xff, 0, 0, 0xff].repeat(4));
        let identity = sa_mod_manager_plugin_host::source_identity(&codec, install.root(), None, Some(TEXTURE));
        assert!(identity.expect("the module runs").is_some());
    }

    let missing = sa_mod_manager_plugin_host::map_image(&codec, loose.root(), None, None)
        .expect_err("a picture without a name is refused");
    assert!(missing.to_string().contains("no `name`"), "{missing}");
}
