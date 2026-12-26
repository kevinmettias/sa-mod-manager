// check-test-coverage: allow-untested The tests in this file exercise these units and are named for the behavior they guarantee, not for each function they touch.
use crate::prelude::*;

/// Stable profile-bundle JSON field carrying a profile's loader priority overrides.
pub(crate) const BUNDLE_PRIORITY_KEY: &str = "modloader_priority";

/// ModLoader's default folder priority and the lowest priority this manager
/// will write.
const DEFAULT_PRIORITY: i32 = 100;
const MIN_PRIORITY: i32 = 2;

/// Per-profile ModLoader priority overrides (folder name → priority), so two
/// manager profiles can share the same mods but order them differently inside
/// ModLoader. A priority of `0` means the mod is disabled *in ModLoader* — its
/// files are still installed, but ModLoader ignores it and it appears disabled in
/// the in-game Mod Configuration menu. Stored under
/// `.sa-mod-manager/modloader_priority/<profile>.json`; applied to
/// `modloader/modloader.ini`'s active-profile `[Profiles.<profile>.Priority]`
/// section on demand.
#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
struct ModLoaderPriorityFile
{
    version: u32,
    priorities: BTreeMap<String, i32>,
}

pub(crate) fn read_modloader_overrides(state_root: &Path, profile: &str) -> BTreeMap<String, i32>
{
    let path = overrides_path(state_root, profile);
    let Ok(text) = read_capped(&path, MAX_CONTROL_FILE_BYTES) else {
        return BTreeMap::new();
    };
    return serde_json::from_str::<ModLoaderPriorityFile>(&text)
        .map(|file| file.priorities)
        .unwrap_or_default();
}

/// The ModLoader priorities a run of `profile_name` writes: its section
/// rendered as the run renders it, from the profile's mods, load order and
/// priority overrides. The game's `modloader.ini` holds that section only once
/// a run of this profile wrote it; before then, or after its cleanup, it holds
/// ModLoader's own priorities, which say nothing about this profile. `None`
/// when the game's load-order strategy refuses the profile: a run is refused
/// too, so it writes no priorities.
pub(crate) fn profile_modloader_priorities(
    game_root: &Path,
    profile_name: &str,
) -> Option<crate::planning::ModLoaderPriorities>
{
    let Some(layout) = crate::workspace::modloader_layout(game_root) else
    {
        return None;
    };
    let modloader = layout.folder;
    let existing = crate::planning::read_modloader_ini(game_root).unwrap_or_default();
    let state = state_directory(game_root);
    let profile_path = state.join("profiles").join(format!("{}.json", safe_name(profile_name)));
    let Ok(profile) = read_profile_json(&profile_path) else
    {
        return crate::planning::read_modloader_priorities_for_profile(game_root, profile_name);
    };
    let ordered = match crate::planning::order_profile(game_root, profile)
    {
        Ok(ordered) => ordered,
        Err(err) =>
        {
            log_warn!("no ModLoader priorities for `{profile_name}`: {err}");
            return None;
        }
    };
    let overrides = read_modloader_overrides(&state, profile_name);
    let render = crate::planning::ModloaderRender {
        entries: &ordered.profile.mods,
        folder_overrides: &overrides,
        ignore_files: &[],
        modloader_root: &modloader,
        loader_folders: &crate::planning::LoaderFolders::of_game(game_root),
    };
    let rendered = crate::planning::render_profile_modloader_ini(&existing, profile_name, render).ok().flatten();
    let Some(rendered) = rendered else {
        return crate::planning::read_modloader_priorities_for_profile(game_root, profile_name);
    };
    let managed = crate::planning::modloader_managed_profile_name(profile_name);
    return Some(crate::planning::parse_modloader_priorities_for(&rendered, &managed));
}

/// Record `folder`'s priority in an override map, replacing the value the
/// map holds for that folder under any spelling: ModLoader matches folder
/// names without case, so two spellings would be two rules for one folder,
/// and the rendered modloader.ini would keep whichever sorts last rather than
/// the newest. `None` clears the folder's priority.
pub(crate) fn set_folder_priority(
    overrides: &mut BTreeMap<String, i32>,
    folder: &str,
    priority: Option<i32>,
)
{
    overrides.retain(|existing, _| !existing.eq_ignore_ascii_case(folder));
    if let Some(priority) = priority
    {
        overrides.insert(folder.to_string(), priority);
    }
}

