//! Building the content index: walking each mod's effective install roots and mapping its files to materialized targets.

use super::{log_warn, IndexedMod, ModInstallRootJson, Path, BTreeMap, ProfileRootOverride, ContentIndex, ContentCategories, ContentCategory, ContentEntry, path_from_package_root, collect_files_recursive, PathBuf, normalize_path, OsStr};

#[derive(Clone, Copy)]
pub(super) struct ContentRootIndexContext<'a>
{
    pub(super) indexed: &'a IndexedMod,
    pub(super) root: &'a ModInstallRootJson,
    pub(super) source_abs: &'a Path,
    pub(super) categories: &'a ContentCategories,
}

/// Resolve a mod's install roots for a profile the same way a run does: drop
/// roots the profile disables, apply any retarget override, and keep only the
/// enabled ones. Shared with the content viewer so its picture matches reality.
pub fn effective_install_roots(
    roots: &[ModInstallRootJson],
    overrides: &BTreeMap<String, ProfileRootOverride>,
) -> Vec<ModInstallRootJson>
{
    return roots
        .iter()
        .filter_map(|root| {
            let over = ProfileRootOverride::for_root(overrides, &root.source);
            let enabled = over.and_then(|over| over.enabled).unwrap_or(root.enabled);
            if !enabled
            {
                return None;
            }
            let mut resolved = root.clone();
            // Resolved, the root is on: a profile can switch on a root its
            // config ships off, and a consumer that checks `enabled` again
            // must see what the run deploys.
            resolved.enabled = true;
            if let Some(target) = over.and_then(|over| over.target.clone())
            {
                resolved.target = target;
            }
            Some(resolved)
        })
        .collect();
}

/// Build the content index for a set of enabled mods **already sorted by load
/// order** (lowest priority first). Files are mapped to their materialized
/// target exactly as [`crate::planning::materialize_profile_for_run`] would, so
/// the reported winner matches what a real run produces. The categories are
/// those of the game at `game_root`.
pub fn build_content_index(game_root: &Path, mods_in_load_order: &[IndexedMod]) -> ContentIndex
{
    let categories = ContentCategories::of_game(game_root);
    // target identity -> (display spelling, category, providers in load order).
    // The identity is case-folded: the manager runs on Windows, where
    // `Data/Thing.cfg` and `data/thing.cfg` are the same file. BTreeMap keeps
    // the output stable and sorted for a predictable viewer.
    let mut by_target: BTreeMap<String, (String, ContentCategory, Vec<String>)> = BTreeMap::new();
    let mut not_indexed = Vec::new();

    for indexed in mods_in_load_order
    {
        let mut read_any = false;
        let mut read_failed = false;
        for root in &indexed.roots
        {
            match index_content_root(indexed, root, &categories, &mut by_target)
            {
                Ok(root_read) => read_any |= root_read,
                Err(()) => read_failed = true,
            }
        }
        if read_failed && !read_any
        {
            not_indexed.push(indexed.id.clone());
        }
    }

    let entries = by_target
        .into_iter()
        .map(|(_identity, (target, category, providers))| ContentEntry {
            target,
            category,
            providers,
            claims: Vec::new(),
        })
        .collect();
    return ContentIndex {
        entries,
        not_indexed,
        categories,
    };
}

pub(super) fn index_content_root(
    indexed: &IndexedMod,
    root: &ModInstallRootJson,
    categories: &ContentCategories,
    by_target: &mut BTreeMap<String, (String, ContentCategory, Vec<String>)>,
) -> Result<bool, ()>
{
    if root.kind.eq_ignore_ascii_case("bootstrap")
    {
        return Ok(false);
    }
    let Ok(relative_source) = path_from_package_root(&root.source) else {
        return Ok(false);
    };
    let source_abs = indexed.source_root.join(&relative_source);
    if !source_abs.exists()
    {
        return Ok(false);
    }
    let files = match collect_files_recursive(&source_abs)
    {
        Ok(files) => files,
        Err(err) =>
        {
            log_warn!("could not scan content root {}: {err}", source_abs.display());
            return Err(());
        }
    };
    let context = ContentRootIndexContext {
        indexed,
        root,
        source_abs: &source_abs,
        categories,
    };
    for file in files
    {
        index_content_file(context, &file, by_target);
    }
    return Ok(true);
}

