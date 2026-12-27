//! Writing the run's own profile (priorities, ignored folders and files) into the config of the game's loader.

use super::super::super::content::{LoaderFolders, LoaderRules, ModLoaderManagedProfileRender};
use super::super::super::copy_journal::apply_generated_bytes_with_journal;
use super::{log_warn, ProfileModEntry, Path, fs, AppError, read_text_any_encoding_capped, MAX_CONTROL_FILE_BYTES, TextEncoding, modloader_folder_priorities, read_modloader_overrides, state_directory, apply_folder_overrides, FolderPriorities, encode_text_strict, CopyJournalContext, BTreeMap, BTreeSet, read_profile_json, read_mod_config_json, is_mod_config_deployable, modloader_folders_of};

/// Express the profile's load order as a native loader profile in
/// the loader's config, so the loader's own per-folder priority — the thing
/// that actually decides which sandboxed mod wins a shared asset — matches the
/// order the user set. Written into a profile of the manager's own (inheriting
/// the user's) and activated per launch with the loader's argument, so the
/// user's own profile is never disturbed. A no-op when the manager's profile has
/// no mods in the loader's folder or the file already reflects the same order.
pub(in crate::planning::run) struct ModLoaderPriorityRunContext<'a>
{
    pub(in crate::planning::run) entries: &'a [ProfileModEntry],
    pub(in crate::planning::run) profile_name: &'a str,
    pub(in crate::planning::run) game_root: &'a Path,
    pub(in crate::planning::run) backup_root: &'a Path,
    pub(in crate::planning::run) ledger: &'a crate::planning::DeploymentLedger,
    pub(in crate::planning::run) activate: bool,
}

