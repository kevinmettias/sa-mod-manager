/// Fixture values: the imported foreign mods under judgment are what this names.
#[cfg(test)]
const SAMPLE_TWO: usize = 2;
use crate::prelude::{
    AppError, DryRun, PackageMetadata, analyze_package, load_profile_for_edit, read_mod_config_json,
    write_profile_json,
};
use crate::workspace::{MatchableMod, match_mods, matchable_for};
use serde::Serialize;
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

/// One archive found in a foreign manager's mod folder, described without
/// importing or extracting it.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct ForeignArchive
{
    pub(crate) path: String,
    pub(crate) entries: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) shape: Option<String>,
    pub(crate) metadata: Vec<PackageMetadata>,
    /// Why the archive could not be read, when it could not.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) error: Option<String>,
}

const FOREIGN_ARCHIVE_EXTENSIONS: [&str; 4] = ["zip", "rar", "7z", "wrap"];

/// Describe every mod archive in `directory` (Fluffy Manager's
/// `Games/<GAME>/Mods`, a Mod Organizer downloads folder, or any archive set).
/// Read-only: an entry reports its shape and declared package metadata
/// (`modinfo.ini`, manifests) so a later import can be chosen deliberately.
pub(crate) fn scan_foreign_archives(directory: &Path) -> Result<Vec<ForeignArchive>, AppError>
{
    let entries = fs::read_dir(directory)?;
    let mut archives = Vec::new();
    for entry in entries.filter_map(|entry| entry.ok())
    {
        let path = entry.path();
        if !path.is_file() || !is_foreign_archive(&path)
        {
            continue;
        }
        let describe_archive_value = describe_archive(&path, directory);
        archives.push(describe_archive_value);
    }
    archives.sort_by(|left, right| left.path.cmp(&right.path));
    return Ok(archives);
}

fn is_foreign_archive(path: &Path) -> bool
{
    let Some(extension) = path.extension().and_then(|extension| extension.to_str()) else {
        return false;
    };
    return FOREIGN_ARCHIVE_EXTENSIONS.contains(&extension.to_ascii_lowercase().as_str());
}

fn describe_archive(path: &Path, directory: &Path) -> ForeignArchive
{
    let path_text = path.display().to_string();
    return match analyze_package(path, directory)
    {
        Ok(report) => ForeignArchive {
            path: path_text,
            entries: report.entries.len(),
            shape: report.shape.map(|shape| shape.as_str().to_string()),
            metadata: report.package_metadata,
            error: None,
        },
        Err(err) => ForeignArchive {
            path: path_text,
            entries: 0,
            shape: None,
            metadata: Vec::new(),
            error: Some(err.to_string()),
        },
    };
}

/// Activate the profile's mods that a foreign manager records as installed, so
/// switching managers carries which mods the player had turned on (names match
/// like every other rule token: id, display name, metadata).
#[derive(Clone, Debug, Serialize)]
pub(crate) struct ForeignActivationReport
{
    pub(crate) profile: String,
    pub(crate) foreign_mods: usize,
    pub(crate) matched: Vec<String>,
    pub(crate) unmatched: Vec<String>,
    pub(crate) activated: usize,
    pub(crate) already_enabled: usize,
    pub(crate) applied: bool,
}

pub(crate) fn activate_profile_from_foreign(
    game_root: &Path,
    profile_name: &str,
    installed_path: &Path,
    apply: DryRun,
) -> Result<ForeignActivationReport, AppError>
{
    let apply = !apply.is_check();
    let foreign_mods = read_installed_ini(installed_path)?;
    let mut profile = load_profile_for_edit(game_root, profile_name)?;
    let matchable: Vec<MatchableMod> = profile
        .mods
        .iter()
        .map(|entry| {
            let config = read_mod_config_json(&entry.config).ok();
            return matchable_for(&entry.id, config.as_ref());
        })
        .collect();
    let mut matched = Vec::new();
    let mut unmatched = Vec::new();
    let mut activated = 0;
    let mut already_enabled = 0;
    for foreign in &foreign_mods
    {
        let token = foreign
            .name
            .clone()
            .unwrap_or_else(|| foreign.section.clone());
        let ids = match_mods(&matchable, &token);
        if ids.is_empty()
        {
            unmatched.push(format!("{token} [{}]", foreign.section));
            continue;
        }
        // A name that fits several mods is a fragment the list does not
        // settle; switching all of them on would enable mods the foreign
        // manager never had, so it is reported, as a load-order import does.
        if ids.len() > 1
        {
            unmatched.push(format!(
                "{token} [{}] (ambiguous: {})",
                foreign.section,
                ids.join(", ")
            ));
            continue;
        }
        for id in ids
        {
            if !matched.contains(&id)
            {
                matched.push(id.clone());
            }
            let Some(target) = profile.mods.iter_mut().find(|entry| entry.id == id) else {
                continue;
            };
            if target.enabled
            {
                already_enabled += 1;
                continue;
            }
            target.enabled = true;
            activated += 1;
        }
    }
    if apply && activated > 0
    {
        write_profile_json(game_root, &profile)?;
    }
    return Ok(ForeignActivationReport {
        profile: profile_name.to_string(),
        foreign_mods: foreign_mods.len(),
        matched,
        unmatched,
        activated,
        already_enabled,
        applied: apply && activated > 0,
    });
}

