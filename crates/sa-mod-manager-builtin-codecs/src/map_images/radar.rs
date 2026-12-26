//! The GTA SA radar map: texture dictionary tiles in a VER2 archive.

use super::{Install, put, shipped_codec};
use sa_mod_manager_plugin_host::{ExternalCodec, MapImage, PluginError};

fn section(kind: u32, body: &[u8]) -> Vec<u8>
{
    let mut bytes = kind.to_le_bytes().to_vec();
    bytes.extend_from_slice(&u32::try_from(body.len()).expect("section fits").to_le_bytes());
    bytes.extend_from_slice(&0x1803_ffffu32.to_le_bytes());
    bytes.extend_from_slice(body);
    return bytes;
}

/// A texture dictionary with one Direct3D 9 texture, as the game's radar tiles
/// are.
fn radar_txd(name: &str, side: u16, compression: &[u8; 4], pixels: &[u8]) -> Vec<u8>
{
    let mut texture = Vec::new();
    texture.extend_from_slice(&9u32.to_le_bytes());
    texture.extend_from_slice(&0x1101u32.to_le_bytes());
    let mut names = [0u8; 64];
    put(&mut names, 0, name.as_bytes());
    texture.extend_from_slice(&names);
    texture.extend_from_slice(&0x200u32.to_le_bytes());
    texture.extend_from_slice(compression);
    texture.extend_from_slice(&side.to_le_bytes());
    texture.extend_from_slice(&side.to_le_bytes());
    texture.extend_from_slice(&[16, 1, 4, 8]);
    texture.extend_from_slice(&u32::try_from(pixels.len()).expect("pixels fit").to_le_bytes());
    texture.extend_from_slice(pixels);
    let native = [section(0x01, &texture), section(0x03, &[])].concat();
    let dictionary = [
        section(0x01, &[1, 0, 2, 0]),
        section(0x15, &native),
        section(0x03, &[]),
    ]
    .concat();
    return section(0x16, &dictionary);
}

/// A VER2 archive with a sector-aligned body for every entry.
fn pack_img(entries: &[(&str, Vec<u8>)]) -> Vec<u8>
{
    let row_start = |index: usize| return index.saturating_mul(32).saturating_add(8);
    let mut out = b"VER2".to_vec();
    out.extend_from_slice(&u32::try_from(entries.len()).expect("count fits").to_le_bytes());
    out.resize(row_start(entries.len()).next_multiple_of(2048), 0);
    for (index, (name, body)) in entries.iter().enumerate()
    {
        let row = row_start(index);
        let sector = u32::try_from(out.len() / 2048).expect("sector fits");
        let sectors = u16::try_from(body.len().div_ceil(2048)).expect("size fits");
        put(&mut out, row, &sector.to_le_bytes());
        put(&mut out, row.saturating_add(4), &sectors.to_le_bytes());
        put(&mut out, row.saturating_add(8), name.as_bytes());
        out.extend_from_slice(body);
        out.resize(out.len().next_multiple_of(2048), 0);
    }
    return out;
}

fn radar_codec() -> ExternalCodec
{
    return shipped_codec("gta-sa.radar-tiles", "gta-sa.radar.wasm");
}

fn radar_map(install: &Install, grid: Option<[usize; 2]>) -> Result<Option<MapImage>, PluginError>
{
    return sa_mod_manager_plugin_host::map_image(&radar_codec(), &install.root, grid, None);
}

fn radar_identity(install: &Install, grid: [usize; 2]) -> Option<String>
{
    return sa_mod_manager_plugin_host::source_identity(
        &radar_codec(),
        &install.root,
        Some(grid),
        None,
    )
    .expect("identity runs");
}

/// One 4x4 DXT1 block of a single RGB565 colour.
fn solid_block(color: u16) -> Vec<u8>
{
    let mut block = color.to_le_bytes().to_vec();
    block.extend_from_slice(&[0; 6]);
    return block;
}

