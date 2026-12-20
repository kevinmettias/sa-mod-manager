// check-test-coverage: allow-untested The tests in this file exercise these units and are named for the behavior they guarantee, not for each function they touch.
use crate::prelude::*;

/// A managed profile folder is named `<prefix>_<profile>`; the prefix is five
/// bytes and the path has a root plus one component.
const MANAGED_PREFIX_BYTES: usize = 5;

/// The sections ModLoader keeps under one `[Profiles.<name>]`.
const PROFILE_SUBSECTIONS: [&str; 6] =
    ["config", "priority", "ignorefiles", "ignoremods", "includemods", "exclusivemods"];

/// Stale manager-owned `[Profiles.SAMM_*]` sections and an active profile that
/// no longer exists. Pruning is an ini edit, so the caller journals the write.
#[derive(Clone, Debug, Default)]
pub(crate) struct ModloaderPrune
{
    /// The ini's new bytes, in its own encoding and line endings.
    pub(crate) rendered: Option<Vec<u8>>,
    pub(crate) removed_profiles: Vec<String>,
    pub(crate) reset_active_profile: bool,
}

/// What the SA-specific safe fixes (`doctor --fix`) changed.
#[derive(Clone, Debug, Default)]
pub(crate) struct SafeDoctorFixes
{
    /// The journal of the `modloader.ini` rewrite, when the prune changed it.
    pub(crate) prune_journal: Option<PathBuf>,
    /// The stale managed profiles the prune removed.
    pub(crate) removed_profiles: Vec<String>,
    /// The catalog fixes applied to the profile.
    pub(crate) fixed: Vec<String>,
}

/// Apply the SA-specific safe fixes: prune stale managed ModLoader profiles
/// (journaled) and apply the catalog fixes to `profile`. The run lock is a
/// parameter so every caller holds it from before `modloader.ini` is read
/// through the profile edits: the UI's own copy of these steps took it only
/// around the ini write, so it read the ini, and with nothing to prune edited
/// the profile, under a live run.
pub(crate) fn apply_safe_doctor_fixes(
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
            crate::workspace::modloader_layout(game_root).and_then(|layout| layout.config_file)
        {
            let journal = crate::planning::rewrite_game_file_journaled(
                run_lock,
                crate::planning::GameFileRewrite {
                    game_root,
                    path: &ini,
                    content: &content,
                    description: "modloader-prune",
                },
            )?;
            fixes.prune_journal = Some(journal);
        }
    }
    fixes.fixed = super::apply_compat_fixes(game_root, profile)?;
    return Ok(fixes);
}

pub(crate) fn prune_stale_managed_profiles(game_root: &Path) -> Result<ModloaderPrune, AppError>
{
    let mut result = ModloaderPrune::default();
    let Some(ini_path) =
        crate::workspace::modloader_layout(game_root).and_then(|layout| layout.config_file)
    else
    {
        return Ok(result);
    };
    // ModLoader writes the file in the system code page; read only as UTF-8,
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
                        .map(|profile| crate::planning::modloader_managed_profile_name(profile).to_ascii_lowercase())
                })
                .collect()
        })
        .unwrap_or_default();
    // A section belongs to a live profile when it is that profile's own
    // `[Profiles.SAMM_<name>]` or one of its subsections. Matching whole
    // managed names keeps the dotted spelling earlier runs wrote
    // (`SAMM_v1.2`, now `SAMM_v1~2`) from passing for a live profile.
    let is_live = |section: &str| {
        let section = section.to_ascii_lowercase();
        return live
            .iter()
            .any(|managed| section == *managed || section.starts_with(&format!("{managed}.")));
    };

    let mut out: Vec<String> = Vec::new();
    let mut skipping = false;
    let mut removed: BTreeSet<String> = BTreeSet::new();
    for line in text.lines()
    {
        let trimmed = line.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']')
        {
            // Every header starts a new section: only a stale managed one is
            // dropped, and dropping ends at the next header.
            match managed_section(trimmed)
            {
                Some(section) if !is_live(section) =>
                {
                    removed.insert(managed_profile_of(section).to_string());
                    skipping = true;
                    continue;
                }
                _ => skipping = false,
            }
        }
        if skipping
        {
            continue;
        }
        if let Some(profile) = managed_active_profile(trimmed)
        {
            if !is_live(&format!("SAMM_{profile}"))
            {
                out.push("Profile = Default".to_string());
                result.reset_active_profile = true;
                continue;
            }
        }
        out.push(line.to_string());
    }
    if removed.is_empty() && !result.reset_active_profile
    {
        return Ok(result);
    }
    result.removed_profiles = removed.into_iter().collect();
    let mut rendered = out.join("\n");
    rendered.push('\n');
    result.rendered = Some(super::modloader_priority::encode_ini_as_read(&rendered, &text, encoding)?);
    return Ok(result);
}

/// What follows `Profiles.` in a managed `[Profiles.SAMM_<name>...]` header:
/// the profile's managed name, then a subsection such as `.Priority`.
fn managed_section(line: &str) -> Option<&str>
{
    let inner = line.strip_prefix('[')?.strip_suffix(']')?;
    let (root, rest) = inner.split_once('.')?;
    if !root.eq_ignore_ascii_case("Profiles")
        // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
        || !rest.to_ascii_lowercase().starts_with("samm_")
    {
        return None;
    }
    return Some(rest);
}

/// The managed profile name a section belongs to, for reporting: the header
/// without the ModLoader subsection it ends in. A stale section from before
/// dots became `~` may name a dotted profile (`SAMM_v1.2`), so only a known
/// subsection is removed.
fn managed_profile_of(section: &str) -> &str
{
    return match section.rsplit_once('.')
    {
        Some((profile, subsection))
            if PROFILE_SUBSECTIONS.contains(&subsection.to_ascii_lowercase().as_str()) =>
        {
            profile
        }
        _ => section,
    };
}

/// The profile a `Profile = samm_<name>` line activates.
fn managed_active_profile(line: &str) -> Option<&str>
{
    let (key, value) = line.split_once('=')?;
    if !key.trim().eq_ignore_ascii_case("Profile")
    {
        return None;
    }
    // ModLoader writes inline `; comments` after values.
    let value = value.split(';').next().unwrap_or(value).trim();
    if !value.to_ascii_lowercase().starts_with("samm_")
    {
        return None;
    }
    return Some(&value[MANAGED_PREFIX_BYTES..]);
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
