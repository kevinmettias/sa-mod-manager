//! Host wrappers around the extracted executable plugin sandbox crate.

use crate::adapter_codecs::ExternalCodec;
use crate::capabilities::package_store::ExternalPluginSpec;
use crate::capabilities::world_map::{MapImage, MarkerPosition};
use crate::prelude::{AppError, Path};
use sa_mod_manager_plugin_host as host;

fn map_error(error: host::PluginError) -> AppError
{
    return AppError::Usage(error.to_string());
}

fn host_codec(codec: &ExternalCodec) -> host::ExternalCodec
{
    return host::ExternalCodec {
        codec_id: codec.codec_id.as_str().to_string(),
        module_path: codec.module_path.clone(),
        contract: codec.contract.clone(),
    };
}

pub(crate) fn encode_hex(bytes: &[u8]) -> String
{
    return host::encode_hex(bytes);
}

pub(crate) fn decode_hex(text: &str) -> Result<Vec<u8>, String>
{
    return host::decode_hex(text);
}

fn native_plugin(_implementation: &str) -> Option<Box<dyn host::NativePlugin>>
{
    return None;
}

pub(crate) fn invoke_plugin(
    plugin: &ExternalPluginSpec,
    install_root: &Path,
    operation: &str,
    payload: &serde_json::Value,
) -> Result<serde_json::Value, AppError>
{
    if let Some(implementation) = plugin.module.strip_prefix("native:")
    {
        if plugin.contract != crate::capabilities::package_store::EXTERNAL_PLUGIN_CONTRACT
        {
            return Err(AppError::Usage(format!(
                "plugin `{}` contract `{}` is not supported (host contract is `{}`)",
                plugin.id,
                plugin.contract,
                crate::capabilities::package_store::EXTERNAL_PLUGIN_CONTRACT
            )));
        }
        let Some(native) = native_plugin(implementation) else
        {
            return Err(AppError::Usage(format!(
                "plugin `{}` native implementation `{implementation}` is not available in this build",
                plugin.id
            )));
        };
        let mut request = serde_json::Map::new();
        request.insert(
            "contract".to_string(),
            serde_json::Value::String(plugin.contract.clone()),
        );
        request.insert(
            "plugin_id".to_string(),
            serde_json::Value::String(plugin.id.as_str().to_string()),
        );
        request.insert(
            "operation".to_string(),
            serde_json::Value::String(operation.to_string()),
        );
        if let Some(entries) = payload.as_object()
        {
            for (key, value) in entries
            {
                request.insert(key.clone(), value.clone());
            }
        }
        return native
            .invoke(&serde_json::Value::Object(request), install_root)
            .map_err(map_error);
    }
    return host::invoke_plugin(
        plugin.id.as_str(),
        &plugin.module_path,
        &plugin.contract,
        install_root,
        operation,
        payload,
    )
    .map_err(map_error);
}

pub(crate) fn item_names(
    codec: &ExternalCodec,
    install_root: &Path,
    file: &str,
    prefix: &str,
) -> Result<Option<Vec<(String, String)>>, AppError>
{
    let codec = host_codec(codec);
    return host::item_names(&codec, install_root, file, prefix).map_err(map_error);
}

pub(crate) fn source_identity(
    codec: &ExternalCodec,
    install_root: &Path,
    grid: Option<[usize; 2]>,
    name: Option<&str>,
) -> Result<Option<String>, AppError>
{
    let codec = host_codec(codec);
    return host::source_identity(&codec, install_root, grid, name).map_err(map_error);
}

pub(crate) fn map_image(
    codec: &ExternalCodec,
    install_root: &Path,
    grid: Option<[usize; 2]>,
    name: Option<&str>,
) -> Result<Option<MapImage>, AppError>
{
    let codec = host_codec(codec);
    return host::map_image(&codec, install_root, grid, name)
        .map(|image| {
            image.map(|image| MapImage {
                width: image.width,
                height: image.height,
                rgba: image.rgba,
            })
        })
        .map_err(map_error);
}