#[cfg(test)]
mod tests
{
    use crate::prelude::FixtureValue;
    use super::*;
    use std::io::Write;

    #[test]
    fn installed_ini_lists_mods_and_their_files()
    {
        let text = r#"[Style Switch Text Short]
ModID_v1=1
ShortModID_v1=2
ModName=Style Switch Text Effects - Short
installtype=invalidate
file=natives\a.efx.7
file=natives\b.tex.11

[Other]
ModName=Other
"#;
        let mods = parse_installed_ini(text);
        assert_eq!(mods.len(), SAMPLE_TWO);
        assert_eq!(
            mods[0].name.as_deref(),
            Some("Style Switch Text Effects - Short")
        );
        assert_eq!(mods[0].install_type.as_deref(), Some("invalidate"));
        assert_eq!(mods[0].files.len(), SAMPLE_TWO);
        assert_eq!(mods[0].files[0], r"natives\a.efx.7");
        assert!(mods[1].files.is_empty());
    }

    #[test]
    fn mo2_modlist_is_refused_by_the_ini_reader()
    {
        let directory = fixture_root("mo2-refusal");
        let list = directory.join("modlist.txt");
        fs::write(
            &list,
            "# This file was automatically generated by Mod Organizer.\n+alpha\n-beta\n",
        )
        .fixture("write fixture");
        let error = read_installed_ini(&list).expect_err("an MO2 list is not an installed.ini");
        assert!(
            error.to_string().contains("--mo2"),
            "the error names the import command: {error}"
        );
        fs::remove_dir_all(&directory).fixture("remove fixture");
    }

    #[test]
    fn bom_prefixed_installed_ini_still_parses()
    {
        let directory = fixture_root("ini-bom");
        let path = directory.join("installed.ini");
        fs::write(&path, "\u{feff}[Mod]\nModName=Mod\n").fixture("write fixture");
        let mods = read_installed_ini(&path).fixture("read ini");
        assert_eq!(mods.len(), 1);
        assert_eq!(mods[0].name.as_deref(), Some("Mod"));
        fs::remove_dir_all(&directory).fixture("remove fixture");
    }

    #[test]
    fn an_installed_ini_saved_in_another_encoding_still_reads()
    {
        // The reader took the other manager's file for one of our own control
        // files, which are UTF-8 only: saved as Notepad's "Unicode" or in the
        // Windows code page with an accented mod name, it refused the file.
        let directory = fixture_root("ini-encoding");
        let text = "[Mod]\r\nModName=Caf\u{e9} Racer\r\nfile=natives\\a.tex\r\n";
        // Little-endian UTF-16 behind its byte order mark, as Notepad saves "Unicode".
        let utf16: Vec<u8> = format!("\u{feff}{text}").encode_utf16().flat_map(u16::to_le_bytes).collect();
        let windows_1252: Vec<u8> = text.chars().map(|character| u8::try_from(character).unwrap_or(b'?')).collect();
        for (name, bytes) in [("unicode.ini", utf16), ("ansi.ini", windows_1252)]
        {
            let path = directory.join(name);
            fs::write(&path, bytes).fixture("write fixture");
            let mods = read_installed_ini(&path).fixture("read ini");
            assert_eq!(mods.first().and_then(|installed| installed.name.as_deref()), Some("Caf\u{e9} Racer"), "{name}");
        }
        fs::remove_dir_all(&directory).fixture("remove fixture");
    }

