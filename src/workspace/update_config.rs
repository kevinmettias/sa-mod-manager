// check-test-coverage: allow-untested The tests in this file exercise these units and are named for the behavior they guarantee, not for each function they touch.
use crate::prelude::*;

/// Normalize a user-supplied scheme label; `None` means the label is not one the
/// compiler or the update checker understands.
pub(crate) fn normalize_scheme_label(label: &str) -> Option<crate::model::VersionScheme>
{
    let normalized = label.trim().to_ascii_lowercase();
    // dispatch-table: allow: update scheme label vocabulary
    return match normalized.as_str()
    {
        "numeric" | "number" => Some(crate::model::VersionScheme::Numeric),
        "semver" => Some(crate::model::VersionScheme::Semver),
        "calver" | "calendar" | "date" => Some(crate::model::VersionScheme::Calver),
        "build" | "build-id" | "buildid" => Some(crate::model::VersionScheme::BuildId),
        "manual" => Some(crate::model::VersionScheme::Manual),
        "unknown" => Some(crate::model::VersionScheme::Unknown),
        _ => None,
    };
}

pub(crate) fn set_mod_release_version(
    game_root: &Path,
    mod_id: &str,
    version: Option<&str>,
    scheme: Option<&str>,
) -> Result<PathBuf, AppError>
{
    let mut fields: Vec<(&str, Option<serde_json::Value>)> = Vec::new();
    // No version leaves the recorded one as it is (setting only the scheme);
    // an empty one clears it.
    if let Some(version) = version
    {
        fields.push(("release_version", optional_string(Some(version))));
    }
    if let Some(scheme) = scheme
    {
        let normalized = normalize_scheme_label(scheme).ok_or_else(|| {
            AppError::Usage(format!(
                "unknown version scheme `{scheme}`; expected numeric, semver, calver, build-id, manual or unknown"
            ))
        })?;
        fields.push((
            "version_scheme",
            Some(serde_json::Value::String(normalized.id().to_string())),
        ));
    }
    let path = write_mod_json_fields(game_root, mod_id, &fields)?;
    // The cached update result compared the version (or scheme) just
    // replaced; left, it would keep offering an update already applied.
    super::update_check::forget_update_cache(game_root, mod_id);
    return Ok(path);
}

fn optional_string(value: Option<&str>) -> Option<serde_json::Value>
{
    return value
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(|value| serde_json::Value::String(value.to_string()));
}

pub(crate) fn set_mod_update_source(
    game_root: &Path,
    mod_id: &str,
    source: Option<&ModUpdateSource>,
) -> Result<PathBuf, AppError>
{
    let value = source
        .map(serde_json::to_value)
        .transpose()
        .map_err(|err| AppError::Tool(format!("serialize update source: {err}")))?;
    return write_mod_json_fields(game_root, mod_id, &[("update_source", value)]);
}

/// Confirm a detected source so update checks may query it. Returns `None` when
/// the mod has no stored source to confirm.
pub(crate) fn confirm_mod_update_source(
    game_root: &Path,
    mod_id: &str,
) -> Result<Option<ModUpdateSource>, AppError>
{
    let path = state_directory(game_root)
        .join("mods")
        .join(safe_name(mod_id))
        .join("mod.json");
    let config = read_mod_config_json(&path)?;
    let Some(mut source) = config.update_source else {
        return Ok(None);
    };
    source.confirmed = true;
    set_mod_update_source(game_root, mod_id, Some(&source))?;
    return Ok(Some(source));
}

pub(crate) fn set_mod_update_policy(
    game_root: &Path,
    mod_id: &str,
    policy: Option<&ModUpdatePolicy>,
) -> Result<PathBuf, AppError>
{
    let value = policy
        .map(serde_json::to_value)
        .transpose()
        .map_err(|err| AppError::Tool(format!("serialize update policy: {err}")))?;
    return write_mod_json_fields(game_root, mod_id, &[("update_policy", value)]);
}

pub(crate) fn set_mod_game_compatibility(
    game_root: &Path,
    mod_id: &str,
    compatibility: Option<&ModGameCompatibility>,
) -> Result<PathBuf, AppError>
{
    let value = compatibility
        .map(serde_json::to_value)
        .transpose()
        .map_err(|err| AppError::Tool(format!("serialize game compatibility: {err}")))?;
    return write_mod_json_fields(
        game_root,
        mod_id,
        &[("game_compatibility", value)],
    );
}

