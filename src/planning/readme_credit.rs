//! Recognition of asset credit lines in mod readmes.
//!
//! An author who writes "Model from: Forza 4" is crediting the source of the
//! assets, not declaring a dependency the manager could install. The readme
//! requirement detector matches the word `need`, and game titles such as
//! "Need for Speed" contain it, so a credit line would otherwise become a
//! dependency insight with an unknown target.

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

#[cfg(test)]
mod tests
{
    use super::is_provenance_credit_line;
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
