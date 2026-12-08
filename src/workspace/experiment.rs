//! A portable record of one reproducible experiment environment.
//!
//! The record ties together what the manager already knows separately: the
//! profile's identity, the deployment engine and environment recipe, the bound
//! save set and its active revision (including runtime/emulator/input-lab
//! provenance), each mod's imported source identity, and the installed game
//! version. A digest over the canonical record makes two environments
//! comparable without shipping their files.

use crate::prelude::*;
use super::content_identity::sha256_bytes;

#[derive(Clone, Debug, Serialize)]
pub(crate) struct ExperimentMod
{
    pub(crate) id: String,
    pub(crate) enabled: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) source_tree_sha256: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct ExperimentSaveSet
{
    pub(crate) name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) active_revision: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) capture_provider: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) capture_format: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct ExperimentEnvironment
{
    pub(crate) mode: String,
    pub(crate) built: bool,
    pub(crate) stale: bool,
    #[serde(default)]
    pub(crate) game_version_changed: bool,
    #[serde(default)]
    pub(crate) write_isolated: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) recipe_sha256: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) game_version: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct ExperimentRecord
{
    pub(crate) version: u32,
    pub(crate) generated_unix: u64,
    pub(crate) manager_version: String,
    pub(crate) game_root: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) adapter: Option<String>,
    pub(crate) profile: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) profile_manifest_hash: Option<String>,
    pub(crate) environment: ExperimentEnvironment,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) save_set: Option<ExperimentSaveSet>,
    pub(crate) mods: Vec<ExperimentMod>,
    /// SHA-256 over the canonical record without this field.
    pub(crate) digest: String,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct ExperimentReport
{
    pub(crate) path: String,
    pub(crate) record: ExperimentRecord,
}

/// Build the record and its digest without writing anything.
pub(crate) fn collect_experiment_record(
    game_root: &Path,
    profile_name: &str,
) -> Result<ExperimentRecord, AppError>
{
    let profile = load_profile_for_edit(game_root, profile_name)?;
    let mode = profile_deployment(&profile);
    let status = environment_status(game_root, profile_name)?;
    let save_set = profile_save_set(&profile).map(|name| {
        let index = read_save_set_index(game_root, &name).ok();
        let active_revision = index.as_ref().and_then(|index| index.active.clone());
        let revision = index.as_ref().and_then(|index| {
            let active = index.active.as_deref()?;
            index
                .revisions
                .iter()
                .find(|revision| revision.id == active)
        });
        return ExperimentSaveSet {
            name,
            active_revision,
            capture_provider: revision.and_then(|revision| revision.capture_provider.clone()),
            capture_format: revision.and_then(|revision| revision.capture_format.clone()),
        };
    });
    let mut mods = Vec::new();
    for entry in &profile.mods
    {
        let manifest_path = state_directory(game_root)
            .join("library")
            .join(safe_name(&entry.id))
            .join("import.json");
        let source_tree_sha256 = read_import_manifest(&manifest_path)
            .ok()
            .and_then(|manifest| manifest.source_tree_sha256);
        mods.push(ExperimentMod {
            id: entry.id.clone(),
            enabled: entry.enabled,
            source_tree_sha256,
        });
    }
    mods.sort_by(|left, right| left.id.cmp(&right.id));
    let manifest = status.manifest.as_ref();
    let mut record = ExperimentRecord {
        version: 1,
        generated_unix: unix_now(),
        manager_version: env!("CARGO_PKG_VERSION").to_string(),
        game_root: game_root.display().to_string(),
        adapter: discover_install_at(game_root)
            .map(|install| install.adapter.as_str().to_string()),
        profile: profile_name.to_string(),
        profile_manifest_hash: profile_manifest_hash(game_root, profile_name).ok(),
        environment: ExperimentEnvironment {
            mode: mode.as_key().to_string(),
            built: status.built,
            stale: status.stale,
            game_version_changed: status.game_version_changed,
            write_isolated: status.write_isolated,
            recipe_sha256: manifest.map(|manifest| manifest.recipe_sha256.clone()),
            game_version: manifest.and_then(|manifest| manifest.game_version.clone()),
        },
        save_set,
        mods,
        digest: String::new(),
    };
    let mut canonical = serde_json::to_value(&record)
        .map_err(|err| AppError::Tool(format!("serialize experiment record: {err}")))?;
    if let Some(object) = canonical.as_object_mut()
    {
        object.remove("digest");
    }
    let canonical = serde_json::to_string(&canonical)
        .map_err(|err| AppError::Tool(format!("serialize experiment digest: {err}")))?;
    record.digest = sha256_bytes(canonical.as_bytes());
    return Ok(record);
}

