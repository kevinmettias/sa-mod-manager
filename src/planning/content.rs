use crate::prelude::*;
const CONTENT_CATEGORY_COUNT: usize = 11;
const MODLOADER_BUILTIN_DEFAULT_PRIORITY: i32 = 50;
const MODLOADER_PRIORITY_MIN: i32 = 1;
#[cfg(test)]
const MODLOADER_PRIORITY_PAIR_COUNT: usize = 2;
#[cfg(test)]
const MODLOADER_PRIORITY_TRIPLE_COUNT: usize = 3;
const MODLOADER_PRIORITY_PAIR_DIVISOR_I32: i32 = 2;
const MODLOADER_PRIORITY_PAIR_DIVISOR_I64: i64 = 2;
#[cfg(test)]
const MODLOADER_TEST_LIMIT: i32 = 100;
#[cfg(test)]
const MODLOADER_TEST_DEFAULT_PRIORITY: i32 = 60;
#[cfg(test)]
const MODLOADER_TEST_LOW_PRIORITY: i32 = 30;
#[cfg(test)]
const MODLOADER_TEST_HIGH_PRIORITY: i32 = 80;
#[cfg(test)]
const MODLOADER_TEST_MID_PRIORITY: i32 = 51;
#[cfg(test)]
const MODLOADER_TEST_EXTENDED_LIMIT: i32 = 200;
const SANDBOXED_ASSET_MIN_SEGMENTS: usize = 2;
const CONFLICT_MIN_CONTENDERS: usize = 2;
#[cfg(test)]
const EXPECTED_HANDLING_FILE_COUNT: usize = 2;
#[cfg(test)]
const EXPECTED_GROUP_ENTRY_COUNT: usize = 2;
#[cfg(test)]
const EXPECTED_LOG_ERROR_COUNT: usize = 2;

/// The San-Andreas-native content buckets a materialized file can fall into.
/// These are the "viewers" the UI groups by: the loader subsystems (ModLoader,
/// CLEO, ASI) plus the direct game resources modders replace.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub(crate) enum ContentCategory
{
    ModLoader,
    Cleo,
    Asi,
    Img,
    Models,
    Text,
    Anim,
    Audio,
    Data,
    Script,
    Other,
}

impl ContentCategory
{
    /// Every category in a stable display order, so the UI can render a fixed
    /// set of tabs/filters without discovering them from the data.
    pub(crate) fn all() -> [ContentCategory; CONTENT_CATEGORY_COUNT]
    {
        return [
            ContentCategory::ModLoader,
            ContentCategory::Cleo,
            ContentCategory::Asi,
            ContentCategory::Img,
            ContentCategory::Models,
            ContentCategory::Text,
            ContentCategory::Anim,
            ContentCategory::Audio,
            ContentCategory::Data,
            ContentCategory::Script,
            ContentCategory::Other,
        ];
    }

    pub(crate) fn label(self) -> &'static str
    {
        return match self
        {
            ContentCategory::ModLoader => "ModLoader",
            ContentCategory::Cleo => "CLEO",
            ContentCategory::Asi => "ASI",
            ContentCategory::Img => "IMG / DFF / TXD",
            ContentCategory::Models => "Models",
            ContentCategory::Text => "Text / GXT",
            ContentCategory::Anim => "Animation",
            ContentCategory::Audio => "Audio",
            ContentCategory::Data => "Data",
            ContentCategory::Script => "Scripts",
            ContentCategory::Other => "Other",
        };
    }

    /// One line describing what this subsystem's viewer shows, so each category
    /// reads as its own tailored viewer rather than a generic file list.
    pub(crate) fn description(self) -> &'static str
    {
        return match self
        {
            ContentCategory::ModLoader =>
            {
                "ModLoader sandboxes each mod in its own modloader/<name> folder, so these rarely \
                 collide — grouped by mod folder below."
        }
            ContentCategory::Cleo =>
            {
                "CLEO scripts (.cs CLEO5, .cs4/.cs3 compat), plugins (.cleo → cleo_plugins), \
                 modules (→ cleo_modules), text (.fxt → cleo_text). Two scripts with the same file \
                 name are the usual conflict."
    }
            ContentCategory::Asi =>
            {
                "ASI plugins load through an ASI loader (e.g. Ultimate ASI Loader). Duplicate .asi \
                 names or clashing loader DLLs are the thing to watch."
    }
            ContentCategory::Img =>
            {
                "Loose DFF/TXD models and IMG archives. Same-named entries: the winning mod's \
                 version is what the game streams."
}
            ContentCategory::Models => "Model files. Later mods overwrite same-named models.",
            ContentCategory::Text =>
            {
                "GXT text tables. Replacing a whole GXT usually wins over partial edits."
            }
            ContentCategory::Anim => "Animation files (.ifp). Same-named packs overwrite.",
            ContentCategory::Audio => "Audio streams and SFX packs.",
            ContentCategory::Data =>
            {
                "Direct data files (handling.cfg, gta.dat, *.ide, *.ipl). The most conflict-prone \
                 category — merges are often needed here."
            }
            ContentCategory::Script => "Mission/script files (main.scm).",
            ContentCategory::Other => "Files that did not match a known San Andreas category.",
        };
    }

    /// A compact chip label for the per-mod flags column, where space is tight.
    pub(crate) fn short_label(self) -> &'static str
    {
        return match self
        {
            ContentCategory::ModLoader => "ML",
            ContentCategory::Cleo => "CS",
            ContentCategory::Asi => "ASI",
            ContentCategory::Img => "IMG",
            ContentCategory::Models => "MDL",
            ContentCategory::Text => "GXT",
            ContentCategory::Anim => "ANM",
            ContentCategory::Audio => "AUD",
            ContentCategory::Data => "DAT",
            ContentCategory::Script => "SCM",
            ContentCategory::Other => "•",
        };
    }
}

/// What one mod contributes, distilled from the content index: the categories it
/// touches, whether it overwrites lower-priority mods, and whether any of its
/// files are overwritten by higher-priority ones. This drives the flags column
/// in the load-order list (MO2's content/conflict icons).
#[derive(Clone, Default)]
pub(crate) struct ModContentFlags
{
    pub(crate) categories: BTreeSet<ContentCategory>,
    pub(crate) overwrites_others: bool,
    pub(crate) overwritten: bool,
    pub(crate) file_count: usize,
}

/// Reduce a content index to per-mod flags keyed by mod id. Only mods that
/// appear in the index (enabled and readable) get an entry.
pub(crate) fn per_mod_flags(index: &ContentIndex) -> BTreeMap<String, ModContentFlags>
{
    let mut map: BTreeMap<String, ModContentFlags> = BTreeMap::new();
    for entry in &index.entries
    {

        let last = entry.providers.len().saturating_sub(1);
        for (position, id) in entry.providers.iter().enumerate()
        {
            let flags = map.entry(id.clone()).or_default();
            flags.categories.insert(entry.category);
            flags.file_count += 1;
            let conflict = ProviderConflict::from_positions(ProviderConflictPresence::from_count(entry.providers.len()), position, last);
            mark_provider_conflict(flags, conflict);
        }
    }
    return map;
}

fn mark_provider_conflict(flags: &mut ModContentFlags, conflict: ProviderConflict)
{
    match conflict
    {
        ProviderConflict::None => {}
        ProviderConflict::Winner => flags.overwrites_others = true,
        ProviderConflict::Loser => flags.overwritten = true,
    }
}

#[derive(Clone, Copy)]
struct ContentRootIndexContext<'a>
{
    indexed: &'a IndexedMod,
    root: &'a ModInstallRootJson,
    source_abs: &'a Path,
}

/// Resolve a mod's install roots for a profile the same way a run does: drop
/// roots the profile disables, apply any retarget override, and keep only the
/// enabled ones. Shared with the content viewer so its picture matches reality.
pub(crate) fn effective_install_roots(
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
enum ProviderConflictPresence
{
    SingleProvider,
    MultipleProviders,
}

impl ProviderConflictPresence
{
    fn from_count(provider_count: usize) -> Self
    {
        return if provider_count > 1
        {
            Self::MultipleProviders
        }
        else
        {
            Self::SingleProvider
        };
    }
}

enum ProviderConflict
{
    None,
    Winner,
    Loser,
}

impl ProviderConflict
{
    fn from_positions(presence: ProviderConflictPresence, position: usize, last: usize) -> Self
    {
        return match presence
        {
            ProviderConflictPresence::SingleProvider => Self::None,
            ProviderConflictPresence::MultipleProviders if position == last => Self::Winner,
            ProviderConflictPresence::MultipleProviders => Self::Loser,
        };
    }
}

/// Build the content index for a set of enabled mods **already sorted by load
/// order** (lowest priority first). Files are mapped to their materialized
/// target exactly as [`crate::planning::materialize_profile_for_run`] would, so
/// the reported winner matches what a real run produces.
pub(crate) fn build_content_index(mods_in_load_order: &[IndexedMod]) -> ContentIndex
{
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
            match index_content_root(indexed, root, &mut by_target)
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
    };
}
/// One enabled mod resolved to what it will actually copy: where its files live
/// on disk (`source_root`) and the effective install roots (profile overrides
/// already applied, disabled roots already dropped). Built by the UI from the
/// selected profile, kept here so the index logic is testable in isolation.
pub(crate) struct IndexedMod
{
    pub(crate) id: String,
    pub(crate) source_root: PathBuf,
    pub(crate) roots: Vec<ModInstallRootJson>,
    /// The profile's `skip_files` patterns: files a run keeps out, matched
    /// against each file's name and root-relative path, as the run does.
    pub(crate) skip_files: Vec<String>,
}

/// One materialized target path and every enabled mod that writes it, listed in
/// load order, with the profile's `winners` claims on it once applied
/// ([`ContentIndex::apply_winner_rules`]). The winner is the mod whose copy a
/// run deploys: the claimed provider, or the last in load order.
#[derive(Clone, Debug)]
pub(crate) struct ContentEntry
{
    pub(crate) target: String,
    pub(crate) category: ContentCategory,
    pub(crate) providers: Vec<String>,
    /// Mods the profile's `winners` rules name for this target.
    pub(crate) claims: Vec<String>,
}

impl ContentEntry
{
    /// The mod whose copy a run deploys, or `None` when disagreeing winner
    /// claims suppress every copy (see [`effective_winner`]).
    pub(crate) fn deployed_winner(&self) -> Option<&str>
    {
        return effective_winner(&self.providers, &self.claims).map(String::as_str);
    }

    /// The mod that wins this file; empty when no provider's copy is deployed.
    pub(crate) fn winner(&self) -> &str
    {
        return self.deployed_winner().unwrap_or("");
    }

    /// Whether more than one enabled mod writes this exact target.
    pub(crate) fn is_conflict(&self) -> bool
    {
        return self.providers.len() > 1;
    }
}

/// The full picture of what a profile materializes: every target file with its
/// providers, plus any mods whose files could not be read (e.g. an archive that
/// was never extracted to the library).
pub(crate) struct ContentIndex
{
    pub(crate) entries: Vec<ContentEntry>,
    pub(crate) not_indexed: Vec<String>,
}

/// The provider whose copy a run deploys, exactly as a run applies `winners`
/// claims: a claim by a mod that does not provide the target decides nothing;
/// with no effective claim load order decides (the last provider); agreeing
/// claims name the winner; disagreeing claims suppress each other, so nothing
/// is copied and there is no winner.
pub(crate) fn effective_winner<'a>(providers: &'a [String], claims: &[String]) -> Option<&'a String>
{
    let effective: Vec<&String> = claims
        .iter()
        .filter(|claim| providers.iter().any(|provider| provider.eq_ignore_ascii_case(claim)))
        .collect();
    let Some(first) = effective.first() else {
        return providers.last();
    };
    if !effective.iter().all(|claim| claim.eq_ignore_ascii_case(first))
    {
        return None;
    }
    return providers
        .iter()
        .find(|provider| provider.eq_ignore_ascii_case(first));
}

impl ContentIndex
{
    /// Record the profile's `winners` claims on every entry, so each entry's
    /// winner is the provider a run actually deploys.
    pub(crate) fn apply_winner_rules(&mut self, winners: &BTreeMap<String, String>)
    {
        for entry in &mut self.entries
        {
            entry.claims = crate::planning::winner_claims(winners, &entry.target);
        }
    }

    pub(crate) fn conflict_count(&self) -> usize
    {
        return self.entries
            .iter()
            .filter(|entry| entry.is_conflict())
            .count();
    }

    pub(crate) fn category_count(&self, category: ContentCategory) -> usize
    {
        return self.entries
            .iter()
            .filter(|entry| entry.category == category)
            .count();
    }
}

fn index_content_root(
    indexed: &IndexedMod,
    root: &ModInstallRootJson,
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
    };
    for file in files
    {
        index_content_file(context, &file, by_target);
    }
    return Ok(true);
}