pub(crate) fn decrypt_save(
    codec: &ExternalCodec,
    install_root: &Path,
    bytes: &[u8],
) -> Result<Option<Vec<u8>>, AppError>
{
    let codec = host_codec(codec);
    return host::decrypt_save(&codec, install_root, bytes).map_err(map_error);
}

pub(crate) fn encrypt_save(
    codec: &ExternalCodec,
    install_root: &Path,
    bytes: &[u8],
) -> Result<Option<Vec<u8>>, AppError>
{
    let codec = host_codec(codec);
    return host::encrypt_save(&codec, install_root, bytes).map_err(map_error);
}

pub(crate) fn marker_positions(
    codec: &ExternalCodec,
    install_root: &Path,
) -> Result<Option<Vec<MarkerPosition>>, AppError>
{
    let codec = host_codec(codec);
    return host::marker_positions(&codec, install_root)
        .map(|positions| positions.map(host_positions))
        .map_err(map_error);
}

fn host_positions(positions: Vec<host::MarkerPosition>) -> Vec<MarkerPosition>
{
    return positions
        .into_iter()
        .map(|position| MarkerPosition {
            id: position.id,
            world: position.world,
        })
        .collect();
}

fn native_codec(codec_id: &str) -> host::ExternalCodec
{
    return host::ExternalCodec {
        codec_id: codec_id.to_string(),
        module_path: std::path::PathBuf::new(),
        contract: crate::capabilities::package_store::EXTERNAL_CODEC_CONTRACT.to_string(),
    };
}

pub(crate) fn native_item_names(
    plugin: &dyn host::NativePlugin,
    codec_id: &str,
    install_root: &Path,
    file: &str,
    prefix: &str,
) -> Result<Option<Vec<(String, String)>>, AppError>
{
    let codec = native_codec(codec_id);
    return host::native_item_names(plugin, &codec, install_root, file, prefix).map_err(map_error);
}

pub(crate) fn native_source_identity(
    plugin: &dyn host::NativePlugin,
    codec_id: &str,
    install_root: &Path,
    grid: Option<[usize; 2]>,
    name: Option<&str>,
) -> Result<Option<String>, AppError>
{
    let codec = native_codec(codec_id);
    return host::native_source_identity(plugin, &codec, install_root, grid, name).map_err(map_error);
}

pub(crate) fn native_map_image(
    plugin: &dyn host::NativePlugin,
    codec_id: &str,
    install_root: &Path,
    grid: Option<[usize; 2]>,
    name: Option<&str>,
) -> Result<Option<MapImage>, AppError>
{
    let codec = native_codec(codec_id);
    return host::native_map_image(plugin, &codec, install_root, grid, name)
        .map(|image| {
            image.map(|image| MapImage {
                width: image.width,
                height: image.height,
                rgba: image.rgba,
            })
        })
        .map_err(map_error);
}

pub(crate) fn native_decrypt_save(
    plugin: &dyn host::NativePlugin,
    codec_id: &str,
    install_root: &Path,
    bytes: &[u8],
) -> Result<Option<Vec<u8>>, AppError>
{
    let codec = native_codec(codec_id);
    return host::native_decrypt_save(plugin, &codec, install_root, bytes).map_err(map_error);
}

pub(crate) fn native_encrypt_save(
    plugin: &dyn host::NativePlugin,
    codec_id: &str,
    install_root: &Path,
    bytes: &[u8],
) -> Result<Option<Vec<u8>>, AppError>
{
    let codec = native_codec(codec_id);
    return host::native_encrypt_save(plugin, &codec, install_root, bytes).map_err(map_error);
}

pub(crate) fn native_marker_positions(
    plugin: &dyn host::NativePlugin,
    codec_id: &str,
    install_root: &Path,
) -> Result<Option<Vec<MarkerPosition>>, AppError>
{
    let codec = native_codec(codec_id);
    return host::native_marker_positions(plugin, &codec, install_root)
        .map(|positions| positions.map(host_positions))
        .map_err(map_error);
}
