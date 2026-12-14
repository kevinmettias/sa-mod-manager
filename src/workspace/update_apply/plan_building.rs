//! Builds a reviewable update plan from the confirmed update checks, pulling in required dependencies.

use super::super::update_check::{UpdateCheckItem, check_updates};
use super::{GameCompatStatus, Path, BTreeMap, UpdatePlanItem, state_directory, safe_name, read_mod_config_json, UpdatePlan, AppError, ensure_state, read_profile_json, read_game_version_info, evaluate_mod_game_compat, human_bytes, claim_record_id, plans_root, unix_now, write_update_plan};

/// Whether a plan item was chosen directly or pulled in as a dependency.
#[derive(Clone, Copy)]
pub(super) enum UpdateItemOrigin
{
    Direct,
    Dependency,
}

impl UpdateItemOrigin
{
    pub(super) fn is_dependency(self) -> bool
    {
        return matches!(self, UpdateItemOrigin::Dependency);
    }
}

pub(super) fn compatibility_label(status: GameCompatStatus) -> String
{
    return match status
    {
        GameCompatStatus::Compatible => "compatible",
        GameCompatStatus::ExplicitIncompatible => "explicit-incompatible",
        GameCompatStatus::Unknown => "unknown",
        GameCompatStatus::NotDeclared => "not-declared",
    }
    .to_string();
}

/// Add a mod's required dependencies to the selected update items.
pub(super) fn add_required_dependencies(
    game_root: &Path,
    mod_id: &str,
    available: &BTreeMap<String, UpdateCheckItem>,
    selected: &mut BTreeMap<String, UpdatePlanItem>,
)
{
    let config_path = state_directory(game_root)
        .join("mods")
        .join(safe_name(mod_id))
        .join("mod.json");
    let Ok(config) = read_mod_config_json(&config_path) else {
        return;
    };
    for dependency in super::super::update_check::required_dependency_ids(&config)
    {
        let Some(dependency_item) = available.get(&dependency) else {
            continue;
        };
        let entry = selected
            .entry(dependency.clone())
            .or_insert_with(|| item_from_check(dependency_item, UpdateItemOrigin::Dependency));
        entry.is_dependency = true;
        if !entry.dependency_of.contains(&mod_id.to_string())
        {
            entry.dependency_of.push(mod_id.to_string());
        }
    }
}

pub(super) fn item_from_check(item: &UpdateCheckItem, origin: UpdateItemOrigin) -> UpdatePlanItem
{
    return UpdatePlanItem {
        mod_id: item.mod_id.clone(),
        from_version: item.current_version.clone(),
        to_version: item.latest_version.clone(),
        source_kind: item.source_kind.clone(),
        page_url: item.page_url.clone(),
        include: true,
        is_dependency: origin.is_dependency(),
        dependency_of: Vec::new(),
        confidence: item.confidence,
        download: item.download.clone(),
        compatibility: None,
    };
}

/// Build a reviewable update plan from confirmed manual sources. A single-mod
/// plan includes its out-of-date dependencies unless disabled; a library-wide
/// plan includes every mod with an available update.
/// What an update plan covers.
pub(crate) struct UpdatePlanRequest<'a>
{
    pub(crate) game_root: &'a Path,
    pub(crate) profile_name: &'a str,
    pub(crate) mod_id: Option<&'a str>,
    pub(crate) include_dependencies: bool,
    pub(crate) profile_only: bool,
}

pub(crate) fn build_update_plan(
    request: UpdatePlanRequest<'_>,
) -> Result<UpdatePlan, AppError>
{
    let UpdatePlanRequest {
        game_root,
        profile_name,
        mod_id,
        include_dependencies,
        profile_only,
    } = request;
    ensure_state(game_root)?;
    let report = check_updates(game_root)?;
    let mut available: BTreeMap<String, UpdateCheckItem> = BTreeMap::new();
    for item in report.items
    {
        if item.status == "update-available"
        {
            available.insert(item.mod_id.clone(), item);
        }
    }
    if profile_only
    {
        let profile_path = state_directory(game_root)
            .join("profiles")
            .join(format!("{}.json", safe_name(profile_name)));
        let profile = read_profile_json(&profile_path).map_err(|err| {
            AppError::Usage(format!(
                "profile `{profile_name}` is not readable: {err}"
            ))
        })?;
        let enabled: std::collections::BTreeSet<String> = profile
            .mods
            .iter()
            .filter(|entry| entry.enabled)
            .map(|entry| entry.id.clone())
            .collect();
        available.retain(|id, _| enabled.contains(id));
    }
    let mut selected: BTreeMap<String, UpdatePlanItem> = BTreeMap::new();
    let mut notes = Vec::new();
    if let Some(mod_id) = mod_id
    {
        let Some(item) = available.get(mod_id) else {
            return Err(AppError::Usage(format!(
                "mod `{mod_id}` has no available confirmed update; run `update check`"
            )));
        };
        let item_from_check_value_2 = item_from_check(item, UpdateItemOrigin::Direct);
        selected.insert(mod_id.to_string(), item_from_check_value_2);
        if include_dependencies
        {
            add_required_dependencies(game_root, mod_id, &available, &mut selected);
        }
    }
    else
    {
        for (id, item) in &available
        {
            let item_from_check_value = item_from_check(item, UpdateItemOrigin::Direct);
            selected.insert(id.clone(), item_from_check_value);
        }
    }
    // Dependencies first, then stable by id.
    let mut items: Vec<UpdatePlanItem> = selected.into_values().collect();
    items.sort_by(|left, right| {
        right
            .is_dependency
            .cmp(&left.is_dependency)
            .then_with(|| left.mod_id.cmp(&right.mod_id))
    });
    // Review-plan context: each mod's compatibility with the installed game and
    // the known download footprint.
    if let Some(info) = read_game_version_info(game_root).ok().flatten()
    {
        let mut incompatible = Vec::new();
        for item in items.iter_mut()
        {
            let config_path = state_directory(game_root)
                .join("mods")
                .join(safe_name(&item.mod_id))
                .join("mod.json");
            let Ok(config) = read_mod_config_json(&config_path) else {
                continue;
            };
            let evaluation = evaluate_mod_game_compat(&config, &info);
            if evaluation.status == GameCompatStatus::ExplicitIncompatible
            {
                incompatible.push(item.mod_id.clone());
            }
            item.compatibility = Some(compatibility_label(evaluation.status));
        }
        if !incompatible.is_empty()
        {
            notes.push(format!(
                "explicitly incompatible with the installed game: {}",
                incompatible.join(", ")
            ));
        }
    }
    let download_bytes: u64 = items.iter().filter_map(|item| item.download.size).sum();
    if download_bytes > 0
    {
        notes.push(format!("provider downloads: {}", human_bytes(download_bytes)));
    }
    let manual_downloads = items
        .iter()
        .filter(|item| item.download.size.is_none())
        .count();
    if manual_downloads > 0
    {
        notes.push(format!(
            "{manual_downloads} update(s) have no known download size; some may need a manual \
             download or a local archive"
        ));
    }
    if items.is_empty()
    {
        notes.push("no confirmed updates are available".to_string());
    }
    let plan_id = claim_record_id(&plans_root(game_root), "update")?;
    let plan = UpdatePlan {
        version: 1,
        plan_id,
        created_unix: unix_now(),
        profile: profile_name.to_string(),
        items,
        skipped: report.skipped,
        notes,
    };
    write_update_plan(game_root, &plan)?;
    return Ok(plan);
}
