//! Package fixtures the analysis tests build on: zip writers, scratch game roots, plan helpers and sample values.

use crate::prelude::FixtureValue;
use crate::prelude::*;
use zip::write::SimpleFileOptions;

/// Fixture values: the analysis under judgment is what these name.
pub(super) const SAMPLE_LEVELS: usize = 12;

pub(super) const SAMPLE_TWO: usize = 2;

pub(super) const SAMPLE_THREE: usize = 3;

/// Fixture values: the analysis under judgment is what these name.
pub(super) const SAMPLE_LEVELS_02: usize = 5;

pub(super) const SAMPLE_TWO_02: usize = 2;

pub(super) const SAMPLE_THREE_02: usize = 3;

pub(super) const REVIEW_CONFIDENCE_ASSERTION: f32 = 0.85;

pub(super) fn write_zip_package(path: &Path, entries: &[(&str, &str)])
{
    let file = fs::File::create(path).fixture("the test fixture is created before this assertion reads it");
    let mut zip = zip::ZipWriter::new(file);
    let options = SimpleFileOptions::default();
    for (name, text) in entries
    {
        zip.start_file(*name, options).fixture("the test fixture is created before this assertion reads it");
        zip.write_all(text.as_bytes()).fixture("the test fixture is created before this assertion reads it");
    }
    zip.finish().fixture("the test fixture is created before this assertion reads it");
}

pub(super) fn test_root(name: &str) -> PathBuf
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-{name}-{}-{}",
        std::process::id(),
        unix_now()
    ));
    remove_directory_if_exists(&root).fixture("the test fixture is created before this assertion reads it");
    fs::create_dir_all(&root).fixture("the test fixture is created before this assertion reads it");
    return root;
}

pub(super) fn remove_directory_if_exists(path: &Path) -> Result<(), AppError>
{
    if path.exists()
    {
        fs::remove_dir_all(path)?;
    }
    return Ok(());
}

    /// Each operation as source -> target (files), for assertion messages.
pub(super) fn describe_plan(plan: &InstallPlan) -> Vec<String>
{
    return plan
        .operations
        .iter()
        .map(|operation| format!("{} -> {} ({})", operation.source_root, operation.target_root.display(), operation.file_count))
        .collect();
}

pub(super) fn plan_without_includes(report: &PackageReport, root: &Path) -> InstallPlan
{
    let options = CommandOptions {
        game_root: root.to_path_buf(),
        profile: "default".to_string(),
        includes: BTreeSet::new(),
        excludes: BTreeSet::new(),
        write_manifest: false,
    };
    return build_install_plan(report, &options);
}