/// Write the record as JSON (default: `.sa-mod-manager/experiments/`).
pub(crate) fn export_experiment(
    game_root: &Path,
    profile_name: &str,
    output: Option<&Path>,
) -> Result<ExperimentReport, AppError>
{
    let record = collect_experiment_record(game_root, profile_name)?;
    let path = output.map(Path::to_path_buf).unwrap_or_else(|| {
        state_directory(game_root)
            .join("experiments")
            .join(format!(
                "{}-{}.json",
                safe_name(profile_name),
                unix_now()
            ))
    });
    if let Some(parent) = path.parent()
    {
        fs::create_dir_all(parent)?;
    }
    let text = serde_json::to_string_pretty(&record)
        .map_err(|err| AppError::Tool(format!("serialize experiment record: {err}")))?;
    write_text_atomic(&path, &format!("{text}\n"))?;
    return Ok(ExperimentReport {
        path: path.display().to_string(),
        record,
    });
}

#[cfg(test)]
mod tests
{
    use super::*;

    static NEXT_FIXTURE: std::sync::atomic::AtomicU64 =
        std::sync::atomic::AtomicU64::new(0);

    fn fixture() -> PathBuf
    {
        let unique = NEXT_FIXTURE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-experiment-{}-{}-{}",
            std::process::id(),
            unix_now(),
            unique
        ));
        let state = state_directory(&root);
        fs::create_dir_all(state.join("library").join("probe").join("source"))
            .expect("library source");
        fs::write(
            state.join("library").join("probe").join("import.json"),
            r#"{"version":1,"id":"probe","package":"x","file_count":1,"total_bytes":1,"source_tree_sha256":"sha256:probe"}"#,
        )
        .expect("import identity");
        let config = state.join("mods").join("probe").join("mod.json");
        fs::create_dir_all(config.parent().expect("config parent")).expect("config dir");
        fs::write(
            &config,
            r#"{"version":1,"id":"probe","package":"x","enabled":true,"install_roots":[]}"#,
        )
        .expect("config");
        let mut profile = ProfileJson {
            name: "p".to_string(),
            ..Default::default()
        };
        profile.mods.push(ProfileModEntry {
            id: "probe".to_string(),
            enabled: true,
            load_order: 0,
            config,
            root_overrides: BTreeMap::new(),
        });
        write_profile_json(&root, &profile).expect("profile");
        return root;
    }

    #[test]
    fn records_identity_provenance_and_a_stable_digest()
    {
        let root = fixture();
        let first = collect_experiment_record(&root, "p").expect("record");
        assert_eq!(first.profile, "p");
        assert_eq!(first.mods.len(), 1);
        assert_eq!(
            first.mods[0].source_tree_sha256.as_deref(),
            Some("sha256:probe")
        );
        assert_eq!(first.environment.mode, "native");
        assert!(first.digest.starts_with("sha256:"));
        let export = export_experiment(&root, "p", None).expect("export");
        assert!(Path::new(&export.path).is_file());
        let stored: serde_json::Value = serde_json::from_str(
            &fs::read_to_string(&export.path).expect("read export"),
        )
        .expect("valid json");
        assert_eq!(
            stored.get("digest").and_then(serde_json::Value::as_str),
            Some(first.digest.as_str())
        );
        fs::remove_dir_all(&root).expect("remove fixture");
    }
}