    #[test]
    fn foreign_archives_report_their_declared_metadata()
    {
        let directory = fixture_root("scan");
        write_zip(
            &directory.join("pink-sherry.zip"),
            &[
                ("PinkSherry/modinfo.ini", "name=Pink Sherry\nversion=v1.0\n"),
                ("PinkSherry/natives/x64/test.tex", "texture"),
            ],
        );
        write_zip(
            &directory.join("plain.zip"),
            &[("Plain/file.txt", "hello")],
        );
        fs::write(directory.join("notes.txt"), b"not an archive").fixture("write fixture");

        let archives = scan_foreign_archives(&directory).fixture("scan");
        assert_eq!(archives.len(), SAMPLE_TWO, "only archives are listed");
        let flavored = archives
            .iter()
            .find(|archive| archive.path.ends_with("pink-sherry.zip"))
            .fixture("flavored archive listed");
        let metadata = flavored
            .metadata
            .iter()
            .find(|metadata| metadata.format == "fluffy-modinfo")
            .fixture("modinfo is reported");
        assert_eq!(metadata.name.as_deref(), Some("Pink Sherry"));
        assert_eq!(metadata.version.as_deref(), Some("v1.0"));
        let plain = archives
            .iter()
            .find(|archive| archive.path.ends_with("plain.zip"))
            .fixture("plain archive listed");
        assert!(plain.metadata.is_empty());
        assert_eq!(plain.entries, 1);
        fs::remove_dir_all(&directory).fixture("remove fixture");
    }

    fn write_zip(path: &Path, entries: &[(&str, &str)])
    {
        let file = fs::File::create(path).fixture("create fixture");
        let mut zip = zip::ZipWriter::new(file);
        let options = zip::write::SimpleFileOptions::default();
        for (name, text) in entries
        {
            zip.start_file(*name, options).fixture("write fixture");
            zip.write_all(text.as_bytes()).fixture("write fixture");
        }
        zip.finish().fixture("finish fixture");
    }

    #[test]
    fn a_foreign_name_that_fits_several_mods_switches_none_on()
    {
        // A foreign mod's name is matched as a fragment of profile mods' ids,
        // names and folders. Every mod it fitted was switched on, so a name
        // shared by several (`HUD Overhaul` against two variants) enabled
        // mods the foreign manager never had enabled. A load-order import
        // reports such a name instead; activation now does too.
        let root = fixture_root("activation-ambiguous");
        let mods = ["hud_overhaul_classic", "hud_overhaul_modern", "better_lights_v2"]
            .into_iter()
            .enumerate()
            .map(|(index, id)| crate::prelude::ProfileModEntry {
                id: id.to_string(),
                enabled: false,
                load_order: index as i32,
                config: root.join("missing").join(format!("{id}.json")),
                ..Default::default()
            })
            .collect();
        write_profile_json(
            &root,
            &crate::prelude::ProfileJson {
                name: "p".to_string(),
                mods,
                ..Default::default()
            },
        )
        .fixture("write profile");
        let installed = root.join("installed.ini");
        fs::write(&installed, "[HUD]\nModName=HUD Overhaul\n[Lights]\nModName=Better Lights\n")
            .fixture("write installed.ini");

        let report = activate_profile_from_foreign(&root, "p", &installed, DryRun::Apply).fixture("activate");

        let profile = load_profile_for_edit(&root, "p").fixture("read profile");
        let enabled: Vec<&str> = profile
            .mods
            .iter()
            .filter(|entry| entry.enabled)
            .map(|entry| entry.id.as_str())
            .collect();
        assert_eq!(enabled, vec!["better_lights_v2"], "only the mod the name settles is switched on");
        assert!(
            report.unmatched.iter().any(|line| line.contains("ambiguous")),
            "the unsettled name is reported: {:?}",
            report.unmatched
        );
        let _ = fs::remove_dir_all(&root);
    }

    fn fixture_root(name: &str) -> std::path::PathBuf
    {
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-foreign-{name}-{}-{}",
            std::process::id(),
            crate::prelude::unix_now()
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).fixture("create fixture");
        return root;
    }
}

