//! Finding a game's save folder: the Documents, `LocalAppData` and Steam cloud candidates, ordered with the EFLC preference.

use super::plugin::{SaveRootCandidate, select_save_root_with_plugin};
use crate::capabilities::{SaveMatcher, SaveStrategyPlugin};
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

/// Find the save root for resolved save rules (a compiled adapter or an
/// external package's specification): the first existing candidate that
/// already holds saves, else the first existing one, else `None`. A save
/// strategy that cannot answer is an error.
pub(crate) fn discover_save_root_for_rules(
    rules: &SaveRules,
    variant: Option<&str>,
) -> Result<Option<PathBuf>, AppError>
{
    let homes = DocumentHomes::current();
    let own = variant_save_candidates_for_rules(Some(rules), variant, &homes);
    let SaveRules::Package(spec) = rules;
    let matcher = SaveMatcher::resolve(spec)?;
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
    if let SaveMatcher::Plugin(plugin) = &matcher
    {
        return root_chosen_by_plugin(plugin, rules, &candidates);
    }
    let own_with_saves: Vec<&PathBuf> = candidates
        .iter()
        .take(own_count)
        .filter(|candidate| return holds_saves(candidate, rules))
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
        return Ok(Some((*first).clone()));
    }
    let with_saves: Vec<&PathBuf> = candidates
        .iter()
        .filter(|candidate| return holds_saves(candidate, rules))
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
        return Ok(Some((*first).clone()));
    }
    return Ok(candidates.into_iter().find(|candidate| return candidate.is_dir()));
}

/// Offer the candidate folders to a package's save strategy. There is nothing
/// to ask when none of them exists.
fn root_chosen_by_plugin(
    plugin: &SaveStrategyPlugin,
    rules: &SaveRules,
    candidates: &[PathBuf],
) -> Result<Option<PathBuf>, AppError>
{
    let mut offered = Vec::with_capacity(candidates.len());
    for path in candidates
    {
        let exists = path.is_dir();
        let save_count =
            if exists { scan_saves_for_rules(path, Some(rules))?.len() } else { 0 };
        offered.push(SaveRootCandidate { path: path.clone(), exists, save_count });
    }
    if !offered.iter().any(|candidate| return candidate.exists)
    {
        return Ok(None);
    }
    return select_save_root_with_plugin(plugin, &offered).map(Some);
}

/// Whether a folder holds saves. One that cannot be read is logged and left to
/// the other candidates.
fn holds_saves(candidate: &Path, rules: &SaveRules) -> bool
{
    if !candidate.is_dir()
    {
        return false;
    }
    return match scan_saves_for_rules(candidate, Some(rules))
    {
        Ok(saves) => !saves.is_empty(),
        Err(error) =>
        {
            log_warn!("save folder {} is passed over: {error}", candidate.display());
            false
        }
    };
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