fn index_content_file(
    context: ContentRootIndexContext<'_>,
    file: &Path,
    by_target: &mut BTreeMap<String, (String, ContentCategory, Vec<String>)>,
)
{
    let Some(target) = target_path_for(context.source_abs, file, &context.root.target) else {
        return;
    };
    if is_runtime_save_target(&target)
    {
        return;
    }
    // A file the profile skips is never copied: it provides and wins nothing.
    if crate::planning::should_skip_file(&context.indexed.skip_files, Path::new(&target))
    {
        return;
    }
    let category = categorize_content_target(ContentCategoryTarget { kind: &context.root.kind, target_lower: &target });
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
fn is_runtime_save_target(target: &str) -> bool
{
    return target
        .split('/')
        .any(|segment| segment.eq_ignore_ascii_case("cleo_saves"));
}

fn categorize_content_target(target: ContentCategoryTarget<'_>) -> ContentCategory
{
    let kind = target.kind;
    let target_lower = target.target_lower;
    let lower = target_lower.to_ascii_lowercase();
    // Anything inside a `modloader/<mod>` sandbox is ModLoader content — including
    // `.asi`/`.cleo`/`.cs`, which ModLoader's std.asi loads straight from the mod
    // folder — so a self-contained mod stays grouped under its sandbox in the
    // viewer instead of scattering into the CLEO/ASI tabs.
    if has_segment_needle(SegmentNeedle { lower: &lower, needle: "modloader" })
    {
        return ContentCategory::ModLoader;
    }
    return match kind.to_ascii_lowercase().as_str()
    {
        "modloader" => ContentCategory::ModLoader,
        "cleo" | "cleo_text" | "cleo_plugin" | "cleo_plugins" | "cleo_modules" | "cleo_saves" => {
            ContentCategory::Cleo
    }
        "asi" | "plugin" => ContentCategory::Asi,
        _ => categorize_by_path(&lower),
    };
}

/// Append `id` as a provider unless it already wrote this target through another
/// root, so a mod that maps two sources onto one file is counted once.
fn push_provider(providers: &mut Vec<String>, id: &str)
{
    if providers.last().map(String::as_str) != Some(id)
    {
        providers.push(id.to_string());
    }
}

/// Where the file for a materialized target lives on disk inside an indexed
/// mod, using the same target mapping as the content index. Generic: any game
/// adapter's roots resolve the same way, so conflict detail works per provider.
pub(crate) fn locate_source_for_target(indexed: &IndexedMod, target: &str) -> Option<PathBuf>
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

/// Sort a materialized file into a viewer bucket. The install root's `kind` wins
/// for loader subsystems (that is the modder's own declaration); direct/managed
/// roots are classified by the target path so `data/`, `models/`, `.gxt`, etc.
/// land in the right resource viewer.
struct ContentCategoryTarget<'a>
{
    kind: &'a str,
    target_lower: &'a str,
}

/// The materialized target for one source file: `target_root` joined with the
/// file's path relative to the root's source, normalized to forward slashes so
/// two mods writing the same logical path compare equal across platforms.
fn target_path_for(source_abs: &Path, file: &Path, target_root: &str) -> Option<String>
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

fn categorize_by_path(lower: &str) -> ContentCategory
{
    return if lower.ends_with(".asi")
    {
        ContentCategory::Asi
    }
    // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
    else if is_cleo_script(lower) || is_cleo_plugin(lower) || lower.ends_with(".fxt")
    {
        // CLEO scripts (.cs/.cs4/.cs3), plugins (.cleo) and text (.fxt) all belong
        // to the CLEO subsystem viewer.
        ContentCategory::Cleo
    }
    // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
    else if lower.ends_with(".img") || lower.ends_with(".dff") || lower.ends_with(".txd")
    {
        ContentCategory::Img
    }
    else if lower.ends_with(".gxt") || has_segment_needle(SegmentNeedle { lower, needle: "text" })
    {
        ContentCategory::Text
    }
    else if lower.ends_with(".ifp") || has_segment_needle(SegmentNeedle { lower, needle: "anim" })
    {
        ContentCategory::Anim
    }
    else if has_segment_needle(SegmentNeedle { lower, needle: "audio" }) || lower.ends_with(".ogg")
    {
        ContentCategory::Audio
    }
    else if has_segment_needle(SegmentNeedle { lower, needle: "models" })
    {
        ContentCategory::Models
    }
    else if lower.ends_with(".scm") || lower.ends_with(".cm")
    {
        ContentCategory::Script
    // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
    } else if has_segment_needle(SegmentNeedle { lower, needle: "data" })
        || lower.ends_with(".dat")
        || lower.ends_with(".ide")
        || lower.ends_with(".ipl")
        || lower.ends_with(".cfg")
    {
        ContentCategory::Data
    }
    else
    {
        ContentCategory::Other
    };
}

/// True when `needle` appears as a whole path segment (bounded by `/`), so
/// `data/handling.cfg` matches "data" but `metadata.dat` does not.
struct SegmentNeedle<'a>
{
    lower: &'a str,
    needle: &'a str,
}

fn has_segment_needle(segment: SegmentNeedle<'_>) -> bool
{
    let lower = segment.lower;
    let needle = segment.needle;
    return lower.split('/').any(|segment| segment == needle);
}

/// Split entries (already filtered to one category) into labeled sections for a
/// tailored viewer. ModLoader groups by its sandboxed `modloader/<name>` folder
/// — the way ModLoader actually isolates mods; every other category groups by
/// the mod that ultimately wins those files. Groups and their rows keep a stable
/// (target-sorted) order for a predictable display.
pub(crate) fn group_entries<'a>(
    category: ContentCategory,
    entries: &[&'a ContentEntry],
) -> Vec<(String, Vec<&'a ContentEntry>)>
{
    let mut groups: BTreeMap<String, Vec<&'a ContentEntry>> = BTreeMap::new();
    for entry in entries
    {
        let key = if category == ContentCategory::ModLoader {
            modloader_folder(&entry.target)
        } else {
            entry.winner().to_string()
        };
        groups.entry(key).or_default().push(entry);
    }
    return groups.into_iter().collect();
}

/// The ModLoader mod folder a target lives in: the segment right after a
/// `modloader` path segment (e.g. `modloader/ImVehFt/x.dff` → `ImVehFt`).
/// Falls back to `(root)` when a modloader target has no named subfolder.
fn modloader_folder(target: &str) -> String
{
    let mut segments = target.split('/');
    while let Some(segment) = segments.next()
    {
        if segment.eq_ignore_ascii_case("modloader")
        {
            return segments.next().unwrap_or("(root)").to_string();
        }
    }
    return "(root)".to_string();
}

// --- ModLoader priorities -------------------------------------------------

/// ModLoader's own per-folder load-order priorities, read from
/// `modloader/modloader.ini`. ModLoader loads folders in ascending priority so
/// higher-priority mods apply last and win — a system layered on top of this
/// manager's profile order, worth surfacing so the two are not confused.
#[derive(Clone, Default)]
pub(crate) struct ModLoaderPriorities
{
    pub(crate) default: i32,
    /// Lowercased folder name → priority.
    pub(crate) by_folder: BTreeMap<String, i32>,
}

impl ModLoaderPriorities
{
    /// The effective priority for a modloader mod folder, falling back to the
    /// configured default when the folder has no explicit entry.
    pub(crate) fn for_folder(&self, folder: &str) -> i32
    {
        return self.by_folder
            .get(&folder.to_ascii_lowercase())
            .copied()
            .unwrap_or(self.default);
    }
}

/// Read and parse `<game_root>/modloader/modloader.ini`, if present, as the
/// game applies it when launched normally: for the active ModLoader profile.
pub(crate) fn read_modloader_priorities(game_root: &Path) -> Option<ModLoaderPriorities>
{
    let text = read_modloader_ini(game_root)?;
    return Some(parse_modloader_priorities(&text));
}

/// The game's `modloader.ini`, decoded whatever its encoding. ModLoader writes
/// it in the system code page, where a Cyrillic folder name is not UTF-8; read
/// only as UTF-8, such a file read as empty.
pub(crate) fn read_modloader_ini(game_root: &Path) -> Option<String>
{
    let path = game_root.join("modloader").join("modloader.ini");
    return read_text_any_encoding_capped(&path, MAX_CONTROL_FILE_BYTES)
        .ok()
        .map(|(text, _encoding)| text);
}

/// The priorities a manager profile's runs see: those of its managed ModLoader
/// profile (`SAMM_<profile>`, activated with `-modprof`) once a run wrote one,
/// otherwise those of the active ModLoader profile.
pub(crate) fn read_modloader_priorities_for_profile(
    game_root: &Path,
    profile_name: &str,
) -> Option<ModLoaderPriorities>
{
    let text = read_modloader_ini(game_root)?;
    let managed = modloader_managed_profile_name(profile_name);
    let prefix = format!("profiles.{}.", managed.to_ascii_lowercase());
    let written = ini_sections(&text)
        .iter()
        .any(|section| section.name.to_ascii_lowercase().starts_with(&prefix));
    let profile = if written { managed } else { modloader_active_profile(&text) };
    return Some(parse_modloader_priorities_for(&text, &profile));
}

/// Parse ModLoader's priority config for the active profile (`[Folder.Config]
/// Profile`, `Default` when unset). See [`parse_modloader_priorities_for`].
pub(crate) fn parse_modloader_priorities(text: &str) -> ModLoaderPriorities
{
    return parse_modloader_priorities_for(text, &modloader_active_profile(text));
}

/// Parse ModLoader's priority config as it applies to `profile`. Every
/// ModLoader profile carries its own `[Profiles.<name>.Priority]`, and other
/// profiles' sections apply nowhere. The profile's own section overrides those
/// of the profiles its `Parents` names (nearest first), which override any
/// priority section outside a profile (older layouts such as
/// `[Config.Priority]`). A `DefaultPriority` key (anywhere) or a `default` key
/// in an applying priority section sets the fallback (ModLoader's built-in
/// default is 50).
pub(crate) fn parse_modloader_priorities_for(text: &str, profile: &str) -> ModLoaderPriorities
{
    let mut priorities = ModLoaderPriorities {
        default: MODLOADER_BUILTIN_DEFAULT_PRIORITY,
        by_folder: BTreeMap::new(),
    };
    let sections = ini_sections(text);
    for section in &sections
    {
        for (key, value) in &section.entries
        {
            if key.eq_ignore_ascii_case("defaultpriority")
                && let Ok(number) = value.parse::<i32>()
            {
                priorities.default = number;
            }
        }
    }
    for section in &sections
    {
        let name = section.name.to_ascii_lowercase();
        if name.contains("priority") && !name.starts_with("profiles.")
        {
            apply_priority_section(section, &mut priorities);
        }
    }
    for name in modloader_profile_chain(&sections, profile).iter().rev()
    {
        let wanted = format!("Profiles.{name}.Priority");
        for section in sections
            .iter()
            .filter(|section| section.name.eq_ignore_ascii_case(&wanted))
        {
            apply_priority_section(section, &mut priorities);
        }
    }
    return priorities;
}

fn apply_priority_section(section: &IniSection, priorities: &mut ModLoaderPriorities)
{
    for (key, value) in &section.entries
    {
        if !key.eq_ignore_ascii_case("defaultpriority")
        {
            apply_modloader_priority_value(ModLoaderPriorityEntry { key, value }, priorities);
        }
    }
}

fn apply_modloader_priority_value(entry: ModLoaderPriorityEntry<'_>, priorities: &mut ModLoaderPriorities)
{
    let key = entry.key;
    let value = entry.value;
    let Ok(number) = value.parse::<i32>() else {
        return;
    };
    if key.eq_ignore_ascii_case("default")
    {
        priorities.default = number;
    }
    else
    {
        priorities
            .by_folder
            .insert(key.to_ascii_lowercase(), number);
    }
}

/// One `[name]` section of an ini with its `key = value` lines, inline `;`
/// comments stripped.
struct IniSection
{
    name: String,
    entries: Vec<(String, String)>,
}

/// `profile` followed by the profiles it inherits through `Parents` in its
/// `[Profiles.<name>.Config]`, nearest first. `$None` and other `$` values
/// name no profile; a cycle stops at the first repeat.
fn modloader_profile_chain(sections: &[IniSection], profile: &str) -> Vec<String>
{
    let mut chain: Vec<String> = Vec::new();
    let mut pending = vec![profile.trim().to_string()];
    while let Some(name) = pending.pop()
    {
        // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
        if name.is_empty()
            || name.starts_with('$')
            // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
            || chain.iter().any(|seen| seen.eq_ignore_ascii_case(&name))
        {
            continue;
        }
        let config = format!("Profiles.{name}.Config");
        let parents: Vec<String> = sections
            .iter()
            .filter(|section| section.name.eq_ignore_ascii_case(&config))
            .flat_map(|section| section.entries.iter())
            .filter(|(key, _)| key.eq_ignore_ascii_case("parents"))
            .flat_map(|(_, value)| value.split(','))
            .map(|parent| parent.trim().to_string())
            .collect();
        chain.push(name);
        // Depth-first, earlier parents nearer: push them last so they pop first.
        pending.extend(parents.into_iter().rev());
    }
    return chain;
}

struct ModLoaderPriorityEntry<'a>
{
    key: &'a str,
    value: &'a str,
}

/// Read and summarize `<game_root>/modloader/modloader.log`, if present.
pub(crate) fn read_modloader_log(game_root: &Path) -> Option<ModLoaderLogSummary>
{
    let path = game_root.join("modloader").join("modloader.log");
    // ModLoader writes the log in the system code page, with each mod folder's
    // name in it; read only as UTF-8, one Cyrillic name hid every error.
    let (text, _encoding) = read_text_any_encoding_capped(&path, MAX_MODLOADER_LOG_BYTES).ok()?;
    return Some(parse_modloader_log(&text));
}
// --- ModLoader log (#3) ---------------------------------------------------

/// ModLoader caps `modloader.log` at 5 MiB; read with headroom above that and
/// refuse anything larger rather than loading an unbounded file.
const MAX_MODLOADER_LOG_BYTES: u64 = 8 * 1024 * 1024;

/// How many warning/error lines to keep — enough to be useful in the viewer
/// without letting a spammy log dictate memory.
const MAX_LOG_LINES: usize = 100;

/// A best-effort read of what ModLoader actually did on the last launch, scraped
/// from `modloader/modloader.log`. The log is free-form, plugin-authored text
/// with no stable schema, so this is a heuristic summary — the `modloader.ini`
/// the manager writes remains the source of truth for intended state; this is the
/// after-the-fact reality check (did a mod fail to load, was something ignored).
#[derive(Clone, Debug, Default)]
pub(crate) struct ModLoaderLogSummary
{
    /// The ModLoader version from the log's session banner, if found.
    pub(crate) version: Option<String>,
    /// Lines that read as errors/failures (capped).
    pub(crate) errors: Vec<String>,
    /// Lines that read as warnings/skips (capped).
    pub(crate) warnings: Vec<String>,
    /// True when more error/warning lines existed than were kept.
    pub(crate) truncated: bool,
}

impl ModLoaderLogSummary
{
    pub(crate) fn is_clean(&self) -> bool
    {
        return self.errors.is_empty() && self.warnings.is_empty();
    }
}

/// Scrape a ModLoader log into a summary. Heuristic and deliberately
/// conservative: it pulls the version banner and the lines that read as
/// errors/warnings, and never claims more than the free-text log supports.
pub(crate) fn parse_modloader_log(text: &str) -> ModLoaderLogSummary
{
    let mut summary = ModLoaderLogSummary::default();
    for raw in text.lines()
    {
        let line = raw.trim().trim_matches('=').trim();
        if line.is_empty()
        {
            continue;
        }
        if summary.version.is_none()
            && let Some(version) = parse_modloader_log_version(line)
        {
            summary.version = Some(version);
            continue;
        }
        let lower = line.to_ascii_lowercase();
        if is_log_error_line(&lower)
        {
            push_log_line(&mut summary.errors, line, &mut summary.truncated);
        }
        else if is_log_warning_line(&lower)
        {
            push_log_line(&mut summary.warnings, line, &mut summary.truncated);
        }
    }
    return summary;
}

/// Extract a `Mod Loader X.Y.Z` version from a banner line, if present.
fn parse_modloader_log_version(line: &str) -> Option<String>
{
    let lower = line.to_ascii_lowercase();
    let idx = lower.find("mod loader ")?;
    let after = line[idx + "mod loader ".len()..].trim_start();
    let token: String = after
        .chars()
        .take_while(|character| character.is_ascii_digit() || *character == '.')
        .collect();
    return if token.chars().next().is_some_and(|character| character.is_ascii_digit())
    {
        Some(token)
    }
    else
    {
        None
    };
}

fn is_log_error_line(lower: &str) -> bool
{
    return [
        "error",
        "failed",
        "failure",
        "could not",
        "couldn't",
        "cannot",
        "unable to",
    ]
    .iter()
    .any(|needle| lower.contains(needle));
}

fn push_log_line(bucket: &mut Vec<String>, line: &str, truncated: &mut bool)
{
    if bucket.len() >= MAX_LOG_LINES
    {
        *truncated = true;
        return;
    }
    bucket.push(line.to_string());
}

fn is_log_warning_line(lower: &str) -> bool
{
    return [
        "warning",
        "warn:",
        "ignoring",
        "ignored",
        "skipping",
        "skipped",
        "deprecated",
    ]
    .iter()
    .any(|needle| lower.contains(needle));
}

fn ini_sections(text: &str) -> Vec<IniSection>
{
    let mut sections: Vec<IniSection> = vec![IniSection {
        name: String::new(),
        entries: Vec::new(),
    }];
    for raw in text.lines()
    {
        let line = raw.split(';').next().unwrap_or("").trim();
        if let Some(name) = line.strip_prefix('[').and_then(|text| text.strip_suffix(']'))
        {
            sections.push(IniSection {
                name: name.trim().to_string(),
                entries: Vec::new(),
            });
            continue;
        }
        if let Some((key, value)) = line.split_once('=')
            && let Some(section) = sections.last_mut()
        {
            section
                .entries
                .push((key.trim().to_string(), value.trim().to_string()));
        }
    }
    return sections;
}

// --- ModLoader cross-folder conflicts -------------------------------------

/// A game asset that two or more ModLoader mod folders both provide. Because
/// ModLoader sandboxes each mod in its own `modloader/<folder>/`, these files
/// never collide on disk — the manager's content index sees distinct targets —
/// yet at runtime ModLoader makes them fight over the same underlying resource,
/// resolved by folder *priority*, not by profile load order or copy sequence.
/// This is the conflict class the plain target-keyed index cannot see.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct ModLoaderConflict
{
    /// The shared virtual asset (e.g. `infernus.dff`, `data/handling.cfg`).
    pub(crate) asset: String,
    /// Every contending folder with its ModLoader priority, ordered so the
    /// runtime winner (highest priority, ties by folder name) is first.
    pub(crate) contenders: Vec<ModLoaderContender>,
    /// True when the top two contenders share a priority, so ModLoader's winner
    /// is decided by an unspecified tie-break — the user should set distinct
    /// priorities to make the outcome deterministic.
    pub(crate) ambiguous: bool,
    /// True when this is a data file ModLoader **merges** entry-by-entry
    /// (handling.cfg, *.ide, carcols…). Then two mods only truly collide on
    /// overlapping entries (same vehicle/model id); everything else combines — so
    /// this is a soft conflict, not winner-take-all. False for override-only files
    /// (models, textures, .ipl, timecyc…), where the highest-priority folder wins
    /// the whole file.
    pub(crate) mergeable: bool,
}

impl ModLoaderConflict
{
    /// The folder ModLoader will let win this asset at runtime.
    pub(crate) fn winner(&self) -> &str
    {
        return self.contenders
            .first()
            .map(|contender| contender.folder.as_str())
            .unwrap_or("");
    }
}

const MERGEABLE: &[&str] = &[
    "handling.cfg",
    "carcols.dat",
    "carmods.dat",
    "weapon.dat",
    "water.dat",
    "plants.dat",
    "melee.dat",
    "object.dat",
    "surface.dat",
    "surfinfo.dat",
    "surfaud.dat",
    "particle.cfg",
    "procobj.dat",
    "stream.ini",
    "ped.dat",
    "pedstats.dat",
    "statdisp.dat",
    "shopping.dat",
    "cargrp.dat",
    "pedgrp.dat",
    "ar_stats.dat",
    "animgrp.dat",
    "fistfite.dat",
    "gta.dat",
    "default.dat",
];
/// Whether a file is one ModLoader's std.data merges line-by-line, so two mods
/// providing it only collide on entries sharing a key rather than the whole file.
/// An allowlist taken from the std.data trait registrations (AddMerger); anything
/// not listed — including override-only data like timecyc/popcycle/fonts/clothes
/// and all `.ipl`/`.zon` — is treated as winner-take-all.
pub(crate) fn is_mergeable_game_resource_file(target: &str) -> bool
{
    let name = target
        .rsplit('/')
        .next()
        .unwrap_or(target)
        .to_ascii_lowercase();
    // Every IDE is merged by model id.
    if name.ends_with(".ide")
    {
        return true;
    }
    return MERGEABLE.contains(&name.as_str());
}

/// ModLoader-reserved folder names inside `modloader/` — its own state, never a
/// user mod. Dot-prefixed entries are skipped by ModLoader's own scan, so a
/// folder like `.data` or `.profiles` must never be treated as a mod.
fn is_reserved_modloader_folder(folder: &str) -> bool
{
    return folder.starts_with('.') || folder == "(root)";
}

/// One folder contending for a shared ModLoader asset, with the priority
/// ModLoader will apply it at.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct ModLoaderContender
{
    pub(crate) folder: String,
    pub(crate) priority: i32,
}

/// Reduce a ModLoader target to the virtual asset ModLoader actually resolves it
/// to, so two mods in different sandbox folders can be compared. Strips the
/// `modloader/<folder>/` prefix and any `*.img` archive-container segment
/// (loose `infernus.dff` and `gta3.img/infernus.dff` inject the same resource).
/// Streamed model/texture/collision/anim assets are keyed by base name, since
/// ModLoader streams those by resource name regardless of subfolder; everything
/// else keeps its relative path to avoid false collisions on generic names.
pub(crate) fn modloader_virtual_asset(target: &str) -> Option<String>
{
    let mut segments = target.split('/');
    // Advance to the segment right after the `modloader` root segment.
    let mut found_root = false;
    let mut rest: Vec<&str> = Vec::new();
    for segment in segments.by_ref()
    {
        if !found_root
        {
            if segment.eq_ignore_ascii_case("modloader")
            {
                found_root = true;
            }
            continue;
        }
        rest.push(segment);
    }
    if !found_root || rest.len() < SANDBOXED_ASSET_MIN_SEGMENTS
    {
        // Not under a named sandbox folder (rest = [folder, file...]) — nothing
        // to compare across mods.
        return None;
    }
    // Drop the sandbox folder itself, then any archive-container segments.
    let tail: Vec<&str> = rest[1..]
        .iter()
        .copied()
        .filter(|segment| !segment.to_ascii_lowercase().ends_with(".img"))
        .collect();
    let name = tail.last()?.to_ascii_lowercase();
    if name.is_empty()
    {
        return None;
    }
    return if is_streamed_by_name(&name)
    {
        Some(name)
    }
    else
    {
        Some(tail.join("/").to_ascii_lowercase())
    };
}
/// Whether a file name is a streamed asset ModLoader resolves by resource name
/// (so its subfolder is irrelevant to conflicts).
fn is_streamed_by_name(name: &str) -> bool
{
    return [".dff", ".txd", ".col", ".ifp"]
        .iter()
        .any(|ext| name.ends_with(ext));
}

/// Find the assets that two or more distinct ModLoader folders both provide,
/// with the runtime winner decided by ModLoader priority. `entries` should be
/// the `ContentCategory::ModLoader` slice; `priorities` is the parsed
/// `modloader.ini` (default priorities are assumed when absent).
pub(crate) fn modloader_conflicts(
    entries: &[&ContentEntry],
    priorities: &ModLoaderPriorities,
) -> Vec<ModLoaderConflict>
{
    // asset -> set of contending folders.
    let mut by_asset: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for entry in entries
    {
        let (Some(asset), folder) = (
            modloader_virtual_asset(&entry.target),
            modloader_folder(&entry.target),
        ) else {
            continue;
        };
        if is_reserved_modloader_folder(&folder)
        {
            continue;
        }
        // ModLoader never loads a readme, licence or manual: two mods that
        // each ship one do not contend for it.
        if crate::workspace::is_documentation_target(&entry.target)
        {
            continue;
        }
        by_asset.entry(asset).or_default().insert(folder);
    }

    let mut conflicts = Vec::new();
    for (asset, folders) in by_asset
    {
        if folders.len() < CONFLICT_MIN_CONTENDERS
        {
            continue;
        }
        let mut contenders: Vec<ModLoaderContender> = folders
            .into_iter()
            .map(|folder| {
                let priority = priorities.for_folder(&folder);
                ModLoaderContender { folder, priority }
            })
            .collect();
        // Highest priority wins; ties fall back to folder name so the display is
        // stable even where ModLoader's own tie-break is unspecified.
        contenders.sort_by(|left, right| {
            right.priority
                .cmp(&left.priority)
                .then_with(|| left.folder.cmp(&right.folder))
        });
        let ambiguous = contenders
            .get(1)
            .is_some_and(|second| second.priority == contenders[0].priority);
        let mergeable = is_mergeable_game_resource_file(&asset);
        conflicts.push(ModLoaderConflict {
            asset,
            contenders,
            ambiguous,
            mergeable,
        });
    }
    return conflicts;
}

// --- ModLoader priority writer --------------------------------------------

/// ModLoader's default upper bound for folder priorities (`PriorityLimit`).
const MODLOADER_DEFAULT_PRIORITY_LIMIT: i32 = 100;

/// The sandbox folder an install-root target lands in: the segment right after
/// the `modloader` segment (e.g. `modloader/vehicle/gta3.img` → `vehicle`).
/// Returns `None` for a target not inside a named `modloader/<folder>`, or one
/// under a reserved dot-folder (`.data`, `.profiles`) ModLoader would never treat
/// as a mod — so we never write priority/ignore entries for those.
pub(crate) fn modloader_folder_from_target(target: &str) -> Option<String>
{
    let mut segments = target.split('/').filter(|segment| !segment.is_empty());
    let mut found_root = false;
    for segment in segments.by_ref()
    {
        if segment.eq_ignore_ascii_case("modloader")
        {
            found_root = true;
            break;
        }
    }
    if !found_root
    {
        return None;
    }
    let folder = segments.next()?.to_string();
    if is_reserved_modloader_folder(&folder)
    {
        return None;
    }
    return Some(folder);
}

/// The active ModLoader profile named in `[Folder.Config] Profile = …`,
/// defaulting to `Default` (ModLoader's own default) when unset. This is the
/// profile whose `Priority` section actually governs load order, so the manager
/// writes into it rather than assuming `Default`.
pub(crate) fn modloader_active_profile(ini: &str) -> String
{
    return ini_value_in_section(IniLookup { ini, section: "folder.config", key: "profile" }).unwrap_or_else(|| "Default".to_string());
}

/// The `PriorityLimit` from `[Folder.Config]`, defaulting to 100 and floored at
/// 2 so a spread of distinct priorities is always possible.
pub(crate) fn modloader_priority_limit(ini: &str) -> i32
{
    return ini_value_in_section(IniLookup { ini, section: "folder.config", key: "prioritylimit" })
        .and_then(|value| value.parse::<i32>().ok())
        .unwrap_or(MODLOADER_DEFAULT_PRIORITY_LIMIT)
        .max(MODLOADER_PRIORITY_PAIR_DIVISOR_I32);
}

/// First `key = value` in the section whose header equals `section`
/// (case-insensitive), with inline `;` comments stripped.
struct IniLookup<'a>
{
    ini: &'a str,
    section: &'a str,
    key: &'a str,
}

/// Map a mod's rank among the modloader mods (0 = applied first / lowest
/// priority) to a distinct ModLoader priority spread across `[1, limit]` and
/// centered on 50, so managed mods straddle ModLoader's default for unlisted
/// mods and preserve the profile's relative order. A lone mod gets ~50.
pub(crate) fn spread_priority(rank: usize, count: usize, limit: i32) -> i32
{
    let limit = limit.max(MODLOADER_PRIORITY_PAIR_DIVISOR_I32);
    if count <= 1
    {
        return (limit / MODLOADER_PRIORITY_PAIR_DIVISOR_I32).clamp(1, limit);
    }
    let numer = rank as i64 * (limit as i64 - 1);
    let denom = (count - 1) as i64;
    let value = 1 + ((numer + denom / MODLOADER_PRIORITY_PAIR_DIVISOR_I64) / denom) as i32;
    return value.clamp(1, limit);
}

/// Produce a `modloader.ini` that reflects `folder_priorities` (folder name →
/// priority) in the `[Profiles.<profile>.Priority]` section, preserving every
/// other line of `existing` (comments, other sections, unmanaged folders). When
/// there is no existing file, a minimal one is generated that also points
/// `[Folder.Config] Profile` at `profile`. Returns `None` when the section
/// already matches, so the caller can skip a needless write.
pub(crate) fn render_modloader_priority_ini(
    existing: Option<&str>,
    profile: &str,
    limit: i32,
    folder_priorities: &BTreeMap<String, i32>,
) -> Option<String>
{
    let header = format!("[Profiles.{profile}.Priority]");
    // Remaining folders to place, lowercased key → (display name, priority).
    let mut pending: BTreeMap<String, (String, i32)> = folder_priorities
        .iter()
        .map(|(folder, priority)| {
            (
                folder.to_ascii_lowercase(),
                (
                    folder.clone(),
                    (*priority).clamp(
                        MODLOADER_PRIORITY_MIN,
                        limit.max(MODLOADER_PRIORITY_PAIR_DIVISOR_I32),
                    ),
                ),
            )
        })
        .collect();

    let text = existing.unwrap_or("");
    if text.trim().is_empty()
    {
        return Some(fresh_priority_ini(profile, limit, &pending));
    }

    let mut out: Vec<String> = Vec::new();
    let mut in_target = false;
    let mut wrote_section = false;
    let mut changed = false;
    let lines: Vec<&str> = text.lines().collect();
    for line in lines
    {
        let trimmed = line.trim();
        let is_header = trimmed.starts_with('[') && trimmed.ends_with(']');
        if in_target && is_header
        {
            // Leaving the target section: flush any folders not already present.
            flush_pending(&mut out, &mut pending, &mut changed);
            in_target = false;
        }
        if is_header
        {
            in_target = trimmed.eq_ignore_ascii_case(&header);
            if in_target
            {
                wrote_section = true;
            }
            out.push(line.to_string());
            continue;
        }
        if in_target
            && has_replaced_rendered_priority_line(trimmed, &mut pending, &mut out, &mut changed)
        {
            continue;
        }
        out.push(line.to_string());
    }
    // File ended while still inside the target section, or the section was never
    // seen: flush the remainder (adding the section header if needed).
    if in_target
    {
        flush_pending(&mut out, &mut pending, &mut changed);
    }
    else if !wrote_section && !pending.is_empty()
    {
        if out.last().map(|line| !line.trim().is_empty()).unwrap_or(false)
        {
            out.push(String::new());
        }
        out.push(header.clone());
        flush_pending(&mut out, &mut pending, &mut changed);
    }

    if !changed
    {
        return None;
    }
    let mut joined = out.join("\n");
    joined.push('\n');
    return Some(joined);
}

/// A minimal `modloader.ini` created when none exists, pointing the active
/// profile at `profile` and listing the folder priorities.
fn fresh_priority_ini(
    profile: &str,
    limit: i32,
    pending: &BTreeMap<String, (String, i32)>,
) -> String
{
    let mut lines = vec![
        "; Generated by SA Mod Manager: ModLoader folder priority from profile load order."
            .to_string(),
        "[Folder.Config]".to_string(),
        format!("Profile = {profile}"),
        format!("PriorityLimit = {limit}"),
        String::new(),
        format!("[Profiles.{profile}.Priority]"),
    ];
    for (display, priority) in pending.values()
    {
        lines.push(format!("{display} = {priority}"));
    }
    let mut text = lines.join("\n");
    text.push('\n');
    return text;
}

fn flush_pending(
    out: &mut Vec<String>,
    pending: &mut BTreeMap<String, (String, i32)>,
    changed: &mut bool,
)
{
    if pending.is_empty()
    {
        return;
    }
    for (_, (display, priority)) in std::mem::take(pending)
    {
        out.push(format!("{display} = {priority}"));
        *changed = true;
    }
}
/// Append each still-pending folder as a `Folder = priority` line.
fn has_replaced_rendered_priority_line(
    trimmed: &str,
    pending: &mut BTreeMap<String, (String, i32)>,
    out: &mut Vec<String>,
    changed: &mut bool,
) -> bool
{
    let Some((key, _)) = trimmed.split_once('=') else {
        return false;
    };
    let folder_key = key.trim().to_ascii_lowercase();
    let Some((display, priority)) = pending.remove(&folder_key) else {
        return false;
    };
    let replacement = format!("{display} = {priority}");
    if replacement != trimmed
    {
        *changed = true;
    }
    out.push(replacement);
    return true;
}

/// The name of the manager-owned ModLoader profile for a given manager profile.
/// Prefixed and sanitized so it never collides with a user's own profiles and is
/// safe inside `[Profiles.<name>.*]` headers and a `-modprof <name>` argument.
/// ModLoader splits such a header on every dot and ignores one that is not
/// exactly three parts, so a dot a profile name keeps (`v1.2`) left the whole
/// managed profile unread. A dot becomes `~`, which `safe_name` never produces,
/// so two manager profiles cannot share one ModLoader profile.
pub(crate) fn modloader_managed_profile_name(profile_name: &str) -> String
{
    return format!("SAMM_{}", safe_name(profile_name).replace('.', "~"));
}

/// The profile a managed ModLoader profile inherits from: the user's own
/// active profile, so their hand-set priorities and ignore lists still apply,
/// but never a managed one. ModLoader adds a parent's IgnoreMods to its
/// child's, so inheriting another manager profile (left active by
/// `--activate` and `cleanup-run --keep-ini`) ignored every mod it disabled.
pub(crate) fn modloader_managed_parent(active: &str) -> String
{
    let managed = active
        .get(..MANAGED_PROFILE_PREFIX.len())
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case(MANAGED_PROFILE_PREFIX));
    return if managed { "Default".to_string() } else { active.to_string() };
}

/// The prefix of every manager-owned ModLoader profile name.
const MANAGED_PROFILE_PREFIX: &str = "SAMM_";

/// Point `[Folder.Config] Profile` at `profile`, leaving every other line
/// untouched. Used only by an explicit `--activate`; the default renderer keeps
/// the user's active profile and relies on `-modprof`.
pub(crate) fn set_folder_config_profile(text: &str, profile: &str) -> String
{
    return set_folder_config_value(FolderConfigEdit { text, key: "Profile", value: profile });
}

// --- ModLoader native profile (2b) ----------------------------------------

pub(crate) fn render_modloader_managed_profile(
    request: ModLoaderManagedProfileRender<'_>,
) -> Option<String>
{
    let base = request.existing.unwrap_or("");
    let config_result = ensure_profile_config_section(ProfileConfigSectionEdit { text: base, profile: request.profile, parent: request.parent });
    let with_config = config_result.text;
    let config_changed = config_result.changed;
    // Layer the priority section on top of the (possibly config-augmented) text.
    // Passing a non-empty text avoids the "fresh file" path, so we never write a
    // `[Folder.Config] Profile =` line — activation is via -modprof only.
    let priority = render_modloader_priority_ini(
        Some(&with_config),
        request.profile,
        request.limit,
        request.folder_priorities,
    );
    let after_priority = priority.clone().unwrap_or(with_config);
    // Regenerate our own IgnoreMods / IgnoreFiles blocks (we fully own this
    // profile's sections): disabled mods, then per-file exclusion globs.
    let mods_result = set_profile_list_section(ProfileListSectionEdit { text: &after_priority, profile: request.profile, section: "IgnoreMods", entries: request.ignore_folders });
    let after_ignore_mods = mods_result.text;
    let mods_changed = mods_result.changed;
    let files_result = set_profile_list_section(ProfileListSectionEdit { text: &after_ignore_mods, profile: request.profile, section: "IgnoreFiles", entries: request.ignore_files });
    let files_changed = files_result.changed;
    let limit_result = raise_priority_limit(&files_result.text, request.limit);
    // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
    return if config_changed || priority.is_some() || mods_changed || files_changed || limit_result.changed
    {
        Some(limit_result.text)
    }
    else
    {
        None
    };
}

/// Render a `modloader.ini` that expresses the profile as a native ModLoader
/// profile: a `[Profiles.<profile>.Config]` (inheriting `parent` so the user's
/// own settings still apply), a `[Profiles.<profile>.Priority]` section from load
/// order, and a `[Profiles.<profile>.IgnoreMods]` section listing `ignore_folders`
/// — the mods the manager has disabled, so ModLoader skips their folders even
/// when they are physically present (a persistent `modloader/` install). All
/// other content is preserved, and `[Folder.Config]` is left alone — the profile
/// is activated per launch with `-modprof`. Returns `None` when nothing changes.
pub(crate) struct ModLoaderManagedProfileRender<'a>
{
    pub(crate) existing: Option<&'a str>,
    pub(crate) profile: &'a str,
    pub(crate) parent: &'a str,
    pub(crate) limit: i32,
    pub(crate) folder_priorities: &'a BTreeMap<String, i32>,
    pub(crate) ignore_folders: &'a [String],
    pub(crate) ignore_files: &'a [String],
}

fn ensure_profile_config_section(edit: ProfileConfigSectionEdit<'_>) -> RenderedProfileSection
{
    let text = edit.text;
    let profile = edit.profile;
    let parent = edit.parent;
    let mut header = "[Profiles.".to_string();
    header.push_str(profile);
    header.push_str(".Config]");
    let mut parents_line = "Parents = ".to_string();
    parents_line.push_str(parent);
    parents_line.push('\n');
    let has_section = text
        .lines()
        .any(|line| line.trim().eq_ignore_ascii_case(&header));
    if has_section
    {
        // The section is the manager's own: a Parents line an earlier render
        // wrote (another profile was active then) is brought up to date.
        return set_profile_config_parent(ProfileConfigSectionEdit { text, profile, parent });
    }
    if text.trim().is_empty()
    {
        return RenderedProfileSection { text: format!("{header}\n{parents_line}"), changed: true };
    }
    let mut out = text.trim_end().to_string();
    out.push_str("\n\n");
    out.push_str(&header);
    out.push('\n');
    out.push_str(&parents_line);
    return RenderedProfileSection { text: out, changed: true };
}

/// Replace this profile's `[Profiles.<profile>.<section>]` list block (e.g.
/// `IgnoreMods`, `IgnoreFiles`) with one listing `entries`, one bare glob per line
/// in ModLoader's list format. The block is dropped entirely when `entries` is
/// empty. Returns the text and whether it changed. Only this profile's own section
/// is touched; everything else is preserved verbatim.
struct RenderedProfileSection
{
    text: String,
    changed: bool,
}

struct ProfileListSectionEdit<'a>
{
    text: &'a str,
    profile: &'a str,
    section: &'a str,
    entries: &'a [String],
}
/// Raise `[Folder.Config] PriorityLimit` to `limit` when the ini allows less.
/// ModLoader reads the limit only there and clamps every priority to it, so a
/// profile spreading more folders than the limit allows collapsed neighbours
/// into ties, which ModLoader breaks by folder name instead of load order. A
/// higher limit the user set is kept.
fn raise_priority_limit(text: &str, limit: i32) -> RenderedProfileSection
{
    if modloader_priority_limit(text) >= limit
    {
        return RenderedProfileSection { text: text.to_string(), changed: false };
    }
    let value = limit.to_string();
    let raised = set_folder_config_value(FolderConfigEdit { text, key: "PriorityLimit", value: &value });
    return RenderedProfileSection { text: raised, changed: true };
}

/// Set `key = value` in the first `[Folder.Config]` section, leaving every
/// other line untouched: a line already there is replaced, a missing one is
/// added to that section, and a file without the section gains one.
struct FolderConfigEdit<'a>
{
    text: &'a str,
    key: &'a str,
    value: &'a str,
}

fn set_folder_config_value(edit: FolderConfigEdit<'_>) -> String
{
    let text = edit.text;
    let line_text = format!("{} = {}", edit.key, edit.value);
    let mut out: Vec<String> = Vec::new();
    let mut in_folder_config = false;
    let mut replaced = false;
    // Where a missing line goes: after the last line of the first
    // `[Folder.Config]` section that is not blank (or after its header).
    let mut insert_at: Option<usize> = None;
    let mut seen_folder_config = false;
    for line in text.lines()
    {
        let trimmed = line.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']')
        {
            in_folder_config = trimmed.eq_ignore_ascii_case("[Folder.Config]") && !seen_folder_config;
            if in_folder_config
            {
                seen_folder_config = true;
                insert_at = Some(out.len() + 1);
            }
        }
        else if in_folder_config && !trimmed.is_empty()
        {
            insert_at = Some(out.len() + 1);
        }
        let key = trimmed.split('=').next().unwrap_or("").trim();
        // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
        if in_folder_config && !replaced && key.eq_ignore_ascii_case(edit.key)
        {
            out.push(line_text.clone());
            replaced = true;
            continue;
        }
        out.push(line.to_string());
    }
    // A `[Folder.Config]` section without the key takes it in place:
    // a second section of that name left ModLoader two to choose between.
    if !replaced
        && let Some(index) = insert_at
    {
        out.insert(index, line_text.clone());
        replaced = true;
    }
    let mut result = out.join("\n");
    if !replaced
    {
        result.push_str("\n\n[Folder.Config]\n");
        result.push_str(&line_text);
    }
    result.push('\n');
    return result;
}

/// Point an existing managed `[Profiles.<name>.Config]` section's `Parents`
/// at `parent`, adding the line when it is missing. A stale parent kept adding
/// its IgnoreMods and priorities to every later run of the profile.
fn set_profile_config_parent(edit: ProfileConfigSectionEdit<'_>) -> RenderedProfileSection
{
    let header = format!("[Profiles.{}.Config]", edit.profile);
    let wanted = format!("Parents = {}", edit.parent);
    let mut out: Vec<String> = Vec::new();
    let mut in_section = false;
    let mut found = false;
    let mut changed = false;
    let mut header_at: Option<usize> = None;
    for line in edit.text.lines()
    {
        let trimmed = line.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']')
        {
            in_section = trimmed.eq_ignore_ascii_case(&header);
            out.push(line.to_string());
            if in_section && header_at.is_none()
            {
                header_at = Some(out.len());
            }
            continue;
        }
        let (key, value) = trimmed.split_once('=').unwrap_or((trimmed, ""));
        let is_parents_line = key.trim().eq_ignore_ascii_case("parents");
        if in_section && is_parents_line
        {
            found = true;
            if !value.trim().eq_ignore_ascii_case(edit.parent)
            {
                out.push(wanted.clone());
                changed = true;
                continue;
            }
        }
        out.push(line.to_string());
    }
    if !found
        && let Some(index) = header_at
    {
        out.insert(index, wanted);
        changed = true;
    }
    let mut text = out.join("\n");
    if edit.text.ends_with('\n')
    {
        text.push('\n');
    }
    return RenderedProfileSection { text, changed };
}

fn set_profile_list_section(edit: ProfileListSectionEdit<'_>) -> RenderedProfileSection
{
    let text = edit.text;
    let profile = edit.profile;
    let section = edit.section;
    let entries = edit.entries;
    let header = format!("[Profiles.{profile}.{section}]");
    // Drop any existing managed block (header + its body up to the next section),
    // preserving everything else.
    let mut out: Vec<String> = Vec::new();
    let mut skipping = false;
    for line in text.lines()
    {
        let trimmed = line.trim();
        let is_header = trimmed.starts_with('[') && trimmed.ends_with(']');
        if skipping
        {
            if is_header
            {
                skipping = false;
            }
            else
            {
                continue;
            }
        }
        if is_header && trimmed.eq_ignore_ascii_case(&header)
        {
            skipping = true;
            continue;
        }
        out.push(line.to_string());
    }
    if !entries.is_empty()
    {
        if out.last().map(|line| !line.trim().is_empty()).unwrap_or(false)
        {
            out.push(String::new());
        }
        out.push(header);
        for entry in entries
        {
            out.push(entry.clone());
        }
    }
    let mut result = out.join("\n");
    if !result.is_empty() && !result.ends_with('\n')
    {
        result.push('\n');
    }
    let changed = result.trim_end() != text.trim_end();
    return RenderedProfileSection { text: result, changed };
}

/// Ensure a `[Profiles.<profile>.Config]` section exists (creating it with
/// `Parents = parent` when absent, so ModLoader recognizes the profile). Returns
/// the text and whether it was changed.
struct ProfileConfigSectionEdit<'a>
{
    text: &'a str,
    profile: &'a str,
    parent: &'a str,
}

fn ini_value_in_section(lookup: IniLookup<'_>) -> Option<String>
{
    let ini = lookup.ini;
    let section = lookup.section;
    let key = lookup.key;
    let mut in_section = false;
    for raw in ini.lines()
    {
        let line = raw.split(';').next().unwrap_or("").trim();
        if let Some(header) = line.strip_prefix('[').and_then(|section_text| section_text.strip_suffix(']'))
        {
            in_section = header.trim().eq_ignore_ascii_case(section);
            continue;
        }
        if !in_section
        {
            continue;
        }
        if let Some((found, value)) = line.split_once('=')
            && found.trim().eq_ignore_ascii_case(key)
        {
            return Some(value.trim().to_string());
        }
    }
    return None;
}

// --- CLEO viewer ----------------------------------------------------------

/// A CLEO script (.cs/.cs4/.cleo …) paired with the companion files that ship
/// alongside it (its `.ini`, `.fxt`, data files sharing the same name), so the
/// viewer can present a script as the unit a modder actually installs.
pub(crate) struct CleoScript<'a>
{
    pub(crate) script: &'a ContentEntry,
    pub(crate) companions: Vec<&'a ContentEntry>,
}

/// The CLEO viewer's model: plugin modules (`.cleo`), scripts with their
/// companions, plus loose files in the CLEO folder that belong to no script.
pub(crate) struct CleoView<'a>
{
    pub(crate) plugins: Vec<&'a ContentEntry>,
    pub(crate) scripts: Vec<CleoScript<'a>>,
    pub(crate) loose: Vec<&'a ContentEntry>,
}

/// Split CLEO-category entries into plugins, scripts-with-companions and loose
/// files. A companion is a non-script file sharing a script's directory and base
/// name (e.g. `cleo/speedo.cs` owns `cleo/speedo.ini`). Plugin modules (`.cleo`,
/// which CLEO5 loads from `cleo_plugins/`) are their own unit, not script
/// companions.
pub(crate) fn cleo_view<'a>(entries: &[&'a ContentEntry]) -> CleoView<'a>
{
    let mut plugins: Vec<&ContentEntry> = Vec::new();
    let mut scripts: Vec<&ContentEntry> = Vec::new();
    let mut companions_by_key: BTreeMap<(String, String), Vec<&'a ContentEntry>> = BTreeMap::new();
    for &entry in entries
    {
        if is_cleo_plugin(&entry.target)
        {
            plugins.push(entry);
        }
        else if is_cleo_script(&entry.target)
        {
            scripts.push(entry);
        }
        else
        {
            let key = directory_and_stem(&entry.target);
            companions_by_key
                .entry((key.dir.to_string(), key.stem.to_string()))
                .or_default()
                .push(entry);
        }
    }
    plugins.sort_by(|left, right| left.target.cmp(&right.target));
    scripts.sort_by(|left, right| left.target.cmp(&right.target));

    let script_keys: BTreeSet<(String, String)> = scripts
        .iter()
        .map(|script| {
            let key = directory_and_stem(&script.target);
            (key.dir.to_string(), key.stem.to_string())
        })
        .collect();

    let script_rows = scripts
        .iter()
        .map(|&script| {
            let key = directory_and_stem(&script.target);
            let mut companions = companions_by_key
                .get(&(key.dir.to_string(), key.stem.to_string()))
                .cloned()
                .unwrap_or_default();
            companions.sort_by(|left, right| left.target.cmp(&right.target));
            CleoScript { script, companions }
        })
        .collect();
    let loose = companions_by_key
        .iter()
        .filter(|(key, _)| !script_keys.contains(*key))
        .flat_map(|(_, files)| files.iter().copied())
        .collect();
    return CleoView {
        plugins,
        scripts: script_rows,
        loose,
    };
}

/// A CLEO5 plugin module (`.cleo`), loaded from `cleo/cleo_plugins/`.
fn is_cleo_plugin(target: &str) -> bool
{
    return target.to_ascii_lowercase().ends_with(".cleo");
}

/// A CLEO script: `.cs` (CLEO5), `.cs4` (CLEO4 compat), `.cs3` (CLEO3 compat).
/// Uses the shared extension list so this never drifts from detection.
fn is_cleo_script(target: &str) -> bool
{
    return has_cleo_script_extension(&target.to_ascii_lowercase());
}

/// A target's directory and file stem (name without its final extension), used
/// to pair CLEO companions with their script.
struct CleoTargetKey<'a>
{
    dir: &'a str,
    stem: &'a str,
}

fn directory_and_stem(target: &str) -> CleoTargetKey<'_>
{
    let (dir, name) = match target.rfind('/') {
        Some(index) => (&target[..index], &target[index + 1..]),
        None => ("", target),
    };
    let stem = match name.rfind('.') {
        Some(index) => &name[..index],
        None => name,
    };
    return CleoTargetKey { dir, stem };
}

// --- ASI viewer -----------------------------------------------------------

/// The ASI viewer's model: actual `.asi` plugins, the loader/proxy DLLs that
/// bootstrap them (Ultimate ASI Loader and friends), and anything else.
pub(crate) struct AsiView<'a>
{
    pub(crate) plugins: Vec<&'a ContentEntry>,
    pub(crate) loaders: Vec<&'a ContentEntry>,
    pub(crate) other: Vec<&'a ContentEntry>,
}

/// Sort ASI-category entries into plugins, loader/proxy DLLs, and other files.
pub(crate) fn asi_view<'a>(entries: &[&'a ContentEntry]) -> AsiView<'a>
{
    let mut plugins = Vec::new();
    let mut loaders = Vec::new();
    let mut other = Vec::new();
    for &entry in entries
    {
        if entry.target.to_ascii_lowercase().ends_with(".asi")
        {
            plugins.push(entry);
        }
        else if is_asi_loader(&entry.target)
        {
            loaders.push(entry);
        }
        else
        {
            other.push(entry);
        }
    }
    for bucket in [&mut plugins, &mut loaders, &mut other]
    {
        bucket.sort_by(|left, right| left.target.cmp(&right.target));
    }
    return AsiView {
        plugins,
        loaders,
        other,
    };
}

const LOADERS: [&str; 8] = [
    "dinput8.dll",
    "dinput.dll",
    "vorbisfile.dll",
    "vorbishooked.dll",
    "dsound.dll",
    "d3d9.dll",
    "ddraw.dll",
    "dxwrapper.dll",
];
/// Known ASI loader / proxy DLL file names. These hook the game's startup to
/// load `.asi` plugins; normally exactly one should be present.
fn is_asi_loader(target: &str) -> bool
{
    let name = target
        .rsplit('/')
        .next()
        .unwrap_or(target)
        .to_ascii_lowercase();
    return LOADERS.contains(&name.as_str());
}

#[cfg(test)]
mod tests
{
    use crate::prelude::FixtureValue;
/// Fixture values: the content index under judgment is what these name.
const SAMPLE_PROVIDER_COUNT: usize = 3;
const SAMPLE_PRIORITY: i32 = 10;
const SAMPLE_OVERRIDE_PRIORITY: i32 = 80;
const SAMPLE_PARENT_PRIORITY: i32 = 90;
    use super::{EXPECTED_GROUP_ENTRY_COUNT, EXPECTED_HANDLING_FILE_COUNT, EXPECTED_LOG_ERROR_COUNT, MODLOADER_BUILTIN_DEFAULT_PRIORITY, MODLOADER_PRIORITY_PAIR_COUNT, MODLOADER_PRIORITY_TRIPLE_COUNT, MODLOADER_TEST_DEFAULT_PRIORITY, MODLOADER_TEST_HIGH_PRIORITY, MODLOADER_TEST_LIMIT, MODLOADER_TEST_LOW_PRIORITY, MODLOADER_TEST_MID_PRIORITY, MODLOADER_TEST_EXTENDED_LIMIT, ModLoaderManagedProfileRender, asi_view, build_content_index, cleo_view, group_entries, is_mergeable_game_resource_file, modloader_conflicts, modloader_folder_from_target, modloader_virtual_asset, modloader_active_profile, modloader_managed_profile_name, modloader_priority_limit, parse_modloader_log, parse_modloader_priorities, parse_modloader_priorities_for, per_mod_flags, render_modloader_managed_profile, render_modloader_priority_ini, set_folder_config_profile, spread_priority};
    use crate::prelude::*;

    struct TestInstallRoot<'a>
    {
        source: &'a str,
        target: &'a str,
        kind: &'a str,
    }

    fn install_root_fixture(root: TestInstallRoot<'_>) -> ModInstallRootJson
    {
        let source = root.source;
        let target = root.target;
        let kind = root.kind;
        return ModInstallRootJson {
            source: source.to_string(),
            target: target.to_string(),
            kind: kind.to_string(),
            enabled: true,
            optional: false,
        };
    }

    #[test]
    fn single_file_roots_index_their_file_names()
    {
        let base = env::temp_dir().join(format!(
            "sa-mod-manager-content-single-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let a = base.join("a");
        let b = base.join("b");
        write_file(&a.join("EarShot.dll"), "a");
        write_file(&b.join("d3d9.dll"), "b");
        let mods = vec![
            IndexedMod {
                id: "a".to_string(),
                skip_files: Vec::new(),
                source_root: a.clone(),
                roots: vec![install_root_fixture(TestInstallRoot {
                    source: "EarShot.dll",
                    target: ".",
                    kind: "direct",
                })],
            },
            IndexedMod {
                id: "b".to_string(),
                skip_files: Vec::new(),
                source_root: b.clone(),
                roots: vec![install_root_fixture(TestInstallRoot {
                    source: "d3d9.dll",
                    target: ".",
                    kind: "direct",
                })],
            },
        ];

        let index = build_content_index(&mods);
        // Two different single-file roots at the game root are distinct targets,
        // never one empty path shared by both.
        assert!(!index.entries.iter().any(|entry| entry.target.is_empty()));
        assert!(index.entries.iter().any(|entry| entry.target == "EarShot.dll"));
        assert!(index.entries.iter().any(|entry| entry.target == "d3d9.dll"));
        assert!(!index
            .entries
            .iter()
            .any(|entry| entry.providers.len() > 1));
        fs::remove_dir_all(&base).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn spellings_of_one_target_folder_index_as_one_target()
    {
        // The run resolves `./data`, `data/` and `data//` to the game's data
        // folder, but the index kept them as written: three mods writing
        // data/handling.cfg showed three targets and no conflict.
        let base = env::temp_dir().join(format!(
            "sa-mod-manager-content-spelling-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let mods: Vec<IndexedMod> = [("plain", "data"), ("dotted", "./data"), ("doubled", "data//")]
            .into_iter()
            .map(|(id, target)| {
                let source_root = base.join(id);
                write_file(&source_root.join("payload").join("handling.cfg"), id);
                return IndexedMod {
                    id: id.to_string(),
                    skip_files: Vec::new(),
                    source_root,
                    roots: vec![install_root_fixture(TestInstallRoot { source: "payload", target, kind: "direct" })],
                };
            })
            .collect();

        let index = build_content_index(&mods);

        assert_eq!(index.entries.len(), 1, "{:?}", index.entries);
        assert_eq!(index.entries[0].target, "data/handling.cfg");
        assert_eq!(index.entries[0].providers.len(), SAMPLE_PROVIDER_COUNT);
        fs::remove_dir_all(&base).expect("remove fixture");
    }

    #[test]
    fn later_mod_wins_a_conflicting_target_and_is_flagged()
    {
        let base = env::temp_dir().join(format!(
            "sa-mod-manager-content-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let early = base.join("early");
        let late = base.join("late");
        write_file(&early.join("payload").join("handling.cfg"), "early");
        write_file(&late.join("payload").join("handling.cfg"), "late");

        let mods = vec![
            IndexedMod {
                id: "early".to_string(),
                skip_files: Vec::new(),
                source_root: early.clone(),
                roots: vec![install_root_fixture(TestInstallRoot { source: "payload", target: "data", kind: "direct" })],
            },
            IndexedMod {
                id: "late".to_string(),
                skip_files: Vec::new(),
                source_root: late.clone(),
                roots: vec![install_root_fixture(TestInstallRoot { source: "payload", target: "data", kind: "direct" })],
            },
        ];

        let index = build_content_index(&mods);
        assert_eq!(index.entries.len(), 1);
        let entry = &index.entries[0];
        assert_eq!(entry.target, "data/handling.cfg");
        assert_eq!(entry.category, ContentCategory::Data);
        assert_eq!(entry.providers, vec!["early", "late"]);
        assert_eq!(entry.winner(), "late");
        assert!(entry.is_conflict());
        assert_eq!(index.conflict_count(), 1);
        fs::remove_dir_all(&base).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn per_mod_flags_mark_winner_and_loser_of_a_conflict()
    {
        let base = env::temp_dir().join(format!(
            "sa-mod-manager-flags-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let early = base.join("early");
        let late = base.join("late");
        write_file(&early.join("p").join("handling.cfg"), "e");
        write_file(&early.join("p").join("solo.dat"), "e");
        write_file(&late.join("p").join("handling.cfg"), "l");

        let mods = vec![
            IndexedMod {
                id: "early".to_string(),
                skip_files: Vec::new(),
                source_root: early.clone(),
                roots: vec![install_root_fixture(TestInstallRoot { source: "p", target: "data", kind: "direct" })],
            },
            IndexedMod {
                id: "late".to_string(),
                skip_files: Vec::new(),
                source_root: late.clone(),
                roots: vec![install_root_fixture(TestInstallRoot { source: "p", target: "data", kind: "direct" })],
            },
        ];
        let index = build_content_index(&mods);
        let flags = per_mod_flags(&index);

        let early_flags = flags.get("early").expect("the test fixture is created before this assertion reads it");
        assert!(early_flags.overwritten, "early loses handling.cfg");
        assert!(!early_flags.overwrites_others);
        assert_eq!(early_flags.file_count, EXPECTED_HANDLING_FILE_COUNT);

        let late_flags = flags.get("late").expect("the test fixture is created before this assertion reads it");
        assert!(late_flags.overwrites_others, "late wins handling.cfg");
        assert!(!late_flags.overwritten);
        assert!(late_flags.categories.contains(&ContentCategory::Data));
        fs::remove_dir_all(&base).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn case_variant_targets_are_one_conflict()
    {
        let base = env::temp_dir().join(format!(
            "sa-mod-manager-content-case-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let a = base.join("a");
        let b = base.join("b");
        write_file(&a.join("Data").join("Thing.cfg"), "a");
        write_file(&b.join("data").join("thing.cfg"), "b");
        let mods = vec![
            IndexedMod {
                id: "a".to_string(),
                skip_files: Vec::new(),
                source_root: a.clone(),
                roots: vec![install_root_fixture(TestInstallRoot { source: "Data", target: ".", kind: "direct" })],
            },
            IndexedMod {
                id: "b".to_string(),
                skip_files: Vec::new(),
                source_root: b.clone(),
                roots: vec![install_root_fixture(TestInstallRoot { source: "data", target: ".", kind: "direct" })],
            },
        ];
        let index = build_content_index(&mods);
        assert_eq!(
            index.conflict_count(),
            1,
            "Windows paths differing only by case name the same file"
        );
        assert_eq!(
            index.entries[0].providers,
            vec!["a".to_string(), "b".to_string()]
        );
        fs::remove_dir_all(&base).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn cleo_saves_are_excluded_from_the_content_index()
    {
        let base = env::temp_dir().join(format!(
            "sa-mod-manager-cleo-saves-index-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let a = base.join("a");
        let b = base.join("b");
        // Two mods both ship the same CLEO save file — normally a conflict.
        write_file(&a.join("s").join("slot1.sav"), "a");
        write_file(&b.join("s").join("slot1.sav"), "b");

        let mods = vec![
            IndexedMod {
                id: "a".to_string(),
                skip_files: Vec::new(),
                source_root: a.clone(),
                roots: vec![install_root_fixture(TestInstallRoot { source: "s", target: "CLEO/cleo_saves", kind: "cleo_saves" })],
            },
            IndexedMod {
                id: "b".to_string(),
                skip_files: Vec::new(),
                source_root: b.clone(),
                roots: vec![install_root_fixture(TestInstallRoot { source: "s", target: "CLEO/cleo_saves", kind: "cleo_saves" })],
            },
        ];

        let index = build_content_index(&mods);
        assert!(
            index.entries.is_empty(),
            "CLEO save data is user data and must not be indexed"
        );
        assert_eq!(index.conflict_count(), 0, "save data is never a conflict");
        assert!(
            per_mod_flags(&index).is_empty(),
            "no mod is flagged for saves"
        );
        fs::remove_dir_all(&base).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn cleo_view_pairs_scripts_with_their_companions()
    {
        let script = content_entry_fixture("cleo/speedo.cs");
        let ini = content_entry_fixture("cleo/speedo.ini");
        let fxt = content_entry_fixture("cleo/speedo.fxt");
        let orphan = content_entry_fixture("cleo/shared_data.dat");
        let refs = vec![&script, &ini, &fxt, &orphan];

        let view = cleo_view(&refs);
        assert!(view.plugins.is_empty());
        assert_eq!(view.scripts.len(), 1);
        assert_eq!(view.scripts[0].script.target, "cleo/speedo.cs");
        let companions: Vec<&str> = view.scripts[0]
            .companions
            .iter()
            .map(|companion| companion.target.as_str())
            .collect();
        assert_eq!(companions, vec!["cleo/speedo.fxt", "cleo/speedo.ini"]);
        assert_eq!(view.loose.len(), 1);
        assert_eq!(view.loose[0].target, "cleo/shared_data.dat");
    }

    #[test]
    fn cleo_view_separates_plugins_from_scripts()
    {
        let script = content_entry_fixture("cleo/mod.cs");
        let compat = content_entry_fixture("cleo/legacy.cs4");
        let plugin = content_entry_fixture("cleo/cleo_plugins/SA.IniFiles.cleo");
        let refs = vec![&script, &compat, &plugin];

        let view = cleo_view(&refs);
        assert_eq!(view.plugins.len(), 1);
        assert_eq!(view.plugins[0].target, "cleo/cleo_plugins/SA.IniFiles.cleo");
        let scripts: Vec<&str> = view
            .scripts
            .iter()
            .map(|script| script.script.target.as_str())
            .collect();
        assert_eq!(scripts, vec!["cleo/legacy.cs4", "cleo/mod.cs"]);
    }

    #[test]
    fn asi_view_separates_plugins_from_loader_libraries()
    {
        let plugin = content_entry_fixture("scripts/CLEO.asi");
        let loader = content_entry_fixture("dinput8.dll");
        let config = content_entry_fixture("scripts/CLEO.ini");
        let refs = vec![&plugin, &loader, &config];

        let view = asi_view(&refs);
        assert_eq!(view.plugins.len(), 1);
        assert_eq!(view.plugins[0].target, "scripts/CLEO.asi");
        assert_eq!(view.loaders.len(), 1);
        assert_eq!(view.loaders[0].target, "dinput8.dll");
        assert_eq!(view.other.len(), 1);
        assert_eq!(view.other[0].target, "scripts/CLEO.ini");
    }

    #[test]
    fn modloader_priorities_parse_section_and_default()
    {
        let ini = "\
[Config]
DefaultPriority = 60

[Config.Priority]
; comment line
ImVehFt = 100
HD_Roads=30   ; inline comment
";
        let priorities = parse_modloader_priorities(ini);
        assert_eq!(priorities.default, MODLOADER_TEST_DEFAULT_PRIORITY);
        assert_eq!(priorities.for_folder("ImVehFt"), MODLOADER_TEST_LIMIT);
        // Case-insensitive folder lookup.
        assert_eq!(
            priorities.for_folder("hd_roads"),
            MODLOADER_TEST_LOW_PRIORITY
        );
        // Unknown folder falls back to the default.
        assert_eq!(
            priorities.for_folder("SomethingElse"),
            MODLOADER_TEST_DEFAULT_PRIORITY
        );
    }

    #[test]
    fn modloader_priorities_follow_one_profile_and_its_parents()
    {
        // Every manager profile leaves its own `SAMM_<profile>` section. All
        // priority sections were merged, so the last one in the file decided
        // every folder for every profile, and for the game's active profile.
        let ini = "\
[Folder.Config]
Profile = Default

[Profiles.Default.Priority]
Alpha = 10

[Profiles.SAMM_a.Config]
Parents = Default

[Profiles.SAMM_a.Priority]
Beta = 80

[Profiles.SAMM_b.Config]
Parents = Default

[Profiles.SAMM_b.Priority]
Alpha = 90
Beta = 5
";
        let active = parse_modloader_priorities(ini);
        assert_eq!(active.for_folder("alpha"), SAMPLE_PRIORITY);
        assert_eq!(active.for_folder("beta"), MODLOADER_BUILTIN_DEFAULT_PRIORITY);

        let managed = parse_modloader_priorities_for(ini, "SAMM_a");
        assert_eq!(managed.for_folder("alpha"), SAMPLE_PRIORITY, "inherited from Default");
        assert_eq!(managed.for_folder("beta"), SAMPLE_OVERRIDE_PRIORITY);
        let other = parse_modloader_priorities_for(ini, "SAMM_b");
        assert_eq!(other.for_folder("alpha"), SAMPLE_PARENT_PRIORITY, "the profile overrides its parent");
    }

    #[test]
    fn modloader_entries_group_by_their_sandboxed_folder()
    {
        let make = |target: &str| ContentEntry {
            target: target.to_string(),
            category: ContentCategory::ModLoader,
            providers: vec!["m".to_string()],
            claims: Vec::new(),
        };
        let a = make("modloader/ImVehFt/veh.dff");
        let b = make("modloader/ImVehFt/veh.txd");
        let c = make("modloader/HD_Roads/road.txd");
        let refs = vec![&a, &b, &c];

        let groups = group_entries(ContentCategory::ModLoader, &refs);
        let labels: Vec<&str> = groups.iter().map(|(label, _)| label.as_str()).collect();
        assert_eq!(labels, vec!["HD_Roads", "ImVehFt"]);
        let imvehft = groups.iter().find(|(label, _)| label == "ImVehFt").expect("the test fixture is created before this assertion reads it");
        assert_eq!(imvehft.1.len(), EXPECTED_GROUP_ENTRY_COUNT);
    }

    #[test]
    fn non_modloader_entries_group_by_winning_mod()
    {
        let entry = ContentEntry {
            target: "data/handling.cfg".to_string(),
            category: ContentCategory::Data,
            providers: vec!["early".to_string(), "late".to_string()],
            claims: Vec::new(),
        };
        let refs = vec![&entry];
        let groups = group_entries(ContentCategory::Data, &refs);
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].0, "late");
    }

    #[test]
    fn kinds_and_paths_route_to_the_right_viewers()
    {
        let base = env::temp_dir().join(format!(
            "sa-mod-manager-content-cat-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let m = base.join("mod");
        write_file(&m.join("cleo").join("script.cs"), "x");
        write_file(&m.join("asi").join("plugin.asi"), "x");
        write_file(&m.join("ml").join("car.dff"), "x");
        write_file(&m.join("direct").join("text").join("american.gxt"), "x");

        let mods = vec![IndexedMod {
            id: "mod".to_string(),
            skip_files: Vec::new(),
            source_root: m.clone(),
            roots: vec![
                install_root_fixture(TestInstallRoot { source: "cleo", target: "cleo", kind: "cleo" }),
                install_root_fixture(TestInstallRoot { source: "asi", target: ".", kind: "asi" }),
                install_root_fixture(TestInstallRoot { source: "ml", target: "modloader/mymod", kind: "modloader" }),
                install_root_fixture(TestInstallRoot { source: "direct", target: ".", kind: "direct" }),
            ],
        }];

        let index = build_content_index(&mods);
        let category_of = |target: &str| {
            index
                .entries
                .iter()
                .find(|entry| entry.target == target)
                .map(|entry| entry.category)
        };
        assert_eq!(category_of("cleo/script.cs"), Some(ContentCategory::Cleo));
        assert_eq!(category_of("plugin.asi"), Some(ContentCategory::Asi));
        assert_eq!(
            category_of("modloader/mymod/car.dff"),
            Some(ContentCategory::ModLoader)
        );
        assert_eq!(
            category_of("text/american.gxt"),
            Some(ContentCategory::Text)
        );
        fs::remove_dir_all(&base).fixture("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn virtual_asset_strips_sandbox_and_img_container()
    {
        // Streamed model resolves by base name, ignoring the img container.
        assert_eq!(
            modloader_virtual_asset("modloader/ModA/gta3.img/infernus.dff").as_deref(),
            Some("infernus.dff")
        );
        assert_eq!(
            modloader_virtual_asset("modloader/ModB/infernus.dff").as_deref(),
            Some("infernus.dff")
        );
        // Non-streamed data keeps its relative path (minus the sandbox folder).
        assert_eq!(
            modloader_virtual_asset("modloader/ModA/data/handling.cfg").as_deref(),
            Some("data/handling.cfg")
        );
        // A bare sandbox folder with no file is not comparable.
        assert_eq!(modloader_virtual_asset("modloader/ModA").as_deref(), None);
    }

    #[test]
    fn modloader_conflicts_detected_across_sandbox_folders_with_priority_winner()
    {
        // Two vehicle mods each replace infernus.dff in their own folder — no
        // literal target collision, but a real ModLoader runtime conflict.
        let a = modloader_entry("modloader/ModA/infernus.dff");
        let b = modloader_entry("modloader/ModB/gta3.img/infernus.dff");
        let refs = vec![&a, &b];

        let mut priorities = ModLoaderPriorities {
            default: MODLOADER_BUILTIN_DEFAULT_PRIORITY,
            by_folder: BTreeMap::new(),
        };
        priorities
            .by_folder
            .insert("moda".to_string(), MODLOADER_TEST_LOW_PRIORITY);
        priorities
            .by_folder
            .insert("modb".to_string(), MODLOADER_TEST_HIGH_PRIORITY);

        let conflicts = modloader_conflicts(&refs, &priorities);
        assert_eq!(conflicts.len(), 1);
        let conflict = &conflicts[0];
        assert_eq!(conflict.asset, "infernus.dff");
        // Higher priority wins.
        assert_eq!(conflict.winner(), "ModB");
        assert!(!conflict.ambiguous);
    }

    fn modloader_entry(target: &str) -> ContentEntry
    {
        return ContentEntry {
            target: target.to_string(),
            category: ContentCategory::ModLoader,
            providers: vec!["m".to_string()],
            claims: Vec::new(),
        };
    }

    fn content_entry_fixture(target: &str) -> ContentEntry
    {
        return ContentEntry {
            target: target.to_string(),
            category: ContentCategory::Cleo,
            providers: vec!["m".to_string()],
            claims: Vec::new(),
        };
    }

    const MOD_COUNT: usize = 120;
    const FILES_PER_MOD: usize = 6;
    #[test]
    fn a_large_library_indexes_every_target_and_keeps_the_last_provider()
    {
        let base = env::temp_dir().join(format!(
            "sa-mod-manager-content-large-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let mut mods = Vec::new();
        for index in 0..MOD_COUNT
        {
            let source = base.join(format!("mod{index:03}"));
            for file in 0..FILES_PER_MOD
            {
                write_file(
                    &source.join("unique").join(format!("{index}-{file}.cfg")),
                    "unique",
                );
            }
            write_file(&source.join("data").join("shared.cfg"), "shared");
            mods.push(IndexedMod {
                id: format!("mod{index:03}"),
                skip_files: Vec::new(),
                source_root: source,
                roots: vec![install_root_fixture(TestInstallRoot {
                    source: ".",
                    target: ".",
                    kind: "direct",
                })],
            });
        }
        let index = build_content_index(&mods);
        assert_eq!(index.entries.len(), MOD_COUNT * FILES_PER_MOD + 1);
        let shared = index
            .entries
            .iter()
            .find(|entry| entry.target.ends_with("shared.cfg"))
            .fixture("the shared target is indexed");
        assert_eq!(shared.providers.len(), MOD_COUNT);
        assert_eq!(
            shared.providers.last().fixture("providers are listed").as_str(),
            format!("mod{:03}", MOD_COUNT - 1)
        );
        fs::remove_dir_all(&base).fixture("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn targets_differing_only_in_non_ascii_case_are_one_conflict()
    {
        // NTFS folds case beyond ASCII, so `Äpfel.txt` and `äpfel.txt` are one
        // file: a run copies both mods there and the later one wins, as its
        // destination key (Unicode lowercase) says. The index folded only
        // ASCII and listed two unrelated files, hiding the conflict.
        let base = env::temp_dir().join(format!(
            "sa-mod-manager-content-unicode-case-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let a = base.join("a");
        let b = base.join("b");
        write_file(&a.join("data").join("\u{c4}pfel.txt"), "a");
        write_file(&b.join("data").join("\u{e4}pfel.txt"), "b");
        let mods: Vec<IndexedMod> = [("a", &a), ("b", &b)]
            .into_iter()
            .map(|(id, source)| IndexedMod {
                id: id.to_string(),
                skip_files: Vec::new(),
                source_root: source.clone(),
                roots: vec![install_root_fixture(TestInstallRoot { source: "data", target: ".", kind: "direct" })],
            })
            .collect();

        let index = build_content_index(&mods);

        assert_eq!(index.conflict_count(), 1, "one file under two spellings");
        assert_eq!(index.entries[0].providers, vec!["a".to_string(), "b".to_string()]);
        fs::remove_dir_all(&base).fixture("the test fixture is created before this assertion reads it");
    }

    fn write_file(path: &Path, contents: &str)
    {
        if let Some(parent) = path.parent()
        {
            fs::create_dir_all(parent).fixture("the test fixture is created before this assertion reads it");
        }
        fs::write(path, contents).fixture("the test fixture is created before this assertion reads it");
    }
/// Fixture values: the priority spread under judgment is what these name.
const SAMPLE_PRIORITY_02: i32 = 100;
const SAMPLE_SPREAD_START: usize = 2;
/// ModLoader reads a section header as exactly `Profiles`, a profile name and a section.
const MODLOADER_PROFILE_HEADER_PARTS: usize = 3;

    #[test]
    fn equal_priority_conflict_is_flagged_ambiguous()
    {
        let a = modloader_entry("modloader/ModA/player.txd");
        let b = modloader_entry("modloader/ModB/player.txd");
        let refs = vec![&a, &b];
        // Both fall back to the default priority.
        let priorities = ModLoaderPriorities {
            default: MODLOADER_BUILTIN_DEFAULT_PRIORITY,
            by_folder: BTreeMap::new(),
        };

        let conflicts = modloader_conflicts(&refs, &priorities);
        assert_eq!(conflicts.len(), 1);
        assert!(
            conflicts[0].ambiguous,
            "equal priorities are non-deterministic"
        );
        // A single-folder asset is never a conflict.
        let solo = modloader_entry("modloader/ModA/unique.dff");
        assert!(modloader_conflicts(&[&solo], &priorities).is_empty());
    }




    #[test]
    fn mergeable_game_resource_files_are_recognized()
    {
        for f in mergeable_game_resource_files_are_recognized_cases()
        {
            assert!(is_mergeable_game_resource_file(f), "{f} should be mergeable");
        }
        // Override-only data, models, and map files are winner-take-all.
        for f in mergeable_game_resource_files_are_recognized_cases_2()
        {
            assert!(!is_mergeable_game_resource_file(f), "{f} should not be mergeable");
        }
    }



    /// Cases for `mergeable_game_resource_files_are_recognized`, declared apart from the logic that reads them.
    fn mergeable_game_resource_files_are_recognized_cases() -> Vec<&'static str>
    {
        return vec!["modloader/x/data/handling.cfg", "modloader/x/vehicles.ide", "carcols.dat", "weapon.dat",];
    }

    /// Cases for `mergeable_game_resource_files_are_recognized`, declared apart from the logic that reads them.
    fn mergeable_game_resource_files_are_recognized_cases_2() -> Vec<&'static str>
    {
        return vec!["modloader/x/data/timecyc.dat", "modloader/x/data/maps/la.ipl", "modloader/x/infernus.dff", "readme.txt",];
    }
    #[test]
    fn conflict_marks_merge_against_override()
    {
        let priorities = ModLoaderPriorities {
            default: MODLOADER_BUILTIN_DEFAULT_PRIORITY,
            by_folder: BTreeMap::new(),
        };
        // Two mods both ship handling.cfg -> mergeable (soft).
        let a = modloader_entry("modloader/ModA/data/handling.cfg");
        let b = modloader_entry("modloader/ModB/data/handling.cfg");
        let merged = modloader_conflicts(&[&a, &b], &priorities);
        assert_eq!(merged.len(), 1);
        assert!(merged[0].mergeable, "handling.cfg is merged by ModLoader");

        // Two mods both ship an .ipl -> override (hard).
        let c = modloader_entry("modloader/ModA/data/maps/city.ipl");
        let d = modloader_entry("modloader/ModB/data/maps/city.ipl");
        let overridden = modloader_conflicts(&[&c, &d], &priorities);
        assert_eq!(overridden.len(), 1);
        assert!(!overridden[0].mergeable, ".ipl is override-only");
    }

    #[test]
    fn reserved_dot_folders_are_never_treated_as_mods()
    {
        let priorities = ModLoaderPriorities::default();
        // A file under modloader/.data must not become a conflicting "mod folder".
        let cached = modloader_entry("modloader/.data/plugins/x.dff");
        let real = modloader_entry("modloader/RealMod/x.dff");
        assert!(modloader_conflicts(&[&cached, &real], &priorities).is_empty());
        // And the priority/ignore writer never targets a reserved folder.
        assert_eq!(modloader_folder_from_target("modloader/.data/x"), None);
        assert_eq!(modloader_folder_from_target("modloader/.profiles/y"), None);
        assert_eq!(
            modloader_folder_from_target("modloader/RealMod/x").as_deref(),
            Some("RealMod")
        );
    }

    #[test]
    fn folder_from_target_extracts_named_sandbox()
    {
        assert_eq!(
            modloader_folder_from_target("modloader/vehicle/gta3.img").as_deref(),
            Some("vehicle")
        );
        // A target that is itself the sandbox folder yields that folder.
        assert_eq!(
            modloader_folder_from_target("modloader/HD_Roads").as_deref(),
            Some("HD_Roads")
        );
        // Bare `modloader` (no named subfolder) and non-modloader targets yield none.
        assert_eq!(modloader_folder_from_target("modloader").as_deref(), None);
        assert_eq!(modloader_folder_from_target("cleo").as_deref(), None);
    }

    #[test]
    fn spread_priority_is_ordered_distinct_and_centered()
    {
        // Two mods land at the extremes; three straddle the default.
        assert_eq!(
            spread_priority(0, MODLOADER_PRIORITY_PAIR_COUNT, MODLOADER_TEST_LIMIT),
            1
        );
        assert_eq!(
            spread_priority(1, MODLOADER_PRIORITY_PAIR_COUNT, MODLOADER_TEST_LIMIT),
            SAMPLE_PRIORITY_02
        );
        assert_eq!(
            spread_priority(0, MODLOADER_PRIORITY_TRIPLE_COUNT, MODLOADER_TEST_LIMIT),
            1
        );
        assert_eq!(
            spread_priority(1, MODLOADER_PRIORITY_TRIPLE_COUNT, MODLOADER_TEST_LIMIT),
            MODLOADER_TEST_MID_PRIORITY
        );
        assert_eq!(
            spread_priority(SAMPLE_SPREAD_START, MODLOADER_PRIORITY_TRIPLE_COUNT, MODLOADER_TEST_LIMIT),
            SAMPLE_PRIORITY_02
        );
        // A lone mod sits near the default.
        assert_eq!(
            spread_priority(0, 1, MODLOADER_TEST_LIMIT),
            MODLOADER_BUILTIN_DEFAULT_PRIORITY
        );
    }

    #[test]
    fn render_priority_ini_from_scratch_sets_profile_and_section()
    {
        let mut priorities = BTreeMap::new();
        priorities.insert("HD_Roads".to_string(), 1);
        priorities.insert("ImVehFt".to_string(), MODLOADER_TEST_LIMIT);
        let ini = render_modloader_priority_ini(None, "Default", MODLOADER_TEST_LIMIT, &priorities)
            .expect("the test fixture is created before this assertion reads it");

        assert!(ini.contains("[Folder.Config]"));
        assert!(ini.contains("Profile = Default"));
        assert!(ini.contains("[Profiles.Default.Priority]"));
        assert!(ini.contains("HD_Roads = 1"));
        assert!(ini.contains("ImVehFt = 100"));
        // Round-trips through our own reader.
        let parsed = parse_modloader_priorities(&ini);
        assert_eq!(parsed.for_folder("ImVehFt"), MODLOADER_TEST_LIMIT);
        assert_eq!(parsed.for_folder("HD_Roads"), 1);
    }

    #[test]
    fn render_priority_ini_preserves_unrelated_lines_and_updates_in_place()
    {
        let existing = "\
; user notes
[Folder.Config]
Profile = Default
PriorityLimit = 100

[Profiles.Default.Config]
IgnoreAllMods = false

[Profiles.Default.Priority]
ImVehFt = 20
UserMod = 90

[Profiles.Default.IgnoreMods]
_ignore
";
        let mut priorities = BTreeMap::new();
        // Update an existing managed folder and add a new one; UserMod untouched.
        priorities.insert("ImVehFt".to_string(), MODLOADER_TEST_LIMIT);
        priorities.insert("HD_Roads".to_string(), 1);
        let ini = render_modloader_priority_ini(
            Some(existing),
            "Default",
            MODLOADER_TEST_LIMIT,
            &priorities,
        )
        .expect("the test fixture is created before this assertion reads it");

        assert!(ini.contains("; user notes"));
        assert!(ini.contains("[Profiles.Default.Config]"));
        assert!(ini.contains("UserMod = 90"), "unmanaged folder preserved");
        assert!(
            ini.contains("ImVehFt = 100"),
            "managed folder updated in place"
        );
        assert!(ini.contains("HD_Roads = 1"), "new managed folder added");
        assert!(ini.contains("[Profiles.Default.IgnoreMods]"));
        assert!(ini.contains("_ignore"));
        // The new folder is inserted inside the Priority section, before the
        // next section header.
        let priority_idx = ini.find("[Profiles.Default.Priority]").expect("the test fixture is created before this assertion reads it");
        let ignore_idx = ini.find("[Profiles.Default.IgnoreMods]").expect("the test fixture is created before this assertion reads it");
        let hd_idx = ini.find("HD_Roads = 1").expect("the test fixture is created before this assertion reads it");
        assert!(priority_idx < hd_idx && hd_idx < ignore_idx);
    }

    #[test]
    fn render_priority_ini_returns_none_when_already_current()
    {
        let existing = "\
[Folder.Config]
Profile = Default

[Profiles.Default.Priority]
ImVehFt = 100
";
        let mut priorities = BTreeMap::new();
        priorities.insert("ImVehFt".to_string(), MODLOADER_TEST_LIMIT);
        assert!(
            render_modloader_priority_ini(
                Some(existing),
                "Default",
                MODLOADER_TEST_LIMIT,
                &priorities
            )
            .is_none(),
            "no change should skip the write"
        );
    }

    #[test]
    fn active_profile_and_limit_read_from_folder_config()
    {
        let ini = "\
[Folder.Config]
Profile = SAMP
PriorityLimit = 200
";
        assert_eq!(modloader_active_profile(ini), "SAMP");
        assert_eq!(modloader_priority_limit(ini), MODLOADER_TEST_EXTENDED_LIMIT);
        // Defaults when absent.
        assert_eq!(modloader_active_profile(""), "Default");
        assert_eq!(modloader_priority_limit(""), MODLOADER_TEST_LIMIT);
    }

    #[test]
    fn managed_profile_name_is_prefixed_and_sanitized()
    {
        assert_eq!(
            modloader_managed_profile_name("vanilla-plus"),
            "SAMM_vanilla-plus"
        );
        // Spaces and unsafe characters are normalized so the name is safe in an
        // INI header and a -modprof argument.
        let name = modloader_managed_profile_name("My Profile!");
        assert!(name.starts_with("SAMM_"));
        assert!(!name.contains(' '));
        assert!(!name.contains('!'));
    }

    #[test]
    fn a_dotted_profile_name_stays_one_modloader_profile()
    {
        // ModLoader splits `[Profiles.<name>.<section>]` on every dot and
        // ignores a header that is not exactly three parts, and `-modprof`
        // names a profile whole. A profile called `v1.2` was written as
        // `[Profiles.SAMM_v1.2.Priority]`, which ModLoader never read: the
        // run's priorities, ignored mods and ignored files did not apply.
        let managed = modloader_managed_profile_name("v1.2");
        assert_ne!(
            managed,
            modloader_managed_profile_name("v1_2"),
            "two manager profiles never share one ModLoader profile"
        );
        let mut priorities = BTreeMap::new();
        priorities.insert("early_mod".to_string(), 1);
        let ini = render_modloader_managed_profile(ModLoaderManagedProfileRender {
            existing: None,
            profile: &managed,
            parent: "Default",
            limit: MODLOADER_TEST_LIMIT,
            folder_priorities: &priorities,
            ignore_folders: &["off_mod".to_string()],
            ignore_files: &[],
        })
        .fixture("a new managed profile renders");
        let headers: Vec<&str> = ini
            .lines()
            .map(str::trim)
            .filter(|line| line.starts_with("[Profiles."))
            .collect();
        assert!(!headers.is_empty(), "{ini}");
        for header in headers
        {
            let parts: Vec<&str> = header.trim_matches(['[', ']']).split('.').collect();
            assert_eq!(parts.len(), MODLOADER_PROFILE_HEADER_PARTS, "ModLoader reads {header} as a profile section");
            assert_eq!(parts[1], managed, "{header} names the profile -modprof activates");
        }
    }

    #[test]
    fn managed_profile_from_scratch_writes_config_and_priority_without_folder_config()
    {
        let mut priorities = BTreeMap::new();
        priorities.insert("early_mod".to_string(), 1);
        priorities.insert("late_mod".to_string(), MODLOADER_TEST_LIMIT);
        let ini = render_modloader_managed_profile(ModLoaderManagedProfileRender {
            existing: None,
            profile: "SAMM_default",
            parent: "Default",
            limit: MODLOADER_TEST_LIMIT,
            folder_priorities: &priorities,
            ignore_folders: &[],
            ignore_files: &[],
        })
        .expect("the test fixture is created before this assertion reads it");

        assert!(ini.contains("[Profiles.SAMM_default.Config]"));
        assert!(ini.contains("Parents = Default"));
        assert!(ini.contains("[Profiles.SAMM_default.Priority]"));
        assert!(ini.contains("early_mod = 1"));
        assert!(ini.contains("late_mod = 100"));
        // Activation is via -modprof, so the file's default profile is untouched.
        assert!(!ini.contains("[Folder.Config]"));
        // No disabled mods -> no IgnoreMods section.
        assert!(!ini.contains("IgnoreMods"));
    }

    #[test]
    fn managed_profile_writes_ignoremods_for_disabled_folders()
    {
        let mut priorities = BTreeMap::new();
        priorities.insert("enabled_mod".to_string(), MODLOADER_TEST_LIMIT);
        let ignore = vec!["off_mod".to_string(), "also_off".to_string()];
        let ini = render_modloader_managed_profile(ModLoaderManagedProfileRender {
            existing: None,
            profile: "SAMM_default",
            parent: "Default",
            limit: MODLOADER_TEST_LIMIT,
            folder_priorities: &priorities,
            ignore_folders: &ignore,
            ignore_files: &[],
        })
        .expect("the test fixture is created before this assertion reads it");

        assert!(
            ini.contains("[Profiles.SAMM_default.IgnoreMods]"),
            "ini was:\n{ini}"
        );
        assert!(ini.contains("off_mod"));
        assert!(ini.contains("also_off"));
        // Clearing the disabled set removes the IgnoreMods block again.
        let cleared = render_modloader_managed_profile(ModLoaderManagedProfileRender {
            existing: Some(&ini),
            profile: "SAMM_default",
            parent: "Default",
            limit: MODLOADER_TEST_LIMIT,
            folder_priorities: &priorities,
            ignore_folders: &[],
            ignore_files: &[],
        })
        .expect("the test fixture is created before this assertion reads it");
        assert!(
            !cleared.contains("IgnoreMods"),
            "cleared ini was:\n{cleared}"
        );
        assert!(!cleared.contains("off_mod"));
    }

    #[test]
    fn managed_profile_writes_ignorefiles_globs()
    {
        let mut priorities = BTreeMap::new();
        priorities.insert("mod".to_string(), MODLOADER_TEST_LIMIT);
        let ignore_files = vec!["*.dff".to_string(), "to_ignore/bad.txd".to_string()];
        let ini = render_modloader_managed_profile(ModLoaderManagedProfileRender {
            existing: None,
            profile: "SAMM_default",
            parent: "Default",
            limit: MODLOADER_TEST_LIMIT,
            folder_priorities: &priorities,
            ignore_folders: &[],
            ignore_files: &ignore_files,
        })
        .expect("the test fixture is created before this assertion reads it");

        assert!(
            ini.contains("[Profiles.SAMM_default.IgnoreFiles]"),
            "ini was:\n{ini}"
        );
        assert!(ini.contains("*.dff"));
        assert!(ini.contains("to_ignore/bad.txd"));
        // Clearing the globs drops the IgnoreFiles block.
        let cleared = render_modloader_managed_profile(ModLoaderManagedProfileRender {
            existing: Some(&ini),
            profile: "SAMM_default",
            parent: "Default",
            limit: MODLOADER_TEST_LIMIT,
            folder_priorities: &priorities,
            ignore_folders: &[],
            ignore_files: &[],
        })
        .expect("the test fixture is created before this assertion reads it");
        assert!(
            !cleared.contains("IgnoreFiles"),
            "cleared ini was:\n{cleared}"
        );
    }

    #[test]
    fn activate_folder_config_replaces_only_the_profile_line()
    {
        let existing = "\
; user notes
[Folder.Config]
Profile = Default
PriorityLimit = 100

[Profiles.Default.Priority]
ImVehFt = 20
";
        let activated = set_folder_config_profile(existing, "SAMM_save-july-2026");
        assert!(activated.contains("Profile = SAMM_save-july-2026"));
        assert!(!activated.contains("Profile = Default"));
        assert!(activated.contains("; user notes"));
        assert!(activated.contains("PriorityLimit = 100"));
        assert!(activated.contains("[Profiles.Default.Priority]"));
        assert!(activated.contains("ImVehFt = 20"));
    }

    #[test]
    fn activate_folder_config_adds_the_section_when_absent()
    {
        let activated = set_folder_config_profile("[Profiles.X.Priority]\nA = 1\n", "SAMM_x");
        assert!(activated.contains("[Folder.Config]"));
        assert!(activated.contains("Profile = SAMM_x"));
        assert!(activated.contains("[Profiles.X.Priority]"));
    }

    #[test]
    fn documentation_in_two_modloader_folders_is_not_an_asset_conflict()
    {
        // Each mod's readme deployed into its own ModLoader folder was listed
        // as an asset conflict whose "highest priority wins when the game
        // starts". ModLoader never loads a readme, and a file conflict over
        // documentation was already left out.
        let entries = [
            modloader_entry("modloader/ModA/readme.txt"),
            modloader_entry("modloader/ModB/readme.txt"),
            modloader_entry("modloader/ModA/Docs/Manual.pdf"),
            modloader_entry("modloader/ModB/Docs/Manual.pdf"),
            modloader_entry("modloader/ModA/infernus.dff"),
            modloader_entry("modloader/ModB/infernus.dff"),
        ];
        let refs: Vec<&ContentEntry> = entries.iter().collect();
        let priorities = ModLoaderPriorities {
            default: MODLOADER_BUILTIN_DEFAULT_PRIORITY,
            by_folder: BTreeMap::new(),
        };

        let conflicts = modloader_conflicts(&refs, &priorities);

        let assets: Vec<&str> = conflicts.iter().map(|conflict| conflict.asset.as_str()).collect();
        assert_eq!(assets, vec!["infernus.dff"]);
    }

    #[test]
    fn managed_profile_preserves_user_config_and_leaves_default_active()
    {
        let existing = "\
[Folder.Config]
Profile = Default
PriorityLimit = 100

[Profiles.Default.Priority]
UserMod = 70
";
        let mut priorities = BTreeMap::new();
        priorities.insert("my_mod".to_string(), MODLOADER_TEST_LIMIT);
        let ini = render_modloader_managed_profile(ModLoaderManagedProfileRender {
            existing: Some(existing),
            profile: "SAMM_default",
            parent: "Default",
            limit: MODLOADER_TEST_LIMIT,
            folder_priorities: &priorities,
            ignore_folders: &[],
            ignore_files: &[],
        })
        .expect("the test fixture is created before this assertion reads it");

        // The user's own profile, active profile, and priorities are untouched.
        assert!(ini.contains("Profile = Default"));
        assert!(ini.contains("UserMod = 70"));
        // Our managed profile is added, inheriting the user's Default.
        assert!(ini.contains("[Profiles.SAMM_default.Config]"));
        assert!(ini.contains("Parents = Default"));
        assert!(ini.contains("[Profiles.SAMM_default.Priority]"));
        assert!(ini.contains("my_mod = 100"));
    }

    #[test]
    fn managed_profile_returns_none_when_already_current()
    {
        let existing = "\
[Profiles.SAMM_default.Config]
Parents = Default

[Profiles.SAMM_default.Priority]
my_mod = 100
";
        let mut priorities = BTreeMap::new();
        priorities.insert("my_mod".to_string(), MODLOADER_TEST_LIMIT);
        assert!(
            render_modloader_managed_profile(ModLoaderManagedProfileRender {
                existing: Some(existing),
                profile: "SAMM_default",
                parent: "Default",
                limit: MODLOADER_TEST_LIMIT,
                folder_priorities: &priorities,
                ignore_folders: &[],
                ignore_files: &[],
            })
            .is_none()
        );
    }

    #[test]
    fn modloader_log_scrapes_version_errors_and_warnings()
    {
        let log = "\
========================== Mod Loader 0.3.7 ==========================
Using data from \"modloader/late_mod\"
Warning: ignoring file \"readme.txt\"
Failed to read \"modloader/broken/veh.dff\"
Everything loaded fine
Could not open archive gta3.img
";
        let summary = parse_modloader_log(log);
        assert_eq!(summary.version.as_deref(), Some("0.3.7")); // test-values: allow: the compared values are strings (versions, settings text) containing digits, not floats
        assert_eq!(
            summary.errors.len(),
            EXPECTED_LOG_ERROR_COUNT,
            "errors: {:?}",
            summary.errors
        );
        assert!(summary.errors.iter().any(|l| l.contains("Failed to read")));
        assert!(summary.errors.iter().any(|l| l.contains("Could not open")));
        assert_eq!(summary.warnings.len(), 1);
        assert!(summary.warnings[0].contains("ignoring"));
        assert!(!summary.is_clean());
    }

    #[test]
    fn a_code_page_modloader_log_is_still_read()
    {
        // ModLoader writes its log in the system code page, naming each mod
        // folder it loads. One Cyrillic folder name made the whole log invalid
        // UTF-8; read only as UTF-8 it read as absent, and doctor and the UI
        // showed none of the errors it recorded.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-modloader-log-code-page-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let modloader = root.join("modloader");
        fs::create_dir_all(&modloader).fixture("create fixture");
        let mut log: Vec<u8> = b"Using data from \"modloader/".to_vec();
        // literal: allow: the fixture bytes are a Cyrillic folder name as CP1251 writes it
        log.extend([0xCC, 0xEE, 0xE9, b' ', 0xEC, 0xEE, 0xE4]);
        log.extend(b"\"\r\nFailed to read \"modloader/broken/veh.dff\"\r\n");
        fs::write(modloader.join("modloader.log"), &log).fixture("write fixture");

        let summary = read_modloader_log(&root).fixture("the log is read");

        assert!(
            summary.errors.iter().any(|line| line.contains("Failed to read")),
            "the recorded error is reported: {:?}",
            summary.errors
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn modloader_log_clean_run_has_no_findings()
    {
        let log = "\
========================== Mod Loader 0.3.7 ==========================
Using data from \"modloader/a\"
Using data from \"modloader/b\"
";
        let summary = parse_modloader_log(log);
        assert_eq!(summary.version.as_deref(), Some("0.3.7")); // test-values: allow: the compared values are strings (versions, settings text) containing digits, not floats
        assert!(summary.is_clean());
        assert!(!summary.truncated);
    }

    #[test]
    fn activating_a_profile_joins_an_existing_folder_config_section()
    {
        // A `[Folder.Config]` section without a `Profile` line (other settings
        // only) got a second `[Folder.Config]` section appended at the end of
        // modloader.ini for the profile, leaving ModLoader two sections of one
        // name to choose between.
        let ini = "[Folder.Config]
PriorityLimit = 100

[Profiles.Default.Priority]
A = 1
";
        let activated = set_folder_config_profile(ini, "SAMM_p");
        assert_eq!(activated.matches("[Folder.Config]").count(), 1, "{activated}");
        assert_eq!(
            activated,
            "[Folder.Config]
PriorityLimit = 100
Profile = SAMM_p

[Profiles.Default.Priority]
A = 1
"
        );
        assert_eq!(set_folder_config_profile(&activated, "SAMM_p"), activated, "activating again changes nothing");
        // With no such section, one is still added.
        let added = set_folder_config_profile("[Profiles.Default.Priority]
A = 1
", "SAMM_p");
        assert!(added.ends_with("[Folder.Config]
Profile = SAMM_p
"), "{added}");
    }

    #[test]
    fn a_managed_profile_never_inherits_another_managed_profile()
    {
        // ModLoader unions a parent's IgnoreMods into its child. Rendered
        // with `SAMM_pa` left active (an `--activate` run cleaned up with
        // `--keep-ini`), `SAMM_pb` inherited pa's ignore list, so every mod
        // pa disabled was ignored under pb, even one pb enables.
        assert_eq!(super::modloader_managed_parent("SAMM_pa"), "Default");
        assert_eq!(super::modloader_managed_parent("samm_pb"), "Default");
        assert_eq!(super::modloader_managed_parent("MyProfile"), "MyProfile");
        // A Parents line an earlier render wrote is corrected, not kept.
        let existing = "[Profiles.SAMM_pb.Config]\nParents = SAMM_pa\n\n[Folder.Config]\nProfile = SAMM_pa\n";
        let rendered = render_modloader_managed_profile(ModLoaderManagedProfileRender {
            existing: Some(existing),
            profile: "SAMM_pb",
            parent: "Default",
            limit: MODLOADER_TEST_LIMIT,
            folder_priorities: &BTreeMap::new(),
            ignore_folders: &[],
            ignore_files: &[],
        })
        .fixture("the stale parent is rewritten");
        assert!(rendered.contains("[Profiles.SAMM_pb.Config]\nParents = Default\n"), "{rendered}");
        assert!(!rendered.contains("Parents = SAMM_pa"), "{rendered}");
    }
}
