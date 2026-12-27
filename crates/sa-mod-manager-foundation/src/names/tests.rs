use super::*;

#[test]
fn resolution_and_quality_spellings_share_one_choice_family()
{
    let hd = variant_family_key("HD Version", &[]);
    assert_eq!(hd, variant_family_key("Low res version(For weak PC's)", &[]));
    assert_ne!(
        variant_family_key("HD Map", &[]),
        variant_family_key("HD Weapons", &[]),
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
