use crate::prelude::*;

/// Files that no install candidate claims but that need an external tool.
/// Without this, an archive-only package (loose `.img`, `.rpf`, `.wtd`, ...)
/// imports with zero operations and its payload silently disappears.
pub(crate) fn collect_manual_payloads(
    game_root: &Path,
    entries: &[PackageEntry],
    candidates: &[InstallCandidate],
) -> Vec<ManualPayload>
{
    let install = discover_install_at(game_root);
    let adapter = install
        .as_ref()
        .map(|install| install.adapter)
        .unwrap_or(GameAdapterId::GtaSa);
    // The game's own executables are runtime, never mod content. A package that
    // ships one would otherwise lose it silently (flagged as a risk only).
    let game_executables: BTreeSet<String> = install
        .as_ref()
        .map(|install| {
            install
                .variants
                .iter()
                .flat_map(|variant| variant.executables.iter())
                .map(|name| name.to_ascii_lowercase())
                .collect()
        })
        .unwrap_or_default();
    let covered: BTreeSet<String> = candidates
        .iter()
        .flat_map(|candidate| candidate.file_paths.iter())
        .map(|path| normalize_path(path).to_ascii_lowercase())
        .collect();
    let has_save = entries
        .iter()
        .filter(|entry| !entry.is_dir)
        .filter_map(|entry| normalize_path(&entry.path).rsplit('/').next().map(str::to_string))
        .any(|name| adapter.is_save_file_name(&name));
    let mut payloads: Vec<ManualPayload> = Vec::new();
    for entry in entries.iter().filter(|entry| !entry.is_dir)
    {
        let path = normalize_path(&entry.path);
        let name = path.rsplit('/').next().unwrap_or(&path);
        let user_data = adapter.is_save_file_name(name)
            || (has_save && adapter.is_user_data_file_name(name));
        if user_data
        {
            payloads.push(ManualPayload {
                path,
                tool: "game saves".to_string(),
                reason: "player save/profile data belongs in the user's save folder; back it up or restore it there, do not install it into the game root"
                    .to_string(),
                readme_evidence: None,
                choice_group: None,
            });
            continue;
        }
        if is_documentation_path(&path)
        {
            continue;
        }
        // An uninstall folder or uninstaller package holds the game's original
        // files; applying it after installing would undo the mod. Report it as
        // a removal step instead of install content.
        if is_uninstall_path(&path)
        {
            payloads.push(ManualPayload {
                path,
                tool: "uninstall".to_string(),
                reason: "restores the game's original files; keep it for removing the mod, do not apply it after installing"
                    .to_string(),
                readme_evidence: None,
                choice_group: None,
            });
            continue;
        }
        if covered.contains(&path.to_ascii_lowercase())
        {
            continue;
        }
        if game_executables.contains(&name.to_ascii_lowercase())
        {
            payloads.push(ManualPayload {
                path,
                tool: "game executable".to_string(),
                reason: "replaces the game executable itself; keep a backup and install it deliberately, or remove it from the package - a run never copies it"
                    .to_string(),
                readme_evidence: None,
                choice_group: None,
            });
            continue;
        }
        let Some((_, extension)) = path.rsplit_once('.') else {
            continue;
        };
        let extension = extension.to_ascii_lowercase();
        let Some((tool, reason)) = adapter.manual_payload_rule(&extension) else {
            continue;
        };
        let reason = adapter
            .add_on_pack_registration_reason(&path)
            .unwrap_or_else(|| reason.to_string());
        payloads.push(ManualPayload {
            path,
            tool: tool.to_string(),
            reason,
            readme_evidence: None,
            choice_group: None,
        });
    }
    payloads.sort_by(|left, right| left.path.cmp(&right.path));
    payloads.dedup_by(|left, right| left.path.eq_ignore_ascii_case(&right.path));
    return payloads;
}

