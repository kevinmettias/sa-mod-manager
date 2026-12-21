//! Official codec implementations exposed through the same JSON operation
//! contract package-declared sandboxed codec modules use.

pub use sa_mod_manager_gta_v_codec::{HEADER_SIZE, PSIN_MAGIC, TITLE_END, title_checksum};
pub use sa_mod_manager_volition_codecs::saints_row_2::vpp::effective_file_source;
use sa_mod_manager_plugin_host::{NativePlugin, PluginError};
use serde_json::Value;
use std::path::Path;

/// An operation a built-in codec implementation supports.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BuiltinCapability
{
    ItemNames,
    SourceIdentity,
    MapImage,
    DecryptSave,
    MarkerPositions,
}

/// Metadata and plugin factory for one package-selectable built-in codec
/// implementation.
pub struct BuiltinImplementation
{
    pub name: &'static str,
    pub family: bool,
    pub capabilities: &'static [BuiltinCapability],
    pub factory: fn() -> Box<dyn NativePlugin>,
}

impl BuiltinImplementation
{
    pub fn plugin(&self) -> Box<dyn NativePlugin>
    {
        return (self.factory)();
    }
}

/// The official GTA SA radar-tiles codec compiled to a sandboxed WebAssembly
/// module. Source: `crates/sa-mod-manager-wasm-codec-guest`.
const GTA_SA_RADAR_WASM: &[u8] = include_bytes!("../modules/gta-sa.radar.wasm");

const GTA_SA_RADAR_TILES: BuiltinImplementation = BuiltinImplementation {
    name: "gta-sa.radar-tiles",
    family: false,
    capabilities: &[BuiltinCapability::SourceIdentity, BuiltinCapability::MapImage],
    factory: || Box::new(WasmCodecPlugin { bytes: GTA_SA_RADAR_WASM }),
};

/// The official GTA SA positions codec compiled to a sandboxed WebAssembly
/// module. Source: `crates/sa-mod-manager-wasm-codec-guest`.
const GTA_SA_POSITIONS_WASM: &[u8] = include_bytes!("../modules/gta-sa.positions.wasm");

const GTA_SA_POSITIONS: BuiltinImplementation = BuiltinImplementation {
    name: "gta-sa.positions",
    family: true,
    capabilities: &[BuiltinCapability::SourceIdentity, BuiltinCapability::MarkerPositions],
    factory: || Box::new(WasmCodecPlugin { bytes: GTA_SA_POSITIONS_WASM }),
};

/// Runs an embedded WebAssembly codec module under the same sandbox limit and
/// filesystem restrictions as package-declared codec modules.
struct WasmCodecPlugin
{
    bytes: &'static [u8],
}

impl NativePlugin for WasmCodecPlugin
{
    fn invoke(&self, request: &Value, install_root: &Path) -> Result<Value, PluginError>
    {
        let input = serde_json::to_string(request)
            .map_err(|error| PluginError::Usage(format!("encode wasm codec request: {error}")))?;
        let output = sa_mod_manager_plugin_host::invoke_embedded_module(
            self.bytes,
            sa_mod_manager_plugin_host::EXTERNAL_CODEC_CONTRACT,
            install_root,
            &input,
        )?;
        return serde_json::from_str(&output).map_err(|error| {
            PluginError::Usage(format!("wasm codec returned invalid JSON: {error}"))
        });
    }
}

/// The official GTA V save codec compiled to a sandboxed WebAssembly module.
/// Source: `crates/sa-mod-manager-wasm-codec-guest`.
const GTA_V_SAVE_WASM: &[u8] = include_bytes!("../modules/gta-v.save.wasm");

const GTA_V_SAVE: BuiltinImplementation = BuiltinImplementation {
    name: "gta-v.save",
    family: false,
    capabilities: &[BuiltinCapability::DecryptSave],
    factory: || Box::new(WasmCodecPlugin { bytes: GTA_V_SAVE_WASM }),
};

/// The official Saints Row 2 CTS/CDS codecs compiled to a sandboxed
/// WebAssembly module. Source: `crates/sa-mod-manager-wasm-codec-guest`.
const SAINTS_ROW_2_CTS_WASM: &[u8] =
    include_bytes!("../modules/saints-row-2.cts.wasm");

const SAINTS_ROW_2_CTS: BuiltinImplementation = BuiltinImplementation {
    name: "saints-row-2.cts-navpoints",
    family: false,
    capabilities: &[BuiltinCapability::ItemNames, BuiltinCapability::SourceIdentity],
    factory: || Box::new(WasmCodecPlugin { bytes: SAINTS_ROW_2_CTS_WASM }),
};

