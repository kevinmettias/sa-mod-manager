// check-test-coverage: allow-untested The tests in this file exercise these units and are named for the behavior they guarantee, not for each function they touch.
use crate::prelude::*;

/// Each remaining entry keeps a 100-priority step; fixtures use position two.
#[cfg(test)]
const LOAD_ORDER_STEP: usize = 100;
#[cfg(test)]
const SAMPLE_POSITION: usize = 2;

/// What removing an imported mod would delete or edit.
#[derive(Clone, Debug, Default)]
pub(crate) struct ModRemoval
{
    pub(crate) id: String,
    pub(crate) config_dir: Option<PathBuf>,
    pub(crate) library_dir: Option<PathBuf>,
    pub(crate) local_package_dir: Option<PathBuf>,
    pub(crate) profiles: Vec<String>,
    /// Profiles that do not parse, so removal cannot tell whether they list
    /// the mod: reported, since one repaired later may still name it.
    pub(crate) unreadable_profiles: Vec<String>,
    pub(crate) bytes: u64,
    pub(crate) trash_batches: Vec<PathBuf>,
    /// The game-folder files a `bootstrap-install` of the mod put in place,
    /// when one is recorded: removal waits for `bootstrap-uninstall`.
    pub(crate) bootstrap_files: Option<Vec<String>>,
}

pub(crate) fn plan_mod_removal(game_root: &Path, mod_id: &str) -> Result<ModRemoval, AppError>
{
    let id = safe_name(mod_id);
    let state = state_directory(game_root);
    let config_dir = state.join("mods").join(&id);
    let library_dir = state.join("library").join(&id);
    let local_package_dir = state.join("local-packages").join(&id);
    let mut removal = ModRemoval {
        id: id.clone(),
        config_dir: config_dir.is_dir().then_some(config_dir.clone()),
        library_dir: library_dir.is_dir().then_some(library_dir.clone()),
        local_package_dir: local_package_dir.is_dir().then_some(local_package_dir.clone()),
        profiles: Vec::new(),
        unreadable_profiles: Vec::new(),
        bytes: 0,
        trash_batches: Vec::new(),
        bootstrap_files: recorded_bootstrap_files(game_root, &id),
    };
    if let Some(path) = &removal.config_dir
    {
        removal.bytes += directory_size(path);
    }
    if let Some(path) = &removal.library_dir
    {
        removal.bytes += directory_size(path);
    }
    if let Some(path) = &removal.local_package_dir
    {
        removal.bytes += directory_size(path);
    }

    let profiles_dir = state.join("profiles");
    if let Ok(entries) = fs::read_dir(&profiles_dir)
    {
        for entry in entries.filter_map(|entry| entry.ok())
        {
            let path = entry.path();
            // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
            if !path.is_file() || path.extension().and_then(OsStr::to_str) != Some("json")
            {
                continue;
            }
            let Ok(profile) = read_profile_json(&path) else {
                let name = path.file_stem().and_then(OsStr::to_str).unwrap_or_default();
                removal.unreadable_profiles.push(name.to_string());
                continue;
            };
            let referenced = profile.mods.iter().any(|member| {
                member.id == id
                    || member
                        .config
                        .parent()
                        .and_then(Path::file_name)
                        .and_then(OsStr::to_str)
                        == Some(id.as_str())
            });
            if referenced
            {
                removal.profiles.push(profile.name);
            }
        }
    }

    // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
    if removal.config_dir.is_none()
        && removal.library_dir.is_none()
        && removal.local_package_dir.is_none()
        && removal.profiles.is_empty()
    {
        return Err(AppError::Usage(format!(
            "no imported mod `{id}` found under {}",
            state.display()
        )));
    }
    return Ok(removal);
}

/// The destinations a recorded `bootstrap-install` of the mod wrote, or
/// `None` when it has none. A record that does not read still counts: its
/// files can be in the game folder all the same.
fn recorded_bootstrap_files(game_root: &Path, id: &str) -> Option<Vec<String>>
{
    let record = state_directory(game_root)
        .join("bootstrap-installs")
        .join(format!("{id}.json"));
    if !record.is_file()
    {
        return None;
    }
    let files = super::collect_bootstrap_installs(game_root)
        .into_iter()
        .find(|install| install.mod_id == id)
        .map_or_else(Vec::new, |install| install.files.into_iter().map(|file| file.destination).collect());
    return Some(files);
}

/// Whether removal leaves the mod's extracted library source in place.
#[derive(Clone, Copy)]
pub(crate) enum LibraryRetention
{
    Keep,
    Discard,
}