/// GTA V add-on content ships as `<folder>/dlc.rpf`; installing it means
/// copying the folder into the dlcpacks tree (or inserting the archive) and
/// registering the folder in `dlclist.xml`, which lives inside an archive the
/// manager cannot patch. The rule is structural — any package with this layout
/// gets the same guidance — not tied to a particular mod.
/// Files and folders no install candidate claims become `manual placement`
/// entries, so a payload is never silently absent. With no plan at all the
/// top-level paths are named once; when a plan exists, an uncovered top-level
/// is still named as a whole, and files inside a partially covered top-level
/// are named individually.
pub(crate) fn synthesize_unrecognized_payloads(
    entries: &[PackageEntry],
    candidates: &[InstallCandidate],
    manual_payloads: &[ManualPayload],
    option_groups: &[String],
) -> Vec<ManualPayload>
{
    let mut covered: BTreeSet<String> = BTreeSet::new();
    let mut covered_tops: BTreeSet<String> = BTreeSet::new();
    let planned = candidates
        .iter()
        .flat_map(|candidate| candidate.file_paths.iter())
        .chain(manual_payloads.iter().map(|payload| &payload.path));
    for path in planned
    {
        let path = normalize_path(path).to_ascii_lowercase();
        if let Some(top) = path.split('/').next()
        {
            covered_tops.insert(top.to_string());
        }
        covered.insert(path);
    }
    let mut seen: BTreeSet<String> = BTreeSet::new();
    let mut payloads = Vec::new();
    for entry in entries.iter().filter(|entry| !entry.is_dir)
    {
        let path = normalize_path(&entry.path);
        if covered.contains(&path.to_ascii_lowercase())
        {
            continue;
        }
        let top = path.split('/').next().unwrap_or(&path).to_string();
        // Documentation is never payload: a documentation file, or anything
        // under an example/template/docs folder.
        if top.is_empty() || is_documentation_path(&path)
        {
            continue;
        }
        // Inside a detected option (a quality tier, a variant folder), the
        // choice itself is the manual step; naming every file in it produces
        // hundreds of identical entries. Otherwise: name the exact file inside
        // a partially planned top-level, or the top-level as a whole.
        let option = option_group_for(&path, option_groups);
        let inside_plan = covered_tops.contains(&top.to_ascii_lowercase());
        let key = if let Some(option) = option
        {
            option
        }
        else if inside_plan
        {
            path.clone()
        }
        else
        {
            top.clone()
        };
        if !seen.insert(key.to_ascii_lowercase())
        {
            continue;
        }
        let folder = key != path;
        payloads.push(ManualPayload {
            path: key,
            tool: "manual placement".to_string(),
            reason: if folder
            {
                "no install rule recognises this path; follow the mod's instructions or place it manually"
                    .to_string()
            }
            else
            {
                "no install rule recognises this file; follow the mod's instructions or place it manually"
                    .to_string()
            },
            readme_evidence: None,
            choice_group: None,
        });
    }
    payloads.sort_by(|left, right| left.path.cmp(&right.path));
    return payloads;
}

/// Whether a package path is documentation rather than installable payload:
/// a documentation file name, any folder segment named as an example, sample,
/// template or docs folder, or a superseded/backup tree — unless an ancestor
/// explicitly offers it as a choice (`Optionals/…/Older versions` is content).
pub(crate) fn is_documentation_path(path: &str) -> bool
{
    let parts: Vec<&str> = path
        .split('/')
        .filter(|part| !part.is_empty())
        .collect();
    let Some(name) = parts.last() else {
        return false;
    };
    if is_non_installable_name(name)
    {
        return true;
    }
    let ancestors = &parts[..parts.len().saturating_sub(1)];
    if ancestors
        .iter()
        .any(|folder| is_documentation_folder_name(folder))
    {
        return true;
    }
    if ancestors.iter().any(|folder| is_optional_folder_name(folder))
    {
        return false;
    }
    return is_reference_folder_name(name)
        || ancestors
            .iter()
            .any(|folder| is_reference_folder_name(folder));
}

fn is_non_installable_name(name: &str) -> bool
{
    return is_documentation_name(name)
        || is_system_metadata_name(name)
        || is_package_artifact_name(name);
}

fn is_documentation_name(name: &str) -> bool
{
    let lower = name.to_ascii_lowercase();
    if is_readme_name(&lower)
    {
        return true;
    }
    if matches!(lower.as_str(), "docs" | "documentation" | "licenses" | "license")
    {
        return true;
    }
    let Some((_, extension)) = lower.rsplit_once('.') else {
        return false;
    };
    return matches!(
        extension,
        "txt" | "md" | "html" | "htm" | "url" | "lnk" | "pdf" | "doc" | "docx" | "rtf" | "jpg"
            | "jpeg" | "nfo"
    );
}

