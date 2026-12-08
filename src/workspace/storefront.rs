//! Package discovery over a local source directory.
//!
//! The update system answers "is an installed package newer?". This module
//! answers "what packages are available here?" for a folder of archives or
//! extracted packages, using the same analysis and refusals as import. It is a
//! provider-neutral starting point: a network provider can return the same
//! entries later without changing the review surface.

use crate::prelude::*;

#[derive(Clone, Debug, Serialize)]
pub(crate) struct StorefrontEntry
{
    pub(crate) path: String,
    /// `installable`, `needs-review` or `refused`.
    pub(crate) status: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) package_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) package_identity: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) display_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) version: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) dependencies: Vec<String>,
    pub(crate) already_imported: bool,
    pub(crate) operations: usize,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) warnings: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) error: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct StorefrontReport
{
    pub(crate) source: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) query: Option<String>,
    pub(crate) entries: Vec<StorefrontEntry>,
    pub(crate) installable: usize,
    pub(crate) refused: usize,
}

fn entry_matches(entry: &StorefrontEntry, query: &str) -> bool
{
    let mut haystack = vec![entry.path.to_ascii_lowercase()];
    for value in [
        entry.package_id.as_deref(),
        entry.display_name.as_deref(),
        entry.version.as_deref(),
        entry.error.as_deref(),
    ]
    .into_iter()
    .flatten()
    {
        haystack.push(value.to_ascii_lowercase());
    }
    haystack.extend(
        entry
            .dependencies
            .iter()
            .map(|dependency| dependency.to_ascii_lowercase()),
    );
    return haystack.iter().any(|value| value.contains(query));
}

/// Browse a directory of candidate packages. Hidden entries are skipped; files
/// and directories are both treated as package sources. Nothing is extracted,
/// imported or changed.
pub(crate) fn browse_package_source(
    game_root: &Path,
    source: &Path,
    query: Option<&str>,
) -> Result<StorefrontReport, AppError>
{
    let query = query
        .map(str::trim)
        .filter(|query| !query.is_empty())
        .map(str::to_ascii_lowercase);
    if !source.is_dir()
    {
        return Err(AppError::Usage(format!(
            "package source is not a directory: {}",
            source.display()
        )));
    }
    let mut candidates = Vec::new();
    for entry in fs::read_dir(source)?.filter_map(|entry| entry.ok())
    {
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with('.')
        {
            continue;
        }
        candidates.push(entry.path());
    }
    candidates.sort();
    let mut entries = Vec::new();
    for candidate in candidates
    {
        match super::import::preview_import_operation(
            &candidate,
            game_root,
            false,
            None,
        )
        {
            Ok(preview) =>
            {
                let already_imported =
                    inspect_imported_mod(game_root, &preview.package_id)
                        .ok()
                        .flatten()
                        .is_some();
                let needs_review = !preview.warnings.is_empty()
                    || !preview.skipped_options.is_empty();
                entries.push(StorefrontEntry {
                    path: candidate.display().to_string(),
                    status: if needs_review
                    {
                        "needs-review".to_string()
                    }
                    else
                    {
                        "installable".to_string()
                    },
                    package_id: Some(preview.package_id),
                    package_identity: Some(preview.package_identity),
                    display_name: preview.display_name,
                    version: preview.version,
                    dependencies: preview.dependencies,
                    already_imported,
                    operations: preview.operations.len(),
                    warnings: preview.warnings,
                    error: None,
                });
            }
            Err(err) =>
            {
                entries.push(StorefrontEntry {
                    path: candidate.display().to_string(),
                    status: "refused".to_string(),
                    package_id: None,
                    package_identity: None,
                    display_name: None,
                    version: None,
                    dependencies: Vec::new(),
                    already_imported: false,
                    operations: 0,
                    warnings: Vec::new(),
                    error: Some(format!("{err}")),
                });
            }
        }
    }
    if let Some(query) = &query
    {
        entries.retain(|entry| entry_matches(entry, query));
    }
    let installable = entries
        .iter()
        .filter(|entry| entry.status == "installable")
        .count();
    let refused = entries
        .iter()
        .filter(|entry| entry.status == "refused")
        .count();
    return Ok(StorefrontReport {
        source: source.display().to_string(),
        query,
        entries,
        installable,
        refused,
    });
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct StorefrontInstallReport
{
    pub(crate) package_id: String,
    pub(crate) path: String,
    pub(crate) imported: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) profile: Option<String>,
    pub(crate) profile_added: bool,
}

