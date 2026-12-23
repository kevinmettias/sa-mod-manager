//! Reading a mod's `mod.json` config into a `ModConfigJson` or a raw JSON value, with format-version, shape and review-state checks.

use super::{log_warn, Deserialize, Path, ModConfigJson, AppError, read_capped, MAX_CONTROL_FILE_BYTES, PackageShape, OsStr, PathBuf, ManualPayload, PackageMetadata, ReadmeOrderEntry, ReadmeConflictEntry, ModUpdateSource, ModUpdatePolicy, ModGameCompatibility, ErrorContext, ModInstallRootJson};

/// Highest mod-config format this manager can read. Versionless legacy configs
/// load as version 1.
pub(super) const CURRENT_MOD_CONFIG_VERSION: u32 = 1;

pub(crate) fn read_mod_config_json(path: &Path) -> Result<ModConfigJson, AppError>
{
    if !path.exists()
    {
        return Err(missing_mod_config_error(path));
    }
    let text = read_capped(path, MAX_CONTROL_FILE_BYTES)?;
    let raw: ModConfigJsonFile = serde_json::from_str(&text)
        .map_err(|err| AppError::Usage(format!("invalid mod json {}: {err}", path.display())))?;
    if let Some(version) = raw.version
        && version > CURRENT_MOD_CONFIG_VERSION
    {
        return Err(AppError::Usage(format!(
            "mod config {} is format version {version}, newer than this manager supports (max {CURRENT_MOD_CONFIG_VERSION}); update sa-mod-manager",
            path.display()
        )));
    }
    let id = raw.id.unwrap_or_else(|| mod_id_from_path(path));
    let package = raw.package.ok_or_else(|| {
        AppError::Usage(format!("mod config missing package: {}", path.display()))
    })?;
    let mut source_root = raw.source_root;
    // A stored config's library source (and a package kept in the state
    // folder) were recorded into the state folder as it was: after the game
    // folder moved they are under the state folder the config lives in now.
    let mut package = package;
    if let Some(state_root) = stored_mod_config_state(path)
    {
        source_root = source_root.map(|source| crate::reporting::rehome_state_path(&source, state_root));
        package = crate::reporting::rehome_state_path(&package, state_root);
    }
    let enabled = raw.enabled.unwrap_or(true);
    let install_roots = raw
        .install_roots
        .into_iter()
        .map(mod_install_root_from_json)
        .collect();
    let shape = raw.shape.and_then(|shape| {
        let parsed = PackageShape::from_str(shape.trim());
        if parsed.is_none()
        {
            log_warn!(
                "mod config {} has unknown shape `{shape}`; treating it as unclassified",
                path.display()
            );
        }
        parsed
    });
    let review = raw.review.map(|review| {
        let normalized = review.trim().to_ascii_lowercase();
        match crate::model::ReviewState::from_id(&normalized)
        {
            Some(state) => state,
            None =>
            {
                // The gate fails closed: no state at all deploys as if approved.
                log_warn!(
                    "mod config {} has unknown review state `{review}`; holding it for review",
                    path.display()
                );
                crate::model::ReviewState::NeedsReview
            }
        }
    });
    return Ok(ModConfigJson {
        id,
        name: raw.name,
        package,
        source_root,
        enabled,
        shape,
        review,
        requires: raw.requires,
        conflicts: raw.conflicts,
        priority_above: raw.priority_above,
        manual_payloads: raw.manual_payloads,
        package_metadata: raw.package_metadata,
        available_options: raw.available_options,
        included_options: raw.included_options,
        notes: raw.notes,
        readme_order: raw.readme_order,
        readme_conflicts: raw.readme_conflicts,
        install_roots,
        release_version: raw
            .release_version
            .map(|version| version.trim().to_string())
            .filter(|version| !version.is_empty()),
        version_scheme: raw
            .version_scheme
            .map(|scheme| scheme.trim().to_string())
            .filter(|scheme| !scheme.is_empty())
            .map(|scheme| crate::parsing::version_scheme_from_label(&scheme)),
        update_source: raw.update_source,
        update_policy: raw.update_policy,
        game_compatibility: raw.game_compatibility,
    });
}

pub(super) fn mod_id_from_path(path: &Path) -> String
{
    return path
        .parent()
        .and_then(Path::file_name)
        .and_then(OsStr::to_str)
        .unwrap_or("mod")
        .to_string();
}

