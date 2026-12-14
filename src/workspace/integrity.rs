// check-test-coverage: allow-untested The tests in this file exercise these units and are named for the behavior they guarantee, not for each function they touch.
use crate::prelude::*;

/// One byte becomes two hex characters.
const HEX_CHARS_PER_BYTE: usize = 2;
use sha2::{Digest, Sha256};

/// Quick (metadata-only) or full (SHA-256 tree) verification of an imported
/// mod's library source against its `import.json`.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct LibraryDrift
{
    pub(crate) mod_id: String,
    pub(crate) source_root: String,
    pub(crate) expected_files: usize,
    pub(crate) actual_files: usize,
    pub(crate) expected_bytes: u64,
    pub(crate) actual_bytes: u64,
    pub(crate) tree_matches: Option<bool>,
    /// The source folder itself is gone, not merely changed.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(crate) source_missing: bool,
}

impl LibraryDrift
{
    pub(crate) fn is_drifted(&self) -> bool
    {
        return self.source_missing
            || self.expected_files != self.actual_files
            || self.expected_bytes != self.actual_bytes
            || self.tree_matches == Some(false);
    }

    pub(crate) fn summary(&self) -> String
    {
        if !self.is_drifted()
        {
            return format!("{} library matches import.json", self.mod_id);
        }
        if self.source_missing
        {
            return format!(
                "{} library source is missing ({})",
                self.mod_id, self.source_root
            );
        }
        let tree = match self.tree_matches
        {
            Some(false) => ", tree hash mismatch",
            _ => "",
        };
        return format!(
            "{} library drifted: {} files/{} bytes expected, {} files/{} bytes found{}",
            self.mod_id,
            self.expected_files,
            self.expected_bytes,
            self.actual_files,
            self.actual_bytes,
            tree
        );
    }
}

/// Compare a mod's extracted source with the import manifest. Returns `None`
/// when there is nothing to compare: no source_root, or no import.json with
/// counts (a legacy import) for a library source that is still there.
pub(crate) fn verify_library(
    game_root: &Path,
    config: &ModConfigJson,
    depth: HashDepth,
) -> Result<Option<LibraryDrift>, AppError>
{
    let full_hash = depth.is_full();
    let Some(source_root) = &config.source_root else {
        return Ok(None);
    };
    let manifest_path = state_directory(game_root)
        .join("library")
        .join(&config.id)
        .join("import.json");
    if !manifest_path.is_file()
    {
        return Ok(missing_library_source(game_root, config, source_root));
    }
    let manifest = read_import_manifest(&manifest_path)?;
    // Older imports predate the hash/count fields; there is nothing to verify
    // against, so do not report a false drift.
    // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
    if manifest.file_count == 0
        && manifest.total_bytes == 0
        && manifest.source_tree_sha256.is_none()
    {
        return Ok(missing_library_source(game_root, config, source_root));
    }
    // A source folder that is gone is the largest drift there is: report it
    // for this mod, rather than failing every check that walks the library.
    let source_missing = !source_root.exists();
    let files = if source_missing
    {
        Vec::new()
    }
    else
    {
        collect_files_recursive(source_root)?
    };
    let actual_files = files.len();
    let actual_bytes: u64 = files
        .iter()
        .filter_map(|file| fs::metadata(file).ok())
        .map(|metadata| metadata.len())
        .sum();
    let mut drift = LibraryDrift {
        mod_id: config.id.clone(),
        source_root: source_root.display().to_string(),
        expected_files: manifest.file_count,
        actual_files,
        expected_bytes: manifest.total_bytes,
        actual_bytes,
        tree_matches: None,
        source_missing,
    };
    if full_hash && !source_missing
    {
        let tree = hash_tree(source_root)?;
        drift.tree_matches = Some(
            manifest
                .source_tree_sha256
                .as_deref()
                .map(|expected| expected == tree.tree_sha256)
                .unwrap_or(true),
        );
    }
    return Ok(Some(drift));
}