/// Update only the metadata fields the update checker owns, preserving every
/// other key (including hand edits and planner-generated data).
fn write_mod_json_fields(
    game_root: &Path,
    mod_id: &str,
    fields: &[(&str, Option<serde_json::Value>)],
) -> Result<PathBuf, AppError>
{
    let path = state_directory(game_root)
        .join("mods")
        .join(safe_name(mod_id))
        .join("mod.json");
    let mut value = crate::parsing::read_mod_config_value(&path)?;
    let Some(object) = value.as_object_mut() else {
        return Err(AppError::Usage(format!(
            "mod json {} is not an object",
            path.display()
        )));
    };
    for (key, field) in fields
    {
        match field
        {
            Some(field) => {
                object.insert(key.to_string(), field.clone());
            }
            None => {
                object.remove(*key);
            }
        }
    }
    before_game_state_write(
        game_root,
        &format!("mod-update-config:{mod_id}"),
        StateWriteKind::Routine,
    )?;
    let formatted = serde_json::to_string_pretty(&value)
        .map_err(|err| AppError::Tool(format!("serialize mod json: {err}")))?;
    write_text_atomic(&path, &format!("{formatted}\n"))?;
    return Ok(path);
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn release_version_and_scheme_round_trip()
    {
        let root = fixture();
        set_mod_release_version(&root, "m", Some("v1.2.3"), Some("semver"))
            .fixture("set version");
        let config = read_mod_config_json(
            &state_directory(&root).join("mods").join("m").join("mod.json"),
        )
        .fixture("read");
        assert_eq!(config.release_version.as_deref(), Some("v1.2.3")); // test-values: allow: the compared values are strings (versions, settings text) containing digits, not floats
        assert_eq!(config.version_scheme, Some(crate::model::VersionScheme::Semver));
        assert_eq!(config.id, "m");
        std::fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn setting_only_the_scheme_keeps_the_installed_version()
    {
        // `mod version <id> --scheme semver` sets the scheme alone, but the
        // absent version was written as "none" and erased the installed one,
        // so every later check reported needs-version and missed updates.
        // Clearing the version stays an explicit `--set ""`.
        let root = fixture();
        let config_path = state_directory(&root).join("mods").join("m").join("mod.json");
        set_mod_release_version(&root, "m", Some("1.2"), None).fixture("set version");

        set_mod_release_version(&root, "m", None, Some("semver")).fixture("set scheme");

        let config = read_mod_config_json(&config_path).fixture("read");
        assert_eq!(config.release_version.as_deref(), Some("1.2")); // test-values: allow: the compared values are strings (versions, settings text) containing digits, not floats
        assert_eq!(config.version_scheme, Some(crate::model::VersionScheme::Semver));
        set_mod_release_version(&root, "m", Some(""), None).fixture("clear version");
        assert_eq!(read_mod_config_json(&config_path).fixture("read").release_version, None);
        std::fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn unknown_scheme_is_rejected()
    {
        let root = fixture();
        let error = set_mod_release_version(&root, "m", Some("1.0"), Some("nonsense"))
            .expect_err("unknown scheme");
        assert!(format!("{error}").contains("unknown version scheme"));
        std::fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn update_source_round_trips()
    {
        let root = fixture();
        let source = ModUpdateSource {
            kind: crate::model::UpdateSourceKind::Manual,
            manual_latest_version: Some("1.3".to_string()),
            confirmed: true,
            ..Default::default()
        };
        set_mod_update_source(&root, "m", Some(&source)).fixture("set source");
        let config = read_mod_config_json(
            &state_directory(&root).join("mods").join("m").join("mod.json"),
        )
        .fixture("read");
        let stored = config.update_source.fixture("source");
        assert_eq!(stored.kind, crate::model::UpdateSourceKind::Manual);
        assert_eq!(stored.manual_latest_version.as_deref(), Some("1.3")); // test-values: allow: the compared values are strings (versions, settings text) containing digits, not floats
        assert!(stored.confirmed);
        std::fs::remove_dir_all(&root).fixture("remove fixture");
    }

    fn fixture() -> PathBuf
    {
        // scope: allow: the counter only makes generated names unique within this process and carries no other state
        static NEXT_FIXTURE: std::sync::atomic::AtomicU64 =
            std::sync::atomic::AtomicU64::new(0);
        let unique = NEXT_FIXTURE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-update-config-{}-{}-{}",
            std::process::id(),
            unix_now(),
            unique
        ));
        let dir = state_directory(&root).join("mods").join("m");
        std::fs::create_dir_all(&dir).fixture("create fixture");
        std::fs::write(
            dir.join("mod.json"),
            r#"{"version":1,"id":"m","package":"x","enabled":true,"install_roots":[]}"#,
        )
        .fixture("write fixture");
        return root;
    }
}
