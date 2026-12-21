//! Official codec implementations exposed through the same JSON operation
//! contract package-declared sandboxed codec modules use.

pub use sa_mod_manager_gta_v_codec::{HEADER_SIZE, PSIN_MAGIC, TITLE_END, title_checksum};
pub use sa_mod_manager_volition_codecs::saints_row_2::vpp::effective_file_source;
use sa_mod_manager_plugin_host::{NativePlugin, PluginError, encode_hex, decode_hex};
use serde_json::{Value, json};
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

const GTA_SA_RADAR_TILES: BuiltinImplementation = BuiltinImplementation {
    name: "gta-sa.radar-tiles",
    family: false,
    capabilities: &[BuiltinCapability::SourceIdentity, BuiltinCapability::MapImage],
    factory: || Box::new(GtaSaRadarTiles),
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

const GTA_V_SAVE: BuiltinImplementation = BuiltinImplementation {
    name: "gta-v.save",
    family: false,
    capabilities: &[BuiltinCapability::DecryptSave],
    factory: || Box::new(GtaVSave),
};

const SAINTS_ROW_2_CTS: BuiltinImplementation = BuiltinImplementation {
    name: "saints-row-2.cts-navpoints",
    family: false,
    capabilities: &[BuiltinCapability::ItemNames, BuiltinCapability::SourceIdentity],
    factory: || Box::new(SaintsRow2Cts),
};

const SAINTS_ROW_2_CDS: BuiltinImplementation = BuiltinImplementation {
    name: "saints-row-2.cds-positions",
    family: false,
    capabilities: &[BuiltinCapability::SourceIdentity, BuiltinCapability::MarkerPositions],
    factory: || Box::new(SaintsRow2Cds),
};

const SAINTS_ROW_2_PEG: BuiltinImplementation = BuiltinImplementation {
    name: "saints-row-2.peg-pc",
    family: false,
    capabilities: &[BuiltinCapability::SourceIdentity, BuiltinCapability::MapImage],
    factory: || Box::new(SaintsRow2Peg),
};

const SAINTS_ROW_3_VBM: BuiltinImplementation = BuiltinImplementation {
    name: "saints-row-3.vbm-pc",
    family: false,
    capabilities: &[BuiltinCapability::SourceIdentity, BuiltinCapability::MapImage],
    factory: || Box::new(SaintsRow3Vbm),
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

fn request_error(codec_id: &str, message: impl AsRef<str>) -> PluginError
{
    return PluginError::Usage(format!(
        "codec `{codec_id}` request invalid: {}",
        message.as_ref()
    ));
}

fn codec_error(message: impl AsRef<str>) -> PluginError
{
    return PluginError::Usage(message.as_ref().to_string());
}

fn operation_error(codec_id: &str, operation: &str) -> PluginError
{
    return PluginError::Usage(format!(
        "codec `{codec_id}` does not support operation `{operation}`"
    ));
}

fn required_str<'a>(request: &'a Value, codec_id: &str, key: &str) -> Result<&'a str, PluginError>
{
    let Some(value) = request.get(key) else
    {
        return Err(request_error(codec_id, format!("missing `{key}`")));
    };
    let Some(text) = value.as_str() else
    {
        return Err(request_error(codec_id, format!("`{key}` must be a string")));
    };
    return Ok(text);
}

fn optional_str<'a>(
    request: &'a Value,
    codec_id: &str,
    key: &str,
) -> Result<Option<&'a str>, PluginError>
{
    let Some(value) = request.get(key) else
    {
        return Ok(None);
    };
    if value.is_null()
    {
        return Ok(None);
    }
    let Some(text) = value.as_str() else
    {
        return Err(request_error(codec_id, format!("`{key}` must be a string")));
    };
    return Ok(Some(text));
}

