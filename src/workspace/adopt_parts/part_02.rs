
/// The one manager mod a folder's name points at, if exactly one: an equal
/// normalized name, or a name that extends the other at a separator
/// (`skygfx` and `skygfx_3_0`, never `car` and `cartoon_shader`).
fn loose_name_match(
    folder: &str,
    known_folders: &BTreeMap<String, (String, String)>,
    known_ids: &BTreeMap<String, String>,
) -> Option<String>
{
    let normalized = safe_name(folder);
    let by_folder: BTreeSet<&String> = known_folders
        .iter()
        .filter(|(known, (mod_id, _))| {
            safe_name(known) == normalized || safe_name(mod_id) == normalized
        })
        .map(|(_, (mod_id, _))| mod_id)
        .collect();
    if !by_folder.is_empty()
    {
        return single_choice(by_folder.into_iter().cloned().collect());
    }
    if let Some(mod_id) = known_ids.get(&normalized)
    {
        return Some(mod_id.clone());
    }
    return single_choice(
        known_ids
            .iter()
            .filter(|(known_id, _)| {
                has_extended_name(known_id, &normalized) || has_extended_name(&normalized, known_id)
            })
            .map(|(_, mod_id)| mod_id.clone())
            .collect(),
    );
}

fn single_choice(mut matches: Vec<String>) -> Option<String>
{
    if matches.len() != 1
    {
        return None;
    }
    return matches.pop();
}

/// Whether `name` is `prefix` followed by a separator and more.
fn has_extended_name(name: &str, prefix: &str) -> bool
{
    return name
        .strip_prefix(prefix)
        .is_some_and(|rest| rest.len() > 1 && rest.starts_with(['_', '-', '.']));
}

struct BootstrapInventory
{
    bootstrap: Vec<String>,
    root_asis: Vec<String>,
}

fn bootstrap_and_root_asis(game_root: &Path) -> BootstrapInventory
{
    let mut bootstrap = Vec::new();
    for item in inspect_infrastructure(game_root)
        .into_iter()
        .filter(|item| item.present)
    {
        bootstrap.push(format!("{} ({})", item.label, item.relative));
    }
    if game_root.join("modloader").join("_ESSENTIALS").is_dir()
    {
        bootstrap.push("modloader/_ESSENTIALS".to_string());
    }
    const BOOTSTRAP_ASIS: [&str; 4] = [
        "cleo.asi",
        "modloader.asi",
        "_nodep.asi",
        "crashinfo.sa.asi",
    ];
    let mut root_asis = Vec::new();
    if let Ok(entries) = fs::read_dir(game_root)
    {
        for entry in entries.filter_map(|entry| entry.ok())
        {
            let name = entry.file_name().to_string_lossy().to_string();
            let lower = name.to_ascii_lowercase();
            if lower.ends_with(".asi") && !BOOTSTRAP_ASIS.contains(&lower.as_str())
            {
                root_asis.push(name);
            }
        }
    }
    root_asis.sort();
    return BootstrapInventory { bootstrap, root_asis };
}

fn count_files(root: &Path) -> usize
{
    return collect_files_recursive(root)
        .map(|files| files.len())
        .unwrap_or(0);
}

fn direct_changes(game_root: &Path) -> Vec<DirectChange>
{
    const DIRECT_PATHS: [&str; 7] = [
        "models/player.img",
        "models/gta3.img",
        "models/gta_int.img",
        "anim/ped.ifp",
        "text/american.gxt",
        "data/clothes.dat",
        "data/shopping.dat",
    ];
    let mut changes = Vec::new();
    for relative in DIRECT_PATHS
    {
        let path = game_root.join(relative);
        let Ok(metadata) = fs::metadata(&path) else {
            continue;
        };
        if !metadata.is_file()
        {
            continue;
        }
        changes.push(DirectChange {
            path: relative.to_string(),
            bytes: metadata.len(),
            mtime_unix: metadata
                .modified()
                .ok()
                .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
                .map(|duration| duration.as_secs())
                .unwrap_or(0),
        });
    }
    return changes;
}

