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
    let adapter = discover_install_at(game_root)
        .map(|install| install.adapter)
        .unwrap_or(GameAdapterId::GtaSa);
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
            });
            continue;
        }
        if covered.contains(&path.to_ascii_lowercase())
        {
            continue;
        }
        let Some((_, extension)) = path.rsplit_once('.') else {
            continue;
        };
        let extension = extension.to_ascii_lowercase();
        let Some((tool, reason)) = adapter.manual_payload_rule(&extension) else {
            continue;
        };
        payloads.push(ManualPayload {
            path,
            tool: tool.to_string(),
            reason: reason.to_string(),
        });
    }
    payloads.sort_by(|left, right| left.path.cmp(&right.path));
    payloads.dedup_by(|left, right| left.path.eq_ignore_ascii_case(&right.path));
    return payloads;
}

/// A package with no install candidates and no recognized manual artifacts
/// would import as empty. Name its top-level payload paths instead, so the
/// user sees what exists and can place it with the mod's instructions.
pub(crate) fn synthesize_unrecognized_payloads(
    entries: &[PackageEntry],
    candidates: &[InstallCandidate],
) -> Vec<ManualPayload>
{
    if !candidates.is_empty()
    {
        return Vec::new();
    }
    let mut seen: BTreeSet<String> = BTreeSet::new();
    let mut payloads = Vec::new();
    for entry in entries.iter().filter(|entry| !entry.is_dir)
    {
        let path = normalize_path(&entry.path);
        let top = path.split('/').next().unwrap_or(&path).to_string();
        if top.is_empty() || seen.contains(&top) || is_documentation_name(&top)
        {
            continue;
        }
        seen.insert(top.clone());
        let folder = path.contains('/');
        payloads.push(ManualPayload {
            path: top,
            tool: "manual placement".to_string(),
            reason: if folder
            {
                "no install rule recognises this folder; follow the mod's instructions or place it manually"
                    .to_string()
            }
            else
            {
                "no install rule recognises this file; follow the mod's instructions or place it manually"
                    .to_string()
            },
        });
    }
    payloads.sort_by(|left, right| left.path.cmp(&right.path));
    return payloads;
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

#[cfg(test)]
mod tests
{
    use super::*;

    fn entry(path: &str) -> PackageEntry
    {
        return PackageEntry {
            path: path.to_string(),
            size: 1,
            is_dir: false,
        };
    }

    fn candidate(path: &str) -> InstallCandidate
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
            entry("radar.img"),
            entry("hud.wtd"),
            entry("README.txt"),
            entry("plugins/NoCursorEscape.asi"),
        ];
        let candidates = vec![candidate("plugins/NoCursorEscape.asi")];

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
            "sa-mod-manager-saves-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).expect("create fixture");
        fs::write(root.join("GTAIV.exe"), b"exe").expect("write fixture");
        let payloads = collect_manual_payloads(&root, &[entry("SGTA400")], &[]);
        assert_eq!(payloads.len(), 1);
        assert_eq!(payloads[0].tool, "game saves");
        assert!(payloads[0].reason.contains("save folder"));
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn packages_with_no_candidates_name_their_payload_paths()
    {
        let entries = vec![
            entry("Shaders/RTGI.fx"),
            entry("Shaders/qUINT.fxh"),
            entry("Textures/bluenoise.png"),
            entry("license agreement.txt"),
            entry("README.md"),
        ];
        let payloads = synthesize_unrecognized_payloads(&entries, &[]);
        let paths: Vec<&str> = payloads.iter().map(|payload| payload.path.as_str()).collect();
        assert_eq!(paths, vec!["Shaders", "Textures"]);
        assert!(payloads.iter().all(|payload| payload.tool == "manual placement"));

        // A detected candidate means the plan has a rule; no synthesis.
        let with_candidate = synthesize_unrecognized_payloads(&entries, &[candidate("Shaders")]);
        assert!(with_candidate.is_empty());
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
        let payloads = collect_manual_payloads(&root, &[entry("update/fix.xdelta")], &[]);
        assert_eq!(payloads.len(), 1);
        assert!(payloads[0].tool.contains("xdelta"));
        fs::remove_dir_all(&root).expect("remove fixture");
    }
}