pub(crate) fn write_modloader_overrides(
    state_root: &Path,
    profile: &str,
    priorities: &BTreeMap<String, i32>,
) -> Result<(), AppError>
{
    if let Some(game_root) = state_root.parent()
    {
        before_game_state_write(
            game_root,
            &format!("modloader-priorities:{profile}"),
            StateWriteKind::Routine,
        )?;
    }
    let path = overrides_path(state_root, profile);
    crate::reporting::ensure_store_replaceable::<ModLoaderPriorityFile>(
        &path,
        MAX_CONTROL_FILE_BYTES,
        "ModLoader priority overrides",
    )?;
    if let Some(parent) = path.parent()
    {
        fs::create_dir_all(parent)
            .with_context(|| format!("create modloader-priority directory {}", parent.display()))?;
    }
    let file = ModLoaderPriorityFile {
        version: 1,
        priorities: priorities.clone(),
    };
    let mut text = serde_json::to_string_pretty(&file)
        .map_err(|err| AppError::Usage(format!("serialize modloader priorities: {err}")))?;
    text.push('\n');
    write_text_atomic(&path, &text)
        .with_context(|| format!("write modloader priorities {}", path.display()))?;
    return Ok(());
}

/// The active ModLoader profile from `[Folder.Config] Profile = …` (defaults to
/// `Default`, ModLoader's own default), i.e. the profile whose Priority section
/// the game actually reads.
pub(crate) fn active_profile(ini: &str) -> String
{
    return ini_value(IniQuery {
        ini,
        section: "folder.config",
        key: "profile",
    })
    .unwrap_or_else(|| "Default".to_string());
}

/// `PriorityLimit` from `[Folder.Config]` (default 100, floored at 2).
pub(crate) fn priority_limit(ini: &str) -> i32
{
    return ini_value(IniQuery {
        ini,
        section: "folder.config",
        key: "prioritylimit",
    })
    .and_then(|value| value.parse::<i32>().ok())
    .unwrap_or(DEFAULT_PRIORITY)
    .max(MIN_PRIORITY);
}

pub(crate) fn write_priority_section(write: PrioritySectionWrite<'_>) -> String
{
    let existing = write.existing;
    let profile = write.profile;
    let limit = write.limit;
    let overrides = write.overrides;
    let limit = limit.max(MIN_PRIORITY);
    let target = format!("Profiles.{profile}.Priority");
    // Remaining folders to place, keyed lowercase → (display name, priority).
    let mut pending: BTreeMap<String, (String, i32)> = overrides
        .iter()
        .map(|(folder, priority)| {
            (
                folder.to_ascii_lowercase(),
                (folder.clone(), (*priority).clamp(0, limit)),
            )
        })
        .collect();

    let mut out: Vec<String> = Vec::new();
    let mut in_target = false;
    let mut found = false;
    for raw in existing.lines()
    {
        let trimmed = raw.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']')
        {
            if in_target
            {
                flush_pending(&mut out, &mut pending);
            }
            let name = trimmed.trim_start_matches('[').trim_end_matches(']').trim();
            in_target = name.eq_ignore_ascii_case(&target);
            if in_target
            {
                found = true;
            }
            out.push(raw.to_string());
            continue;
        }
        if in_target && has_replaced_pending_priority_line(trimmed, &mut pending, &mut out)
        {
            continue;
        }
        out.push(raw.to_string());
    }
    if in_target
    {
        flush_pending(&mut out, &mut pending);
    }
    if !found && !pending.is_empty()
    {
        if out.last().is_some_and(|line| !line.trim().is_empty())
        {
            out.push(String::new());
        }
        out.push(format!("[{target}]"));
        flush_pending(&mut out, &mut pending);
    }
    // `lines` dropped the final terminator and every `\r`: rejoin with the
    // file's own line ending and end with one, so writing the same priorities
    // again changes nothing (no trailing blank line lost, CRLF kept).
    let line_ending = if existing.contains("\r\n") { "\r\n" } else { "\n" };
    let mut text = out.join(line_ending);
    text.push_str(line_ending);
    return text;
}

struct IniQuery<'a>
{
    ini: &'a str,
    section: &'a str,
    key: &'a str,
}

fn flush_pending(out: &mut Vec<String>, pending: &mut BTreeMap<String, (String, i32)>)
{
    for (display, priority) in pending.values()
    {
        out.push(format!("{display}={priority}"));
    }
    pending.clear();
}

/// Return `existing` with each `overrides` folder set to its priority in the
/// active profile's `[Profiles.<profile>.Priority]` section — updating a matching
/// line in place (preserving its folder-name case), appending new folders to the
/// section, and creating the section if absent. Every other line (comments, other
/// folders, other sections) is preserved. Priorities are clamped to `[0, limit]`,
/// where `0` disables the mod in ModLoader.
pub(crate) struct PrioritySectionWrite<'a>
{
    pub(crate) existing: &'a str,
    pub(crate) profile: &'a str,
    pub(crate) limit: i32,
    pub(crate) overrides: &'a BTreeMap<String, i32>,
}

