
/// Name key shared by sibling variant folders. `None` when the folder
/// carries no variant marker, so ordinary folders are never a choice.
pub(crate) fn variant_family_key(folder: &str) -> Option<String>
{
    let lower = folder.to_ascii_lowercase();
    let tokens: Vec<&str> = lower
        .split(|character: char| !character.is_ascii_alphanumeric())
        .filter(|token| !token.is_empty())
        .collect();
    if tokens.is_empty()
    {
        return None;
    }
    let is_resolution = |token: &str| {
        let digits = token.strip_suffix('p').unwrap_or("");
        (!digits.is_empty() && digits.chars().all(|digit| digit.is_ascii_digit()))
            || matches!(token, "2k" | "4k" | "8k" | "hd" | "sd")
    };
    if tokens.iter().any(|token| is_resolution(token))
    {
        let remaining: Vec<&str> = tokens
            .iter()
            .copied()
            .filter(|token| !is_resolution(token))
            .collect();
        let generic = remaining
            .iter()
            .all(|token| matches!(*token, "version" | "res" | "resolution" | "quality" | "texture" | "textures" | "pack" | "mode"));
        return Some(if remaining.is_empty() {
            "resolution".to_string()
        } else if generic {
            // "HD Version" beside "Low res version" is one quality choice, not
            // two unrelated families.
            "kind:quality".to_string()
        } else {
            remaining.join(" ")
        });
    }
    // Distribution modes are one choice per package: additive vs replacement
    // content, and single-player vs multiplayer-server content. Siblings are
    // grouped whatever the folder spelling (`[Add-On]`, `Replace`, `FiveM`,
    // `SP - OIV`, `Multiplayer`).
    let is_install_mode = tokens.windows(PAIR_WINDOW).any(|pair| {
        pair == ["add", "on"]
            || pair == ["five", "m"]
            || pair == ["single", "player"]
            || pair == ["multi", "player"]
    }) || tokens.iter().any(|token| {
        matches!(
            *token,
            "addon"
                | "replace"
                | "replacement"
                | "fivem"
                | "sp"
                | "mp"
                | "singleplayer"
                | "multiplayer"
                | "samp" | "mta"
                // Loader delivery for DirectX hooking mods (ENB, ReShade,
                // dgVoodoo): a wrapper DLL and an injector are one choice.
                | "wrapper"
                | "injector"
                // Delivery method stated as a folder: a loose manual install
                // beside the tool's own installer (OIV, package installer).
                | "manual"
                | "install"
                | "installer"
        )
    });
    if is_install_mode
    {
        return Some("kind:install-mode".to_string());
    }
    // Architecture folders: install the build for the game's bitness, not both.
    let is_architecture = tokens.iter().any(|token| {
        matches!(*token, "x64" | "x86" | "x32" | "win64" | "win32" | "amd64")
    }) || tokens
        .windows(PAIR_WINDOW)
        .any(|pair| pair == ["64", "bit"] || pair == ["32", "bit"]);
    if is_architecture
    {
        return Some("kind:architecture".to_string());
    }
    // Quality tiers ship the same content at different settings ("1 - High",
    // "2 - Medium", "Low", "Ultra"); install one, not all.
    if tokens
        .iter()
        .any(|token| matches!(*token, "high" | "medium" | "low" | "ultra" | "quality"))
    {
        return Some("kind:quality".to_string());
    }
    // Degree and quantity levels: "For Less Mods" / "For More Mods",
    // "Default Trash Density" / "More Trash Density", "0,5x traffic" /
    // "5x traffic". Siblings each name one setting level; installing all of
    // them would overwrite one complete choice with another.
    if tokens.iter().any(|token| {
        matches!(
            *token,
            "less"
                | "more"
                | "fewer"
                | "default"
                | "standard"
                | "stock"
                | "vanilla"
                | "custom"
                | "remove"
                | "none"
                | "disabled"
                | "enabled"
        ) || is_multiplier_token(token)
    })
    {
        return Some("kind:level".to_string());
    }
    for marker in ["version", "edition", "variant", "preset", "alternative"]
    {
        if tokens
            .iter()
            .any(|token| *token == marker || token.ends_with(marker))
        {
            return Some(format!("kind:{marker}"));
        }
    }
    return None;
}