/// The drift of a mod whose library source is gone altogether, with no import
/// record left to compare files with: the library folder was deleted, or a
/// profile bundle came from another machine. A run would deploy nothing of
/// the mod. A source kept in place outside the library (a dev link, an
/// adopted folder) is not the library's to report.
fn missing_library_source(game_root: &Path, config: &ModConfigJson, source_root: &Path) -> Option<LibraryDrift>
{
    let library = state_directory(game_root).join("library");
    if source_root.exists() || !is_inside_folder(source_root, &library)
    {
        return None;
    }
    return Some(LibraryDrift {
        mod_id: config.id.clone(),
        source_root: source_root.display().to_string(),
        expected_files: 0,
        actual_files: 0,
        expected_bytes: 0,
        actual_bytes: 0,
        tree_matches: None,
        source_missing: true,
    });
}

/// Whether `path` lies inside `folder`, compared as Windows compares paths:
/// without regard to case or to which separator is spelled.
fn is_inside_folder(path: &Path, folder: &Path) -> bool
{
    let path = path.to_string_lossy().replace('\\', "/").to_lowercase();
    let folder = folder.to_string_lossy().replace('\\', "/").to_lowercase();
    let folder = folder.trim_end_matches('/');
    return path.strip_prefix(folder).is_some_and(|rest| rest.starts_with('/'));
}

/// A stable hash of what a profile contained at run time: enabled mod ids,
/// load order, config paths and their imported source tree hashes. A config is
/// named by its place in the state folder, so moving the game folder changes
/// nothing.
pub(crate) fn profile_manifest_hash(
    game_root: &Path,
    profile_name: &str,
) -> Result<String, AppError>
{
    return manifest_hash_by(game_root, profile_name, ConfigIdentity::InStateFolder);
}

/// Whether a recorded [`profile_manifest_hash`] still names what the profile
/// contains. One recorded before configs were named by their place in the
/// state folder took their absolute path, and still counts while the game
/// folder has not moved: otherwise every environment would read as stale.
pub(crate) fn is_profile_manifest_current(game_root: &Path, profile_name: &str, recorded: &str) -> bool
{
    return [ConfigIdentity::InStateFolder, ConfigIdentity::Absolute]
        .into_iter()
        .any(|identity| manifest_hash_by(game_root, profile_name, identity).is_ok_and(|hash| hash == recorded));
}

/// How the run hash names a mod's config.
#[derive(Clone, Copy)]
enum ConfigIdentity
{
    /// Its place in the state folder.
    InStateFolder,
    /// Its absolute path, as hashes recorded before named it.
    Absolute,
}

/// A revision of everything a run reads to decide what a profile deploys:
/// the profile itself (membership, order, skip_files, winners, root
/// overrides, patches), each member's `mod.json` and imported source tree,
/// and the profile's ModLoader priority overrides. The manager writes these
/// files deterministically, so saving one unchanged is not a change.
pub(crate) fn profile_inputs_revision(
    game_root: &Path,
    profile_name: &str,
) -> Result<String, AppError>
{
    let state = state_directory(game_root);
    let path = state.join("profiles").join(format!("{profile_name}.json"));
    let bytes = fs::read(&path).with_context(|| format!("read profile {}", path.display()))?;
    let profile = read_profile_json(&path)?;
    let mut hasher = Sha256::new();
    hasher.update(&bytes);
    for entry in &profile.mods
    {
        let import_manifest = state
            .join("library")
            .join(safe_name(&entry.id))
            .join("import.json");
        for file in [&entry.config, &import_manifest]
        {
            hasher.update(b"\n");
            match fs::read(file)
            {
                Ok(bytes) => hasher.update(&bytes),
                Err(_) => hasher.update(b"missing"),
            }
        }
    }
    hasher.update(b"\nmodloader-priority\n");
    let overrides_path_value = super::modloader_priority::overrides_path(&state, profile_name);
    if let Ok(bytes) = fs::read(overrides_path_value)
    {
        hasher.update(&bytes);
    }
    return Ok(format!("sha256:{}", hex_lower(&hasher.finalize())));
}