#[derive(Deserialize)]
pub(super) struct ModConfigJsonFile
{
    pub(super) version: Option<u32>,
    pub(super) id: Option<String>,
    pub(super) name: Option<String>,
    pub(super) package: Option<PathBuf>,
    pub(super) source_root: Option<PathBuf>,
    pub(super) enabled: Option<bool>,
    pub(super) shape: Option<String>,
    pub(super) review: Option<String>,
    #[serde(default)]
    pub(super) requires: Vec<String>,
    #[serde(default)]
    pub(super) conflicts: Vec<String>,
    #[serde(default)]
    pub(super) priority_above: Vec<String>,
    #[serde(default)]
    pub(super) manual_payloads: Vec<ManualPayload>,
    #[serde(default)]
    pub(super) package_metadata: Vec<PackageMetadata>,
    #[serde(default)]
    pub(super) available_options: Vec<String>,
    #[serde(default)]
    pub(super) included_options: Vec<String>,
    #[serde(default)]
    pub(super) notes: Vec<String>,
    #[serde(default)]
    pub(super) readme_order: Vec<ReadmeOrderEntry>,
    #[serde(default)]
    pub(super) readme_conflicts: Vec<ReadmeConflictEntry>,
    #[serde(default)]
    pub(super) install_roots: Vec<ModInstallRootJsonFile>,
    pub(super) release_version: Option<String>,
    pub(super) version_scheme: Option<String>,
    pub(super) update_source: Option<ModUpdateSource>,
    pub(super) update_policy: Option<ModUpdatePolicy>,
    pub(super) game_compatibility: Option<ModGameCompatibility>,
}

#[derive(Deserialize)]
pub(super) struct ModInstallRootJsonFile
{
    pub(super) source: Option<String>,
    pub(super) target: Option<String>,
    pub(super) kind: Option<String>,
    pub(super) enabled: Option<bool>,
    pub(super) optional: Option<bool>,
}

/// The state folder of a config stored at `<state>/mods/<id>/mod.json`.
pub(super) fn stored_mod_config_state(path: &Path) -> Option<&Path>
{
    let mods = path.parent()?.parent()?;
    let state = mods.parent()?;
    let in_mods = mods
        .file_name()
        .is_some_and(|name| name.eq_ignore_ascii_case("mods"));
    let in_state = state
        .file_name()
        .is_some_and(|name| name.eq_ignore_ascii_case(".sa-mod-manager"));
    return (in_mods && in_state).then_some(state);
}

/// A mod config as JSON, for an edit that must keep every key it holds (hand
/// edits, planner data). A missing config names the mod, as
/// [`read_mod_config_json`] does.
pub(crate) fn read_mod_config_value(path: &Path) -> Result<serde_json::Value, AppError>
{
    if !path.exists()
    {
        return Err(missing_mod_config_error(path));
    }
    let text = read_capped(path, MAX_CONTROL_FILE_BYTES)
        .with_context(|| format!("read mod config {}", path.display()))?;
    return serde_json::from_str(&text)
        .map_err(|err| AppError::Usage(format!("invalid mod json {}: {err}", path.display())));
}

pub(super) fn mod_install_root_from_json(object: ModInstallRootJsonFile) -> ModInstallRootJson
{
    let source = object.source.unwrap_or_else(|| ".".to_string());
    let target = object.target.unwrap_or_else(|| ".".to_string());
    let kind = object
        .kind
        .unwrap_or_else(|| crate::model::TargetKind::DIRECT_MANAGED.key().to_string());
    let enabled = object.enabled.unwrap_or(true);
    let optional = object.optional.unwrap_or(false);
    return ModInstallRootJson {
        source,
        target,
        kind,
        enabled,
        optional,
    };
}

/// The error for a mod config that is not there. In the state folder it is
/// `mods/<id>/mod.json` for an id someone typed, so the error names the mod,
/// not the operating system's "cannot find the path".
pub(super) fn missing_mod_config_error(path: &Path) -> AppError
{
    let is_state_config = path.file_name().is_some_and(|name| name.eq_ignore_ascii_case("mod.json"));
    let id = path.parent().and_then(Path::file_name).filter(|_folder| is_state_config);
    return match id
    {
        Some(id) => AppError::Usage(format!(
            "no imported mod `{}` (`mod list` shows the imported ids): {} does not exist",
            id.to_string_lossy(),
            path.display()
        )),
        None => AppError::Usage(format!("mod config {} does not exist", path.display())),
    };
}

/// The review state a run holds back until the user approves it.
pub(super) const NEEDS_REVIEW: &str = "needs-review";
