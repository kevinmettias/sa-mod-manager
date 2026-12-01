use crate::prelude::*;

#[derive(Clone, Debug, Serialize)]
pub(crate) struct CompatFinding
{
    pub(crate) rule: String,
    pub(crate) severity: String,
    pub(crate) message: String,
    pub(crate) evidence: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct ProviderInfo
{
    pub(crate) mod_id: String,
    pub(crate) load_order: i32,
    pub(crate) modloader_folder: Option<String>,
    pub(crate) modloader_priority: Option<i32>,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct ExplainedTarget
{
    pub(crate) target: String,
    pub(crate) category: String,
    pub(crate) providers: Vec<ProviderInfo>,
    pub(crate) winner: String,
    pub(crate) mergeable: bool,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct Explanation
{
    pub(crate) query: String,
    pub(crate) profile: String,
    pub(crate) matches: Vec<ExplainedTarget>,
}

/// SA-specific semantic checks that are not simple file collisions.
pub(crate) fn check_profile_compat(
    game_root: &Path,
    profile_name: &str,
) -> Result<Vec<CompatFinding>, AppError>
{
    let ids = profile_ids(game_root, profile_name)?;
    let mut findings = Vec::new();
    if ids.contains("storyline_improvement-2952-v1-1766614258")
        && ids.contains("proper_fixes_for_rosa_evolved")
    {
        findings.push(CompatFinding {
            rule: "storyline-proper-fixes".to_string(),
            severity: "error".to_string(),
            message: "Storyline Improvement and Proper Fixes both replace the mission script; do not enable both."
                .to_string(),
            evidence: vec![
                "Storyline replaces main.scm/script.img".to_string(),
                "Proper Fixes is built for the original mission script".to_string(),
            ],
        });
    }
    if ids.contains("immersive_weapons_pack-2888-2-1-1773709759")
        && ids.contains("rosa_evolved_june")
    {
        let rosa_weapon_present = collect_files_recursive(
            &state_directory(game_root)
                .join("library")
                .join("rosa_evolved_june")
                .join("source"),
        )
        .map(|files| {
            files
                .iter()
                .any(|path| path.file_name().and_then(OsStr::to_str) == Some("weapon.dat"))
        })
        .unwrap_or(false);
        let ini = read_capped(&game_root.join("modloader").join("modloader.ini"), MAX_CONTROL_FILE_BYTES)
            .unwrap_or_default();
        if rosa_weapon_present && !ini.to_ascii_lowercase().contains("weapon.dat")
        {
            findings.push(CompatFinding {
                rule: "immersive-weapons-rosa-weapon-dat".to_string(),
                severity: "warning".to_string(),
                message: "Immersive Weapons requires RoSA's weapon.dat to be ignored/removed."
                    .to_string(),
                evidence: vec!["modloader.ini has no weapon.dat IgnoreFiles entry".to_string()],
            });
        }
    }
    if ids.contains("proper_fixes_for_rosa_evolved") && !ids.contains("rosa_evolved_june")
    {
        findings.push(CompatFinding {
            rule: "proper-fixes-rosa-without-rosa".to_string(),
            severity: "warning".to_string(),
            message: "The RoSA-adapted Proper Fixes is enabled without RoSA Evolved."
                .to_string(),
            evidence: vec!["Use the standard Proper Fixes for a non-RoSA profile".to_string()],
        });
    }
    if let Some(priorities) = read_modloader_priorities(game_root)
    {
        let proper = priorities.by_folder.get("proper fixes");
        let rosa = priorities.by_folder.get("rosa project evolved");
        if let (Some(proper), Some(rosa)) = (proper, rosa)
            && proper <= rosa
        {
            findings.push(CompatFinding {
                rule: "proper-fixes-priority-above-rosa".to_string(),
                severity: "error".to_string(),
                message: "Proper Fixes must have higher ModLoader priority than RoSA Evolved."
                    .to_string(),
                evidence: vec![format!("Proper Fixes={proper}, RoSA={rosa}")],
            });
        }
    }
    if ids.contains("first_person_mod_fixed")
    {
        findings.push(CompatFinding {
            rule: "first-person-direct-root".to_string(),
            severity: "info".to_string(),
            message: "First Person is installed directly into the game root; it is not ModLoader-compatible."
                .to_string(),
            evidence: vec!["See First Person readme".to_string()],
        });
    }
    if ids.contains("hd_carl_johnson_main_file-2483-latest-1584399292")
    {
        findings.push(CompatFinding {
            rule: "hd-cj-direct-player-img".to_string(),
            severity: "info".to_string(),
            message: "HD Carl Johnson replaces models/player.img and several data/text files directly."
                .to_string(),
            evidence: vec!["Run backups are required before switching CJ packs".to_string()],
        });
    }
    return Ok(findings);
}

/// Explain every content target that matches `query`, in load order, including
/// the ModLoader priority for sandboxed folders.
pub(crate) fn explain_target(
    game_root: &Path,
    profile_name: &str,
    query: &str,
) -> Result<Explanation, AppError>
{
    let mods = indexed_mods(game_root, profile_name)?;
    let index = build_content_index(&mods);
    let priorities = read_modloader_priorities(game_root);
    let normalized = normalize_path(query.trim()).to_ascii_lowercase();
    let mut matches = Vec::new();
    for entry in &index.entries
    {
        let target = entry.target.to_ascii_lowercase();
        let basename = target.rsplit('/').next().unwrap_or(&target);
        if target != normalized && !target.ends_with(&normalized) && basename != normalized
        {
            continue;
        }
        let providers = entry
            .providers
            .iter()
            .map(|provider| {
                let load_order = mods
                    .iter()
                    .position(|indexed| &indexed.id == provider)
                    .map(|position| position as i32)
                    .unwrap_or(-1);
                let folder = modloader_folder_for_target(&entry.target);
                let priority = folder
                    .as_deref()
                    .and_then(|folder| priorities.as_ref().map(|p| p.for_folder(folder)));
                return ProviderInfo {
                    mod_id: provider.clone(),
                    load_order,
                    modloader_folder: folder,
                    modloader_priority: priority,
                };
            })
            .collect();
        matches.push(ExplainedTarget {
            target: entry.target.clone(),
            category: format!("{:?}", entry.category),
            providers,
            winner: entry.winner().to_string(),
            mergeable: is_mergeable_game_resource_file(&entry.target),
        });
    }
    matches.sort_by(|left, right| left.target.cmp(&right.target));
    return Ok(Explanation {
        query: query.to_string(),
        profile: profile_name.to_string(),
        matches,
    });
}

fn profile_ids(game_root: &Path, profile_name: &str) -> Result<BTreeSet<String>, AppError>
{
    let path = state_directory(game_root)
        .join("profiles")
        .join(format!("{profile_name}.json"));
    let profile = read_profile_json(&path)?;
    return Ok(profile
        .mods
        .iter()
        .filter(|entry| entry.enabled)
        .map(|entry| entry.id.clone())
        .collect());
}

fn indexed_mods(game_root: &Path, profile_name: &str) -> Result<Vec<IndexedMod>, AppError>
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
    let mut indexed = Vec::new();
    for entry in profile.mods
    {
        let config = read_mod_config_json(&entry.config)?;
        let roots = effective_install_roots(&config.install_roots, &entry.root_overrides);
        let source_root = config
            .source_root
            .clone()
            .unwrap_or_else(|| config.package.clone());
        indexed.push(IndexedMod {
            id: config.id,
            source_root,
            roots,
        });
    }
    return Ok(indexed);
}

fn modloader_folder_for_target(target: &str) -> Option<String>
{
    let mut segments = target.split('/');
    if !segments.next()?.eq_ignore_ascii_case("modloader")
    {
        return None;
    }
    let folder = segments.next()?;
    if folder.is_empty() || folder.starts_with('.')
    {
        return None;
    }
    return Some(folder.to_string());
}