impl LibraryRetention
{
    fn is_keeping(self) -> bool
    {
        return matches!(self, LibraryRetention::Keep);
    }
}

fn directory_size(path: &Path) -> u64
{
    return collect_files_recursive(path)
        .map(|files| {
            files
                .iter()
                .filter_map(|file| fs::metadata(file).ok())
                .map(|metadata| metadata.len())
                .sum()
        })
        .unwrap_or(0);
}

/// Remove the mod's library/config folders and drop it from every profile.
/// `keep_library` leaves the extracted source in place (re-import is cheap).
pub(crate) fn remove_mod(
    game_root: &Path,
    mod_id: &str,
    keep_library: LibraryRetention,
) -> Result<ModRemoval, AppError>
{
    let keep_library = keep_library.is_keeping();
    let mut removal = plan_mod_removal(game_root, mod_id)?;
    // The runtime files a bootstrap install put in the game folder outlive
    // the mod's record otherwise: still loaded, and no longer listed.
    if let Some(files) = &removal.bootstrap_files
    {
        return Err(bootstrap_still_installed(&removal.id, files));
    }
    let state = state_directory(game_root);
    let profiles_dir = state.join("profiles");
    let profile_paths: Vec<PathBuf> = removal
        .profiles
        .iter()
        .map(|name| profiles_dir.join(format!("{name}.json")))
        .collect();
    // Keep the pre-removal profile files recoverable before rewriting them.
    if let Some(batch) = crate::workspace::trash::copy_paths_to_trash(
        game_root,
        "profiles",
        &profile_paths,
    )?
    {
        removal.trash_batches.push(batch);
    }
    for profile_name in removal.profiles.clone()
    {
        let path = profiles_dir.join(format!("{profile_name}.json"));
        let mut profile = read_profile_json(&path)?;
        let is_removed = |member: &ProfileModEntry| {
            return member.id == removal.id
                || member
                    .config
                    .parent()
                    .and_then(Path::file_name)
                    .and_then(OsStr::to_str)
                    == Some(removal.id.as_str());
        };
        let removed_slots = super::separators::shown_slots(&profile.mods, is_removed);
        profile.mods.retain(|member| !is_removed(member));
        let forgot = super::membership::try_forget_profile_mod_references(&mut profile, &removal.id);
        if !removed_slots.is_empty() || forgot
        {
            write_profile_json_file(&path, game_root, &profile)?;
        }
        if !removed_slots.is_empty()
        {
            super::separators::shift_separators_after_removal(&state, &profile_name, &removed_slots)?;
        }
    }
    forget_mod_records(game_root, &mut removal)?;
    // The cached update result is keyed by the id too; it is only a cache, so
    // nothing is kept: the next mod under this id gets its own check.
    super::update_check::forget_update_cache(game_root, &removal.id);
    if let Some(path) = &removal.config_dir
        && let Some(batch) =
            crate::workspace::trash::move_paths_to_trash(game_root, "mod-config", std::slice::from_ref(path))?
    {
        removal.trash_batches.push(batch);
    }
    if !keep_library
        && let Some(path) = &removal.library_dir
        && let Some(batch) =
            crate::workspace::trash::move_paths_to_trash(game_root, "mod-library", std::slice::from_ref(path))?
    {
        removal.trash_batches.push(batch);
    }
    if let Some(path) = &removal.local_package_dir
        && let Some(batch) = crate::workspace::trash::move_paths_to_trash(
            game_root,
            "local-packages",
            std::slice::from_ref(path),
        )?
    {
        removal.trash_batches.push(batch);
    }
    if keep_library
    {
        removal.library_dir = None;
    }
    return Ok(removal);
}

/// The refusal for a mod whose bootstrap install is still in the game folder.
fn bootstrap_still_installed(id: &str, files: &[String]) -> AppError
{
    let names: Vec<&str> = files
        .iter()
        .map(|file| Path::new(file).file_name().and_then(OsStr::to_str).unwrap_or(file.as_str()))
        .collect();
    let listed = if names.is_empty()
    {
        "its files".to_string()
    }
    else
    {
        names.join(", ")
    };
    return AppError::Usage(format!(
        "mod `{id}` still has a bootstrap install in the game folder ({listed}); run `bootstrap-uninstall {id}` first, so those files leave with the mod"
    ));
}