fn hex_lower(bytes: &[u8]) -> String
{
    let mut out = String::with_capacity(bytes.len() * HEX_CHARS_PER_BYTE);
    for byte in bytes
    {
        out.push_str(&format!("{byte:02x}"));
    }
    return out;
}

fn manifest_hash_by(game_root: &Path, profile_name: &str, identity: ConfigIdentity) -> Result<String, AppError>
{
    let path = state_directory(game_root)
        .join("profiles")
        .join(format!("{profile_name}.json"));
    let mut profile = read_profile_json(&path)?;
    profile.mods.retain(|entry| entry.enabled);
    profile.mods.sort_by(|left, right| {
        left.load_order
            .cmp(&right.load_order)
            .then_with(|| left.id.cmp(&right.id))
    });
    let mut hasher = Sha256::new();
    for entry in &profile.mods
    {
        let tree_hash = read_import_manifest(
            &state_directory(game_root)
                .join("library")
                .join(&entry.id)
                .join("import.json"),
        )
        .ok()
        .and_then(|manifest| manifest.source_tree_sha256)
        .unwrap_or_else(|| "missing".to_string());
        let config = match identity
        {
            ConfigIdentity::InStateFolder => crate::reporting::path_in_state_folder(&entry.config)
                .unwrap_or_else(|| entry.config.clone()),
            ConfigIdentity::Absolute => entry.config.clone(),
        };
        hasher.update(
            format!(
                "{}|{}|{}|{}\n",
                entry.id,
                entry.load_order,
                normalize_path(&config.display().to_string()),
                tree_hash
            )
            .as_bytes(),
        );
    }
    return Ok(format!("sha256:{}", hex_lower(&hasher.finalize())));
}

#[cfg(test)]
mod tests
{
    use super::*;

    /// Fixture values: the integrity report under judgment is what these name.
    const FIRST_LOAD_ORDER: i32 = 100;
    const SECOND_LOAD_ORDER: i32 = 200;

    #[test]
    fn verifies_manifest_and_reports_drift()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-integrity-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let source = root.join(".sa-mod-manager").join("library").join("probe").join("source");
        fs::create_dir_all(&source).fixture("create fixture");
        fs::write(source.join("file.bin"), b"data").fixture("write fixture");
        let hash = crate::workspace::hash_tree(&source).fixture("hash tree");
        let manifest = serde_json::json!({
            "version": 1,
            "id": "probe",
            "package": "x",
            "file_count": hash.files.len(),
            "total_bytes": hash.total_bytes,
            "source_tree_sha256": hash.tree_sha256,
        });
        fs::write(
            root.join(".sa-mod-manager").join("library").join("probe").join("import.json"),
            serde_json::to_string(&manifest).fixture("serialize"),
        )
        .fixture("write manifest");
        let config = ModConfigJson {
            id: "probe".to_string(),
            name: None,
            package: PathBuf::from("x"),
            source_root: Some(source.clone()),
            enabled: true,
            shape: None,
            review: None,
            requires: Vec::new(),
            conflicts: Vec::new(),
            priority_above: Vec::new(),
            manual_payloads: Vec::new(),
            package_metadata: Vec::new(),
            available_options: Vec::new(),
            included_options: Vec::new(),
            notes: Vec::new(),
            readme_order: Vec::new(),
            readme_conflicts: Vec::new(),
            install_roots: Vec::new(),
            release_version: None,
            version_scheme: None,
            update_source: None,
            update_policy: None,
            game_compatibility: None,
        };

        let clean = verify_library(&root, &config, HashDepth::Full)
            .fixture("verify")
            .fixture("manifest exists");
        assert!(!clean.is_drifted());