const SAINTS_ROW_2_CDS: BuiltinImplementation = BuiltinImplementation {
    name: "saints-row-2.cds-positions",
    family: false,
    capabilities: &[BuiltinCapability::SourceIdentity, BuiltinCapability::MarkerPositions],
    factory: || Box::new(WasmCodecPlugin { bytes: SAINTS_ROW_2_CTS_WASM }),
};

/// The official Saints Row 2 PEG texture codec compiled to a sandboxed
/// WebAssembly module. Source: `crates/sa-mod-manager-wasm-codec-guest`.
const SAINTS_ROW_2_PEG_WASM: &[u8] =
    include_bytes!("../modules/saints-row-2.peg.wasm");

const SAINTS_ROW_2_PEG: BuiltinImplementation = BuiltinImplementation {
    name: "saints-row-2.peg-pc",
    family: false,
    capabilities: &[BuiltinCapability::SourceIdentity, BuiltinCapability::MapImage],
    factory: || Box::new(WasmCodecPlugin { bytes: SAINTS_ROW_2_PEG_WASM }),
};

/// The official Saints Row 3 VBM texture codec compiled to a sandboxed
/// WebAssembly module. Source: `crates/sa-mod-manager-wasm-codec-guest`.
const SAINTS_ROW_3_VBM_WASM: &[u8] =
    include_bytes!("../modules/saints-row-3.vbm.wasm");

const SAINTS_ROW_3_VBM: BuiltinImplementation = BuiltinImplementation {
    name: "saints-row-3.vbm-pc",
    family: false,
    capabilities: &[BuiltinCapability::SourceIdentity, BuiltinCapability::MapImage],
    factory: || Box::new(WasmCodecPlugin { bytes: SAINTS_ROW_3_VBM_WASM }),
};

const IMPLEMENTATIONS: &[&BuiltinImplementation] = &[
    &GTA_SA_RADAR_TILES,
    &GTA_SA_POSITIONS,
    &GTA_V_SAVE,
    &SAINTS_ROW_2_CTS,
    &SAINTS_ROW_2_CDS,
    &SAINTS_ROW_2_PEG,
    &SAINTS_ROW_3_VBM,
];

/// Every built-in implementation this crate provides. Package data decides
/// which of them register and under which codec ids; this list is the parity
/// oracle for that declaration.
pub fn implementations() -> &'static [&'static BuiltinImplementation]
{
    return IMPLEMENTATIONS;
}

/// Looks up a package-declared built-in codec implementation by its
/// `codecs.toml` implementation name.
pub fn lookup(name: &str) -> Option<&'static BuiltinImplementation>
{
    return IMPLEMENTATIONS
        .iter()
        .copied()
        .find(|implementation| implementation.name == name);
}

#[cfg(test)]
mod tests
{
    use super::*;
    use sa_mod_manager_plugin_host::encode_hex;
    use serde_json::json;

