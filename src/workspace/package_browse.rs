//! Discovery and browsing across the packages the manager already knows.
//!
//! This is deliberately a read-only index over existing sources: the imported
//! library, each mod's preserved source/version metadata, profile membership and
//! the last update check. It does not fetch, install or mutate anything, so a
//! storefront or assistant can present what is available and what the manager
//! can substantiate before proposing an operation.

// check-test-coverage: allow-untested The tests in this file exercise these units and are named for the behavior they guarantee, not for each function they touch.
use crate::prelude::*;

/// Fixture values: the browsed package under judgment is what this names.
#[cfg(test)]
const SAMPLE_COUNT: usize = 2;

#[derive(Clone, Debug, Serialize)]
pub(crate) struct PackageSourceSummary
{
    /// `nexus`, `github`, `page` or `manual`.
    pub(crate) kind: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) page_url: Option<String>,
    pub(crate) confirmed: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) confidence: Option<f32>,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct PackageUpdateSummary
{
    pub(crate) status: String,
    pub(crate) latest_version: String,
    pub(crate) source_kind: String,
    pub(crate) checked_unix: u64,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct PackageCompatibilitySummary
{
    pub(crate) mode: String,
    pub(crate) origin: String,
    pub(crate) confirmed: bool,
    pub(crate) supported: usize,
    pub(crate) unsupported: usize,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct PackageBrowseEntry
{
    pub(crate) id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) name: Option<String>,
    pub(crate) package: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) release_version: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) version_scheme: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) source: Option<PackageSourceSummary>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) update: Option<PackageUpdateSummary>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) compatibility: Option<PackageCompatibilitySummary>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) profiles: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) import_files: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) import_bytes: Option<u64>,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct PackageBrowseReport
{
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) query: Option<String>,
    /// Entries before the query filter.
    pub(crate) available: usize,
    pub(crate) matched: usize,
    pub(crate) entries: Vec<PackageBrowseEntry>,
}

/// Browse every imported package. `query` is a case-insensitive substring match
/// over the id, package name, display name, release version and known source.
pub(crate) fn browse_packages(
    game_root: &Path,
    query: Option<&str>,
) -> Result<PackageBrowseReport, AppError>
{
    let query = query
        .map(str::trim)
        .filter(|query| !query.is_empty())
        .map(str::to_ascii_lowercase);
    let cache = read_update_cache(game_root);
    let mut entries = Vec::new();
    let mut configs = Vec::new();
    for item in list_imported_mods(game_root)?
    {
        let config = read_config(game_root, &item.id);
        let update = cache.get(&item.id).map(|item| PackageUpdateSummary {
            status: item.status.clone(),
            latest_version: item.latest_version.clone(),
            source_kind: item.source_kind.clone(),
            checked_unix: item.checked_unix,
        });
        entries.push(PackageBrowseEntry {
            id: item.id,
            name: config.as_ref().and_then(|config| config.name.clone()),
            package: item.package,
            release_version: config
                .as_ref()
                .and_then(|config| config.release_version.clone()),
            version_scheme: config
                .as_ref()
                .and_then(|config| config.version_scheme)
                .map(|scheme| scheme.id().to_string()),
            source: source_summary(&config),
            update,
            compatibility: compatibility_summary(&config),
            profiles: item.profiles,
            import_files: item.import_files,
            import_bytes: item.import_bytes,
        });
        configs.push(config);
    }
    let available = entries.len();
    let mut matched = Vec::new();
    for (entry, config) in entries.into_iter().zip(configs.iter())
    {
        if query
            .as_deref()
            .is_none_or(|query| is_entry_match(&entry, config, query))
        {
            matched.push(entry);
        }
    }
    matched.sort_by(|left, right| {
        left.package
            .to_ascii_lowercase()
            .cmp(&right.package.to_ascii_lowercase())
            .then_with(|| left.id.cmp(&right.id))
    });
    return Ok(PackageBrowseReport {
        query,
        available,
        matched: matched.len(),
        entries: matched,
    });
}

fn read_config(game_root: &Path, mod_id: &str) -> Option<ModConfigJson>
{
    return read_mod_config_json(
        &state_directory(game_root)
            .join("mods")
            .join(safe_name(mod_id))
            .join("mod.json"),
    )
    .ok();
}

fn source_summary(config: &Option<ModConfigJson>) -> Option<PackageSourceSummary>
{
    let source = config.as_ref()?.update_source.as_ref()?;
    return Some(PackageSourceSummary {
        kind: source.kind.id().to_string(),
        page_url: source.page_url.clone(),
        confirmed: source.confirmed,
        confidence: source.confidence,
    });
}