/// Drop the mod's presentation record and the owner's notes, which are keyed
/// by its id: left behind, the next mod imported under that id would inherit
/// them. The files are copied to the trash first so the records stay recoverable.
fn forget_mod_records(game_root: &Path, removal: &mut ModRemoval) -> Result<(), AppError>
{
    let state = state_directory(game_root);
    let mut records = super::display_meta::read_display_meta(&state);
    let mut meta = super::mod_meta::read_mod_meta(&state);
    let has_record = records.contains_key(&removal.id);
    let has_meta = meta.contains_key(&removal.id);
    if !has_record && !has_meta
    {
        return Ok(());
    }
    let mut paths = Vec::new();
    if has_record
    {
        paths.push(super::display_meta::display_meta_path(&state));
    }
    if has_meta
    {
        paths.push(super::mod_meta::mod_meta_path(&state));
    }
    if let Some(batch) = crate::workspace::trash::copy_paths_to_trash(game_root, "mod-records", &paths)?
    {
        removal.trash_batches.push(batch);
    }
    if records.remove(&removal.id).is_some()
    {
        super::display_meta::write_display_meta(&state, &records)?;
    }
    if meta.remove(&removal.id).is_some()
    {
        super::mod_meta::write_mod_meta(&state, &meta)?;
    }
    return Ok(());
}

#[cfg(test)]
mod tests
{
    use super::*;
    #[test]
    fn removal_drops_profile_entries_and_directories()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-modremove-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        fs::create_dir_all(state.join("mods").join("probe")).fixture("create fixture");
        fs::create_dir_all(state.join("library").join("probe").join("source"))
            .fixture("create fixture");
        fs::create_dir_all(state.join("local-packages").join("probe"))
            .fixture("create fixture");
        fs::write(
            state.join("local-packages").join("probe").join("manifest.json"),
            "{}",
        )
        .fixture("create fixture");
        fs::create_dir_all(state.join("profiles")).fixture("create fixture");
        let config = state.join("mods").join("probe").join("mod.json");
        fs::write(
            &config,
            r#"{"version":1,"id":"probe","package":"x","install_roots":[]}"#,
        )
        .fixture("write fixture");
        fs::write(
            state.join("profiles").join("keep.json"),
            format!(
                r#"{{"version":1,"name":"keep","game_root":"{}","mods":[{{"id":"probe","enabled":true,"load_order":100,"config":"{}"}}]}}"#,
                root.display().to_string().replace('\\', "\\\\"),
                config.display().to_string().replace('\\', "\\\\")
            ),
        )
        .fixture("write fixture");