    fn pack_vpp(entries: &[(&str, &[u8])]) -> Vec<u8>
    {
        let align_up = |value: usize, alignment: usize| -> usize
        {
            let mask = alignment.saturating_sub(1);
            return value
                .saturating_add(mask)
                .checked_div(alignment)
                .unwrap_or(0)
                .saturating_mul(alignment);
        };
        let mut names = Vec::new();
        let mut extensions = Vec::new();
        let mut records = Vec::new();
        for (full_name, data) in entries
        {
            let (name, extension) = match full_name.rsplit_once('.')
            {
                Some((name, extension)) => (name, extension),
                None => (*full_name, ""),
            };
            let name_offset = u32::try_from(names.len()).unwrap_or(0);
            names.extend_from_slice(name.as_bytes());
            names.push(0);
            let extension_offset = u32::try_from(extensions.len()).unwrap_or(0);
            extensions.extend_from_slice(extension.as_bytes());
            extensions.push(0);
            records.push((name_offset, extension_offset, *data));
        }
        let offsets_len = records.len().saturating_mul(28);
        let names_offset = align_up(0x800usize.saturating_add(offsets_len), 0x800);
        let extensions_offset = align_up(names_offset.saturating_add(names.len()), 0x800);
        let data_offset = align_up(extensions_offset.saturating_add(extensions.len()), 0x800);
        let mut bodies = Vec::new();
        let mut body_offsets = Vec::new();
        for (_, _, data) in &records
        {
            let aligned = align_up(bodies.len(), 16);
            bodies.resize(aligned, 0);
            body_offsets.push(u32::try_from(bodies.len()).unwrap_or(0));
            bodies.extend_from_slice(data);
        }
        let file_len = data_offset.saturating_add(bodies.len());
        let mut out = vec![0u8; file_len];
        out[..4].copy_from_slice(&0x5189_0ACEu32.to_le_bytes());
        out[4..8].copy_from_slice(&4u32.to_le_bytes());
        out[0x154..0x158]
            .copy_from_slice(&u32::try_from(records.len()).unwrap_or(0).to_le_bytes());
        out[0x15c..0x160]
            .copy_from_slice(&u32::try_from(offsets_len).unwrap_or(0).to_le_bytes());
        out[0x160..0x164]
            .copy_from_slice(&u32::try_from(names.len()).unwrap_or(0).to_le_bytes());
        out[0x164..0x168]
            .copy_from_slice(&u32::try_from(extensions.len()).unwrap_or(0).to_le_bytes());
        out[0x16c..0x170].copy_from_slice(&u32::MAX.to_le_bytes());
        for (index, (name_offset, extension_offset, data)) in records.iter().enumerate()
        {
            let row = 0x800usize.saturating_add(index.saturating_mul(28));
            let body_offset = body_offsets.get(index).copied().unwrap_or(0);
            out[row..row.saturating_add(4)].copy_from_slice(&name_offset.to_le_bytes());
            out[row.saturating_add(4)..row.saturating_add(8)]
                .copy_from_slice(&extension_offset.to_le_bytes());
            out[row.saturating_add(12)..row.saturating_add(16)]
                .copy_from_slice(&body_offset.to_le_bytes());
            out[row.saturating_add(16)..row.saturating_add(20)].copy_from_slice(
                &u32::try_from(data.len()).unwrap_or(0).to_le_bytes(),
            );
            out[row.saturating_add(20)..row.saturating_add(24)]
                .copy_from_slice(&u32::MAX.to_le_bytes());
        }
        out[names_offset..names_offset.saturating_add(names.len())].copy_from_slice(&names);
        out[extensions_offset..extensions_offset.saturating_add(extensions.len())]
            .copy_from_slice(&extensions);
        out[data_offset..data_offset.saturating_add(bodies.len())].copy_from_slice(&bodies);
        return out;
    }

