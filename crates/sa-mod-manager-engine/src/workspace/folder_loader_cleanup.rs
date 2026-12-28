// check-test-coverage: allow-untested The tests in this file exercise these units and are named for the behavior they guarantee, not for each function they touch.
use crate::capabilities::{PluginOperation, PluginScope, resolve_operation_plugin};
use crate::prelude::*;

/// The program's own profiles in the loader's config whose profile is gone, and
/// whether one of them was in use. Pruning is an ini edit, so the caller journals the write.
#[derive(Clone, Debug, Default)]
pub struct FolderLoaderPrune
{
    /// The ini's new bytes, in its own encoding and line endings.
    pub rendered: Option<Vec<u8>>,
    pub removed_profiles: Vec<String>,
    pub reset_active_profile: bool,
}

/// What the safe fixes of `doctor --fix` changed.
#[derive(Clone, Debug, Default)]
pub struct SafeDoctorFixes
{
    /// The journal of the loader config's rewrite, when the prune changed it.
    pub prune_journal: Option<PathBuf>,
    /// The stale managed profiles the prune removed.
    pub removed_profiles: Vec<String>,
    /// The catalog fixes applied to the profile.
    pub fixed: Vec<String>,
}

/// Apply the safe fixes a game has: prune the program's stale profiles from its
/// loader's config (journaled), when it has such a loader, and apply the catalog
/// fixes to `profile`. The run lock is a
/// parameter so every caller holds it from before that config is read
/// through the profile edits: the UI's own copy of these steps took it only
/// around the ini write, so it read the ini, and with nothing to prune edited
/// the profile, under a live run.
pub fn apply_safe_doctor_fixes(
    game_root: &Path,
    profile: &str,
    run_lock: &crate::planning::RunLock,
) -> Result<SafeDoctorFixes, AppError>
{
    let prune = prune_stale_managed_profiles(game_root)?;
    let mut fixes = SafeDoctorFixes {
        removed_profiles: prune.removed_profiles,
        ..Default::default()
    };
    if let Some(content) = prune.rendered
    {
        if let Some(ini) =
            crate::workspace::folder_loader_layout(game_root).and_then(|layout| layout.config_file)
        {
            let journal = crate::planning::rewrite_game_file_journaled(
                run_lock,
                crate::planning::GameFileRewrite {
                    game_root,
                    path: &ini,
                    content: &content,
                    // domain-vocabulary: allow: stable journal operation key
                    description: "loader-prune",
                },
            )?;
            fixes.prune_journal = Some(journal);
        }
    }
    // Without a rule there is nothing to look for in the profile, which a game
    // that has never run through the program does not have yet.
    if super::has_compat_rules(game_root)
    {
        fixes.fixed = super::apply_compat_fixes(game_root, profile)?;
    }
    return Ok(fixes);
}

/// What [`apply_safe_doctor_fixes`] would change now, one line for each. What cannot
/// be worked out is not promised.
pub fn waiting_safe_fixes(game_root: &Path, profile: &str) -> Vec<String>
{
    let label = crate::workspace::loader_label(game_root);
    let stale = prune_stale_managed_profiles(game_root).map(|prune| return prune.removed_profiles).unwrap_or_default();
    let mut waiting: Vec<String> = stale.into_iter().map(|name| return format!("take out the {label} profile {name}, which nothing uses")).collect();
    if super::has_compat_rules(game_root)
    {
        waiting.extend(super::waiting_compat_fixes(game_root, profile).unwrap_or_default());
    }
    return waiting;
}

/// Whether the package of the game at `game_root` declares anything the safe
/// fixes work from: rules of the catalog, a loader whose config keeps profiles,
/// or checks of its own. A folder no package claims has none.
pub fn offers_safe_fixes(game_root: &Path) -> bool
{
    let has_own_checks = || {
        return resolve_operation_plugin(PluginScope::GameRoot(game_root), PluginOperation::Diagnose)
            .is_ok_and(|plugin| return plugin.is_some());
    };
    return super::has_compat_rules(game_root)
        || crate::planning::LoaderRules::of_game(game_root).profiles().is_some()
        || has_own_checks();
}

