//! Finding a game's save folder: the Documents, `LocalAppData` and Steam cloud candidates, ordered with the EFLC preference.

use super::{log_warn, Path, PathBuf, AppError, SaveRules, SaveSpec, scan_saves_for_rules, DocumentHomes, env, BTreeSet, fs};

/// A game's save folders as owned data, so compiled adapters and package
/// `saves` specifications share one candidate builder.
struct OwnedLocations
{
    documents_folders: Vec<Vec<String>>,
    local_app_data_folder: Option<Vec<String>>,
    steam_app_id: Option<String>,
}

impl OwnedLocations
{
    fn from_spec(spec: &SaveSpec) -> Self
    {
        return Self {
            documents_folders: spec.documents_folders.clone(),
            local_app_data_folder: spec.local_app_data_folder.clone(),
            steam_app_id: spec.steam_app_id.clone(),
        };
    }
}

/// Find the save root a resolved save policy names (or `explicit` when set).
pub(crate) fn discover_save_root_for_policy(
    policy: &crate::prelude::ResolvedSavePolicy,
    explicit: Option<&Path>,
) -> Result<PathBuf, AppError>
{
    if let Some(root) = explicit
    {
        return Ok(root.to_path_buf());
    }
    let Some(rules) = policy.save_rules() else
    {
        return Err(AppError::Usage(
            "no save rules resolved for this game; load its package or pass --save-root"
                .to_string(),
        ));
    };
    return discover_save_root_for_rules(&rules, None, None);
}

/// Find the save root for resolved save rules (a compiled adapter or an
/// external package's specification). Explicit wins; otherwise the first
/// existing candidate that already holds saves, else the first existing one.
pub(crate) fn discover_save_root_for_rules(
    rules: &SaveRules,
    variant: Option<&str>,
    explicit: Option<&Path>,
) -> Result<PathBuf, AppError>
{
    if let Some(root) = explicit
    {
        return Ok(root.to_path_buf());
    }
    let homes = DocumentHomes::current();
    let own = variant_save_candidates_for_rules(Some(rules), variant, &homes);
    let custom = match rules
    {
        SaveRules::Package(spec) =>
        {
            match &spec.strategy
            {
                Some(crate::game::SaveStrategy::Custom(strategy_text)) =>
                {
                    let strategy_id = crate::model::StrategyId::parse(strategy_text).map_err(|reason| {
                        return AppError::Usage(format!("saves strategy `{strategy_text}`: {reason}"));
                    })?;
                    let catalogs = crate::capabilities::PackageCatalogs::from_platform();
                    let plugin = crate::capabilities::global_strategy_plugin(
                        crate::model::StrategyConcern::Saves,
                        &strategy_id,
                        &catalogs,
                    )?
                    .ok_or_else(|| {
                        return AppError::Usage(format!(
                            "saves strategy `{strategy_id}` has no plugin declared for the saves concern"
                        ));
                    })?;
                    Some((plugin, strategy_id))
                }
                _ => None,
            }
        }
    };
    let own_count = own.len();
    let mut candidates = own;
    candidates.extend(save_root_candidates_for_rules_from(Some(rules), &homes));
    let mut seen: BTreeSet<String> = BTreeSet::new();
    candidates.retain(|path| {
        seen.insert(
            path.to_string_lossy()
                .replace('\\', "/")
                .to_ascii_lowercase(),
        )
    });
    if let Some((plugin, strategy_id)) = custom
    {
        let offered: Vec<super::SaveRootCandidate> = candidates
            .iter()
            .map(|path| {
                let exists = path.is_dir();
                let save_count = if exists
                {
                    scan_saves_for_rules(path, Some(rules))
                        .map(|saves| return saves.len())
                        .unwrap_or(0)
                }
                else
                {
                    0
                };
                return super::SaveRootCandidate {
                    path: path.clone(),
                    exists,
                    save_count,
                };
            })
            .collect();
        return super::select_save_root_with_plugin(&plugin, &strategy_id, &offered);
    }
    let own_with_saves: Vec<&PathBuf> = candidates
        .iter()
        .take(own_count)
        .filter(|candidate| {
            return candidate.is_dir()
                && scan_saves_for_rules(candidate, Some(rules))
                    .is_ok_and(|saves| return !saves.is_empty());
        })
        .collect();
    if let Some(first) = own_with_saves.first()
    {
        if own_with_saves.len() > 1
        {
            log_warn!(
                "several save folders for the selected variant contain saves ({}); using {} — set save_root to choose",
                own_with_saves
                    .iter()
                    .map(|path| path.display().to_string())
                    .collect::<Vec<_>>()
                    .join(", "),
                first.display()
            );
        }
        return Ok((*first).clone());
    }
    let with_saves: Vec<&PathBuf> = candidates
        .iter()
        .filter(|candidate| candidate.is_dir())
        .filter(|candidate| {
            scan_saves_for_rules(candidate, Some(rules))
                .map(|saves| !saves.is_empty())
                .unwrap_or(false)
        })
        .collect();
    if let Some(first) = with_saves.first()
    {
        if with_saves.len() > 1
        {
            log_warn!(
                "several save folders contain saves ({}); using {} — set save_root to choose",
                with_saves
                    .iter()
                    .map(|path| path.display().to_string())
                    .collect::<Vec<_>>()
                    .join(", "),
                first.display()
            );
        }
        return Ok((*first).clone());
    }
    if let Some(existing) = candidates.iter().find(|candidate| candidate.is_dir())
    {
        return Ok(existing.clone());
    }
    return Err(AppError::Usage(
        "could not find the game's save folder (the game may not have been launched yet); set save_root in the config or pass --save-root"
            .to_string(),
    ));
}

