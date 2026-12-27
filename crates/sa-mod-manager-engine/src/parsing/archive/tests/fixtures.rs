//! Fixture packages and folders the archive tests build and remove.

use zip::write::SimpleFileOptions;
use crate::prelude::FixtureValue;
use crate::prelude::*;

/// Fixture values: the archive under judgment is what these name.
pub(super) const SAMPLE_READ_LIMIT: usize = 1024;

pub(super) fn zip_bytes(entries: &[(&str, &[u8])]) -> Vec<u8>
{
    let mut bytes = Vec::new();
    {
        let mut zip = zip::ZipWriter::new(io::Cursor::new(&mut bytes));
        for (name, content) in entries
        {
            zip.start_file(*name, SimpleFileOptions::default()).fixture("start entry");
            zip.write_all(content).fixture("write entry");
        }
        zip.finish().fixture("finish zip");
    }
    return bytes;
}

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