/// Install one discovered package and optionally add it to a profile. The
/// package must still be present in the source and match the identity the
/// catalog reported; import uses the same engine and the run lock.
pub(crate) fn install_storefront_package(
    game_root: &Path,
    source: &Path,
    package_id: &str,
    profile: Option<&str>,
) -> Result<StorefrontInstallReport, AppError>
{
    let report = browse_package_source(game_root, source, Some(package_id))?;
    let entry = report
        .entries
        .iter()
        .find(|entry| {
            entry.package_id.as_deref() == Some(package_id)
                && entry.status != "refused"
        })
        .ok_or_else(|| {
            AppError::Usage(format!(
                "package `{package_id}` is not an installable entry in {}",
                source.display()
            ))
        })?;
    let options = CommandOptions {
        game_root: game_root.to_path_buf(),
        profile: profile.unwrap_or("default").to_string(),
        includes: BTreeSet::new(),
        excludes: BTreeSet::new(),
        write_manifest: false,
    };
    let _run_lock = acquire_run_lock(game_root)?;
    super::import::import_package_with_options_as(
        Path::new(&entry.path),
        &options,
        false,
        false,
        Some(package_id),
    )?;
    let mut profile_added = false;
    if let Some(profile) = profile
    {
        let config = state_directory(game_root)
            .join("mods")
            .join(safe_name(package_id))
            .join("mod.json");
        if !config.is_file()
        {
            return Err(AppError::Tool(format!(
                "imported package `{package_id}` has no mod config at {}",
                config.display()
            )));
        }
        add_mod_to_profile_json(game_root, profile, &config)?;
        profile_added = true;
    }
    return Ok(StorefrontInstallReport {
        package_id: package_id.to_string(),
        path: entry.path.clone(),
        imported: true,
        profile: profile.map(str::to_string),
        profile_added,
    });
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn browses_a_local_package_source_without_importing()
    {
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-storefront-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let game_root = root.join("game");
        fs::create_dir_all(&game_root).expect("game");
        fs::write(game_root.join("gta_sa.exe"), b"exe").expect("exe");
        let source = root.join("source");
        let package = source.join("demo");
        fs::create_dir_all(package.join("modloader").join("demo")).expect("package");
        fs::write(
            package.join("modloader").join("demo").join("demo.txd"),
            b"texture",
        )
        .expect("payload");
        fs::write(source.join("README.txt"), b"not a package").expect("readme");

        let report = browse_package_source(&game_root, &source, None).expect("browse");
        assert_eq!(report.entries.len(), 2);
        assert_eq!(report.installable, 1);
        assert_eq!(report.refused, 1);
        let demo = report
            .entries
            .iter()
            .find(|entry| entry.package_id.as_deref() == Some("demo"))
            .expect("demo");
        assert_eq!(demo.status, "installable");
        assert!(!demo.already_imported);
        assert!(demo.operations > 0);
        assert!(report.entries.iter().any(|entry| entry.status == "refused"));
        let filtered =
            browse_package_source(&game_root, &source, Some("DEMO")).expect("query");
        assert_eq!(filtered.entries.len(), 1);
        assert_eq!(filtered.query.as_deref(), Some("demo"));
        assert!(
            fs::read_dir(state_directory(&game_root).join("library"))
                .map(|entries| entries.count())
                .unwrap_or(0)
                == 0,
            "browsing must not import anything"
        );
        let installed =
            install_storefront_package(&game_root, &source, "demo", Some("p"))
                .expect("install");
        assert!(installed.imported && installed.profile_added);
        let profile = read_profile_json(
            &state_directory(&game_root)
                .join("profiles")
                .join("p.json"),
        )
        .expect("profile");
        assert!(
            profile
                .mods
                .iter()
                .any(|entry| entry.id == "demo"),
            "the package is added to the requested profile"
        );
        fs::remove_dir_all(&root).expect("remove fixture");
    }
}
