//! Library provenance: where each package came from and what it contains.
//!
//! Consolidates the import identity, release/source metadata and captured
//! version count that are otherwise scattered across `mod.json`, `import.json`
//! and the version index, so storefront/research tooling has one view.

// check-test-coverage: allow-untested The tests in this file exercise these units and are named for the behavior they guarantee, not for each function they touch.
use crate::prelude::*;

#[derive(Clone, Debug, Serialize)]
pub(crate) struct ProvenanceMod
{
    pub(crate) id: String,
    pub(crate) package: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) shape: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) review: Option<String>,
    pub(crate) profiles: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) release_version: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) update_source: Option<ModUpdateSource>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) update_policy: Option<ModUpdatePolicy>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) source_tree_sha256: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) archive_sha256: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) import_files: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) import_bytes: Option<u64>,
    pub(crate) captured_versions: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) latest_version_key: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct ProvenanceReport
{
    pub(crate) version: u32,
    pub(crate) game_root: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) adapter: Option<String>,
    pub(crate) generated_unix: u64,
    pub(crate) mods: Vec<ProvenanceMod>,
}

pub(crate) fn collect_provenance_report(
    game_root: &Path,
) -> Result<ProvenanceReport, AppError>
{
    let state = state_directory(game_root);
    let mut mods = Vec::new();
    for imported in super::mod_inspect::list_imported_mods(game_root)?
    {
        let config = read_mod_config_json(
            &state.join("mods").join(&imported.id).join("mod.json"),
        )
        .ok();
        let manifest = read_import_manifest(
            &state
                .join("library")
                .join(&imported.id)
                .join("import.json"),
        )
        .ok();
        let versions = super::update_history::list_mod_versions(game_root, &imported.id)
            .unwrap_or_default();
        mods.push(ProvenanceMod {
            id: imported.id.clone(),
            package: imported.package.clone(),
            shape: imported.shape.clone(),
            review: imported.review.clone(),
            profiles: imported.profiles.clone(),
            release_version: config
                .as_ref()
                .and_then(|config| config.release_version.clone()),
            update_source: config
                .as_ref()
                .and_then(|config| config.update_source.clone()),
            update_policy: config
                .as_ref()
                .and_then(|config| config.update_policy.clone()),
            source_tree_sha256: manifest
                .as_ref()
                .and_then(|manifest| manifest.source_tree_sha256.clone()),
            archive_sha256: manifest
                .as_ref()
                .and_then(|manifest| manifest.archive_sha256.clone()),
            import_files: imported.import_files,
            import_bytes: imported.import_bytes,
            captured_versions: versions.len(),
            latest_version_key: versions.last().map(|entry| entry.key.clone()),
        });
    }
    mods.sort_by(|left, right| left.id.cmp(&right.id));
    return Ok(ProvenanceReport {
        version: 1,
        game_root: game_root.display().to_string(),
        adapter: discover_install_at(game_root)
            .map(|install| install.adapter.as_str().to_string()),
        generated_unix: unix_now(),
        mods,
    });
}

pub(crate) fn render_provenance_markdown(report: &ProvenanceReport) -> String
{
    let mut text = format!(
        "# Library provenance\n\nGame root: {}\nAdapter: {}\n\n",
        report.game_root,
        report.adapter.as_deref().unwrap_or("(not detected)")
    );
    if report.mods.is_empty()
    {
        text.push_str("(no imported mods)\n");
        return text;
    }
    for item in &report.mods
    {
        text.push_str(&format!("## `{}`\n\n", item.id));
        text.push_str(&format!("- Package: {}\n", item.package));
        if let Some(release) = &item.release_version
        {
            text.push_str(&format!("- Release version: {release}\n"));
        }
        if let Some(source) = &item.update_source
        {
            text.push_str(&format!(
                "- Update source: {} ({}){} — {}\n",
                source.kind,
                if source.confirmed {
                    "confirmed"
                } else {
                    "unconfirmed"
                },
                source
                    .page_url
                    .as_deref()
                    .map(|url| format!(" {url}"))
                    .unwrap_or_default(),
                source.evidence.as_deref().unwrap_or("no evidence recorded")
            ));
        }
        if let Some(policy) = &item.update_policy
        {
            text.push_str(&format!(
                "- Update policy: {} (dependencies: {}, prereleases: {})\n",
                policy.mode, policy.include_dependencies, policy.allow_prerelease
            ));
        }
        if let Some(tree) = &item.source_tree_sha256
        {
            text.push_str(&format!("- Source tree: {tree}\n"));
        }
        if let Some(archive) = &item.archive_sha256
        {
            text.push_str(&format!("- Archive: {archive}\n"));
        }
        if let (Some(files), Some(bytes)) = (item.import_files, item.import_bytes)
        {
            text.push_str(&format!(
                "- Imported: {files} file(s), {}\n",
                human_bytes(bytes)
            ));
        }
        text.push_str(&format!(
            "- Captured versions: {}{}\n",
            item.captured_versions,
            item.latest_version_key
                .as_deref()
                .map(|key| format!(" (latest `{key}`)"))
                .unwrap_or_default()
        ));
        text.push_str(&format!(
            "- Profiles: {}\n\n",
            if item.profiles.is_empty()
            {
                "(none)".to_string()
            }
            else
            {
                item.profiles.join(", ")
            }
        ));
    }
    return text;
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn provenance_reports_import_identity_and_source()
    {
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-provenance-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        fs::create_dir_all(state.join("mods").join("m")).fixture("mod dir");
        fs::write(
            state.join("mods").join("m").join("mod.json"),
            r#"{"version":1,"id":"m","package":"m.zip","enabled":true,"release_version":"1.2.3","update_source":{"kind":"manual","manual_latest_version":"1.2.3","confirmed":false},"update_policy":{"mode":"notify","include_dependencies":true,"allow_prerelease":false}}"#,
        )
        .fixture("config");
        fs::create_dir_all(state.join("library").join("m")).fixture("library");
        fs::write(
            state.join("library").join("m").join("import.json"),
            r#"{"version":1,"id":"m","package":"m.zip","file_count":2,"total_bytes":10,"source_tree_sha256":"sha256:tree","archive_sha256":"sha256:archive"}"#,
        )
        .fixture("import");
        let report = collect_provenance_report(&root).fixture("report");
        assert_eq!(report.mods.len(), 1);
        let item = report.mods.first().fixture("the reported mod");
        assert_eq!(item.release_version.as_deref(), Some("1.2.3")); // test-values: allow: the compared values are strings (versions, settings text) containing digits, not floats
        assert_eq!(item.source_tree_sha256.as_deref(), Some("sha256:tree"));
        assert_eq!(
            item.update_source.as_ref().map(|source| source.kind.as_str()),
            Some("manual")
        );
        let text = render_provenance_markdown(&report);
        assert!(text.contains("sha256:tree"), "{text}");
        assert!(text.contains("Update policy: notify"), "{text}");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
}