fn compatibility_summary(
    config: &Option<ModConfigJson>,
) -> Option<PackageCompatibilitySummary>
{
    let compatibility = config.as_ref()?.game_compatibility.as_ref()?;
    return Some(PackageCompatibilitySummary {
        mode: compatibility.mode.id().to_string(),
        origin: compatibility.origin.id().to_string(),
        confirmed: compatibility.confirmed,
        supported: compatibility.supported.len(),
        unsupported: compatibility.unsupported.len(),
    });
}

fn is_entry_match(
    entry: &PackageBrowseEntry,
    config: &Option<ModConfigJson>,
    query: &str,
) -> bool
{
    let mut haystack = vec![
        entry.id.to_ascii_lowercase(),
        entry.package.to_ascii_lowercase(),
    ];
    if let Some(name) = &entry.name
    {
        haystack.push(name.to_ascii_lowercase());
    }
    if let Some(version) = &entry.release_version
    {
        haystack.push(version.to_ascii_lowercase());
    }
    if let Some(source) = &entry.source
    {
        if let Some(url) = &source.page_url
        {
            haystack.push(url.to_ascii_lowercase());
        }
        haystack.push(source.kind.to_ascii_lowercase());
    }
    if let Some(config) = config
        && let Some(source) = &config.update_source
    {
        if let Some(owner) = &source.github_owner
        {
            haystack.push(owner.to_ascii_lowercase());
        }
        if let Some(repo) = &source.github_repo
        {
            haystack.push(repo.to_ascii_lowercase());
        }
        if let Some(game) = &source.nexus_game
        {
            haystack.push(game.to_ascii_lowercase());
        }
    }
    return haystack
        .iter()
        .any(|value| value.contains(query));
}

#[cfg(test)]
mod tests
{
    use super::*;


    #[test]
    fn browses_imported_packages_and_filters_by_source()
    {
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-package-browse-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        for (id, name, version, kind, url) in browses_imported_packages_and_filters_by_source_cases()
        {
            fs::create_dir_all(state.join("mods").join(id)).fixture("mod dir");
            fs::write(
                state.join("mods").join(id).join("mod.json"),
                format!(
                    r#"{{"version":1,"id":"{id}","name":"{name}","package":"{id}.zip","enabled":true,"release_version":"{version}","update_source":{{"kind":"{kind}","page_url":"{url}","confirmed":true}}}}"#
                ),
            )
            .fixture("mod config");
        }
        let mut profile = ProfileJson {
            name: "p".to_string(),
            ..Default::default()
        };
        profile.mods.push(ProfileModEntry {
            id: "alpha".to_string(),
            enabled: true,
            load_order: 0,
            config: state.join("mods").join("alpha").join("mod.json"),
            root_overrides: BTreeMap::new(),
        });
        write_profile_json(&root, &profile).fixture("profile");

        let all = browse_packages(&root, None).fixture("browse");
        assert_eq!(all.available, SAMPLE_COUNT);
        assert_eq!(all.matched, SAMPLE_COUNT);
        let alpha = all
            .entries
            .iter()
            .find(|entry| entry.id == "alpha")
            .fixture("alpha");
        assert_eq!(alpha.name.as_deref(), Some("Alpha Pack"));
        assert_eq!(alpha.release_version.as_deref(), Some("1.2.0")); // test-values: allow: the compared values are strings (versions, settings text) containing digits, not floats
        assert_eq!(alpha.profiles, vec!["p".to_string()]);
        assert_eq!(
            alpha.source.as_ref().map(|source| source.kind.as_str()),
            Some("github")
        );

        let github = browse_packages(&root, Some("GITHUB")).fixture("query");
        assert_eq!(github.matched, 1);
        assert_eq!(github.entries.first().fixture("the github entry").id, "alpha");
        let beta = browse_packages(&root, Some("Beta Tweak")).fixture("query");
        assert_eq!(beta.matched, 1);
        assert_eq!(beta.entries.first().fixture("the beta entry").id, "beta");
        assert_eq!(browse_packages(&root, Some("nothing")).fixture("query").matched, 0);
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    /// Cases for `browses_imported_packages_and_filters_by_source`, declared apart from the logic that reads them.
    fn browses_imported_packages_and_filters_by_source_cases() -> Vec<(&'static str, &'static str, &'static str, &'static str, &'static str)>
    {
        return vec![ ("alpha", "Alpha Pack", "1.2.0", "github", "https://github.com/example/alpha",), ("beta", "Beta Tweak", "3", "page", "https://example.invalid/beta",),];
    }
}
