use crate::prelude::{
    AppError, Path, Serialize, effective_install_roots, is_runtime_layer_file,
    load_profile_for_edit, read_mod_config_json,
};

/// One install root shown while the owner decides whether to approve a package.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct ReviewQueueRoot
{
    pub(crate) source: String,
    pub(crate) target: String,
    pub(crate) kind: String,
    /// The root names a runtime-layer file (a loader proxy or the game
    /// executable). A run never copies one, so approving must not be read as
    /// "this will be installed".
    pub(crate) runtime_file: bool,
}

/// One enabled package whose recorded shape requires the owner's review.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct ReviewQueueEntry
{
    pub(crate) id: String,
    pub(crate) shape: Option<String>,
    pub(crate) roots: Vec<ReviewQueueRoot>,
    pub(crate) manual_steps: usize,
    pub(crate) approve: String,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct ReviewQueueReport
{
    pub(crate) profile: String,
    pub(crate) entries: Vec<ReviewQueueEntry>,
}

/// The owner's review workload for one profile: every enabled package still in
/// `needs-review`, with the roots the approval would deploy and the exact
/// command that approves it. Read-only; approval stays an owner action.
pub(crate) fn collect_review_queue(
    game_root: &Path,
    profile_name: &str,
) -> Result<ReviewQueueReport, AppError>
{
    let profile = load_profile_for_edit(game_root, profile_name)?;
    let mut entries = Vec::new();
    for entry in profile.mods.iter().filter(|entry| entry.enabled)
    {
        let Ok(config) = read_mod_config_json(&entry.config) else {
            continue;
        };
        if config.review.as_deref() != Some("needs-review")
        {
            continue;
        }
        let roots = effective_install_roots(&config.install_roots, &entry.root_overrides)
            .into_iter()
            .map(|root| ReviewQueueRoot {
                runtime_file: is_runtime_layer_file(Path::new(&root.source)),
                source: root.source,
                target: root.target,
                kind: root.kind,
            })
            .collect();
        entries.push(ReviewQueueEntry {
            id: entry.id.clone(),
            shape: config.shape.clone(),
            roots,
            manual_steps: config.manual_payloads.len(),
            approve: format!("review {} approved", entry.id),
        });
    }
    entries.sort_by(|left, right| left.id.cmp(&right.id));
    return Ok(ReviewQueueReport {
        profile: profile.name,
        entries,
    });
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::prelude::{
        ProfileJson, ProfileModEntry, fs, state_directory, unix_now, write_profile_json,
    };
    use std::collections::BTreeMap;
    use std::env;

    #[test]
    fn the_queue_names_review_work_roots_and_the_approval_command()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-review-queue-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        fs::create_dir_all(state.join("mods").join("b")).expect("create fixture");
        fs::create_dir_all(state.join("mods").join("a")).expect("create fixture");
        let config_b = state.join("mods").join("b").join("mod.json");
        fs::write(
            &config_b,
            r#"{"version":1,"id":"b","package":"x","enabled":true,"shape":"img-pack","review":"needs-review","install_roots":[{"source":"img","target":"models","kind":"img","enabled":true,"optional":false},{"source":"to SA folder/gta_sa.exe","target":".","kind":"direct-managed","enabled":true,"optional":false}],"manual_payloads":[{"path":"a.img","tool":"OpenIV","reason":"archive"}]}"#,
        )
        .expect("write fixture");
        let config_a = state.join("mods").join("a").join("mod.json");
        fs::write(
            &config_a,
            r#"{"version":1,"id":"a","package":"x","enabled":true,"review":"auto","install_roots":[]}"#,
        )
        .expect("write fixture");
        let mut profile = ProfileJson {
            name: "p".to_string(),
            ..Default::default()
        };
        for id in ["a", "b"]
        {
            profile.mods.push(ProfileModEntry {
                id: id.to_string(),
                enabled: true,
                load_order: 100,
                config: state.join("mods").join(id).join("mod.json"),
                root_overrides: BTreeMap::new(),
            });
        }
        write_profile_json(&root, &profile).expect("write profile");

        let report = collect_review_queue(&root, "p").expect("queue");
        assert_eq!(report.entries.len(), 1, "only the needs-review package");
        let entry = &report.entries[0];
        assert_eq!(entry.id, "b");
        assert_eq!(entry.shape.as_deref(), Some("img-pack"));
        assert_eq!(entry.roots.len(), 2);
        assert_eq!(entry.roots[0].source, "img");
        assert_eq!(entry.roots[0].target, "models");
        assert!(!entry.roots[0].runtime_file);
        let executable = entry
            .roots
            .iter()
            .find(|root| root.source.ends_with("gta_sa.exe"))
            .expect("the executable root is listed");
        assert!(
            executable.runtime_file,
            "approving does not install a runtime-layer file"
        );
        assert_eq!(entry.manual_steps, 1);
        assert_eq!(entry.approve, "review b approved");
        fs::remove_dir_all(&root).expect("remove fixture");
    }
}