pub(in crate::planning::run) fn write_modloader_priorities_for_run(
    context: ModLoaderPriorityRunContext<'_>,
    journal: &mut fs::File,
) -> Result<(), AppError>
{
    let Some(layout) = crate::workspace::modloader_layout(context.game_root) else
    {
        return Ok(());
    };
    let Some(ini_path) = layout.config_file.clone() else
    {
        return Ok(());
    };
    // The order of a run is written as a profile; a loader without profiles
    // keeps its own.
    let rules = LoaderRules::of_game(context.game_root);
    let Some(profiles) = rules.profiles() else
    {
        return Ok(());
    };
    // The user's ini may be in their code page or UTF-16, with CRLF lines. It
    // is edited in place and written back the same way; one that cannot be
    // read is left alone, never replaced by a fresh file.
    let existing = if ini_path.exists()
    {
        match read_text_any_encoding_capped(&ini_path, MAX_CONTROL_FILE_BYTES)
        {
            Ok(read) => Some(read),
            Err(err) =>
            {
                log_warn!(
                    "leaving {} unchanged: it could not be read ({err}); the run's loader settings are not applied",
                    ini_path.display()
                );
                return Ok(());
            }
        }
    }
    else
    {
        None
    };
    let encoding = existing
        .as_ref()
        .map(|(_, encoding)| *encoding)
        .unwrap_or(TextEncoding::Utf8);
    let existing: Option<String> = existing.map(|(text, _)| text);
    let existing_ref = existing.as_deref().unwrap_or("");
    let crlf = existing_ref.contains("\r\n");
    let ini_limit = rules.priority_limit(existing_ref);
    let loader_folders = LoaderFolders::of_game(context.game_root);
    let mut folders = modloader_folder_priorities(context.entries, ini_limit, &loader_folders)?;
    // Disabled loader mods still sitting in the loader's folder (a persistent install)
    // are expressed as IgnoreMods so the loader skips them; never ignore a folder an
    // enabled mod is actively using.
    let mut ignore_folders =
        undeployed_modloader_folders(&context, &loader_folders, &folders.priorities)?;
    let deployed_folders = deployed_modloader_folders(&layout.folder);
    let overrides =
        read_modloader_overrides(&state_directory(context.game_root), context.profile_name);
    apply_folder_overrides(&mut folders, &overrides, &mut ignore_folders);
    let FolderPriorities { priorities: folder_priorities, limit } = folders;
    // Mod Loader 0.3.9 follows an ignore entry that names no folder and crashes
    // during startup. An override can outlive the folder it was set
    // for (the mod was disabled before it was ever materialized), so drop those
    // entries at render time; they return automatically once the folder exists.
    ignore_folders.retain(|folder| {
        deployed_folders
            .iter()
            .any(|name| name.eq_ignore_ascii_case(folder))
    });
    // Per-file exclusion globs the profile declares (a hand-added `ignore_files`
    // list), mapped to the loader's own `[IgnoreFiles]` so one file can be hidden
    // inside a mod without editing the mod.
    let ignore_files = profile_ignore_files(context.game_root, context.profile_name)?;
    // Nothing to express: no managed priority and nothing to ignore (ignore
    // lists only mean something where the loader is installed). A profile whose
    // loader mods are all disabled still needs its IgnoreMods written.
    let ignore_files_apply =
        !ignore_files.is_empty() && layout.folder.is_dir();
    // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
    if folder_priorities.is_empty()
        && ignore_folders.is_empty()
        && !ignore_files_apply
        && !context.activate
    {
        return Ok(());
    }
    let managed = profiles.managed_name(context.profile_name);
    // Inherit the user's own active profile so their hand-set priorities and
    // ignore lists still apply; our section only layers the managed mods on top.
    // A managed profile never parents itself or another managed profile (a
    // previous `--activate` can leave `Profile = SAMM_<any>` active).
    let active = profiles.active(existing_ref);
    let parent = profiles.managed_parent(&active);
    let rendered = profiles.render_managed(ModLoaderManagedProfileRender {
        existing: existing.as_deref(),
        profile: &managed,
        parent: &parent,
        limit,
        folder_priorities: &folder_priorities,
        ignore_folders: &ignore_folders,
        ignore_files: &ignore_files,
    });
    let needs_activation = context.activate && !active.eq_ignore_ascii_case(&managed);
    if rendered.is_none() && !needs_activation
    {
        return Ok(());
    }
    let mut rendered = rendered.unwrap_or_else(|| existing_ref.to_string());
    if needs_activation
    {
        rendered = profiles.activate(&rendered, &managed);
    }
    // The renderers work line by line in LF; restore the file's own endings,
    // then its encoding. A name the encoding cannot hold leaves the file alone
    // rather than silently corrupting it.
    if crlf
    {
        rendered = rendered.replace("\r\n", "\n").replace('\n', "\r\n");
    }
    let bytes = match encode_text_strict(&rendered, encoding)
    {
        Ok(bytes) => bytes,
        Err(err) =>
        {
            log_warn!(
                "leaving {} unchanged: the run's loader settings cannot be written in its encoding ({err})",
                ini_path.display()
            );
            return Ok(());
        }
    };
    let mut copy_context = CopyJournalContext {
        game_root: context.game_root,
        backup_root: context.backup_root,
        journal,
        deployment: crate::planning::DeploymentExecution::for_generated_files(),
        ledger: context.ledger,
    };
    return apply_generated_bytes_with_journal(&bytes, &ini_path, &mut copy_context);
}

pub(crate) fn render_profile_modloader_ini(
    existing: &str,
    profile_name: &str,
    render: ModloaderRender<'_>,
) -> Result<Option<String>, AppError>
{
    let ModloaderRender {
        entries,
        folder_overrides,
        ignore_files,
        modloader_root,
        loader_folders,
        rules,
    } = render;
    let Some(profiles) = rules.profiles() else
    {
        return Ok(None);
    };
    let ini_limit = rules.priority_limit(existing);
    let mut folders = modloader_folder_priorities(entries, ini_limit, loader_folders)?;
    let mut ignore_folders: Vec<String> = Vec::new();
    apply_folder_overrides(&mut folders, folder_overrides, &mut ignore_folders);
    let FolderPriorities { priorities: folder_priorities, limit } = folders;
    let deployed_folders = deployed_modloader_folders(modloader_root);
    ignore_folders.retain(|folder| {
        deployed_folders
            .iter()
            .any(|name| name.eq_ignore_ascii_case(folder))
    });
    let managed = profiles.managed_name(profile_name);
    let rendered = profiles.render_managed(ModLoaderManagedProfileRender {
        existing: Some(existing),
        profile: &managed,
        parent: profiles.default_name(),
        limit,
        folder_priorities: &folder_priorities,
        ignore_folders: &ignore_folders,
        ignore_files,
    });
    return Ok(rendered.map(|text| return profiles.activate(&text, &managed)));
}