fn has_replaced_pending_priority_line(
    trimmed: &str,
    pending: &mut BTreeMap<String, (String, i32)>,
    out: &mut Vec<String>,
) -> bool
{
    let code = trimmed.split(';').next().unwrap_or("").trim();
    let Some((key, _)) = code.split_once('=') else {
        return false;
    };
    let key_lower = key.trim().to_ascii_lowercase();
    let Some((display, priority)) = pending.remove(&key_lower) else {
        return false;
    };
    out.push(format!("{display}={priority}"));
    return true;
}

/// Apply a profile's priority overrides to `modloader/modloader.ini`, writing
/// them into the active ModLoader profile's Priority section.
pub(crate) fn apply_modloader_priorities(
    run_lock: &crate::planning::RunLock,
    game_root: &Path,
    overrides: &BTreeMap<String, i32>,
) -> Result<(), AppError>
{
    let Some(path) = crate::workspace::modloader_layout(game_root).and_then(|layout| layout.config_file) else
    {
        return Err(AppError::Usage(
            "ModLoader runtime is not declared by the loaded game package".to_string(),
        ));
    };
    let (existing, encoding) = read_text_any_encoding_capped(&path, MAX_CONTROL_FILE_BYTES).map_err(|err| {
        AppError::Usage(format!(
            "modloader.ini not found at {} — install/run ModLoader first",
            path.display()
        ))
        .context(format!("read ModLoader priority file: {err}"))
    })?;
    let profile = active_profile(&existing);
    let limit = priority_limit(&existing);
    let updated = write_priority_section(PrioritySectionWrite {
        existing: &existing,
        profile: &profile,
        limit,
        overrides,
    });
    let bytes = encode_ini_as_read(&updated, &existing, encoding)?;
    crate::planning::rewrite_game_file_journaled(
        run_lock,
        crate::planning::GameFileRewrite {
            game_root,
            path: &path,
            content: &bytes,
            description: "modloader-priorities",
        },
    )?;
    return Ok(());
}

/// A rendered `modloader.ini` encoded the way the file it came from was
/// written: its line endings, then its encoding. ModLoader writes the file in
/// the system code page and matches folder names byte for byte, so a name
/// re-encoded as UTF-8 would no longer name its folder.
pub(crate) fn encode_ini_as_read(
    rendered: &str,
    original: &str,
    encoding: TextEncoding,
) -> Result<Vec<u8>, AppError>
{
    let mut text = rendered.replace("\r\n", "\n");
    if original.contains("\r\n")
    {
        text = text.replace('\n', "\r\n");
    }
    return encode_text_strict(&text, encoding)
        .map_err(|detail| AppError::Usage(format!("cannot write modloader.ini in its own encoding: {detail}")));
}
pub(crate) fn overrides_path(state_root: &Path, profile: &str) -> PathBuf
{
    return state_root
        .join("modloader_priority")
        .join(format!("{}.json", safe_name(profile)));
}