/// Screenshots, debug symbols, build projects and helper scripts are artifacts
/// of the package, not game content; they have no install destination and no
/// manual placement value.
fn is_package_artifact_name(name: &str) -> bool
{
    let lower = name.to_ascii_lowercase();
    let Some((_, extension)) = lower.rsplit_once('.') else
    {
        return false;
    };
    return matches!(
        extension,
        "png"
            | "jpg"
            | "jpeg"
            | "gif"
            | "webp"
            | "pdb"
            | "c"
            | "cc"
            | "cpp"
            | "h"
            | "hpp"
            | "hxx"
            | "sln"
            | "vcxproj"
            | "vcproj"
            | "def"
            | "bat"
            | "cmd"
            | "ps1"
            | "sh"
    );
}

/// An ancestor that explicitly offers its contents as a choice: an `Optionals`
/// folder, a conditional add-on sentence, or a folder whose name says options.
fn is_optional_folder_name(folder: &str) -> bool
{
    let lower = folder.to_ascii_lowercase();
    return lower.contains("option") || is_conditional_folder_name(&lower);
}

/// Package files that neither a plan operation nor a manual payload covers.
/// A readme instruction that refines a coarse package root can leave the rest
/// of that root out of the plan; those files must stay visible as manual
/// steps instead of vanishing.
pub(crate) fn recovered_manual_payloads(
    report: &PackageReport,
    payloads: &[ManualPayload],
    plan: &InstallPlan,
) -> Vec<ManualPayload>
{
    let adapter = discover_install_at(&report.game_root)
        .map(|install| install.adapter)
        .unwrap_or(GameAdapterId::GtaSa);
    let mut covered: Vec<String> = plan
        .operations
        .iter()
        .map(|operation| normalize_path(&operation.source_root).to_ascii_lowercase())
        .collect();
    covered.extend(
        payloads
            .iter()
            .map(|payload| normalize_path(&payload.path).to_ascii_lowercase()),
    );
    let mut recovered = Vec::new();
    for entry in report.entries.iter().filter(|entry| !entry.is_dir)
    {
        let path = normalize_path(&entry.path);
        let lower = path.to_ascii_lowercase();
        if is_path_accounted(&covered, &lower) || is_documentation_path(&path)
        {
            continue;
        }
        if is_uninstall_path(&path)
        {
            continue;
        }
        if option_group_for(&path, &report.option_groups).is_some()
        {
            continue;
        }
        let rule = manual_rule_for(&adapter, &lower);
        recovered.push(ManualPayload {
            path,
            tool: rule.tool,
            reason: rule.reason,
            readme_evidence: None,
            choice_group: None,
        });
    }
    return recovered;
}

fn is_path_accounted(sources: &[String], path: &str) -> bool
{
    return sources
        .iter()
        .any(|source| is_source_path_accounted(source, path));
}

fn is_source_path_accounted(source: &str, path: &str) -> bool
{
    if source == "."
    {
        return true;
    }
    if source == path
    {
        return true;
    }
    return path.starts_with(&format!("{source}/"));
}

fn manual_rule_for(adapter: &GameAdapterId, path_lower: &str) -> ManualRule
{
    if let Some((_, extension)) = path_lower.rsplit_once('.')
    {
        if let Some((tool, reason)) = adapter.manual_payload_rule(extension)
        {
            return ManualRule { tool: tool.to_string(), reason: reason.to_string() };
        }
    }
    return ManualRule {
        tool: "manual placement".to_string(),
        reason: "the plan does not install this file; follow the mod's instructions or place it manually"
            .to_string(),
    };
}

struct ManualRule
{
    tool: String,
    reason: String,
}