/// The profile data a render of the loader's config reads.
pub(crate) struct ModloaderRender<'a>
{
    /// The entries in deployment order (`crate::planning::order_profile`).
    pub(crate) entries: &'a [ProfileModEntry],
    pub(crate) folder_overrides: &'a BTreeMap<String, i32>,
    pub(crate) ignore_files: &'a [String],
    pub(crate) modloader_root: &'a Path,
    /// Where the game's loader reads its mods from.
    pub(crate) loader_folders: &'a LoaderFolders,
    /// The numbers and profiles of the game's loader.
    pub(crate) rules: &'a LoaderRules,
}

/// Folder names physically present in the loader's folder. Only those may be
/// ignored, because a loader may crash on an entry that names none; an override
/// for a folder that is added later takes effect on the next render.
pub(in crate::planning::run) fn deployed_modloader_folders(modloader_root: &Path) -> BTreeSet<String>
{
    let mut folders = BTreeSet::new();
    let Ok(entries) = fs::read_dir(modloader_root)
    else
    {
        return folders;
    };
    for entry in entries.flatten()
    {
        if entry
            .file_type()
            .map(|kind| kind.is_dir())
            .unwrap_or(false)
            && let Some(name) = entry.file_name().to_str()
        {
            folders.insert(name.to_string());
        }
    }
    return folders;
}

/// Folders of loader mods the run does **not** deploy (disabled in the
/// profile or in their own mod.json, or held for review), so the loader can be
/// told to ignore them even when they persist on disk. Excludes any folder a
/// deployed mod uses, so a shared folder is never ignored out from under an
/// active mod. Reads the full (unfiltered) profile; an entry whose config is
/// missing or unreadable is skipped rather than failing the run.
pub(in crate::planning::run) fn undeployed_modloader_folders(
    context: &ModLoaderPriorityRunContext<'_>,
    loader_folders: &LoaderFolders,
    enabled_priorities: &BTreeMap<String, i32>,
) -> Result<Vec<String>, AppError>
{
    let profile_path = state_directory(context.game_root)
        .join("profiles")
        .join(format!("{}.json", context.profile_name));
    let profile = read_profile_json(&profile_path)?;
    let enabled: BTreeSet<String> = enabled_priorities.keys().cloned().collect();
    let mut ignore: BTreeSet<String> = BTreeSet::new();
    for entry in &profile.mods
    {
        let Ok(config) = read_mod_config_json(&entry.config) else {
            continue;
        };
        // Every mod the run does not deploy: disabled in the profile or in its
        // own mod.json, or held for review. Only profile-disabled mods were
        // ignored, so a held mod's folder already in place still loaded.
        if entry.enabled && is_mod_config_deployable(&config)
        {
            continue;
        }
        for folder in modloader_folders_of(&config, &entry.root_overrides, loader_folders)
        {
            if !enabled.contains(&folder)
            {
                ignore.insert(folder);
            }
        }
    }
    return Ok(ignore.into_iter().collect());
}

/// Per-file exclusion globs declared by the profile's hand-added `ignore_files`
/// array (preserved verbatim in the profile's `extra` map). Each becomes an entry
/// of the run's own profile; the loader matches them against a file's
/// basename and its mod-relative path (`*`/`?` globs, case-insensitive). Absent or
/// malformed → no exclusions.
pub(in crate::planning::run) fn profile_ignore_files(game_root: &Path, profile_name: &str) -> Result<Vec<String>, AppError>
{
    let profile_path = state_directory(game_root)
        .join("profiles")
        .join(format!("{profile_name}.json"));
    let profile = read_profile_json(&profile_path)?;
    return Ok(extract_ignore_files(&profile.extra));
}

/// Pull a `["*.dff", …]` string array out of the profile's unmodeled `extra`,
/// trimming blanks. Anything that is not an array of string_list is ignored.
pub(in crate::planning::run) fn extract_ignore_files(extra: &BTreeMap<String, serde_json::Value>) -> Vec<String>
{
    return extra
        .get("ignore_files")
        .and_then(|value| value.as_array())
        .map(|items| {
            items
                .iter()
                .filter_map(|item| item.as_str())
                .map(|text| text.trim().to_string())
                .filter(|text| !text.is_empty())
                .collect()
        })
        .unwrap_or_default();
}