fn ini_value(query: IniQuery<'_>) -> Option<String>
{
    let ini = query.ini;
    let section = query.section;
    let key = query.key;
    let mut in_section = false;
    for raw in ini.lines()
    {
        let line = raw.split(';').next().unwrap_or("").trim();
        if let Some(header) = line.strip_prefix('[').and_then(|section_text| section_text.strip_suffix(']'))
        {
            in_section = header.trim().eq_ignore_ascii_case(section);
            continue;
        }
        if in_section
            && let Some((found, value)) = line.split_once('=')
            && found.trim().eq_ignore_ascii_case(key)
        {
            return Some(value.trim().to_string());
        }
    }
    return None;
}

#[cfg(test)]
mod tests
{

    #[test]
    fn writing_the_same_priorities_again_changes_nothing()
    {
        // The section was rebuilt from `str::lines`, which drops the final line
        // terminator: a modloader.ini ending in blank lines lost one on every
        // write, so applying unchanged priorities rewrote (and journaled) the
        // file each time, and a CRLF file was turned into LF.
        // literal: allow: the fixture value is the specimen under judgment
        let overrides: BTreeMap<String, i32> = [("My Mod".to_string(), 30)].into_iter().collect();
        let write = |existing: &str| {
            return write_priority_section(PrioritySectionWrite {
                existing,
                profile: "Default",
                // literal: allow: the fixture value is the specimen under judgment
                limit: 100,
                overrides: &overrides,
            });
        };
        for existing in writing_the_same_priorities_again_changes_nothing_cases()
        {
            assert_eq!(write(existing), existing, "an unchanged file stays byte for byte");
        }
        let crlf = "[Folder.Config]\r\nProfile = Default\r\n";
        let written = write(crlf);
        assert!(written.contains("My Mod=30\r\n"), "{written:?}");
        assert!(!written.replace("\r\n", "").contains('\n'), "every line keeps CRLF: {written:?}");
    }


    /// Cases for `writing_the_same_priorities_again_changes_nothing`, declared apart from the logic that reads them.
    fn writing_the_same_priorities_again_changes_nothing_cases() -> Vec<&'static str>
    {
        return vec!["[Profiles.Default.Priority]\nMy Mod=30\n\n\n", "[Profiles.Default.Priority]\r\nMy Mod=30\r\n[Folder.Config]\r\nProfile = Default\r\n",];
    }
    use super::*;

    /// Fixture values: the priority file under judgment is what these name.
    const EXISTING_PRIORITY: i32 = 80;
    const NEW_PRIORITY: i32 = 10;
    const UPDATED_PRIORITY: i32 = 90;
    const APPENDED_PRIORITY: i32 = 30;
    const SAMPLE_LIMIT: i32 = 100;
    const ANOTHER_PRIORITY: i32 = 60;

    #[test]
    fn overrides_round_trip()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-mlprio-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root)
            .expect("the test fixture is created before this assertion reads it");
        let mut priorities = BTreeMap::new();
        priorities.insert("ImVehFt".to_string(), EXISTING_PRIORITY);
        priorities.insert("OldMod".to_string(), 0);
        write_modloader_overrides(&root, "default", &priorities)
            .expect("the test fixture is created before this assertion reads it");
        let read = read_modloader_overrides(&root, "default");
        assert_eq!(read.get("ImVehFt"), Some(&EXISTING_PRIORITY));
        assert_eq!(read.get("OldMod"), Some(&0));
        fs::remove_dir_all(&root)
            .expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn a_priority_change_never_replaces_an_overrides_file_it_could_not_read()
    {
        // An unreadable overrides file reads as no overrides, so changing
        // one mod's priority wrote just that one over every other override,
        // and the next run loaded the mods in a different order.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-mlprio-unreadable-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let path = overrides_path(&root, "default");
        fs::create_dir_all(path.parent().expect("overrides directory"))
            .expect("the test fixture is created before this assertion reads it");
        let damaged = "{\"version\":1,\"priorities\":{\"Keep\":80,}}";
        fs::write(&path, damaged).expect("the test fixture is created before this assertion reads it");

        let mut priorities = read_modloader_overrides(&root, "default");
        priorities.insert("New".to_string(), NEW_PRIORITY);
        let saved = write_modloader_overrides(&root, "default", &priorities);

        assert!(saved.is_err(), "the save is refused, not written over the overrides");
        assert_eq!(
            fs::read_to_string(&path).expect("the test fixture is created before this assertion reads it"),
            damaged
        );
        fs::remove_dir_all(&root)
            .expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn write_section_updates_appends_and_allows_zero()
    {
        let ini = "\
[Folder.Config]
Profile = Default
PriorityLimit = 100

[Profiles.Default.Priority]
; comment kept
ImVehFt=50
HD_Roads=40
";
        let mut overrides = BTreeMap::new();
        overrides.insert("ImVehFt".to_string(), UPDATED_PRIORITY); // update in place
        overrides.insert("NewMod".to_string(), APPENDED_PRIORITY); // append
        overrides.insert("OldMod".to_string(), 0); // disabled (priority 0)
        let out = write_priority_section(PrioritySectionWrite {
            existing: ini,
            profile: "Default",
            limit: SAMPLE_LIMIT,
            overrides: &overrides,
        });

        assert!(out.contains("; comment kept"));
        assert!(out.contains("ImVehFt=90"));
        assert!(out.contains("HD_Roads=40")); // untouched preserved
        assert!(out.contains("NewMod=30"));
        assert!(out.contains("OldMod=0"));
        // The Folder.Config section is preserved.
        assert!(out.contains("PriorityLimit = 100"));
    }

    #[test]
    fn write_section_creates_when_absent()
    {
        let ini = "[Folder.Config]\nProfile = Default\n";
        let mut overrides = BTreeMap::new();
        overrides.insert("Mod".to_string(), ANOTHER_PRIORITY);
        let out = write_priority_section(PrioritySectionWrite {
            existing: ini,
            profile: "Default",
            limit: SAMPLE_LIMIT,
            overrides: &overrides,
        });
        assert!(out.contains("[Profiles.Default.Priority]"));
        assert!(out.contains("Mod=60"));
    }
}