    #[test]
    fn the_positions_codec_wasm_module_answers_source_identity()
    {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |duration| duration.as_nanos());
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-builtin-codec-wasm-{}-{nanos}",
            std::process::id()
        ));
        let script = root.join("data").join("script");
        std::fs::create_dir_all(&script).expect("create fixture folder");
        std::fs::write(script.join("main.scm"), b"script bytes").expect("write fixture");
        let plugin = WasmCodecPlugin {
            bytes: GTA_SA_POSITIONS_WASM,
        };
        let marker = plugin
            .invoke(
                &json!({
                    "contract": "1.0",
                    "codec_id": "gta-sa.seventh-positions",
                    "operation": "marker_positions",
                }),
                &root,
            )
            .expect("embedded wasm module executes marker positions");
        assert_eq!(marker.get("positions"), Some(&json!([])));
        let response = plugin
            .invoke(
                &json!({
                    "contract": "1.0",
                    "codec_id": "gta-sa.seventh-positions",
                    "operation": "source_identity",
                }),
                &root,
            )
            .expect("embedded wasm module executes");
        assert_eq!(
            response.get("identity").and_then(Value::as_str),
            Some("sha256:ed968e74a20874f489df9b580821d50535f2bedae48293eb091d396a54fc70b0")
        );
        std::fs::remove_dir_all(&root).expect("remove fixture folder");
    }

    #[test]
    fn the_saints_row_2_codecs_run_as_sandboxed_wasm_modules()
    {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |duration| duration.as_nanos());
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-builtin-sr2-wasm-{}-{nanos}",
            std::process::id()
        ));
        let mods = root.join("Mods");
        std::fs::create_dir_all(&mods).expect("create fixture folder");
        let content = "$Navpoint: cds_sr2_city_a\n$Pos: <1.5 2.5 3.5>\n\
$Navpoint: cds_sr2_city_a\n$Pos: <9 9 9>\n\
$Navpoint: \"other\"\n$Pos: <4 5 6>\n";
        std::fs::write(mods.join("cds_sr2_city.cts"), content).expect("write fixture");
        let plugin = WasmCodecPlugin {
            bytes: SAINTS_ROW_2_CTS_WASM,
        };
        let items = plugin
            .invoke(
                &json!({
                    "contract": "1.0",
                    "codec_id": "saints-row-2.cts-navpoints",
                    "operation": "item_names",
                    "file": "cds_sr2_city.cts",
                    "prefix": "cds_sr2_city_",
                }),
                &root,
            )
            .expect("embedded wasm CTS module runs");
        assert_eq!(
            items.get("items"),
            Some(&json!([["cds_sr2_city_a", "cds_sr2_city_a"]]))
        );
        let positions = plugin
            .invoke(
                &json!({
                    "contract": "1.0",
                    "codec_id": "saints-row-2.cds-positions",
                    "operation": "marker_positions",
                }),
                &root,
            )
            .expect("embedded wasm CDS module runs");
        assert_eq!(positions.get("positions"), Some(&json!([[1.5, 3.5]])));
        let identity = plugin
            .invoke(
                &json!({
                    "contract": "1.0",
                    "codec_id": "saints-row-2.cds-positions",
                    "operation": "source_identity",
                }),
                &root,
            )
            .expect("embedded wasm source identity runs");
        assert_eq!(
            identity.get("identity").and_then(Value::as_str),
            Some("sha256:6695be4b4e838b4f515a8c8fe8c5ee5f83694e30b46d3a34b1c1c2858e7befde")
        );
        std::fs::remove_dir_all(&root).expect("remove fixture folder");
    }

    #[test]
    fn the_saints_row_2_peg_codec_runs_as_a_sandboxed_wasm_module()
    {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |duration| duration.as_nanos());
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-builtin-sr2-peg-{}-{nanos}",
            std::process::id()
        ));
        let mods = root.join("Mods");
        std::fs::create_dir_all(&mods).expect("create fixture folder");
        let mut header = vec![0u8; 0x5e];
        header[..4].copy_from_slice(b"GEKV");
        header[4..8].copy_from_slice(&10u32.to_le_bytes());
        header[8..12].copy_from_slice(&0x5eu32.to_le_bytes());
        header[0x1c..0x1e].copy_from_slice(&2u16.to_le_bytes());
        header[0x1e..0x20].copy_from_slice(&2u16.to_le_bytes());
        header[0x20..0x22].copy_from_slice(&400u16.to_le_bytes());
        let mut pixels = vec![0u8; 8];
        pixels[..2].copy_from_slice(&0xf800u16.to_le_bytes());
        std::fs::write(mods.join("ui_map_world_city.peg_pc"), &header)
            .expect("write header");
        std::fs::write(mods.join("ui_map_world_city.g_peg_pc"), &pixels)
            .expect("write pixels");
        let plugin = WasmCodecPlugin {
            bytes: SAINTS_ROW_2_PEG_WASM,
        };
        let image = plugin
            .invoke(
                &json!({
                    "contract": "1.0",
                    "codec_id": "saints-row-2.peg-pc",
                    "operation": "map_image",
                    "name": "ui_map_world_city",
                }),
                &root,
            )
            .expect("embedded wasm PEG module runs");
        assert_eq!(
            image.get("image").and_then(|image| image.get("width")),
            Some(&json!(2))
        );
        assert_eq!(
            image.get("image").and_then(|image| image.get("rgba_hex")),
            Some(&json!("ff0000ffff0000ffff0000ffff0000ff"))
        );
        let identity = plugin
            .invoke(
                &json!({
                    "contract": "1.0",
                    "codec_id": "saints-row-2.peg-pc",
                    "operation": "source_identity",
                    "name": "ui_map_world_city",
                }),
                &root,
            )
            .expect("embedded wasm PEG identity runs");
        assert!(identity.get("identity").and_then(Value::as_str).is_some());
        let missing = plugin
            .invoke(
                &json!({
                    "contract": "1.0",
                    "codec_id": "saints-row-2.peg-pc",
                    "operation": "map_image",
                }),
                &root,
            )
            .expect_err("missing name is refused");
        assert!(missing.to_string().contains("sandbox"), "{missing}");
        std::fs::remove_dir_all(&root).expect("remove fixture folder");

        let vpp_root = std::env::temp_dir().join(format!(
            "sa-mod-manager-builtin-sr2-peg-vpp-{}-{nanos}",
            std::process::id()
        ));
        std::fs::create_dir_all(&vpp_root).expect("create vpp fixture folder");
        std::fs::write(
            vpp_root.join("pegs.vpp_pc"),
            pack_vpp(&[("ui_map_world_city.peg_pc", &header)]),
        )
        .expect("write header archive");
        std::fs::write(
            vpp_root.join("chunks4.vpp_pc"),
            pack_vpp(&[("ui_map_world_city.g_peg_pc", &pixels)]),
        )
        .expect("write pixel archive");
        let image = plugin
            .invoke(
                &json!({
                    "contract": "1.0",
                    "codec_id": "saints-row-2.peg-pc",
                    "operation": "map_image",
                    "name": "ui_map_world_city",
                }),
                &vpp_root,
            )
            .expect("embedded wasm PEG module reads archives");
        assert_eq!(
            image.get("image").and_then(|image| image.get("rgba_hex")),
            Some(&json!("ff0000ffff0000ffff0000ffff0000ff"))
        );
        let identity = plugin
            .invoke(
                &json!({
                    "contract": "1.0",
                    "codec_id": "saints-row-2.peg-pc",
                    "operation": "source_identity",
                    "name": "ui_map_world_city",
                }),
                &vpp_root,
            )
            .expect("embedded wasm PEG identity reads archives");
        assert!(identity.get("identity").and_then(Value::as_str).is_some());
        std::fs::remove_dir_all(&vpp_root).expect("remove vpp fixture folder");
    }

    #[test]
    fn the_gta_v_save_codec_runs_as_a_sandboxed_wasm_module()
    {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |duration| duration.as_nanos());
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-builtin-gta-v-save-{}-{nanos}",
            std::process::id()
        ));
        std::fs::create_dir_all(&root).expect("create fixture folder");
        let mut plain = vec![0u8; HEADER_SIZE + 16];
        plain[..4].copy_from_slice(&1u32.to_be_bytes());
        let checksum = title_checksum(&plain[..HEADER_SIZE]).expect("checksum");
        plain[TITLE_END..TITLE_END + 4].copy_from_slice(&checksum.to_be_bytes());
        plain[HEADER_SIZE..HEADER_SIZE + 4].copy_from_slice(PSIN_MAGIC);
        let plain_hex = encode_hex(&plain);
        let plugin = WasmCodecPlugin {
            bytes: GTA_V_SAVE_WASM,
        };
        let response = plugin
            .invoke(
                &json!({
                    "contract": "1.0",
                    "codec_id": "gta-v.save",
                    "operation": "decrypt_save",
                    "bytes_hex": plain_hex,
                }),
                &root,
            )
            .expect("embedded wasm save codec passes plaintext saves");
        assert_eq!(
            response.get("bytes_hex").and_then(Value::as_str),
            Some(plain_hex.as_str())
        );
        let mut encrypted = plain;
        encrypted[HEADER_SIZE..HEADER_SIZE + 4].copy_from_slice(&[0u8; 4]);
        let error = plugin
            .invoke(
                &json!({
                    "contract": "1.0",
                    "codec_id": "gta-v.save",
                    "operation": "decrypt_save",
                    "bytes_hex": encode_hex(&encrypted),
                }),
                &root,
            )
            .expect_err("missing executable is refused");
        assert!(error.to_string().contains("codec sandbox"), "{error}");
        std::fs::remove_dir_all(&root).expect("remove fixture folder");
    }

    #[test]
    fn the_gta_sa_radar_codec_runs_as_a_sandboxed_wasm_module()
    {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |duration| duration.as_nanos());
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-builtin-gta-sa-radar-{}-{nanos}",
            std::process::id()
        ));
        let models = root.join("models");
        std::fs::create_dir_all(&models).expect("create fixture folder");
        let png: [u8; 70] = [
            137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1, 0, 0, 0,
            1, 8, 6, 0, 0, 0, 31, 21, 196, 137, 0, 0, 0, 13, 73, 68, 65, 84, 120, 156, 99,
            248, 207, 192, 240, 31, 0, 5, 0, 1, 255, 137, 153, 61, 29, 0, 0, 0, 0, 73, 69, 78,
            68, 174, 66, 96, 130,
        ];
        let mut archive = vec![0u8; 6144];
        archive[..4].copy_from_slice(b"VER2");
        archive[4..8].copy_from_slice(&2u32.to_le_bytes());
        archive[8..19].copy_from_slice(b"radar01.png");
        archive[32..36].copy_from_slice(&1u32.to_le_bytes());
        archive[36..38].copy_from_slice(&1u16.to_le_bytes());
        archive[40..51].copy_from_slice(b"radar02.png");
        archive[64..68].copy_from_slice(&2u32.to_le_bytes());
        archive[68..70].copy_from_slice(&1u16.to_le_bytes());
        archive[2048..2048 + png.len()].copy_from_slice(&png);
        archive[4096..4096 + png.len()].copy_from_slice(&png);
        std::fs::write(models.join("gta3.img"), &archive).expect("write archive");
        let plugin = WasmCodecPlugin {
            bytes: GTA_SA_RADAR_WASM,
        };
        let image = plugin
            .invoke(
                &json!({
                    "contract": "1.0",
                    "codec_id": "gta-sa.radar-tiles",
                    "operation": "map_image",
                }),
                &root,
            )
            .expect("embedded wasm radar module decodes a tile");
        assert_eq!(
            image.get("image"),
            Some(&json!({
                "width": 1,
                "height": 1,
                "rgba_hex": "ff0000ff",
            }))
        );
        let stitched = plugin
            .invoke(
                &json!({
                    "contract": "1.0",
                    "codec_id": "gta-sa.radar-tiles",
                    "operation": "map_image",
                    "grid": [2, 1],
                }),
                &root,
            )
            .expect("embedded wasm radar module stitches a grid");
        assert_eq!(
            stitched.get("image"),
            Some(&json!({
                "width": 2,
                "height": 1,
                "rgba_hex": "ff0000ffff0000ff",
            }))
        );
        let identity = plugin
            .invoke(
                &json!({
                    "contract": "1.0",
                    "codec_id": "gta-sa.radar-tiles",
                    "operation": "source_identity",
                    "grid": [1, 1],
                }),
                &root,
            )
            .expect("embedded wasm radar module hashes the archive");
        let identity = identity
            .get("identity")
            .and_then(Value::as_str)
            .unwrap_or_default();
        assert!(identity.starts_with("sha256:"), "{identity}");
        assert!(identity.ends_with(":1x1"), "{identity}");
        std::fs::remove_dir_all(&root).expect("remove fixture folder");
    }

    #[test]
    fn the_saints_row_2_codecs_read_a_vpp_pc_archive()
    {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |duration| duration.as_nanos());
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-builtin-sr2-vpp-{}-{nanos}",
            std::process::id()
        ));
        std::fs::create_dir_all(&root).expect("create fixture folder");
        let content = b"$Navpoint: cds_sr2_city_vpp\n$Pos: <7 8 9>\n";
        let mut archive = vec![0u8; 0x2000];
        archive[..4].copy_from_slice(&0x5189_0ACEu32.to_le_bytes());
        archive[4..8].copy_from_slice(&4u32.to_le_bytes());
        archive[0x154..0x158].copy_from_slice(&1u32.to_le_bytes());
        archive[0x15c..0x160].copy_from_slice(&28u32.to_le_bytes());
        archive[0x160..0x164].copy_from_slice(&17u32.to_le_bytes());
        archive[0x164..0x168].copy_from_slice(&4u32.to_le_bytes());
        archive[0x16c..0x170].copy_from_slice(&u32::MAX.to_le_bytes());
        archive[0x800..0x804].copy_from_slice(&0u32.to_le_bytes());
        archive[0x804..0x808].copy_from_slice(&0u32.to_le_bytes());
        archive[0x80c..0x810].copy_from_slice(&0u32.to_le_bytes());
        archive[0x810..0x814].copy_from_slice(
            &u32::try_from(content.len()).unwrap_or(0).to_le_bytes(),
        );
        archive[0x814..0x818].copy_from_slice(&u32::MAX.to_le_bytes());
        archive[0x1000..0x100d].copy_from_slice(b"cds_sr2_city\0");
        archive[0x1800..0x1804].copy_from_slice(b"cts\0");
        archive.extend_from_slice(content);
        std::fs::write(root.join("city.vpp_pc"), archive).expect("write archive fixture");
        let plugin = WasmCodecPlugin {
            bytes: SAINTS_ROW_2_CTS_WASM,
        };
        let positions = plugin
            .invoke(
                &json!({
                    "contract": "1.0",
                    "codec_id": "saints-row-2.cds-positions",
                    "operation": "marker_positions",
                }),
                &root,
            )
            .expect("embedded wasm module reads the archive");
        assert_eq!(positions.get("positions"), Some(&json!([[7.0, 9.0]])));
        std::fs::remove_dir_all(&root).expect("remove fixture folder");
    }
}