        let removal = remove_mod(&root, "probe", LibraryRetention::Discard).fixture("remove");
        assert_eq!(removal.profiles, vec!["keep".to_string()]);
        assert!(!state.join("mods").join("probe").exists());
        assert!(!state.join("library").join("probe").exists());
        assert!(!state.join("local-packages").join("probe").exists());
        let profile = fs::read_to_string(state.join("profiles").join("keep.json"))
            .fixture("read profile");
        assert!(!profile.contains("probe"));
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn removing_a_mod_keeps_each_separator_above_the_same_mod()
    {
        // A separator's position is a display slot in the profile's list.
        // Removing a mod above it moved every later mod up a slot but left
        // the separator's number alone, so it fell onto the next mod down.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-modremove-separators-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        fs::create_dir_all(state.join("profiles")).fixture("create fixture");
        let mut entries = Vec::new();
        for (slot, id) in ["a", "b", "c", "d"].into_iter().enumerate()
        {
            let config = state.join("mods").join(id).join("mod.json");
            fs::create_dir_all(config.parent().fixture("config dir")).fixture("create fixture");
            fs::write(
                &config,
                format!(r#"{{"version":1,"id":"{id}","package":"x","install_roots":[]}}"#),
            )
            .fixture("write fixture");
            entries.push(serde_json::json!({
                "id": id,
                "enabled": true,
                "load_order": slot * LOAD_ORDER_STEP,
                "config": config,
            }));
        }
        fs::write(
            state.join("profiles").join("keep.json"),
            serde_json::json!({"version": 1, "name": "keep", "mods": entries}).to_string(),
        )
        .fixture("write fixture");
        let separator = crate::workspace::Separator {
            id: "s1".to_string(),
            name: "Graphics".to_string(),
            position: SAMPLE_POSITION,
        };
        crate::workspace::write_separators(&state, "keep", &[separator]).fixture("write separators");

        remove_mod(&root, "a", LibraryRetention::Discard).fixture("remove");

        let separators = crate::workspace::read_separators(&state, "keep");
        let mut shown = read_profile_json(&state.join("profiles").join("keep.json"))
            .fixture("read profile")
            .mods;
        shown.sort_by(|left, right| {
            left.load_order
                .cmp(&right.load_order)
                .then_with(|| left.id.cmp(&right.id))
        });
        assert_eq!(shown[separators[0].position].id, "c", "Graphics stays above c");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }




    #[test]
    fn a_removed_mods_title_and_notes_do_not_pass_to_the_next_mod_with_its_id()
    {
        // The mod's presentation record and the owner's notes are keyed by
        // its id. Removing the mod left both behind, so the next, unrelated
        // mod imported under that id showed the old Nexus title and notes.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-modremove-meta-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        let config = state.join("mods").join("probe").join("mod.json");
        fs::create_dir_all(config.parent().fixture("config dir")).fixture("create fixture");
        fs::write(
            &config,
            r#"{"version":1,"id":"probe","package":"x","install_roots":[]}"#,
        )
        .fixture("write fixture");
        let mut records = BTreeMap::new();
        for id in a_removed_mods_title_and_notes_do_not_pass_to_the_next_mod_with_its_id_cases()
        {
            records.insert(
                id.to_string(),
                ModDisplayRecord {
                    title: Some(format!("{id} from Nexus")),
                    source_kind: "nexus".to_string(),
                    ..Default::default()
                },
            );
        }
        crate::workspace::write_display_meta(&state, &records).fixture("write display records");
        let mut meta = BTreeMap::new();
        for id in a_removed_mods_title_and_notes_do_not_pass_to_the_next_mod_with_its_id_cases_2()
        {
            meta.insert(
                id.to_string(),
                crate::workspace::ModMeta {
                    note: format!("notes on {id}"),
                    ..Default::default()
                },
            );
        }
        crate::workspace::write_mod_meta(&state, &meta).fixture("write mod notes");

        let removal = remove_mod(&root, "probe", LibraryRetention::Discard).fixture("remove");

        let records = crate::workspace::read_display_meta(&state);
        let meta = crate::workspace::read_mod_meta(&state);
        assert!(!records.contains_key("probe"), "the removed mod's title is gone");
        assert!(!meta.contains_key("probe"), "the removed mod's notes are gone");
        assert!(records.contains_key("other"), "other mods keep their titles");
        assert!(meta.contains_key("other"), "other mods keep their notes");
        let kept_in_trash = removal.trash_batches.iter().any(|batch| {
            return collect_files_recursive(batch).is_ok_and(|files| {
                files.iter().any(|file| {
                    fs::read_to_string(file).is_ok_and(|text| text.contains("probe from Nexus"))
                })
            });
        });
        assert!(kept_in_trash, "the removed records stay recoverable from the trash");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }



    /// Cases for `a_removed_mods_title_and_notes_do_not_pass_to_the_next_mod_with_its_id`, declared apart from the logic that reads them.
    fn a_removed_mods_title_and_notes_do_not_pass_to_the_next_mod_with_its_id_cases() -> Vec<&'static str>
    {
        return vec!["probe", "other"];
    }

    /// Cases for `a_removed_mods_title_and_notes_do_not_pass_to_the_next_mod_with_its_id`, declared apart from the logic that reads them.
    fn a_removed_mods_title_and_notes_do_not_pass_to_the_next_mod_with_its_id_cases_2() -> Vec<&'static str>
    {
        return vec!["probe", "other"];
    }

    #[test]
    fn a_removed_mods_update_result_does_not_pass_to_the_next_mod_with_its_id()
    {
        // The cached update result is keyed by the mod's id, like its title
        // and notes. Removing the mod left it, so the next, unrelated mod
        // imported under that id showed the old mod's "update available",
        // with its version and download, until its own check ran.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-modremove-update-cache-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        let config = state.join("mods").join("probe").join("mod.json");
        fs::create_dir_all(config.parent().fixture("config dir")).fixture("create fixture");
        fs::write(&config, r#"{"version":1,"id":"probe","package":"x","install_roots":[]}"#)
            .fixture("write fixture");
        let other = state.join("mods").join("other").join("mod.json");
        fs::create_dir_all(other.parent().fixture("config dir")).fixture("create fixture");
        fs::write(&other, r#"{"version":1,"id":"other","package":"y","install_roots":[]}"#)
            .fixture("write fixture");
        let cache = state.join("update").join("cache");
        fs::create_dir_all(&cache).fixture("create fixture");
        for id in a_removed_mods_update_result_does_not_pass_to_the_next_mod_with_its_id_cases()
        {
            fs::write(
                cache.join(format!("{id}.json")),
                serde_json::json!({
                    "version": 1,
                    "checked_unix": 1,
                    "item": {
                        "mod_id": id,
                        "latest_version": "2.0",
                        "scheme": "semver",
                        "relation": "newer",
                        "status": "update-available",
                        "source_kind": "github",
                        "checked_unix": 1
                    }
                })
                .to_string(),
            )
            .fixture("write cached result");
        }
        assert!(crate::workspace::read_update_cache(&root).contains_key("probe"), "fixture is cached");

        remove_mod(&root, "probe", LibraryRetention::Discard).fixture("remove");

        let cached = crate::workspace::read_update_cache(&root);
        assert!(!cached.contains_key("probe"), "the removed mod's update result is gone");
        assert!(cached.contains_key("other"), "other mods keep theirs");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }


    /// Cases for `a_removed_mods_update_result_does_not_pass_to_the_next_mod_with_its_id`, declared apart from the logic that reads them.
    fn a_removed_mods_update_result_does_not_pass_to_the_next_mod_with_its_id_cases() -> Vec<&'static str>
    {
        return vec!["probe", "other"];
    }
    #[test]
    fn a_removed_mods_rules_and_choices_do_not_pass_to_a_namesake()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-modremove-references-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        fs::create_dir_all(state.join("mods").join("fix")).fixture("create fixture");
        let entry = |id: &str, load_order: i32| ProfileModEntry {
            id: id.to_string(),
            enabled: true,
            load_order,
            config: state.join("mods").join(id).join("mod.json"),
            ..Default::default()
        };
        let mut profile = ProfileJson {
            name: "refs".to_string(),
            mods: vec![entry("fix_hd", 0), entry("base", 1), entry("fix", LOAD_ORDER_STEP as i32)],
            load_order_rules: vec![ProfileOrderRule {
                before: "base".to_string(),
                after: "fix".to_string(),
                ..Default::default()
            }],
            ..Default::default()
        };
        profile.extra.insert("winners".to_string(), serde_json::json!({"x.dat": "fix"}));
        write_profile_json(&root, &profile).fixture("write fixture profile");
        remove_mod(&root, "fix", LibraryRetention::Discard).fixture("remove");
        let read = load_profile_for_edit(&root, "refs").fixture("read profile");
        assert!(read.load_order_rules.is_empty(), "{:?}", read.load_order_rules);
        assert!(!read.extra.contains_key("winners"), "{:?}", read.extra);
        let order = crate::workspace::plan_load_order(&root, "refs").fixture("plan order");
        let ids: Vec<&str> = order.order.iter().map(|entry| entry.id.as_str()).collect();
        assert_eq!(ids, vec!["fix_hd", "base"], "no rule names fix_hd");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn a_profile_removal_could_not_read_is_reported()
    {
        // A profile that does not parse was skipped without a word: once
        // repaired it still listed the removed mod, whose config was gone.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-modremove-unreadable-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        fs::create_dir_all(state.join("mods").join("probe")).fixture("create fixture");
        fs::write(
            state.join("mods").join("probe").join("mod.json"),
            r#"{"version":1,"id":"probe","package":"x","install_roots":[]}"#,
        )
        .fixture("write fixture");
        fs::create_dir_all(state.join("profiles")).fixture("create fixture");
        fs::write(state.join("profiles").join("broken.json"), r#"{"mods":[{"id":"probe""#).fixture("write fixture");

        let removal = plan_mod_removal(&root, "probe").fixture("plan removal");

        assert_eq!(removal.unreadable_profiles, vec!["broken".to_string()]);
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn a_mod_with_a_bootstrap_install_is_kept_until_the_install_is_undone()
    {
        // `mod remove` removed a mod whose `bootstrap-install` had put
        // dinput8.dll in the game folder, and said nothing of it: the loader
        // stayed installed for a mod the manager no longer listed, and its
        // record kept any later mod of that id from installing its own.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-modremove-bootstrap-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        fs::create_dir_all(state.join("mods").join("loader")).fixture("create fixture");
        fs::write(
            state.join("mods").join("loader").join("mod.json"),
            r#"{"version":1,"id":"loader","package":"x","install_roots":[]}"#,
        )
        .fixture("write fixture");
        fs::create_dir_all(state.join("bootstrap-installs")).fixture("create fixture");
        let destination = root.join("dinput8.dll").display().to_string();
        let record = serde_json::json!({
            "version": 1,
            "mod_id": "loader",
            "installed_unix": 1,
            "files": [{"destination": destination, "action": "copied"}],
        });
        fs::write(state.join("bootstrap-installs").join("loader.json"), record.to_string()).fixture("write fixture");

        let refused = remove_mod(&root, "loader", LibraryRetention::Discard);

        let message = refused.err().map_or_else(String::new, |err| err.to_string());
        assert!(message.contains("bootstrap-uninstall loader"), "{message}");
        assert!(message.contains("dinput8.dll"), "{message}");
        assert!(state.join("mods").join("loader").is_dir(), "nothing is removed");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
}
