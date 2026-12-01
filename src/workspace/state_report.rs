use crate::prelude::*;

#[derive(Clone, Debug, Serialize)]
pub(crate) struct StateMod
{
    pub(crate) id: String,
    pub(crate) enabled: bool,
    pub(crate) load_order: i32,
    pub(crate) targets: Vec<String>,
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
}

pub(crate) fn collect_state_report(game_root: &Path) -> Result<StateReport, AppError>
{
    let adapter = discover_install_at(game_root).map(|install| install.adapter.as_str().to_string());
    let profile = read_active_profile(game_root);
    let profile_path = state_directory(game_root)
        .join("profiles")
        .join(format!("{profile}.json"));
    let mut mods = Vec::new();
    if let Ok(profile_json) = read_profile_json(&profile_path)
    {
        for entry in profile_json.mods
        {
            let targets = read_mod_config_json(&entry.config)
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
            });
        }
    }
    mods.sort_by(|left, right| {
        left.load_order
            .cmp(&right.load_order)
            .then_with(|| left.id.cmp(&right.id))
    });
    let priorities = read_modloader_priorities(game_root)
        .map(|priorities| priorities.by_folder)
        .unwrap_or_default();
    let bootstrap = collect_bootstrap_report(game_root);
    let doctor = collect_doctor_report(game_root)?;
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
    if let Some(journal) = &report.latest_journal
    {
        out.push_str(&format!("- Latest journal: `{journal}`\n"));
    }
    out.push_str("\n## Mods\n\n| Order | Mod | Enabled | Targets |\n|---|---|---|---|\n");
    for module in &report.mods
    {
        out.push_str(&format!(
            "| {} | `{}` | {} | {} |\n",
            module.load_order,
            module.id,
            if module.enabled { "yes" } else { "no" },
            module.targets.join("<br>")
        ));
    }
    if !report.priorities.is_empty()
    {
        out.push_str("\n## ModLoader priorities\n\n| Folder | Priority |\n|---|---|\n");
        for (folder, priority) in &report.priorities
        {
            out.push_str(&format!("| `{folder}` | {priority} |\n"));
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
                load_order: 10,
                targets: vec!["source -> modloader/example".to_string()],
            }],
            priorities: BTreeMap::from([("Example".to_string(), 50)]),
            bootstrap_errors: 0,
            bootstrap_warnings: 1,
            latest_journal: None,
            last_run: None,
            saves: Vec::new(),
        };
        let text = render_state_report_markdown(&report);
        assert!(text.contains("| 10 | `example` | yes |"));
        assert!(text.contains("| `Example` | 50 |"));
    }
}