pub fn prune_stale_managed_profiles(game_root: &Path) -> Result<FolderLoaderPrune, AppError>
{
    let mut result = FolderLoaderPrune::default();
    let Some(ini_path) =
        crate::workspace::folder_loader_layout(game_root).and_then(|layout| layout.config_file)
    else
    {
        return Ok(result);
    };
    let rules = crate::planning::LoaderRules::of_game(game_root);
    let Some(profiles) = rules.profiles() else
    {
        return Ok(result);
    };
    // A loader may write the file in the system code page; read only as UTF-8,
    // a Cyrillic folder name hid every stale profile and the ini read clean.
    let Ok((text, encoding)) = read_text_any_encoding_capped(&ini_path, MAX_CONTROL_FILE_BYTES) else {
        return Ok(result);
    };
    // Each live profile's managed name, as a run writes it into the ini.
    let live: BTreeSet<String> = fs::read_dir(state_directory(game_root).join("profiles"))
        .map(|entries| {
            entries
                .filter_map(|entry| entry.ok())
                .filter_map(|entry| {
                    let name = entry.file_name().to_string_lossy().to_string();
                    name.strip_suffix(".json")
                        .map(|profile| profiles.managed_name(profile).to_ascii_lowercase())
                })
                .collect()
        })
        .unwrap_or_default();
    let live_values: Vec<serde_json::Value> = live
        .iter()
        .map(|name| return serde_json::Value::String(name.clone()))
        .collect();
    let payload = serde_json::json!({
        "text": text,
        "live_managed_profiles": live_values,
    });
    let Some(response) = rules.ask("prune_stale_profiles", payload)
    else
    {
        return Ok(result);
    };
    if let Some(removed) = response.get("removed_profiles").and_then(serde_json::Value::as_array)
    {
        result.removed_profiles = removed
            .iter()
            .filter_map(serde_json::Value::as_str)
            .map(str::to_string)
            .collect();
    }
    result.reset_active_profile = response
        .get("reset_active_profile")
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(false);
    if let Some(rendered) = response.get("rendered").and_then(serde_json::Value::as_str)
    {
        result.rendered = Some(super::loader_priority::encode_ini_as_read(rendered, &text, encoding)?);
    }
    return Ok(result);
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn prunes_only_sections_for_missing_profiles()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-modloader-prune-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let ini = root.join("modloader").join("modloader.ini");
        fs::create_dir_all(&root).fixture("create fixture");
        fs::write(root.join("gta_sa.exe"), b"exe").fixture("write fixture");
        fs::create_dir_all(ini.parent().fixture("parent")).fixture("create fixture");
        fs::create_dir_all(state_directory(&root).join("profiles")).fixture("create fixture");
        fs::write(state_directory(&root).join("profiles").join("keep.json"), "{}")
            .fixture("write fixture");
        fs::write(
            &ini,
            "[Folder.Config]\nProfile = SAMM_gone\n\n[Profiles.SAMM_keep.Priority]\nA = 1\n\n[Profiles.SAMM_gone.Priority]\nB = 2\n",
        )
        .fixture("write fixture");

        let result = prune_stale_managed_profiles(&root).fixture("prune");
        let rendered = String::from_utf8(result.rendered.fixture("changed")).fixture("a UTF-8 fixture");
        assert!(rendered.contains("Profiles.SAMM_keep.Priority"));
        assert!(!rendered.contains("SAMM_gone.Priority"));
        assert!(rendered.contains("Profile = Default"));
        assert!(result.reset_active_profile);
        assert_eq!(result.removed_profiles, vec!["SAMM_gone".to_string()]);
        fs::remove_dir_all(&root).fixture("remove fixture");
    }


    #[test]
    fn pruning_a_stale_section_keeps_every_section_after_it()
    {
        // Skipping a stale section never ended at the next header, so every
        // section after it was deleted too: other live profiles' priorities
        // and IgnoreMods, and the user's own profiles.
        let root = prune_fixture(
            "after-stale",
            &["keep"],
            "[Folder.Config]\nProfile = SAMM_keep\n[Profiles.SAMM_gone.Priority]\nB = 2\n[Profiles.SAMM_keep.Config]\nParents = Default\n[Profiles.SAMM_keep.Priority]\nA = 1\n[Profiles.Mine.Priority]\nC = 3\n",
        );

        let result = prune_stale_managed_profiles(&root).fixture("prune");

        let rendered = String::from_utf8(result.rendered.fixture("changed")).fixture("a UTF-8 fixture");
        assert!(!rendered.contains("SAMM_gone") && !rendered.contains("B = 2"), "{rendered}");
        for kept in pruning_a_stale_section_keeps_every_section_after_it_cases()
        {
            assert!(rendered.contains(kept), "`{kept}` is kept: {rendered}");
        }
        assert_eq!(result.removed_profiles, vec!["SAMM_gone".to_string()]);
        fs::remove_dir_all(&root).fixture("remove fixture");
    }


    /// Cases for `pruning_a_stale_section_keeps_every_section_after_it`, declared apart from the logic that reads them.
    fn pruning_a_stale_section_keeps_every_section_after_it_cases() -> Vec<&'static str>
    {
        return vec!["[Profiles.SAMM_keep.Config]", "[Profiles.SAMM_keep.Priority]", "A = 1", "[Profiles.Mine.Priority]", "C = 3"];
    }
    #[test]
    fn a_live_profile_with_a_dot_in_its_name_is_not_stale()
    {
        // A profile may be named `v1.2`; its sections are
        // `[Profiles.SAMM_v1~2.*]`, since ModLoader ignores a header with a
        // dot in the profile name. The live sections stay; the dotted
        // spelling earlier runs wrote, which ModLoader never read, is stale.
        let root = prune_fixture(
            "dotted",
            &["v1.2"],
            "[Folder.Config]\nProfile = SAMM_v1~2\n[Profiles.SAMM_v1~2.Priority]\nA = 1\n[Profiles.SAMM_v1.2.Priority]\nA = 1\n",
        );

        let result = prune_stale_managed_profiles(&root).fixture("prune");

        assert_eq!(result.removed_profiles, vec!["SAMM_v1.2".to_string()]);
        assert!(!result.reset_active_profile, "the live profile stays active");
        let rendered = String::from_utf8(result.rendered.fixture("the stale spelling is pruned")).fixture("a UTF-8 fixture");
        assert!(rendered.contains("[Profiles.SAMM_v1~2.Priority]"), "{rendered}");
        assert!(!rendered.contains("[Profiles.SAMM_v1.2.Priority]"), "{rendered}");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn a_code_page_ini_is_pruned_and_written_back_as_it_was()
    {
        // ModLoader writes modloader.ini in the system code page: a Russian
        // install names its folders in CP1251. The prune read the file only as
        // UTF-8, so it found nothing to prune and `modloader prune` reported
        // the ini clean though a stale managed profile was still in it.
        let ini_text = "[Folder.Config]\r\nProfile = Default\r\n\r\n[Profiles.Default.Priority]\r\n\u{41c}\u{43e}\u{439} \u{43c}\u{43e}\u{434} = 80\r\n\r\n[Profiles.SAMM_gone.Priority]\r\nx = 5\r\n";
        // The Cyrillic letters above, as CP1251 writes them.
        // literal: allow: the fixture bytes are the specimen under judgment
        let cyrillic_name: &[u8] = &[0xCC, 0xEE, 0xE9, b' ', 0xEC, 0xEE, 0xE4];
        let root = prune_fixture("code-page", &["keep"], "");
        let ini = root.join("modloader").join("modloader.ini");
        let mut bytes: Vec<u8> = Vec::new();
        for character in ini_text.chars()
        {
            let code = u32::from(character);
            // literal: allow: CP1251 places the Cyrillic block at a fixed offset from Unicode
            let byte = if code < 0x80 { code } else { code - 0x410 + 0xC0 };
            bytes.push(u8::try_from(byte).fixture("a CP1251 byte"));
        }
        fs::write(&ini, &bytes).fixture("write fixture");

        let result = prune_stale_managed_profiles(&root).fixture("prune");

        assert_eq!(result.removed_profiles, vec!["SAMM_gone".to_string()], "the stale profile is found");
        let rendered = result.rendered.fixture("the ini is rewritten");
        let has = |needle: &[u8]| rendered.windows(needle.len()).any(|window| window == needle);
        assert!(has(cyrillic_name), "the folder name keeps its CP1251 bytes");
        assert!(!has(b"SAMM_gone"), "the stale profile is gone");
        assert!(has(b"= 80\r\n"), "the lines keep their CRLF endings");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    fn prune_fixture(name: &str, profiles: &[&str], ini_text: &str) -> PathBuf
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-modloader-prune-{name}-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let ini = root.join("modloader").join("modloader.ini");
        fs::create_dir_all(&root).fixture("create fixture");
        fs::write(root.join("gta_sa.exe"), b"exe").fixture("write fixture");
        fs::create_dir_all(ini.parent().fixture("parent")).fixture("create fixture");
        fs::create_dir_all(state_directory(&root).join("profiles")).fixture("create fixture");
        for profile in profiles
        {
            fs::write(state_directory(&root).join("profiles").join(format!("{profile}.json")), "{}")
                .fixture("write fixture");
        }
        fs::write(&ini, ini_text).fixture("write fixture");
        return root;
    }
}
