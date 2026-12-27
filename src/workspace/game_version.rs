//! Plugin-backed game version facade.
//!
//! Version detection comes from the package-declared `detect_game_version`
//! plugin operation. A package without that plugin resolves as unreadable.

use crate::prelude::Path;
use std::fmt;

/// A detected game executable version supplied by a package plugin.
#[derive(Clone, Debug)]
pub(crate) struct GameVersion
{
    pub(crate) id: String,
    pub(crate) display: String,
    supported: bool,
}

impl GameVersion
{
    pub(crate) fn unreadable() -> Self
    {
        return Self {
            id: "unreadable".to_string(),
            display: "unreadable".to_string(),
            supported: false,
        };
    }

    /// Whether the package's plugin calls this version one the game's mods support.
    pub(crate) fn is_supported(&self) -> bool
    {
        return self.supported;
    }
}

impl fmt::Display for GameVersion
{
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result
    {
        return formatter.write_str(&self.display);
    }
}

/// The install variant selected by a detected version.
pub(crate) struct DetectedVariant
{
    pub(crate) id: String,
    pub(crate) numeric: Option<String>,
    pub(crate) display: String,
}

/// A detected version together with the variant it selects.
pub(crate) struct DetectedGameVersion
{
    pub(crate) version: GameVersion,
    pub(crate) variant: DetectedVariant,
}

fn invoke_version_plugin(
    game_root: &Path,
    exe_path: &Path,
) -> Option<DetectedGameVersion>
{
    let context = crate::game::GameContext::resolve(game_root);
    let plugin = context.plugin_for_operation(crate::capabilities::PluginOperation::DetectGameVersion)?;
    let relative = exe_path
        .strip_prefix(game_root)
        .unwrap_or(exe_path)
        .to_string_lossy()
        .replace('\\', "/");
    let payload = serde_json::json!({ "path": relative });
    let response = match crate::adapter_codecs::CodecSet::invoke_plugin(
        plugin,
        game_root,
        crate::capabilities::PluginOperation::DetectGameVersion.id(),
        &payload,
    )
    {
        Ok(response) => response,
        Err(error) =>
        {
            crate::logging::log_warn!(
                "game-version plugin `{}` failed: {error}",
                plugin.id
            );
            return None;
        }
    };
    let version = response.get("version")?;
    let variant = response.get("variant")?;
    let version_id = version
        .get("id")
        .and_then(serde_json::Value::as_str)?
        .to_string();
    let display = version
        .get("display")
        .and_then(serde_json::Value::as_str)?
        .to_string();
    let supported = version
        .get("supported")
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(false);
    let variant = DetectedVariant {
        id: variant
            .get("id")
            .and_then(serde_json::Value::as_str)?
            .to_string(),
        numeric: variant
            .get("numeric")
            .and_then(serde_json::Value::as_str)
            .map(str::to_string),
        display: variant
            .get("display")
            .and_then(serde_json::Value::as_str)?
            .to_string(),
    };
    return Some(DetectedGameVersion {
        version: GameVersion {
            id: version_id,
            display,
            supported,
        },
        variant,
    });
}

/// Detect a game executable version through the package-declared plugin.
pub(crate) fn detect_game_version(game_root: &Path, exe_path: &Path) -> GameVersion
{
    return invoke_version_plugin(game_root, exe_path)
        .map(|detected| detected.version)
        .unwrap_or_else(GameVersion::unreadable);
}

/// Detect both the game version and the install variant through the
/// package-declared plugin.
pub(crate) fn detect_game_version_with_variant(
    game_root: &Path,
    exe_path: &Path,
) -> Option<DetectedGameVersion>
{
    return invoke_version_plugin(game_root, exe_path);
}