/// The longest detected option folder containing this path, if any.
fn option_group_for(path: &str, option_groups: &[String]) -> Option<String>
{
    let lower = path.to_ascii_lowercase();
    return option_groups
        .iter()
        .map(|option| normalize_path(option))
        .filter(|option| {
            let option = option.to_ascii_lowercase();
            !option.is_empty()
                && (lower == option || lower.starts_with(&(option.clone() + "/")))
        })
        .max_by_key(|option| option.len());
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn uncovered_archive_assets_become_manual_payloads()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-manual-payloads-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).expect("create fixture");
        fs::write(root.join("GTAIV.exe"), b"exe").expect("write fixture");
        let entries = vec![
            fixture_entry("radar.img"),
            fixture_entry("hud.wtd"),
            fixture_entry("README.txt"),
            fixture_entry("plugins/NoCursorEscape.asi"),
        ];
        let candidates = vec![candidate_shape("plugins/NoCursorEscape.asi")];

        let payloads = collect_manual_payloads(&root, &entries, &candidates);

        let paths: Vec<&str> = payloads.iter().map(|payload| payload.path.as_str()).collect();
        assert_eq!(paths, vec!["hud.wtd", "radar.img"]);
        assert!(payloads.iter().all(|payload| payload.tool == "OpenIV"));
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn game_saves_are_identified_per_adapter()
    {
        assert!(GameAdapterId::GtaSa.is_save_file_name("GTASAsf1.b"));
        assert!(!GameAdapterId::GtaSa.is_save_file_name("scripts/GTASAsf1.cs"));
        assert!(GameAdapterId::GtaIv.is_save_file_name("SGTA400"));
        assert!(GameAdapterId::GtaV.is_save_file_name("SGTA50015"));
        assert!(GameAdapterId::SaintsRow2.is_save_file_name("slot1.bbsave"));
        assert!(GameAdapterId::SaintsRow3.is_save_file_name("sr3save_01.sr3s_pc"));
    }

    #[test]
    fn save_packages_are_manual_save_data_not_game_files()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-save-packages-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).expect("create fixture");
        fs::write(root.join("GTAIV.exe"), b"exe").expect("write fixture");
        let payloads = collect_manual_payloads(&root, &[fixture_entry("SGTA400")], &[]);
        assert_eq!(payloads.len(), 1);
        assert_eq!(payloads[0].tool, "game saves");
        assert!(payloads[0].reason.contains("save folder"));
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn packages_with_no_candidates_name_their_payload_paths()
    {
        let entries = vec![
            fixture_entry("Shaders/RTGI.fx"),
            fixture_entry("Shaders/qUINT.fxh"),
            fixture_entry("Textures/bluenoise.bmp"),
            fixture_entry("license agreement.txt"),
            fixture_entry("README.md"),
        ];
        let payloads = synthesize_unrecognized_payloads(&entries, &[], &[], &[]);
        let paths: Vec<&str> = payloads.iter().map(|payload| payload.path.as_str()).collect();
        assert_eq!(paths, vec!["Shaders", "Textures"]);
        assert!(payloads.iter().all(|payload| payload.tool == "manual placement"));

        // A candidate for one top-level still leaves the rest named: files
        // inside the planned top-level are named individually.
        let with_candidate =
            synthesize_unrecognized_payloads(&entries, &[candidate_shape("Shaders")], &[], &[]);
        let paths: Vec<&str> = with_candidate
            .iter()
            .map(|payload| payload.path.as_str())
            .collect();
        assert_eq!(paths, vec!["Shaders/RTGI.fx", "Shaders/qUINT.fxh", "Textures"]);
    }

    #[test]
    fn uncovered_files_beside_manual_artifacts_are_named()
    {
        let entries = vec![
            fixture_entry("pedhealth.meta"),
            fixture_entry("Realistic Euphoria Reactions 1.2.oiv"),
            fixture_entry("ReadMe.txt"),
        ];
        let manual = vec![ManualPayload {
            path: "Realistic Euphoria Reactions 1.2.oiv".to_string(),
            tool: "OpenIV".to_string(),
            reason: "OpenIV package".to_string(),
            readme_evidence: None,
            choice_group: None,
        }];
        let payloads = synthesize_unrecognized_payloads(&entries, &[], &manual, &[]);
        let paths: Vec<&str> = payloads.iter().map(|payload| payload.path.as_str()).collect();
        assert_eq!(paths, vec!["pedhealth.meta"]);
        assert_eq!(payloads[0].tool, "manual placement");
    }

    #[test]
    fn installers_and_uninstallers_are_classified_separately()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-uninstall-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).expect("create fixture");
        let entries = vec![
            fixture_entry("Install.oiv"),
            fixture_entry("Uninstall.oiv"),
            fixture_entry("Traffic/popcycle.dat"),
            fixture_entry("Traffic/Uninstall/popcycle.dat"),
        ];
        let payloads = collect_manual_payloads(&root, &entries, &[]);
        let install = payloads
            .iter()
            .find(|payload| payload.path == "Install.oiv")
            .expect("the installer is a payload");
        assert_eq!(install.tool, "OpenIV");
        let uninstall = payloads
            .iter()
            .find(|payload| payload.path == "Uninstall.oiv")
            .expect("the uninstaller is listed");
        assert_eq!(uninstall.tool, "uninstall");
        let original = payloads
            .iter()
            .find(|payload| payload.path == "Traffic/Uninstall/popcycle.dat")
            .expect("the original copy is listed");
        assert_eq!(original.tool, "uninstall");
        assert!(original.reason.contains("do not apply"));
        fs::remove_dir_all(&root).expect("remove fixture");
    }


    #[test]
    fn addon_package_archives_are_given_registration_guidance()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-addon-guidance-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).expect("create fixture");
        fs::write(root.join("GTA5.exe"), b"exe").expect("write fixture");
        let entries = vec![
            fixture_entry("enzo02/dlc.rpf"),
            fixture_entry("[Add-On]/update/x64/dlcpacks/bc/dlc.rpf"),
            fixture_entry("1955 Gullwing/Add-on/x64/dlcpacks/300sl/dlc.rpf"),
            fixture_entry("2017 Ford GT/ADD-ON/Files/dlc.rpf"),
            fixture_entry("dlc.rpf"),
            fixture_entry("readme.txt"),
        ];
        let payloads = collect_manual_payloads(&root, &entries, &[]);
        let addon = payloads
            .iter()
            .find(|payload| payload.path == "enzo02/dlc.rpf")
            .expect("the add-on archive is a manual payload");
        assert_eq!(addon.tool, "OpenIV");
        assert!(addon.reason.contains("dlclist.xml"));
        assert!(addon.reason.contains("enzo02"));
        for (path, folder) in addon_package_archives_are_given_registration_guidance_cases()
        {
            let payload = payloads
                .iter()
                .find(|payload| payload.path == path)
                .expect("the add-on archive is a manual payload");
            assert!(payload.reason.contains(folder), "{}", payload.reason);
            assert!(payload.reason.contains("dlclist.xml"));
        }
        let generic = payloads
            .iter()
            .find(|payload| payload.path == "2017 Ford GT/ADD-ON/Files/dlc.rpf")
            .expect("the archive is still a manual payload");
        assert!(!generic.reason.contains("dlclist.xml"));
        // A loose archive has no folder to register.
        let loose = payloads
            .iter()
            .find(|payload| payload.path == "dlc.rpf")
            .expect("the loose archive is a manual payload");
        assert!(!loose.reason.contains("dlclist.xml"));
        fs::remove_dir_all(&root).expect("remove fixture");
    }


    /// Cases for `addon_package_archives_are_given_registration_guidance`, declared apart from the logic that reads them.
    fn addon_package_archives_are_given_registration_guidance_cases() -> Vec<(&'static str, &'static str)>
    {
        return vec![ ("[Add-On]/update/x64/dlcpacks/bc/dlc.rpf", "bc"), ("1955 Gullwing/Add-on/x64/dlcpacks/300sl/dlc.rpf", "300sl"),];
    }
    #[test]
    fn binary_patches_name_the_patcher()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-manual-patches-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).expect("create fixture");
        fs::write(root.join("GTAIV.exe"), b"exe").expect("write fixture");
        let payloads = collect_manual_payloads(&root, &[fixture_entry("update/fix.xdelta")], &[]);
        assert_eq!(payloads.len(), 1);
        assert!(payloads[0].tool.contains("xdelta"));
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn example_template_and_documentation_folders_are_not_payloads()
    {
        let entries = vec![
            fixture_entry("advanced_plugin_management_example/settings.ini"),
            fixture_entry("templates/thing.dat"),
            fixture_entry("docs/notes.txt"),
            fixture_entry("ExampleMod/data/thing.dat"),
            fixture_entry("scripts/global.ini"),
        ];
        let payloads = synthesize_unrecognized_payloads(&entries, &[], &[], &[]);
        let paths: Vec<&str> = payloads.iter().map(|payload| payload.path.as_str()).collect();
        assert_eq!(paths, vec!["ExampleMod", "scripts"]);
    }

    #[test]
    fn adapter_rules_skip_files_under_example_folders()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-doc-folders-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).expect("create fixture");
        fs::write(root.join("GTA5.exe"), b"exe").expect("write fixture");
        let entries = vec![
            fixture_entry("examples/Realistic Euphoria Reactions.oiv"),
            fixture_entry("Realistic Euphoria Reactions.oiv"),
        ];
        let payloads = collect_manual_payloads(&root, &entries, &[]);
        let paths: Vec<&str> = payloads.iter().map(|payload| payload.path.as_str()).collect();
        assert_eq!(paths, vec!["Realistic Euphoria Reactions.oiv"]);
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn reference_trees_are_documentation_unless_explicitly_optional()
    {
        assert!(is_documentation_path("Old Versions/Gta Config v10/gameconfig.xml"));
        assert!(is_documentation_path("Backup/handling.dat"));
        assert!(!is_documentation_path("Optionals/Miscellaneous/Older versions/Files/mod.zip"));
        assert!(!is_documentation_path("Traffic/popcycle.dat"));
    }

    #[test]
    fn packages_shipping_the_game_executable_report_a_manual_step()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-game-exe-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).expect("create fixture");
        fs::write(root.join("GTAIV.exe"), b"exe").expect("write fixture");
        let entries = vec![fixture_entry("GTAIV.exe"), fixture_entry("plugins/Probe.asi")];
        let payloads = collect_manual_payloads(&root, &entries, &[candidate_shape("plugins/Probe.asi")]);
        assert_eq!(payloads.len(), 1);
        assert_eq!(payloads[0].path, "GTAIV.exe");
        assert_eq!(payloads[0].tool, "game executable");
        assert!(payloads[0].reason.contains("backup"));
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn option_contents_collapse_into_one_payload_per_choice()
    {
        let entries = vec![
            fixture_entry("SA DirectX/1 - High/a.fx"),
            fixture_entry("SA DirectX/1 - High/b.png"),
            fixture_entry("SA DirectX/2 - Medium/a.fx"),
        ];
        let options = vec![
            "SA DirectX/1 - High".to_string(),
            "SA DirectX/2 - Medium".to_string(),
        ];
        let payloads = synthesize_unrecognized_payloads(&entries, &[], &[], &options);
        let paths: Vec<&str> = payloads.iter().map(|payload| payload.path.as_str()).collect();
        assert_eq!(paths, vec!["SA DirectX/1 - High", "SA DirectX/2 - Medium"]);
        assert!(payloads.iter().all(|payload| payload.tool == "manual placement"));
    }

    #[test]
    fn preview_images_and_debug_symbols_are_not_payloads()
    {
        let entries = vec![
            fixture_entry("Pack/vlcsnap-2016.png"),
            fixture_entry("Pack/gta_sa.pdb"),
            fixture_entry("Pack/notes.txt"),
            fixture_entry("Pack/enbhelper.cpp"),
            fixture_entry("Pack/enbhelper.sln"),
            fixture_entry("Pack/run.bat"),
        ];
        let payloads = synthesize_unrecognized_payloads(&entries, &[], &[], &[]);
        assert!(
            payloads.is_empty(),
            "previews and symbols are not payloads: {:?}",
            payloads.iter().map(|payload| payload.path.as_str()).collect::<Vec<_>>()
        );
    }

    #[test]
    fn filesystem_metadata_is_not_payload()
    {
        let entries = vec![
            fixture_entry("90s Pack/Tool.asi"),
            fixture_entry("90s Pack/desktop.ini"),
            fixture_entry("90s Pack/Thumbs.db"),
        ];
        let payloads = synthesize_unrecognized_payloads(
            &entries,
            &[candidate_shape("90s Pack/Tool.asi")],
            &[],
            &[],
        );
        assert!(
            payloads.is_empty(),
            "metadata files are not payloads: {:?}",
            payloads.iter().map(|payload| payload.path.as_str()).collect::<Vec<_>>()
        );
    }

    fn fixture_entry(path: &str) -> PackageEntry
    {
        return PackageEntry {
            path: path.to_string(),
            size: 1,
            is_dir: false,
        };
    }

    fn candidate_shape(path: &str) -> InstallCandidate
    {
        return InstallCandidate {
            source_root: path.to_string(),
            target_strategy: "game root".to_string(),
            file_count: 1,
            total_bytes: 1,
            component_paths: BTreeSet::new(),
            notes: BTreeSet::new(),
            file_paths: vec![path.to_string()],
        };
    }
}