fn optional_grid(request: &Value, codec_id: &str) -> Result<Option<[usize; 2]>, PluginError>
{
    let Some(value) = request.get("grid") else
    {
        return Ok(None);
    };
    if value.is_null()
    {
        return Ok(None);
    }
    let Some(entries) = value.as_array() else
    {
        return Err(request_error(codec_id, "`grid` must be a two-number array"));
    };
    let [first, second] = entries.as_slice() else
    {
        return Err(request_error(codec_id, "`grid` must be a two-number array"));
    };
    let Some(first) = first.as_u64().and_then(|number| usize::try_from(number).ok()) else
    {
        return Err(request_error(codec_id, "`grid` entries must be non-negative integers"));
    };
    let Some(second) = second.as_u64().and_then(|number| usize::try_from(number).ok()) else
    {
        return Err(request_error(codec_id, "`grid` entries must be non-negative integers"));
    };
    return Ok(Some([first, second]));
}

fn operation<'a>(request: &'a Value, codec_id: &str) -> Result<&'a str, PluginError>
{
    return required_str(request, codec_id, "operation");
}

fn codec_id<'a>(request: &'a Value) -> Result<&'a str, PluginError>
{
    return required_str(request, "", "codec_id");
}

fn bytes_request(request: &Value, codec_id: &str, key: &str) -> Result<Vec<u8>, PluginError>
{
    let text = required_str(request, codec_id, key)?;
    return decode_hex(text).map_err(|error| request_error(codec_id, error));
}

struct GtaSaRadarTiles;

impl NativePlugin for GtaSaRadarTiles
{
    fn invoke(&self, request: &Value, install_root: &Path) -> Result<Value, PluginError>
    {
        let codec_id = codec_id(request)?;
        let operation = operation(request, codec_id)?;
        let codecs = sa_mod_manager_gta_sa_codec::GtaSaCodecs::new();
        return match operation
        {
            "source_identity" =>
            {
                let grid = optional_grid(request, codec_id)?;
                let identity = codecs
                    .radar_source_identity(install_root, grid)
                    .map_err(|error| codec_error(error.to_string()))?;
                Ok(json!({ "identity": identity }))
            }
            "map_image" =>
            {
                let grid = optional_grid(request, codec_id)?;
                let image = codecs
                    .radar_image(install_root, grid)
                    .map_err(|error| codec_error(error.to_string()))?;
                let image = image.map(|image| {
                    json!({
                        "width": image.width,
                        "height": image.height,
                        "rgba_hex": encode_hex(&image.rgba),
                    })
                });
                Ok(json!({ "image": image }))
            }
            _ => Err(operation_error(codec_id, operation)),
        };
    }
}

#[cfg(test)]
mod tests
{
    use super::*;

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
}

struct GtaVSave;

impl NativePlugin for GtaVSave
{
    fn invoke(&self, request: &Value, install_root: &Path) -> Result<Value, PluginError>
    {
        let codec_id = codec_id(request)?;
        let operation = operation(request, codec_id)?;
        return match operation
        {
            "decrypt_save" =>
            {
                let bytes = bytes_request(request, codec_id, "bytes_hex")?;
                let plain = sa_mod_manager_gta_v_codec::GtaVCodecs::new()
                    .decrypt_save(install_root, &bytes)
                    .map_err(|error| codec_error(error.to_string()))?;
                Ok(json!({ "bytes_hex": encode_hex(&plain) }))
            }
            _ => Err(operation_error(codec_id, operation)),
        };
    }
}

struct SaintsRow2Cts;