/// Candidate save folders for resolved rules. No rules means no game is
/// resolved (or a package declares none): there are no folders to guess at,
/// and the user supplies `save_root` explicitly.
pub(super) fn save_root_candidates_for_rules_from(
    rules: Option<&SaveRules>,
    homes: &DocumentHomes,
) -> Vec<PathBuf>
{
    let Some(SaveRules::Package(spec)) = rules else
    {
        return Vec::new();
    };
    let locations = OwnedLocations::from_spec(spec);
    return candidates_from_locations(&locations, homes);
}

fn candidates_from_locations(locations: &OwnedLocations, homes: &DocumentHomes) -> Vec<PathBuf>
{
    let mut candidates = Vec::new();
    let documents = homes.documents();
    for folder in &locations.documents_folders
    {
        for home in &documents
        {
            let mut path = home.clone();
            for segment in folder
            {
                path = path.join(segment);
            }
            candidates.push(path);
        }
    }
    if let Some(folder) = &locations.local_app_data_folder
        && let Some(local) = env::var_os("LOCALAPPDATA")
    {
        // Preferred over the Documents fallback.
        let mut path = PathBuf::from(local);
        for segment in folder
        {
            path = path.join(segment);
        }
        candidates.insert(0, path);
    }
    if let Some(app_id) = &locations.steam_app_id
    {
        let mut steam = steam_userdata_remote_candidates(app_id);
        steam.append(&mut candidates);
        candidates = steam;
    }
    // USERPROFILE\OneDrive and the OneDrive env var often resolve to the same
    // folder; deduplicate so the ambiguity check does not warn about one path
    // offered twice.
    let mut seen: BTreeSet<String> = BTreeSet::new();
    candidates.retain(|path| {
        seen.insert(
            path.to_string_lossy()
                .replace('\\', "/")
                .to_ascii_lowercase(),
        )
    });
    return candidates;
}

/// Steam cloud save folders for one app id: `<Steam>\userdata\<uid>\<app>\remote`.
/// Steam keeps userdata beside the client even when games live on other drives,
/// so the usual install locations are probed; only folders that exist are
/// returned.
pub(super) fn steam_userdata_remote_candidates(app_id: &str) -> Vec<PathBuf>
{
    let mut paths = Vec::new();
    for client in super::super::steam::steam_client_roots()
    {
        let userdata = client.join("userdata");
        let Ok(entries) = fs::read_dir(&userdata) else {
            continue;
        };
        for entry in entries.filter_map(|entry| entry.ok())
        {
            let name = entry.file_name().to_string_lossy().to_string();
            // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
            if name.is_empty() || !name.chars().all(|character| character.is_ascii_digit())
            {
                continue;
            }
            let remote = entry.path().join(app_id).join("remote");
            if remote.is_dir()
            {
                paths.push(remote);
            }
        }
    }
    return paths;
}

pub(super) fn variant_save_candidates_for_rules(
    rules: Option<&SaveRules>,
    variant: Option<&str>,
    homes: &DocumentHomes,
) -> Vec<PathBuf>
{
    match rules
    {
        Some(SaveRules::Package(spec)) =>
        {
            let Some(variant) = variant else
            {
                return Vec::new();
            };
            let mut candidates = Vec::new();
            for (owner, folders) in &spec.variant_documents_folders
            {
                if !owner.eq_ignore_ascii_case(variant)
                {
                    continue;
                }
                for folder in folders
                {
                    for home in homes.documents()
                    {
                        let candidate = folder.iter().fold(home, |path, segment| path.join(segment));
                        if !candidates.contains(&candidate)
                        {
                            candidates.push(candidate);
                        }
                    }
                }
            }
            return candidates;
        }
        None => return Vec::new(),
    }
}