/// Where `root` puts the `file` below `source_abs`, or `None` for one that a run leaves out.
pub(super) fn target_in_game(indexed: &IndexedMod, root: &ModInstallRootJson, source_abs: &Path, file: &Path) -> Option<String>
{
    let target = target_path_for(source_abs, file, &root.target)?;
    // A file the profile skips is never copied: it provides and wins nothing.
    let is_left_out = is_runtime_save_target(&target) || crate::planning::should_skip_file(&indexed.skip_files, Path::new(&target));
    return (!is_left_out).then_some(target);
}

pub(super) fn index_content_file(
    context: ContentRootIndexContext<'_>,
    file: &Path,
    by_target: &mut BTreeMap<String, (String, ContentCategory, Vec<String>)>,
)
{
    let Some(target) = target_in_game(context.indexed, context.root, context.source_abs, file) else {
        return;
    };
    let category = context.categories.categorize(&context.root.kind, &target);
    // Folded as a run folds its destinations (Unicode, as NTFS does): one
    // file under two spellings must be one entry, or its conflict is hidden.
    let identity = target.to_lowercase();
    let entry = by_target
        .entry(identity)
        .or_insert_with(|| (target.clone(), category, Vec::new()));
    let (_, _, providers) = entry;
    push_provider(providers, &context.indexed.id);
}

/// Whether a materialized target is CLEO runtime user data — per-script save
/// files under `cleo_saves/`. These are generated by the game at play time, not
/// authored mod content, so the content index skips them: they are never a
/// conflict and never reported as overwritten.
pub(super) fn is_runtime_save_target(target: &str) -> bool
{
    return target
        .split('/')
        .any(|segment| crate::parsing::component_rule_matches_role(segment, "script-save"));
}

/// Append `id` as a provider unless it already wrote this target through another
/// root, so a mod that maps two sources onto one file is counted once.
pub(super) fn push_provider(providers: &mut Vec<String>, id: &str)
{
    if providers.last().map(String::as_str) != Some(id)
    {
        providers.push(id.to_string());
    }
}

/// Where the file for a materialized target lives on disk inside an indexed
/// mod, using the same target mapping as the content index. Generic: any game
/// adapter's roots resolve the same way, so conflict detail works per provider.
pub fn locate_source_for_target(indexed: &IndexedMod, target: &str) -> Option<PathBuf>
{
    let wanted = normalize_path(target).to_ascii_lowercase();
    for root in &indexed.roots
    {
        if root.kind.eq_ignore_ascii_case("bootstrap")
        {
            continue;
        }
        let Ok(relative_source) = path_from_package_root(&root.source) else {
            continue;
        };
        let source_abs = indexed.source_root.join(&relative_source);
        if !source_abs.exists()
        {
            continue;
        }
        let Ok(files) = collect_files_recursive(&source_abs) else {
            continue;
        };
        for file in files
        {
            let Some(candidate) = target_path_for(&source_abs, &file, &root.target) else {
                continue;
            };
            if normalize_path(&candidate).to_ascii_lowercase() == wanted
            {
                return Some(file);
            }
        }
    }
    return None;
}

/// The materialized target for one source file: `target_root` joined with the
/// file's path relative to the root's source, normalized to forward slashes so
/// two mods writing the same logical path compare equal across platforms.
pub(super) fn target_path_for(source_abs: &Path, file: &Path, target_root: &str) -> Option<String>
{
    let relative = file.strip_prefix(source_abs).ok()?;
    // A single-file root (for example a root DLL/ASI) has no relative part; the
    // file's own name is the target, not an empty path.
    let relative_str = if relative.as_os_str().is_empty()
    {
        file.file_name().and_then(OsStr::to_str)?.to_string()
    }
    else
    {
        relative.to_string_lossy().replace('\\', "/")
    };
    // Resolve the target folder the way a run does, so `./data` and `data`
    // are one folder; a target the run refuses (`..`, a drive) places nothing.
    let base = path_from_package_root(target_root)
        .ok()?
        .to_string_lossy()
        .replace('\\', "/");
    let combined = if base.is_empty()
    {
        relative_str
    }
    else
    {
        let mut combined = base.trim_end_matches('/').to_string();
        combined.push('/');
        combined.push_str(&relative_str);
        combined
    };
    return Some(combined);
}
