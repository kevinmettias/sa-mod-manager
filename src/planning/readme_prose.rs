//! Readme prose that mentions "need"/"require" without declaring a dependency.
//!
//! The requirement detector matches words such as `need`, so three kinds of
//! prose become false dependency insights unless they are recognised first:
//! asset credits ("Model from: Forza 4 … Need for Speed Rivals"), usage advice
//! ("you will need to press the key") and support prose ("if you need help").

/// Asset credit lines ("Model from: Forza 4", "Textures are from GTA V",
/// "Converted from GTA IV") are provenance, not installation requirements.
pub(crate) fn is_provenance_credit_line(line: &str) -> bool
{
    const SUBJECTS: [&str; 12] = [
        "model", "models", "texture", "textures", "sound", "sounds", "audio", "music",
        "asset", "assets", "mesh", "meshes",
    ];
    const PREFIXES: [&str; 3] = ["converted from ", "ported from ", "originally from "];
    let line = line.trim();
    if PREFIXES.iter().any(|prefix| line.starts_with(prefix))
    {
        return true;
    }
    let mut words = line.split_whitespace();
    let Some(subject) = words.next() else
    {
        return false;
    };
    let subject = subject.trim_end_matches(':').to_ascii_lowercase();
    if !SUBJECTS.contains(&subject.as_str())
    {
        return false;
    }
    let mut connector = words
        .next()
        .map(|word| word.trim_end_matches(':').to_ascii_lowercase());
    if matches!(connector.as_deref(), Some("is") | Some("are") | Some("was") | Some("were"))
    {
        connector = words
            .next()
            .map(|word| word.trim_end_matches(':').to_ascii_lowercase());
    }
    return matches!(connector.as_deref(), Some("from") | Some("by"));
}

/// Words that follow `need to` when the sentence is telling the user what to do
/// with the mod rather than what to install. `need to download`/`need to
/// install` stay requirements.
const INTERACTION_VERBS: [&str; 13] = [
    "need to press", "need to click", "need to select", "need to toggle", "need to type",
    "need to enter", "need to assign", "need to play", "need to edit", "need to change",
    "need to set ", "need to open", "need to close",
];

/// A line that says `need`/`require` but is usage advice, support prose, a
/// first-person author note, a soft "may/might" statement, or ends in a bare
/// "you need." with nothing to obtain. None of those is a dependency the
/// manager can check or the user must install.
pub(crate) fn is_requirement_advice(line: &str) -> bool
{
    const SOFT: [&str; 4] = ["may need", "might need", "may require", "might require"];
    const SUPPORT: [&str; 4] = ["need help", "need assistance", "need support", "need any help"];
    const FIRST_PERSON: [&str; 3] = ["i need", "i'll need", "we need"];
    if SOFT.iter().any(|phrase| line.contains(phrase))
    {
        return true;
    }
    if SUPPORT.iter().any(|phrase| line.contains(phrase))
    {
        return true;
    }
    if FIRST_PERSON.iter().any(|phrase| line.contains(phrase))
    {
        return true;
    }
    if INTERACTION_VERBS.iter().any(|phrase| line.contains(phrase))
    {
        return true;
    }
    let trimmed = line.trim_end();
    let without_punctuation = trimmed.trim_end_matches(['.', '!', '?']).trim_end();
    return without_punctuation.ends_with("you need")
        || without_punctuation.ends_with("you'll need");
}

#[cfg(test)]
mod tests
{
    use super::{is_provenance_credit_line, is_requirement_advice};
    use crate::prelude::{Path, PathBuf, ReadmeAction, Write, analyze_package, env, fs, unix_now};
    use zip::write::SimpleFileOptions;

    #[test]
    fn asset_credit_wording_is_recognized()
    {
        assert!(is_provenance_credit_line(
            "model from: forza 4, need for speed rivals"
        ));
        assert!(is_provenance_credit_line("textures are from gta v"));
        assert!(is_provenance_credit_line("converted from gta iv"));
        assert!(!is_provenance_credit_line(
            "you need openiv to install these files"
        ));
        assert!(!is_provenance_credit_line("models are included in this pack"));
    }

