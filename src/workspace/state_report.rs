// check-test-coverage: allow-untested The tests in this file exercise these units and are named for the behavior they guarantee, not for each function they touch.
use crate::prelude::*;

#[derive(Clone, Debug, Serialize)]
pub(crate) struct StateMod
{
    pub(crate) id: String,
    pub(crate) enabled: bool,
    pub(crate) load_order: i32,
    pub(crate) targets: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) package_metadata: Vec<PackageMetadata>,
    /// Files requiring an external tool; each is a manual step.
    #[serde(default)]
    pub(crate) manual_steps: usize,
    /// Detected option groups; their content is installed only when chosen.
    #[serde(default)]
    pub(crate) option_groups: usize,
    /// Readme load-after constraints the solver consumes.
    #[serde(default)]
    pub(crate) readme_constraints: usize,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct StateReport
{
    pub(crate) version: u32,
    pub(crate) game_root: String,
    pub(crate) adapter: Option<String>,
    pub(crate) profile: String,
    pub(crate) mods: Vec<StateMod>,
    pub(crate) priorities: BTreeMap<String, i32>,
    pub(crate) bootstrap_errors: usize,
    pub(crate) bootstrap_warnings: usize,
    pub(crate) latest_journal: Option<String>,
    pub(crate) last_run: Option<RunOutcome>,
    pub(crate) saves: Vec<serde_json::Value>,
    pub(crate) restores: Vec<serde_json::Value>,
    pub(crate) doctor_errors: usize,
    pub(crate) doctor_warnings: usize,
    pub(crate) doctor_infos: usize,
    pub(crate) preflight_blockers: Vec<String>,
    pub(crate) preflight_warnings: Vec<String>,
    pub(crate) conflicts: usize,
    /// Shared targets a run never copies (the game executable, a loader proxy,
    /// save data), part of `conflicts` but not functional overrides.
    pub(crate) protected_conflicts: usize,
    /// Documentation-only shared targets, part of `conflicts` too.
    pub(crate) documentation_conflicts: usize,
    /// Profile patch targets and their line/key operations applied after copies.
    pub(crate) patch_targets: usize,
    pub(crate) patch_operations: usize,
    pub(crate) dependencies: Vec<serde_json::Value>,
    pub(crate) baseline: Option<serde_json::Value>,
    pub(crate) trash_batches: usize,
    pub(crate) trash_bytes: u64,
    pub(crate) state_backups: usize,
    pub(crate) state_backup_bytes: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) last_state_backup: Option<String>,
}

pub(crate) fn collect_state_report(game_root: &Path) -> Result<StateReport, AppError>
{
    let context = crate::game::GameContext::resolve(game_root);
    let adapter = context.game_identity();
    let profile = read_active_profile(game_root);
    let profile_path = state_directory(game_root)
        .join("profiles")
        .join(format!("{profile}.json"));
    let mut mods = Vec::new();
    let mut patch_targets = 0usize;
    let mut patch_operations = 0usize;
    if let Ok(profile_json) = read_profile_json(&profile_path)
    {
        if let Some(patches) = profile_json
            .extra
            .get("patches")
            .and_then(serde_json::Value::as_object)
        {
            patch_targets = patches.len();
            patch_operations = patches
                .values()
                .map(|operations| operations.as_array().map(Vec::len).unwrap_or(0))
                .sum();
        }
        for entry in profile_json.mods
        {
            let config = read_mod_config_json(&entry.config).ok();
            let targets = config
                .as_ref()
                .map(|config| {
                    config
                        .install_roots
                        .iter()
                        .filter(|root| root.enabled)
                        .map(|root| format!("{} -> {}", root.source, root.target))
                        .collect()
                })
                .unwrap_or_default();
            mods.push(StateMod {
                id: entry.id,
                enabled: entry.enabled,
                load_order: entry.load_order,
                targets,
                package_metadata: config
                    .as_ref()
                    .map(|config| config.package_metadata.clone())
                    .unwrap_or_default(),
                manual_steps: config
                    .as_ref()
                    .map(|config| config.manual_payloads.len())
                    .unwrap_or(0),
                option_groups: config
                    .as_ref()
                    .map(|config| config.available_options.len())
                    .unwrap_or(0),
                readme_constraints: config
                    .as_ref()
                    .map(|config| config.readme_order.len())
                    .unwrap_or(0),
            });
        }
    }
    mods.sort_by(|left, right| {
        left.load_order
            .cmp(&right.load_order)
            .then_with(|| left.id.cmp(&right.id))
    });
    // ModLoader priorities and the dependency catalog describe the SA runtime
    // layout; reporting them for another adapter would be misleading.
    let sa_layout = context.has_modloader_runtime()
        || (context.install.is_none() && context.external_packages.is_empty());
    let priorities = if sa_layout
    {
        read_modloader_priorities(game_root)
            .map(|priorities| priorities.by_folder)
            .unwrap_or_default()
    }
    else
    {
        BTreeMap::new()
    };
    let bootstrap = collect_bootstrap_report(game_root);
    let doctor = collect_doctor_report(game_root)?;
    let preflight = preflight_profile(game_root, &profile, ForceMode::Unforced).unwrap_or_default();
    let conflicts = super::compat::collect_profile_conflicts(game_root, &profile).unwrap_or_default();
    let conflict_total = conflicts.len();
    let protected_conflicts = conflicts
        .iter()
        .filter(|conflict| conflict.protected.is_some())
        .count();
    let documentation_conflicts = conflicts
        .iter()
        .filter(|conflict| conflict.documentation)
        .count();
    let dependencies = if sa_layout
    {
        super::dependencies::collect_dependency_status(game_root)
            .into_iter()
            .filter_map(|status| serde_json::to_value(status).ok())
            .collect()
    }
    else
    {
        Vec::new()
    };
    let baseline = super::baseline::diff_baseline(game_root)
        .ok()
        .flatten()
        .and_then(|diff| serde_json::to_value(diff).ok());
    let (trash_batches, trash_bytes) = super::trash::list_trash(game_root)
        .map(|batches| {
            (
                batches.len(),
                batches.iter().map(|batch| batch.bytes).sum::<u64>(),
            )
        })
        .unwrap_or((0, 0));
    let state_backups = super::state_backup::list_state_backups(
        super::state_backup::StateBackupTarget::Game(game_root),
    )
    .unwrap_or_default();
    let state_backup_count = state_backups.len();
    let state_backup_bytes = state_backups.iter().map(|backup| backup.bytes).sum();
    let last_state_backup = state_backups.first().map(|backup| backup.id.clone());
    return Ok(StateReport {
        version: 1,
        game_root: game_root.display().to_string(),
        adapter,
        profile,
        mods,
        priorities,
        bootstrap_errors: bootstrap.errors,
        bootstrap_warnings: bootstrap.warnings,
        latest_journal: doctor.latest_journal,
        last_run: doctor.last_run,
        saves: save_history(game_root),
        restores: restore_history(game_root),
        doctor_errors: doctor.summary.errors,
        doctor_warnings: doctor.summary.warnings,
        doctor_infos: doctor.summary.infos,
        preflight_blockers: preflight.blockers,
        preflight_warnings: preflight.warnings,
        conflicts: conflict_total,
        protected_conflicts,
        documentation_conflicts,
        patch_targets,
        patch_operations,
        dependencies,
        baseline,
        trash_batches,
        trash_bytes,
        state_backups: state_backup_count,
        state_backup_bytes,
        last_state_backup,
    });
}