/// One mod recorded in Fluffy Manager's `installed.ini`.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct ForeignInstalledMod
{
    /// The `[Section]` label the manager used for the mod.
    pub(crate) section: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) name: Option<String>,
    /// `invalidate`, `replace`, … as the manager wrote it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) install_type: Option<String>,
    /// Game-relative paths the mod installed, verbatim (RE Engine mod files can
    /// carry numeric name suffixes; those are part of the file name).
    pub(crate) files: Vec<String>,
}
/// Parse Fluffy Manager's `installed.ini`: `[Section]` per mod, `ModName`,
/// `installtype` and repeated `file=` lines. Unknown keys are ignored so a
/// newer manager version still reads. A UTF-8 BOM is dropped: it would
/// otherwise attach itself to the first section header.
pub(crate) fn parse_installed_ini(text: &str) -> Vec<ForeignInstalledMod>
{
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut mods: Vec<ForeignInstalledMod> = Vec::new();
    let mut current: Option<ForeignInstalledMod> = None;
    for raw in text.lines()
    {
        let line = raw.trim();
        if is_foreign_comment_or_blank(line)
        {
            continue;
        }
        if let Some(section) = line.strip_prefix('[').and_then(|rest| rest.strip_suffix(']'))
        {
            if let Some(finished) = current.take()
            {
                mods.push(finished);
            }
            current = Some(ForeignInstalledMod {
                section: section.trim().to_string(),
                name: None,
                install_type: None,
                files: Vec::new(),
            });
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let Some(active) = current.as_mut() else {
            continue;
        };
        let value = value.trim();
        match key.trim().to_ascii_lowercase().as_str()
        {
            "modname" => active.name = Some(value.to_string()),
            "installtype" => active.install_type = Some(value.to_string()),
            "file" if !value.is_empty() => active.files.push(value.to_string()),
            _ => {}
        }
    }
    if let Some(finished) = current
    {
        mods.push(finished);
    }
    return mods;
}

/// Read and parse a Fluffy Manager `installed.ini`. It is another program's
/// file, read in whatever encoding it was saved in (UTF-8, UTF-16 with a byte
/// order mark, or the Windows code page), not as one of our UTF-8 control
/// files. A Mod Organizer modlist is refused with the command that does read
/// it: parsing it as an ini would otherwise yield an empty, silently wrong
/// state.
pub(crate) fn read_installed_ini(path: &Path) -> Result<Vec<ForeignInstalledMod>, AppError>
{
    let (text, _encoding) =
        crate::prelude::read_text_any_encoding_capped(path, crate::prelude::MAX_CONTROL_FILE_BYTES)?;
    let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
    if is_mod_organizer_list_shaped(text)
    {
        return Err(AppError::Usage(format!(
            "`{}` is a Mod Organizer 2 modlist, not Fluffy Manager's installed.ini; import it with `load-order <profile> --import-list \"{}\" --mo2 --apply-activation`",
            path.display(),
            path.display()
        )));
    }
    return Ok(parse_installed_ini(text));
}

/// A Mod Organizer 2 `modlist.txt` is recognizable by its first content line:
/// a `#` header comment is followed by `+`, `-` or `*` entries. Fluffy's
/// `installed.ini` always begins with a `[Section]` header instead.
fn is_mod_organizer_list_shaped(text: &str) -> bool
{
    for line in text.lines()
    {
        let line = line.trim();
        if is_foreign_comment_or_blank(line)
        {
            continue;
        }
        return line.starts_with('+') || line.starts_with('-') || line.starts_with('*');
    }
    return false;
}

/// Compare an `installed.ini` with the plan targets of a profile. `None` for
/// the plan (no profile given) reports every installed file as only-installed.
pub(crate) fn diff_foreign_state(
    installed_path: &Path,
    game_root: Option<&Path>,
    profile: Option<&str>,
) -> Result<ForeignStateDiff, AppError>
{
    let installed = read_installed_ini(installed_path)?;
    let installed_files: BTreeMap<String, String> = installed
        .iter()
        .flat_map(|installed| installed.files.iter())
        .map(|file| {
            let normalized = file.replace('\\', "/");
            (normalized.to_ascii_lowercase(), normalized)
        })
        .collect();
    let mut plan_targets: BTreeMap<String, String> = BTreeMap::new();
    if let (Some(game_root), Some(profile)) = (game_root, profile)
    {
        let mods = crate::workspace::compose::profile_mods(game_root, profile)?;
        let index = crate::planning::build_content_index(&mods);
        for entry in &index.entries
        {
            plan_targets.insert(entry.target.to_ascii_lowercase(), entry.target.clone());
        }
    }
    let only_installed = installed_files
        .iter()
        .filter(|(key, _)| !plan_targets.contains_key(*key))
        .map(|(_, display)| display.clone())
        .collect();
    let only_plan = plan_targets
        .iter()
        .filter(|(key, _)| !installed_files.contains_key(*key))
        .map(|(_, display)| display.clone())
        .collect();
    return Ok(ForeignStateDiff {
        profile: profile.unwrap_or_default().to_string(),
        installed_files: installed_files.len(),
        plan_targets: plan_targets.len(),
        only_installed,
        only_plan,
    });
}

/// Differences between a foreign manager's installed file set and what a
/// profile's plan would write: what a switch would drop and what it would add.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct ForeignStateDiff
{
    pub(crate) profile: String,
    pub(crate) installed_files: usize,
    pub(crate) plan_targets: usize,
    /// Installed by the other manager but not written by our plan.
    pub(crate) only_installed: Vec<String>,
    /// Written by our plan but not installed by the other manager.
    pub(crate) only_plan: Vec<String>,
}

fn is_foreign_comment_or_blank(line: &str) -> bool
{
    return line.is_empty() || line.starts_with(';') || line.starts_with('#');
}