    fn write_zip_package(path: &Path, entries: &[(&str, &str)])
    {
        let file = fs::File::create(path).expect("create fixture zip");
        let mut zip = zip::ZipWriter::new(file);
        for (name, text) in entries
        {
            zip.start_file(*name, SimpleFileOptions::default())
                .expect("start zip entry");
            zip.write_all(text.as_bytes()).expect("write zip entry");
        }
        zip.finish().expect("finish zip");
    }

    #[test]
    fn usage_advice_and_support_prose_are_not_requirements()
    {
        assert!(is_requirement_advice(
            "you will need to press the key assigned to reload"
        ));
        assert!(is_requirement_advice(
            "settings_menu.ini should contain all info you need."
        ));
        assert!(is_requirement_advice(
            "if you need help or have any questions message me"
        ));
        assert!(is_requirement_advice(
            "you may need something that disables that"
        ));
        assert!(is_requirement_advice("i need to edit their animations"));
        assert!(!is_requirement_advice(
            "you need openiv to install these files"
        ));
        assert!(!is_requirement_advice("you will need scripthook installed"));
    }

    #[test]
    fn advice_lines_do_not_become_dependency_instructions()
    {
        let root: PathBuf = env::temp_dir().join(format!(
            "sa-mod-manager-advice-line-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).expect("create fixture");
        fs::write(root.join("GTAIV.exe"), b"exe").expect("write fixture");
        let package = root.join("advice.zip");
        write_zip_package(
            &package,
            &[
                (
                    "readme.txt",
                    "In the case you want to update settings from the XML file, you will need to press the key assigned to the \"ReloadSettings\" option.\nsettings_menu.ini should contain all info you need.\nYou need OpenIV to install these files.\n",
                ),
                ("payload/data.dat", "x"),
            ],
        );
        let report = analyze_package(&package, &root).expect("analyze package");
        let texts: Vec<&str> = report
            .readme_instructions
            .iter()
            .map(|instruction| instruction.text.as_str())
            .collect();
        assert!(
            report.readme_instructions.iter().any(|instruction| {
                instruction.action == ReadmeAction::Requires
                    && instruction.text.contains("OpenIV")
            }),
            "the real requirement is kept: {texts:?}"
        );
        assert!(
            !texts
                .iter()
                .any(|text| text.contains("press the key") || text.contains("should contain")),
            "usage advice is not a dependency: {texts:?}"
        );
        crate::test_support::remove_fixture_tree(&root);
    }

    #[test]
    fn a_credit_line_is_not_a_dependency_instruction()
    {
        let root: PathBuf = env::temp_dir().join(format!(
            "sa-mod-manager-credit-line-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).expect("create fixture");
        fs::write(root.join("GTAIV.exe"), b"exe").expect("write fixture");
        let package = root.join("credit.zip");
        write_zip_package(
            &package,
            &[
                (
                    "readme.txt",
                    "Model from: Forza 4, Forza Horizon 2, Need for Speed Rivals\nYou need OpenIV to install these files.\n",
                ),
                ("payload/data.dat", "x"),
            ],
        );
        let report = analyze_package(&package, &root).expect("analyze package");
        let texts: Vec<&str> = report
            .readme_instructions
            .iter()
            .map(|instruction| instruction.text.as_str())
            .collect();
        assert!(
            report.readme_instructions.iter().any(|instruction| {
                instruction.action == ReadmeAction::Requires
                    && instruction.text.contains("OpenIV")
            }),
            "the real requirement is kept: {texts:?}"
        );
        assert!(
            !texts
                .iter()
                .any(|text| text.contains("Model from") || text.contains("Need for Speed")),
            "an asset credit is not a dependency: {texts:?}"
        );
        crate::test_support::remove_fixture_tree(&root);
    }
}