pub(crate) fn render_state_report_markdown(report: &StateReport) -> String
{
    let mut out = String::new();
    out.push_str("# Game state report\n\n");
    out.push_str(&format!("- Game root: `{}`\n", report.game_root));
    out.push_str(&format!(
        "- Adapter: `{}`\n",
        report.adapter.as_deref().unwrap_or("(unknown)")
    ));
    out.push_str(&format!("- Profile: `{}`\n", report.profile));
    out.push_str(&format!(
        "- Bootstrap: {} error(s), {} warning(s)\n",
        report.bootstrap_errors, report.bootstrap_warnings
    ));
    out.push_str(&format!(
        "- Doctor: {} error(s), {} warning(s), {} info(s)\n",
        report.doctor_errors, report.doctor_warnings, report.doctor_infos
    ));
    out.push_str(&format!(
        "- Preflight: {} blocker(s), {} warning(s)\n",
        report.preflight_blockers.len(),
        report.preflight_warnings.len()
    ));
    out.push_str(&format!(
        "- File conflicts: {} ({} protected, {} documentation-only)\n",
        report.conflicts, report.protected_conflicts, report.documentation_conflicts
    ));
    out.push_str(&format!(
        "- Profile patches: {} target(s), {} operation(s)\n",
        report.patch_targets, report.patch_operations
    ));
    out.push_str(&format!(
        "- Trash: {} batch(es), {}\n",
        report.trash_batches,
        human_bytes(report.trash_bytes)
    ));
    out.push_str(&format!(
        "- Control-state backups: {} snapshot(s), {}{}\n",
        report.state_backups,
        human_bytes(report.state_backup_bytes),
        report
            .last_state_backup
            .as_deref()
            .map(|id| format!(", latest {id}"))
            .unwrap_or_default()
    ));
    if let Some(baseline) = &report.baseline
    {
        let clean = baseline
            .get("changed")
            .and_then(serde_json::Value::as_array)
            .map(Vec::is_empty)
            .unwrap_or(true)
            && baseline
                .get("missing")
                .and_then(serde_json::Value::as_array)
                .map(Vec::is_empty)
                .unwrap_or(true);
        out.push_str(&format!(
            "- Baseline: {}\n",
            if clean { "clean" } else { "drifted" }
        ));
    }
    if let Some(journal) = &report.latest_journal
    {
        out.push_str(&format!("- Latest journal: `{journal}`\n"));
    }
    out.push_str(
        "\n## Mods\n\n| Order | Mod | Enabled | Targets | Declared metadata | Manual steps | Options | Readme rules |\n|---|---|---|---|---|---|---|---|\n",
    );
    for module in &report.mods
    {
        let metadata = module
            .package_metadata
            .iter()
            .map(|entry| {
                format!(
                    "{}:{}",
                    entry.format,
                    entry.id.as_deref().unwrap_or("unknown")
                )
            })
            .collect::<Vec<_>>()
            .join("<br>");
        out.push_str(&format!(
            "| {} | `{}` | {} | {} | {} | {} | {} | {} |\n",
            module.load_order,
            module.id,
            if module.enabled { "yes" } else { "no" },
            module.targets.join("<br>"),
            metadata,
            module.manual_steps,
            module.option_groups,
            module.readme_constraints
        ));
    }
    if !report.priorities.is_empty()
    {
        let loader_label = crate::model::ContentCategory::viewer_label(
            ContentViewerKind::LoaderFolders,
            "Loader",
        );
        out.push_str(&format!("\n## {loader_label} priorities\n\n| Folder | Priority |\n|---|---|\n"));
        for (folder, priority) in &report.priorities
        {
            out.push_str(&format!("| `{folder}` | {priority} |\n"));
        }
    }
    if !report.preflight_blockers.is_empty()
    {
        out.push_str("\n## Preflight blockers\n\n");
        for blocker in &report.preflight_blockers
        {
            out.push_str(&format!("- {blocker}\n"));
        }
    }
    if !report.dependencies.is_empty()
    {
        out.push_str("\n## Dependencies\n\n");
        for dependency in &report.dependencies
        {
            let id = dependency
                .get("id")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("?");
            let found = dependency
                .get("found")
                .and_then(serde_json::Value::as_bool)
                .unwrap_or(false);
            out.push_str(&format!(
                "- `{id}`: {}\n",
                if found { "present" } else { "missing" }
            ));
        }
    }
    if !report.saves.is_empty()
    {
        out.push_str("\n## Save provenance\n\n");
        for record in &report.saves
        {
            out.push_str(&format!("- `{record}`\n"));
        }
    }
    return out;
}