/// A quantity multiplier folder token: `2x`, `0,5x`, `1.5x` (the tokenizer
/// splits punctuation, so the numeric part is what remains before the `x`).
fn is_multiplier_token(token: &str) -> bool
{
    let Some(digits) = token.strip_suffix('x') else {
        return false;
    };
    return !digits.is_empty()
        && digits.chars().all(|character| character.is_ascii_digit());
}

/// The variant-family folder a candidate belongs to, when one of its ancestors
/// is a marked choice (`1 - High`, `Minimal Edition`, …). Shared-file
/// alternative detection then groups whole choices instead of every file
/// candidate inside them, which otherwise turns one tier folder into dozens of
/// per-file option roots.
pub(crate) fn option_family_root(source: &str) -> String
{
    let parts: Vec<&str> = source.split('/').filter(|part| !part.is_empty()).collect();
    for index in (0..parts.len()).rev()
    {
        if variant_family_key(parts[index]).is_some()
        {
            return parts[..=index].join("/");
        }
    }
    return source.to_string();
}

/// A name reduced to lowercase alphanumeric words, for comparing a readme's
/// prose to a package folder or file name ("Wheel Detach" == "wheeldetach"
/// only when compacted separately; this keeps the words spaced).
pub(crate) fn name_words(name: &str) -> String
{
    return name
        .split(|character: char| !character.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
}

/// A file name without its extension, for stem matching beside a plugin.
pub(crate) fn file_stem(lower_path: &str) -> String
{
    let name = lower_path.rsplit('/').next().unwrap_or(lower_path);
    return name.rsplit_once('.').map(|(stem, _)| stem).unwrap_or(name).to_string();
}

#[cfg(test)]
mod tests
{
    use super::*;

    /// Fixture values: the report lines under judgment are what these name.
    const THIRD_LINE_INDEX: usize = 2;
    const FOURTH_LINE_INDEX: usize = 3;
    const ONE_DAY_UNIX: u64 = SECONDS_PER_DAY;
    const BILLION_SECONDS_UNIX: u64 = 1_000_000_000;
    const RECENT_SAMPLE_UNIX: u64 = 1_700_000_000;

    #[test]
    fn human_datetime_formats_known_timestamps()
    {
        assert_eq!(human_datetime(0), "—");
        assert_eq!(human_datetime(ONE_DAY_UNIX), "1970-01-02 00:00:00 UTC");
        assert_eq!(
            human_datetime(BILLION_SECONDS_UNIX),
            "2001-09-09 01:46:40 UTC"
        );
        assert_eq!(
            human_datetime(RECENT_SAMPLE_UNIX),
            "2023-11-14 22:13:20 UTC"
        );
    }

    #[test]
    fn resolution_and_quality_spellings_share_one_choice_family()
    {
        let hd = variant_family_key("HD Version");
        assert_eq!(hd, variant_family_key("Low res version(For weak PC's)"));
        assert_ne!(
            variant_family_key("HD Map"),
            variant_family_key("HD Weapons"),
            "distinct payload families stay apart"
        );
    }




    #[test]
    fn readme_names_are_text_documents_only()
    {
        for name in readme_names_are_text_documents_only_cases()
        {
            assert!(is_readme_name(name), "{name} is a readme");
        }
        for name in readme_names_are_text_documents_only_cases_2()
        {
            assert!(!is_readme_name(name), "{name} is payload, not a readme");
        }
    }




    /// Cases for `readme_names_are_text_documents_only`, declared apart from the logic that reads them.
    fn readme_names_are_text_documents_only_cases() -> Vec<&'static str>
    {
        return vec!["readme.txt", "Installation Read Me.rtf", "Read Me.txt", "install_notes.md", "README", "changelog.nfo", "readme.html", "Incompatible Mods.txt", "Incompatibilities.txt", "ENB Files (READ or nothing will work!).txt",];
    }

    /// Cases for `readme_names_are_text_documents_only`, declared apart from the logic that reads them.
    fn readme_names_are_text_documents_only_cases_2() -> Vec<&'static str>
    {
        return vec!["Install.oiv", "Uninstaller.oiv", "installer.exe", "Install.dll", "install_package.7z", "spread_sheet.txt", "reader_notes.txt",];
    }


    #[test]
    fn instructions_and_readmes_in_other_languages_are_readmes()
    {
        // `Instructions.txt` is as common an English readme name as any, and
        // modders write theirs in their own language (`Инструкция.txt`,
        // `Liesmich.txt`, `Léeme.txt`). None was read as a readme: its install
        // lines were ignored, and a handling row in it was not flagged, though
        // ModLoader scans a mod folder's .txt files and applies such rows.
        for name in instructions_and_readmes_in_other_languages_are_readmes_cases()
        {
            assert!(is_readme_name(name), "{name} is a readme");
        }
    }

    /// Cases for `instructions_and_readmes_in_other_languages_are_readmes`, declared apart from the logic that reads them.
    fn instructions_and_readmes_in_other_languages_are_readmes_cases() -> Vec<&'static str>
    {
        return vec![
            "Instructions.txt", "INSTRUCTION.txt", "Инструкция.txt", "Установка.txt", "Прочти меня.txt", "ЧИТАТЬ!.txt",
            "Liesmich.txt", "Léeme.txt", "Instrucciones.txt", "Lisez-moi.txt", "Leggimi.txt", "Przeczytaj.txt",
            "Instrukcja.txt", "Instruções.txt", "Beni Oku.txt",
        ];
    }

    #[test]
    fn legal_documents_are_not_readmes()
    {
        for name in legal_documents_are_not_readmes_cases()
        {
            assert!(is_legal_document_name(name), "{name} is legal text");
            assert!(!is_readme_name(name), "{name} must not be read as a readme");
        }
        for name in legal_documents_are_not_readmes_cases_2()
        {
            assert!(!is_legal_document_name(name), "{name} is not legal text");
        }
    }



    /// Cases for `legal_documents_are_not_readmes`, declared apart from the logic that reads them.
    fn legal_documents_are_not_readmes_cases() -> Vec<&'static str>
    {
        return vec!["license.txt", "LICENCE.rtf", "COPYING.txt", "GPLv3.txt", "lgpl-2.1.md", "EULA.txt", "Copyright Notice.txt",];
    }

    /// Cases for `legal_documents_are_not_readmes`, declared apart from the logic that reads them.
    fn legal_documents_are_not_readmes_cases_2() -> Vec<&'static str>
    {
        return vec!["README.txt", "informations.txt", "Install notes.txt"];
    }
    #[test]
    fn uninstall_paths_are_recognized_by_whole_tokens()
    {
        assert!(is_uninstall_path("Uninstall.oiv"));
        assert!(is_uninstall_path("Traffic/Uninstall/popcycle.dat"));
        assert!(is_uninstall_path("Tools\\Uninstaller\\readme.txt"));
        assert!(!is_uninstall_path("UninstallableContent/hud.dat"));
        assert!(!is_uninstall_path("Traffic/popcycle.dat"));
    }

    #[test]
    fn option_paths_render_as_an_indented_tree()
    {
        let options = vec![
            "optionals/Optional presets/motion blur".to_string(),
            "optionals/ENB presets".to_string(),
            "Standalone".to_string(),
            "optionals".to_string(),
        ];
        let lines = option_tree_lines(&options);
        // Sorted so a parent always precedes its children.
        assert_eq!(lines[0], "Standalone");
        assert_eq!(lines[1], "optionals");
        assert_eq!(lines[THIRD_LINE_INDEX], "  optionals/ENB presets");
        // Only ancestors that are themselves options add indentation.
        assert_eq!(lines[FOURTH_LINE_INDEX], "  optionals/Optional presets/motion blur");
    }

    #[test]
    fn superseded_versions_and_backups_are_reference_material()
    {
        assert!(is_reference_folder_name("Old Versions"));
        assert!(is_reference_folder_name("Old ver. 1.9.3"));
        assert!(is_reference_folder_name("Previous Versions"));
        assert!(is_reference_folder_name("Backup"));
        assert!(is_reference_folder_name("Backups"));
        assert!(!is_reference_folder_name("Versions"));
        assert!(!is_reference_folder_name("Old School Cars"));
        assert!(!is_reference_folder_name("Legacy"));
        assert!(is_documentation_folder_name("advanced_plugin_management_example"));
        assert!(!is_documentation_folder_name("ExampleMod"));
        assert!(!is_documentation_folder_name("Old Versions"));
    }
}