/// Result of turning the installed ModLoader state into a draft profile.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct AdoptApply
{
    pub(crate) profile: String,
    pub(crate) matched: usize,
    pub(crate) local: usize,
    pub(crate) skipped_bootstrap: usize,
    pub(crate) skipped_direct: usize,
    /// Folders already represented in the profile (merge runs only).
    pub(crate) skipped_existing: usize,
    /// Profile entries whose roots were retargeted to their live ModLoader
    /// folder (a per-profile identity root).
    pub(crate) identity_roots: usize,
}

fn adopt_existing_matched(request: AdoptMatchRequest<'_>) -> Result<Option<()>, AppError>
{
    let path = request.state.join("mods").join(request.id).join("mod.json");
    let live_folder_value = live_folder(request.candidate, request.roots);
    let overrides = identity_root_overrides(&path, &live_folder_value)?;
    if overrides.is_empty()
    {
        return Ok(None);
    }
    if try_apply_identity_overrides(request.entries, request.id, &overrides)
    {
        return Ok(Some(()));
    }
    return Ok(None);
}

/// Give an already-matched profile entry an identity-root override, when its
/// recorded roots do not already own the live folder. `None` means nothing was
/// adopted (no override applies, or the entry already had it).
struct AdoptMatchRequest<'a>
{
    state: &'a Path,
    candidate: &'a AdoptCandidate,
    id: &'a str,
    roots: AdoptRoots,
    entries: &'a mut [ProfileModEntry],
}

/// Per-profile root overrides that make a matched mod's payload live in the
/// game-relative folder it was matched to (`wanted`, from `live_folder`), when
/// none of its roots targets that folder. Empty when the mod already owns it or
/// has no enabled roots.
fn identity_root_overrides(
    config_path: &Path,
    wanted: &str,
) -> Result<BTreeMap<String, String>, AppError>
{
    let config = read_mod_config_json(config_path)?;
    let wanted = wanted.to_string();
    let roots: Vec<&ModInstallRootJson> = config
        .install_roots
        .iter()
        .filter(|root| root.enabled)
        .collect();
    if roots.is_empty()
    {
        return Ok(BTreeMap::new());
    }
    if roots
        .iter()
        .any(|root| normalize_path(&root.target).eq_ignore_ascii_case(&wanted))
    {
        return Ok(BTreeMap::new());
    }
    let mut overrides = BTreeMap::new();
    for root in roots
    {
        overrides.insert(root.source.clone(), wanted.clone());
    }
    return Ok(overrides);
}

/// Apply identity-root overrides to an existing profile entry; returns whether
/// anything changed (an already-overridden entry is an idempotent skip).
fn try_apply_identity_overrides(
    entries: &mut [ProfileModEntry],
    id: &str,
    overrides: &BTreeMap<String, String>,
) -> bool
{
    let Some(entry) = entries
        .iter_mut()
        .find(|entry| entry.id.eq_ignore_ascii_case(id))
    else {
        return false;
    };
    let mut changed = false;
    for (source, target) in overrides
    {
        let root_override = entry.root_overrides.entry(source.clone()).or_default();
        if root_override.target.as_deref() != Some(target.as_str())
        {
            root_override.target = Some(target.clone());
            changed = true;
        }
    }
    return changed;
}

/// Local packages already created for an adopted folder, keyed by folder name.
fn local_package_configs(game_root: &Path) -> BTreeMap<String, PathBuf>
{
    let state = state_directory(game_root);
    let mut map = BTreeMap::new();
    let Ok(entries) = fs::read_dir(state.join("local-packages")) else {
        return map;
    };
    for entry in entries.filter_map(|entry| entry.ok())
    {
        let Ok(text) = read_capped(
            &entry.path().join("manifest.json"),
            MAX_CONTROL_FILE_BYTES,
        ) else {
            continue;
        };
        let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) else {
            continue;
        };
        let folder = value.get("folder").and_then(serde_json::Value::as_str);
        let id = value.get("id").and_then(serde_json::Value::as_str);
        if let (Some(folder), Some(id)) = (folder, id)
        {
            map.insert(
                folder.to_string(),
                state.join("mods").join(id).join("mod.json"),
            );
        }
    }
    return map;
}

/// Whether adoption adds to an existing profile or refuses to reuse it.
#[derive(Clone, Copy)]
pub(crate) enum ProfileMerge
{
    Merge,
    RefuseExisting,
}

impl ProfileMerge
{
    fn is_merging(self) -> bool
    {
        return matches!(self, ProfileMerge::Merge);
    }
}