impl NativePlugin for SaintsRow2Cts
{
    fn invoke(&self, request: &Value, install_root: &Path) -> Result<Value, PluginError>
    {
        let codec_id = codec_id(request)?;
        let operation = operation(request, codec_id)?;
        let codecs = sa_mod_manager_volition_codecs::saints_row_2::SaintsRow2Codecs::new();
        return match operation
        {
            "item_names" =>
            {
                let file = required_str(request, codec_id, "file")?;
                let prefix = required_str(request, codec_id, "prefix")?;
                let items = codecs
                    .item_names(codec_id, install_root, file, prefix)
                    .map_err(|error| codec_error(error.to_string()))?
                    .map(|pairs| {
                        pairs
                            .into_iter()
                            .map(|(key, name)| json!([key, name]))
                            .collect::<Vec<Value>>()
                    });
                Ok(json!({ "items": items }))
            }
            "source_identity" =>
            {
                let identity = codecs
                    .file_source_identity(install_root, "cds_sr2_city.cts")
                    .map_err(|error| codec_error(error.to_string()))?;
                Ok(json!({ "identity": identity }))
            }
            _ => Err(operation_error(codec_id, operation)),
        };
    }
}

struct SaintsRow2Cds;

impl NativePlugin for SaintsRow2Cds
{
    fn invoke(&self, request: &Value, install_root: &Path) -> Result<Value, PluginError>
    {
        let codec_id = codec_id(request)?;
        let operation = operation(request, codec_id)?;
        let codecs = sa_mod_manager_volition_codecs::saints_row_2::SaintsRow2Codecs::new();
        return match operation
        {
            "source_identity" =>
            {
                let identity = codecs
                    .file_source_identity(install_root, "cds_sr2_city.cts")
                    .map_err(|error| codec_error(error.to_string()))?;
                Ok(json!({ "identity": identity }))
            }
            "marker_positions" =>
            {
                let positions = codecs
                    .marker_positions(codec_id, install_root)
                    .map_err(|error| codec_error(error.to_string()))?;
                Ok(json!({ "positions": positions }))
            }
            _ => Err(operation_error(codec_id, operation)),
        };
    }
}

struct SaintsRow2Peg;

impl NativePlugin for SaintsRow2Peg
{
    fn invoke(&self, request: &Value, install_root: &Path) -> Result<Value, PluginError>
    {
        let codec_id = codec_id(request)?;
        let operation = operation(request, codec_id)?;
        let name = optional_str(request, codec_id, "name")?;
        let codecs = sa_mod_manager_volition_codecs::saints_row_2::SaintsRow2Codecs::new();
        return match operation
        {
            "source_identity" =>
            {
                let identity = codecs
                    .texture_source_identity(install_root, name)
                    .map_err(|error| codec_error(error.to_string()))?;
                Ok(json!({ "identity": identity }))
            }
            "map_image" =>
            {
                let image = codecs
                    .map_image(install_root, name)
                    .map_err(|error| codec_error(error.to_string()))?;
                let image = image.map(|image| {
                    json!({
                        "width": image.width,
                        "height": image.height,
                        "rgba_hex": encode_hex(&image.rgba),
                    })
                });
                Ok(json!({ "image": image }))
            }
            _ => Err(operation_error(codec_id, operation)),
        };
    }
}

struct SaintsRow3Vbm;

impl NativePlugin for SaintsRow3Vbm
{
    fn invoke(&self, request: &Value, install_root: &Path) -> Result<Value, PluginError>
    {
        let codec_id = codec_id(request)?;
        let operation = operation(request, codec_id)?;
        let name = optional_str(request, codec_id, "name")?;
        let codecs = sa_mod_manager_volition_codecs::saints_row_3::SaintsRow3Codecs::new();
        return match operation
        {
            "source_identity" =>
            {
                let identity = codecs
                    .texture_source_identity(install_root, name)
                    .map_err(|error| codec_error(error.to_string()))?;
                Ok(json!({ "identity": identity }))
            }
            "map_image" =>
            {
                let image = codecs
                    .map_image(install_root, name)
                    .map_err(|error| codec_error(error.to_string()))?;
                let image = image.map(|image| {
                    json!({
                        "width": image.width,
                        "height": image.height,
                        "rgba_hex": encode_hex(&image.rgba),
                    })
                });
                Ok(json!({ "image": image }))
            }
            _ => Err(operation_error(codec_id, operation)),
        };
    }
}
