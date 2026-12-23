//! Detects the installed game version from the install's adapter, executable and Steam manifest.

use super::{Path, fs, GameVersionInfo, AppError, game_executable_path_for_launch, collect_steam_status, unix_now};

pub(super) fn exe_fingerprint(path: &Path) -> Option<String>
{
    let metadata = fs::metadata(path).ok()?;
    let modified = metadata
        .modified()
        .ok()
        .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|duration| duration.as_secs())
        .unwrap_or(0);
    let name = path.file_name().map(|name| name.to_string_lossy().to_string());
    return Some(format!(
        "{}:{}:{}",
        name.unwrap_or_default(),
        metadata.len(),
        modified
    ));
}

pub(crate) fn detect_game_version_info(
    game_root: &Path,
) -> Result<GameVersionInfo, AppError>
{
    let context = crate::game::GameContext::resolve(game_root);
    if context.install.is_none()
        && let Some(external) = context.external_install()
    {
        let variant = external.variants.first();
        let exe_name = variant
            .and_then(|variant| variant.executables.first())
            .cloned()
            .or_else(|| Some(external.executable.clone()));
        let exe_path = exe_name
            .as_ref()
            .map(|name| game_root.join(name))
            .filter(|path| path.is_file())
            .or_else(|| {
                game_executable_path_for_launch(game_root, None, None)
                    .ok()
                    .flatten()
            });
        return Ok(GameVersionInfo {
            version: 1,
            adapter: external.game.as_str().to_string(),
            variant: variant
                .map(|variant| variant.id.clone())
                .unwrap_or_else(|| external.game.as_str().to_string()),
            display: variant
                .map(|variant| variant.display_name.clone())
                .unwrap_or_else(|| external.display_name.clone()),
            numeric_version: None,
            build_id: None,
            steam_last_updated: None,
            steam_app_id: None,
            exe_name,
            exe_fingerprint: exe_path.as_deref().and_then(exe_fingerprint),
            detected_unix: unix_now(),
            changed_unix: None,
            generation: 1,
            evidence: vec![format!(
                "external package discovery executable: {}",
                external.executable
            )],
        });
    }
    let modloader_runtime = context
        .metadata()
        .and_then(|metadata| metadata.modloader_runtime)
        .unwrap_or(false);
    let version_detector = context
        .plugin_for_operation(crate::capabilities::PluginOperation::DetectGameVersion)
        .is_some();
    let install = context.install.ok_or_else(|| {
        AppError::Usage(format!(
            "no supported game install was detected under {}",
            game_root.display()
        ))
    })?;
    let adapter = install.adapter.as_str().to_string();
    let variant = install.variants.first();
    let exe_name = variant
        .and_then(|variant| variant.executables.first())
        .cloned();
    let exe_path = exe_name
        .as_ref()
        .map(|name| game_root.join(name))
        .filter(|path| path.is_file())
        .or_else(|| {
            game_executable_path_for_launch(game_root, None, None)
                .ok()
                .flatten()
        });
    let steam = collect_steam_status(&[(install.id.clone(), game_root.to_path_buf())])
        .into_iter()
        .next();
    let mut info = GameVersionInfo {
        version: 1,
        adapter: adapter.clone(),
        variant: variant
            .map(|variant| variant.id.clone())
            .unwrap_or_else(|| adapter.clone()),
        display: variant
            .map(|variant| variant.display_name.clone())
            .unwrap_or_else(|| install.display_name.clone()),
        numeric_version: None,
        build_id: steam.as_ref().and_then(|status| status.build_id),
        steam_last_updated: steam.as_ref().and_then(|status| status.last_updated),
        steam_app_id: steam.as_ref().and_then(|status| status.app_id.clone()),
        exe_name: exe_name.clone(),
        exe_fingerprint: exe_path.as_deref().and_then(exe_fingerprint),
        detected_unix: unix_now(),
        changed_unix: None,
        generation: 1,
        evidence: install.evidence.clone(),
    };
    if modloader_runtime && version_detector
        && let Some(exe_path) = exe_path.as_deref()
        && let Some(detected) =
            super::super::game_version::detect_game_version_with_variant(game_root, exe_path)
    {
        info.variant = detected.variant.id;
        info.numeric_version = detected.variant.numeric;
        info.display = detected.variant.display;
        info.evidence.push(format!("executable version: {}", detected.version));
    }
    return Ok(info);
}
