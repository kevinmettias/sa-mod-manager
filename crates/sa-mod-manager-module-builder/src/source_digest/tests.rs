//! What counts as a change of a module's source, and what does not.

use super::source_digest;
use std::fs;
use std::path::{Path, PathBuf};

/// A repository with a module crate that uses one library crate.
struct Repository
{
    root: PathBuf,
}

impl Repository
{
    fn new(name: &str) -> Self
    {
        let root = std::env::temp_dir()
            .join(format!("sa-mod-manager-module-builder-{name}-{}", std::process::id()));
        let repository = Self { root };
        repository.write(
            "crates/package-modules/game/Cargo.toml",
            "[dependencies]\nlibrary = { path = \"../../library\" }\nserde_json = \"1\"\n",
        );
        repository.write("crates/package-modules/game/src/lib.rs", "fn answer() {}\n");
        repository.write("crates/library/Cargo.toml", "[package]\nname = \"library\"\n");
        repository.write("crates/library/src/lib.rs", "mod tests;\n");
        repository.write("crates/library/src/tests.rs", "// one\n");
        return repository;
    }

    fn write(&self, relative: &str, text: &str)
    {
        let path = self.root.join(relative);
        fs::create_dir_all(path.parent().expect("a file has a folder")).expect("create folder");
        fs::write(path, text).expect("write file");
    }

    fn digest(&self) -> String
    {
        return source_digest(&self.root, Path::new("crates/package-modules/game")).expect("digest");
    }
}

impl Drop for Repository
{
    fn drop(&mut self)
    {
        let _ = fs::remove_dir_all(&self.root);
    }
}

#[test]
fn a_change_in_the_crate_or_in_one_it_uses_changes_the_digest()
{
    let repository = Repository::new("change");
    let before = repository.digest();
    repository.write("crates/library/src/reader.rs", "fn read() {}\n");
    let with_library_change = repository.digest();
    assert_ne!(before, with_library_change);
    repository.write("crates/package-modules/game/src/lib.rs", "fn answer() -> u8 { 1 }\n");
    assert_ne!(with_library_change, repository.digest());
}

#[test]
fn line_endings_and_tests_do_not_change_the_digest()
{
    let repository = Repository::new("same");
    let before = repository.digest();
    repository.write("crates/package-modules/game/src/lib.rs", "fn answer() {}\r\n");
    repository.write("crates/library/src/tests.rs", "// two\n");
    repository.write("crates/library/src/tests/more.rs", "// three\n");
    assert_eq!(before, repository.digest());
}