fn solid_tile(name: &str, color: u16) -> Vec<u8>
{
    return radar_txd(name, 4, b"DXT1", &solid_block(color));
}

#[test]
fn radar_tiles_are_joined_in_number_order_from_the_top_left()
{
    let install = Install::new("radar");
    install.write(
        "models/gta3.img",
        &pack_img(&[
            ("a51_radarroom.dff", vec![0u8; 16]),
            ("radar02.txd", solid_tile("radar02", 0x001f)),
            ("RADAR00.TXD", solid_tile("radar00", 0xf800)),
            ("radar03.txd", solid_tile("radar03", 0xffff)),
            ("radar01.txd", solid_tile("radar01", 0x07e0)),
            ("laradarmast.txd", vec![0u8; 16]),
        ]),
    );
    let image = radar_map(&install, Some([2, 2])).expect("decode").expect("image present");
    assert_eq!((image.width, image.height), (8, 8));
    let (pixels, _) = image.rgba.as_chunks::<4>();
    let pixel = |x: usize, y: usize| *pixels.get(y * 8 + x).expect("a pixel of the map");
    assert_eq!(pixel(0, 0), [255, 0, 0, 255]);
    assert_eq!(pixel(7, 3), [0, 255, 0, 255]);
    assert_eq!(pixel(3, 4), [0, 0, 255, 255]);
    assert_eq!(pixel(4, 7), [255, 255, 255, 255]);
}

#[test]
fn the_radar_identity_follows_the_tiles_and_not_the_rest_of_the_archive()
{
    let install = Install::new("radar-identity");
    let identity = |other: u8, color: u16| {
        let archive = pack_img(&[
            ("a51_radarroom.dff", vec![other; 16]),
            ("radar00.txd", solid_tile("radar00", color)),
        ]);
        install.write("models/gta3.img", &archive);
        return radar_identity(&install, [1, 1]).expect("identity present");
    };
    let first = identity(0, 0xf800);
    assert!(first.starts_with("sha256:") && first.ends_with(":1x1"), "{first}");
    assert_eq!(identity(1, 0xf800), first, "another file changed");
    assert_ne!(identity(0, 0x001f), first, "a tile changed");
}

#[test]
fn radar_tiles_that_cannot_make_a_map_are_refused_with_the_reason()
{
    let install = Install::new("radar-refusals");
    let refusal = |grid| radar_map(&install, grid).expect_err("refused").to_string();
    let error = refusal(Some([1, 1]));
    assert!(error.contains("no `models/gta3.img`"), "{error}");
    install.write("models/gta3.img", &pack_img(&[("a51_radarroom.dff", vec![0u8; 16])]));
    let error = refusal(Some([1, 1]));
    assert!(error.contains("holds no radar tiles"), "{error}");
    let good = solid_tile("radar00", 0xf800);
    install.write("models/gta3.img", &pack_img(&[("radar00.txd", good.clone())]));
    assert!(refusal(None).contains("grid"), "{}", refusal(None));
    assert!(refusal(Some([0, 4])).contains("empty"), "{}", refusal(Some([0, 4])));
    let error = refusal(Some([2, 1]));
    assert!(error.contains("no radar tile `radar01.txd`"), "{error}");
    for (second, reason) in [
        (radar_txd("radar01", 8, b"DXT1", &solid_block(0).repeat(4)), "is 8x8"),
        (radar_txd("radar01", 4, b"DXT3", &solid_block(0).repeat(2)), "not a Direct3D 9 DXT1"),
        (radar_txd("radar01", 8, b"DXT1", &solid_block(0)), "truncated"),
        (vec![0x16, 0, 0, 0], "not a Direct3D 9 DXT1"),
    ]
    {
        let archive = pack_img(&[("radar00.txd", good.clone()), ("radar01.txd", second)]);
        install.write("models/gta3.img", &archive);
        let error = refusal(Some([2, 1]));
        assert!(error.contains(reason) && error.contains("radar01.txd"), "{reason}: {error}");
    }
}
