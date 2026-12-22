// check-test-coverage: allow-untested The tests in this file exercise these units and are named for the behavior they guarantee, not for each function they touch.
use crate::prelude::{
    AppError, Path, Serialize, ShadowedMod, collect_profile_conflict_report,
    effective_install_roots, is_runtime_layer_file, load_profile_for_edit, read_mod_config_json,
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
    pub(crate) shape: Option<crate::model::PackageShape>,
    pub(crate) roots: Vec<ReviewQueueRoot>,
    pub(crate) manual_steps: usize,
    /// When every copyable target this package provides is won by another
    /// enabled mod, approving it changes nothing at deploy time.
    pub(crate) shadowed_by: Option<String>,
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
    let shadowed = collect_profile_conflict_report(game_root, profile_name)
        .map(|report| report.shadowed)
        .unwrap_or_default();
    let mut entries = Vec::new();
    for entry in profile.mods.iter().filter(|entry| entry.enabled)
    {
        let Ok(config) = read_mod_config_json(&entry.config) else {
            continue;
        };
        if config.review != Some(crate::model::ReviewState::NeedsReview)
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
            shadowed_by: shadowed_winner(&shadowed, &entry.id),
            approve: format!("review {} approved", entry.id),
        });
    }
    entries.sort_by(|left, right| left.id.cmp(&right.id));
    return Ok(ReviewQueueReport {
        profile: profile.name,
        entries,
    });
}

/// The winner that makes this package a no-op, when it is fully shadowed.
fn shadowed_winner(shadowed: &[ShadowedMod], mod_id: &str) -> Option<String>
{
    return shadowed
        .iter()
        .find(|item| item.mod_id == mod_id)
        .map(|item| item.winner.clone());
}

#[cfg(test)]
mod tests
{
    use crate::prelude::FixtureValue;
    use super::*;

    /// Fixture values: the review queue under judgment is what these name.
    const SAMPLE_LOAD_ORDER: i32 = 100;
    const SAMPLE_ROOT_COUNT: usize = 2;
    const SAMPLE_PROVIDED: usize = 3;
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
        fs::create_dir_all(state.join("mods").join("b")).fixture("create fixture");
        fs::create_dir_all(state.join("mods").join("a")).fixture("create fixture");
        let config_b = state.join("mods").join("b").join("mod.json");
        fs::write(
            &config_b,
            r#"{"version":1,"id":"b","package":"x","enabled":true,"shape":"img-pack","review":"needs-review","install_roots":[{"source":"img","target":"models","kind":"img","enabled":true,"optional":false},{"source":"to SA folder/gta_sa.exe","target":".","kind":"direct-managed","enabled":true,"optional":false}],"manual_payloads":[{"path":"a.img","tool":"OpenIV","reason":"archive"}]}"#,
        )
        .fixture("write fixture");
        let config_a = state.join("mods").join("a").join("mod.json");
        fs::write(
            &config_a,
            r#"{"version":1,"id":"a","package":"x","enabled":true,"review":"auto","install_roots":[]}"#,
        )
        .fixture("write fixture");
        let mut profile = ProfileJson {
            name: "p".to_string(),
            ..Default::default()
        };
        for id in the_queue_names_review_work_roots_and_the_approval_command_cases()
        {
            profile.mods.push(ProfileModEntry {
                id: id.to_string(),
                enabled: true,
                load_order: SAMPLE_LOAD_ORDER,
                config: state.join("mods").join(id).join("mod.json"),
                root_overrides: BTreeMap::new(),
            });
        }
        write_profile_json(&root, &profile).fixture("write profile");

        let report = collect_review_queue(&root, "p").fixture("queue");
        let [entry] = report.entries.as_slice() else {
            panic!("only the needs-review package, got {}", report.entries.len());
        };
        assert_eq!(entry.id, "b");
        assert_eq!(entry.shape, Some(crate::model::PackageShape::ImgPack));
        assert_eq!(entry.roots.len(), SAMPLE_ROOT_COUNT);
        let first_root = entry.roots.first().expect("a root");
        assert_eq!(first_root.source, "img");
        assert_eq!(first_root.target, "models");
        assert!(!first_root.runtime_file);
        let executable = entry
            .roots
            .iter()
            .find(|root| root.source.ends_with("gta_sa.exe"))
            .fixture("the executable root is listed");
        assert!(
            executable.runtime_file,
            "approving does not install a runtime-layer file"
        );
        assert_eq!(entry.manual_steps, 1);
        assert_eq!(
            entry.shadowed_by, None,
            "a package with no shared targets deploys something"
        );
        assert_eq!(entry.approve, "review b approved");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }


    /// Cases for `the_queue_names_review_work_roots_and_the_approval_command`, declared apart from the logic that reads them.
    fn the_queue_names_review_work_roots_and_the_approval_command_cases() -> Vec<&'static str>
    {
        return vec!["a", "b"];
    }
    #[test]
    fn a_fully_shadowed_package_names_the_winner_that_hides_it()
    {
        let shadowed = vec![
            ShadowedMod {
                mod_id: "old_patch".to_string(),
                provided: SAMPLE_PROVIDED,
                winner: "patch_v2".to_string(),
                won_by_winner: SAMPLE_PROVIDED,
            },
            ShadowedMod {
                mod_id: "other".to_string(),
                provided: 1,
                winner: "winner".to_string(),
                won_by_winner: 1,
            },
        ];
        assert_eq!(
            shadowed_winner(&shadowed, "old_patch").as_deref(),
            Some("patch_v2")
        );
        assert_eq!(shadowed_winner(&shadowed, "not_shadowed"), None);
    }
}
