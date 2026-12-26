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
        return sa_mod_manager_plugin_host::invoke_embedded_module(
            self.bytes,
            sa_mod_manager_plugin_host::EXTERNAL_CODEC_CONTRACT,
            install_root,
            request,
        );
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

const GTA_V_MAP_TILES: BuiltinImplementation = BuiltinImplementation {
    name: "gta-v.map-tiles",
    family: false,
    capabilities: &[BuiltinCapability::SourceIdentity, BuiltinCapability::MapImage],
    factory: || Box::new(WasmCodecPlugin { bytes: GTA_V_SAVE_WASM }),
};

/// The GTA IV map codecs. Every file in `modules/` is the same build, so they
/// need no copy of their own.
const GTA_IV_WASM: &[u8] = GTA_V_SAVE_WASM;

const GTA_IV_PAUSE_MAP: BuiltinImplementation = BuiltinImplementation {
    name: "gta-iv.pause-map",
    family: false,
    capabilities: &[BuiltinCapability::SourceIdentity, BuiltinCapability::MapImage],
    factory: || Box::new(WasmCodecPlugin { bytes: GTA_IV_WASM }),
};

const GTA_IV_POSITIONS: BuiltinImplementation = BuiltinImplementation {
    name: "gta-iv.positions",
    family: true,
    capabilities: &[BuiltinCapability::SourceIdentity, BuiltinCapability::MarkerPositions],
    factory: || Box::new(WasmCodecPlugin { bytes: GTA_IV_WASM }),
};

/// The official Saints Row 2 navpoint and position codecs compiled to a
/// sandboxed WebAssembly module. Source: `crates/sa-mod-manager-wasm-codec-guest`.
const SAINTS_ROW_2_CTS_WASM: &[u8] =
    include_bytes!("../modules/saints-row-2.cts.wasm");

const SAINTS_ROW_2_CTS: BuiltinImplementation = BuiltinImplementation {
    name: "saints-row-2.cts-navpoints",
    family: false,
    capabilities: &[BuiltinCapability::ItemNames, BuiltinCapability::SourceIdentity],
    factory: || Box::new(WasmCodecPlugin { bytes: SAINTS_ROW_2_CTS_WASM }),
};

const SAINTS_ROW_2_POSITIONS: BuiltinImplementation = BuiltinImplementation {
    name: "saints-row-2.positions",
    family: true,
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
    &GTA_IV_PAUSE_MAP,
    &GTA_IV_POSITIONS,
    &GTA_V_SAVE,
    &GTA_V_MAP_TILES,
    &SAINTS_ROW_2_CTS,
    &SAINTS_ROW_2_POSITIONS,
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
mod map_images;

#[cfg(test)]
mod marker_positions;

#[cfg(test)]
mod tests
{
    use super::*;
    use sa_mod_manager_plugin_host::encode_hex;
    use serde_json::json;

    /// Writes one field of a fixture file.
    fn put(bytes: &mut [u8], offset: usize, value: &[u8])
    {
        bytes
            .get_mut(offset..offset.saturating_add(value.len()))
            .expect("the field lies inside the fixture")
            .copy_from_slice(value);
    }

    /// Archive bytes in the real VPP_PC version 4 framing.
    pub(super) fn pack_vpp(entries: &[(&str, &[u8])]) -> Vec<u8>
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
        put(&mut out, 0, &0x5189_0ACEu32.to_le_bytes());
        put(&mut out, 4, &4u32.to_le_bytes());
        put(&mut out, 0x154, &u32::try_from(records.len()).unwrap_or(0).to_le_bytes());
        put(&mut out, 0x15c, &u32::try_from(offsets_len).unwrap_or(0).to_le_bytes());
        put(&mut out, 0x160, &u32::try_from(names.len()).unwrap_or(0).to_le_bytes());
        put(&mut out, 0x164, &u32::try_from(extensions.len()).unwrap_or(0).to_le_bytes());
        put(&mut out, 0x16c, &u32::MAX.to_le_bytes());
        for (index, (name_offset, extension_offset, data)) in records.iter().enumerate()
        {
            let row = 0x800usize.saturating_add(index.saturating_mul(28));
            let body_offset = body_offsets.get(index).copied().unwrap_or(0);
            put(&mut out, row, &name_offset.to_le_bytes());
            put(&mut out, row.saturating_add(4), &extension_offset.to_le_bytes());
            put(&mut out, row.saturating_add(12), &body_offset.to_le_bytes());
            put(
                &mut out,
                row.saturating_add(16),
                &u32::try_from(data.len()).unwrap_or(0).to_le_bytes(),
            );
            put(&mut out, row.saturating_add(20), &u32::MAX.to_le_bytes());
        }
        put(&mut out, names_offset, &names);
        put(&mut out, extensions_offset, &extensions);
        put(&mut out, data_offset, &bodies);
        return out;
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
        assert_eq!(positions.get("ids"), Some(&json!(["cds_sr2_city_a"])));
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
        put(&mut header, 0, b"GEKV");
        put(&mut header, 4, &10u32.to_le_bytes());
        put(&mut header, 8, &0x5eu32.to_le_bytes());
        put(&mut header, 0x1c, &2u16.to_le_bytes());
        put(&mut header, 0x1e, &2u16.to_le_bytes());
        put(&mut header, 0x20, &400u16.to_le_bytes());
        let mut pixels = vec![0u8; 8];
        put(&mut pixels, 0, &0xf800u16.to_le_bytes());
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
        assert!(missing.to_string().contains("no `name`"), "{missing}");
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
        put(&mut plain, 0, &1u32.to_be_bytes());
        let header = plain.get(..HEADER_SIZE).expect("the save holds its header");
        let checksum = title_checksum(header).expect("checksum");
        put(&mut plain, TITLE_END, &checksum.to_be_bytes());
        put(&mut plain, HEADER_SIZE, PSIN_MAGIC);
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
        // The codec adds its progress table after the save itself.
        let answer = response.get("bytes_hex").and_then(Value::as_str).unwrap_or_default();
        assert!(answer.starts_with(&plain_hex), "{answer}");
        let mut encrypted = plain;
        put(&mut encrypted, HEADER_SIZE, &[0u8; 4]);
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
        assert!(
            error.to_string().contains("codec sandbox") && error.to_string().contains("GTA5.exe"),
            "{error}"
        );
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
        put(&mut archive, 0, &0x5189_0ACEu32.to_le_bytes());
        put(&mut archive, 4, &4u32.to_le_bytes());
        put(&mut archive, 0x154, &1u32.to_le_bytes());
        put(&mut archive, 0x15c, &28u32.to_le_bytes());
        put(&mut archive, 0x160, &17u32.to_le_bytes());
        put(&mut archive, 0x164, &4u32.to_le_bytes());
        put(&mut archive, 0x16c, &u32::MAX.to_le_bytes());
        put(&mut archive, 0x800, &0u32.to_le_bytes());
        put(&mut archive, 0x804, &0u32.to_le_bytes());
        put(&mut archive, 0x80c, &0u32.to_le_bytes());
        put(&mut archive, 0x810, &u32::try_from(content.len()).unwrap_or(0).to_le_bytes());
        put(&mut archive, 0x814, &u32::MAX.to_le_bytes());
        put(&mut archive, 0x1000, b"cds_sr2_city\0");
        put(&mut archive, 0x1800, b"cts\0");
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