#[cfg(test)]
mod tests
{
    use super::*;

    /// Fixture values: the state report under judgment is what these name.
    const SAMPLE_LOAD_ORDER: i32 = 10;
    const SAMPLE_MANUAL_STEPS: usize = 2;
    const SAMPLE_OPTION_GROUPS: usize = 3;
    const SAMPLE_PRIORITY: i32 = 50;
    const SAMPLE_CONFLICTS: usize = 4;
    const SAMPLE_DOCUMENTATION_CONFLICTS: usize = 2;
    const SAMPLE_PATCH_TARGETS: usize = 2;
    const SAMPLE_PATCH_OPERATIONS: usize = 5;

    #[test]
    fn non_sa_adapters_omit_sa_catalog_sections()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-state-iv-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).expect("create fixture");
        fs::write(root.join("GTAIV.exe"), b"exe").expect("write fixture");
        ensure_state(&root).expect("create state");

        let report = collect_state_report(&root).expect("state report");
        assert_eq!(report.adapter.as_deref(), Some("gta-iv"));
        // ModLoader priorities and the SA dependency catalog do not apply.
        assert!(report.priorities.is_empty());
        assert!(report.dependencies.is_empty());
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn state_report_renders_a_markdown_table()
    {
        let report = StateReport {
            version: 1,
            game_root: "G".to_string(),
            adapter: Some("gta-sa".to_string()),
            profile: "default".to_string(),
            mods: vec![StateMod {
                id: "example".to_string(),
                enabled: true,
                load_order: SAMPLE_LOAD_ORDER,
                targets: vec!["source -> modloader/example".to_string()],
                package_metadata: Vec::new(),
                manual_steps: SAMPLE_MANUAL_STEPS,
                option_groups: SAMPLE_OPTION_GROUPS,
                readme_constraints: 1,
            }],
            priorities: BTreeMap::from([("Example".to_string(), SAMPLE_PRIORITY)]),
            bootstrap_errors: 0,
            bootstrap_warnings: 1,
            latest_journal: None,
            last_run: None,
            saves: Vec::new(),
            restores: Vec::new(),
            doctor_errors: 0,
            doctor_warnings: 0,
            doctor_infos: 0,
            preflight_blockers: Vec::new(),
            preflight_warnings: Vec::new(),
            conflicts: SAMPLE_CONFLICTS,
            protected_conflicts: 1,
            documentation_conflicts: SAMPLE_DOCUMENTATION_CONFLICTS,
            patch_targets: SAMPLE_PATCH_TARGETS,
            patch_operations: SAMPLE_PATCH_OPERATIONS,
            dependencies: Vec::new(),
            baseline: None,
            trash_batches: 0,
            trash_bytes: 0,
            state_backups: 0,
            state_backup_bytes: 0,
            last_state_backup: None,
        };
        let text = render_state_report_markdown(&report);
        assert!(text.contains("| 10 | `example` | yes |"));
        assert!(text.contains("| 2 | 3 | 1 |"), "manual/options/readme columns");
        assert!(text.contains("File conflicts: 4 (1 protected, 2 documentation-only)"));
        assert!(text.contains("Profile patches: 2 target(s), 5 operation(s)"));
        assert!(text.contains("| `Example` | 50 |"));
    }
}
