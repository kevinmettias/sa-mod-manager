//! Map pictures decoded by the shipped WebAssembly modules, at the size the
//! games ship them. The fixtures use the real file framing with made-up pixels.

use super::tests::pack_vpp;
use sa_mod_manager_plugin_host::{EXTERNAL_CODEC_CONTRACT, ExternalCodec, MapImage, PluginError};
use sa_mod_manager_volition_codecs::volition_texture::decode_dxt1;
use std::path::{Path, PathBuf};

mod radar;
mod remastered;

const TEXTURE: &str = "ui_map_world_city";

pub(super) struct Install
{
    root: PathBuf,
}

impl Install
{
    pub(super) fn new(name: &str) -> Self
    {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |duration| duration.as_nanos());
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-builtin-map-{name}-{}-{nanos}",
            std::process::id()
        ));
        std::fs::create_dir_all(root.join("models")).expect("create fixture folder");
        return Self { root };
    }

    pub(super) fn root(&self) -> &Path
    {
        return &self.root;
    }

    pub(super) fn write(&self, name: &str, bytes: &[u8])
    {
        std::fs::write(self.root.join(name), bytes).expect("write fixture file");
    }
}

impl Drop for Install
{
    fn drop(&mut self)
    {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

/// A shipped module, run the way the host runs a package's module.
/// The codec as the package that owns it ships it: `<package>.<codec>`.
pub(super) fn shipped_codec(codec_id: &str) -> ExternalCodec
{
    let (package, _) = codec_id.split_once('.').expect("a codec id starts with its package");
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages").join(package);
    let module_path = ["codecs.wasm", "domain.wasm"]
        .into_iter()
        .map(|module| return folder.join(module))
        .find(|module| return module.is_file())
        .expect("the package ships a module");
    return ExternalCodec {
        codec_id: codec_id.to_string(),
        module_path,
        contract: EXTERNAL_CODEC_CONTRACT.to_string(),
    };
}

fn saints_row_2_map(install: &Install) -> Result<Option<MapImage>, PluginError>
{
    return sa_mod_manager_plugin_host::map_image(
        &shipped_codec("saints-row-2.peg-pc"),
        &install.root,
        None,
        Some(TEXTURE),
    );
}

/// Bytes that look random but are the same on every run.
fn noise(len: usize) -> Vec<u8>
{
    let mut state = 0x9e37_79b9u32;
    let mut bytes = Vec::with_capacity(len.next_multiple_of(4));
    while bytes.len() < len
    {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        bytes.extend_from_slice(&state.to_le_bytes());
    }
    bytes.truncate(len);
    return bytes;
}

/// Write `value` into fixture bytes at `offset`.
fn put(bytes: &mut [u8], offset: usize, value: &[u8])
{
    bytes
        .get_mut(offset..)
        .and_then(|rest| return rest.get_mut(..value.len()))
        .expect("the value lies inside the fixture")
        .copy_from_slice(value);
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