        fs::write(source.join("extra.bin"), b"more").fixture("write fixture");
        let drifted = verify_library(&root, &config, HashDepth::Full)
            .fixture("verify")
            .fixture("manifest exists");
        assert!(drifted.is_drifted());
        assert_eq!(drifted.tree_matches, Some(false));
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn profile_hash_is_stable_and_order_sensitive()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-profile-hash-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let profiles = root.join(".sa-mod-manager").join("profiles");
        fs::create_dir_all(&profiles).fixture("create fixture");
        let write_profile = |order: i32| {
            let document = serde_json::json!({
                "version": 1,
                "name": "p",
                "mods": [{"id": "a", "enabled": true, "load_order": order, "config": "a/mod.json"}]
            });
            fs::write(
                profiles.join("p.json"),
                serde_json::to_string(&document).fixture("serialize"),
            )
            .fixture("write profile");
        };
        write_profile(FIRST_LOAD_ORDER);
        let first = profile_manifest_hash(&root, "p").fixture("hash");
        let second = profile_manifest_hash(&root, "p").fixture("hash");
        assert_eq!(first, second);
        write_profile(SECOND_LOAD_ORDER);
        assert_ne!(first, profile_manifest_hash(&root, "p").fixture("hash"));
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn profile_display_title_does_not_change_the_run_hash()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-profile-title-hash-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let profiles = root.join(".sa-mod-manager").join("profiles");
        fs::create_dir_all(&profiles).fixture("create fixture");
        let document = |title: &str| {
            serde_json::json!({
                "version": 1,
                "name": "p",
                "display_name": title,
                "mods": [{"id": "a", "enabled": true, "load_order": FIRST_LOAD_ORDER, "config": "a/mod.json"}]
            })
        };
        fs::write(
            profiles.join("p.json"),
            serde_json::to_string(&document("Save July 2026")).fixture("serialize"),
        )
        .fixture("write profile");
        let first = profile_manifest_hash(&root, "p").fixture("hash");
        fs::write(
            profiles.join("p.json"),
            serde_json::to_string(&document("A different display title")).fixture("serialize"),
        )
        .fixture("write profile");
        assert_eq!(first, profile_manifest_hash(&root, "p").fixture("hash"));
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn moving_the_game_folder_does_not_change_the_run_hash()
    {
        // A profile names each mod's config by its path in the game's state
        // folder, read back from wherever that folder is now. The run hash
        // took the absolute path, so moving the game folder (a Steam library
        // moved to another drive) made every environment stale and asked for
        // a full rebuild, though no mod or setting had changed.
        let parent = env::temp_dir().join(format!(
            "sa-mod-manager-profile-hash-moved-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let before = parent.join("Games").join("GTA San Andreas");
        let after = parent.join("Other Drive").join("GTA San Andreas");
        let state = before.join(".sa-mod-manager");
        fs::create_dir_all(state.join("profiles")).fixture("create profiles");
        fs::create_dir_all(state.join("mods").join("a")).fixture("create mod");
        let config = state.join("mods").join("a").join("mod.json");
        fs::write(&config, r#"{"version":1,"id":"a","package":"x","install_roots":[]}"#).fixture("write config");
        let document = serde_json::json!({
            "version": 1,
            "name": "p",
            "mods": [{"id": "a", "enabled": true, "load_order": FIRST_LOAD_ORDER, "config": config}]
        });
        fs::write(state.join("profiles").join("p.json"), document.to_string()).fixture("write profile");
        let recorded = profile_manifest_hash(&before, "p").fixture("hash");
        fs::create_dir_all(after.parent().fixture("new parent")).fixture("create new parent");
        fs::rename(&before, &after).fixture("move the game folder");

        let moved = profile_manifest_hash(&after, "p").fixture("hash after the move");

        assert_eq!(moved, recorded, "the same profile hashes the same wherever the game is");
        fs::remove_dir_all(&parent).fixture("remove fixture");
    }
}
