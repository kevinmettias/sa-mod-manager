//! Tests of which plugin a package set gives for an archive file extension.

use super::super::{LoadedPackage, PackageOutcome, PackageRoots, PackageSet, load_packages};
use crate::test_support::{StubGame, remove_fixture_tree, test_fixture_root};
use crate::prelude::*;

/// Write a package with one archive plugin that claims `extensions`.
fn write_reader(packages: &Path, id: &str, extensions: &str)
{
    write_reader_on(packages, id, extensions, &[]);
}

/// Write such a package that builds on others.
fn write_reader_on(packages: &Path, id: &str, extensions: &str, depends: &[&str])
{
    let stub = StubGame {
        id,
        operations: &["archive_format"],
        needle: "",
        accepted: "{}",
        refused: "{}",
        capabilities: &[],
    };
    stub.write_depending_on(packages, depends);
    declare(packages, id, &format!("archive_extensions = {extensions}\n"));
}

/// Append to a package's plugin declaration.
fn declare(packages: &Path, id: &str, text: &str)
{
    let path = packages.join(id).join("plugins.toml");
    let declared = fs::read_to_string(&path).fixture("read the plugin declaration");
    fs::write(&path, format!("{declared}{text}")).fixture("change the plugin declaration");
}

fn load(packages: &Path) -> PackageSet
{
    let roots = PackageRoots {
        configured: Vec::new(),
        installed: packages.join("installed"),
        bundled: packages.to_path_buf(),
    };
    return load_packages(&roots).fixture("load the packages");
}

fn resolved(packages: &PackageSet, id: &str) -> LoadedPackage
{
    return packages.resolved(id).fixture("the package is loaded");
}

/// The id of the plugin a package gives for an extension.
fn reader_of(package: &LoadedPackage, extension: &str) -> Result<Option<String>, AppError>
{
    let plugins = package.plugins.as_ref().fixture("the package has plugins");
    return plugins
        .archive_plugin(extension)
        .map(|plugin| return plugin.map(|plugin| return plugin.id.as_str().to_string()));
}

/// Why the package was not loaded.
fn rejection(packages: &PackageSet, id: &str) -> String
{
    let record = packages.records().iter().find(|record| return record.id == id).fixture("a record");
    return match &record.outcome
    {
        PackageOutcome::Loaded(_) => panic!("`{id}` was loaded"),
        other => format!("{other:?}"),
    };
}

#[test]
fn a_package_gives_the_plugin_that_claims_an_extension()
{
    let root = test_fixture_root("archive-format-claims");
    write_reader(&root, "reader-one", r#"[".Pak", "bundle", "pak"]"#);
    let packages = load(&root);
    let package = resolved(&packages, "reader-one");

    for extension in ["pak", "PAK", "bundle"]
    {
        assert_eq!(reader_of(&package, extension).fixture("an answer").as_deref(), Some("reader-one.stub"));
    }
    assert_eq!(reader_of(&package, "zip").fixture("an answer"), None);
    assert_eq!(reader_of(&package, "").fixture("an answer"), None);
    remove_fixture_tree(&root);
}

#[test]
fn an_archive_plugin_and_its_extensions_are_declared_together()
{
    let root = test_fixture_root("archive-format-declaration");
    write_reader(&root, "names-nothing", "[]");
    write_reader(&root, "names-a-path", r#"["data/pak"]"#);
    let other = StubGame {
        id: "reads-nothing",
        operations: &["save_codec"],
        needle: "",
        accepted: "{}",
        refused: "{}",
        capabilities: &[],
    };
    other.write(&root);
    declare(&root, "reads-nothing", "archive_extensions = [\"pak\"]\n");
    write_reader(&root, "claims-twice", r#"["pak"]"#);
    declare(
        &root,
        "claims-twice",
        "\n[[plugin]]\nid = \"claims-twice.other\"\nmodule = \"plugin.wasm\"\ncontract = \"1.0\"\noperations = [\"archive_format\"]\narchive_extensions = [\"PAK\"]\n",
    );
    write_reader(&root, "reads-two-formats", r#"["pak"]"#);
    declare(
        &root,
        "reads-two-formats",
        "\n[[plugin]]\nid = \"reads-two-formats.other\"\nmodule = \"plugin.wasm\"\ncontract = \"1.0\"\noperations = [\"archive_format\"]\narchive_extensions = [\"bundle\"]\n",
    );
    let packages = load(&root);

    for (id, reason) in [
        ("names-nothing", "must list the `archive_extensions`"),
        ("names-a-path", "must be a file extension"),
        ("reads-nothing", "without the operation `archive_format`"),
        ("claims-twice", "are claimed by both"),
    ]
    {
        let error = rejection(&packages, id);
        assert!(error.contains(reason), "{id}: {error}");
    }
    let package = resolved(&packages, "reads-two-formats");
    assert_eq!(reader_of(&package, "pak").fixture("an answer").as_deref(), Some("reads-two-formats.stub"));
    assert_eq!(reader_of(&package, "bundle").fixture("an answer").as_deref(), Some("reads-two-formats.other"));
    remove_fixture_tree(&root);
}

#[test]
fn a_package_reads_archives_with_its_dependencies_plugins_unless_it_has_its_own()
{
    let root = test_fixture_root("archive-format-dependencies");
    write_reader(&root, "reader-one", r#"["pak", "bundle"]"#);
    write_reader(&root, "reader-two", r#"["pak"]"#);
    write_reader_on(&root, "game-with-own", r#"["pak"]"#, &["reader-one"]);
    write_reader_on(&root, "game-with-both", r#"["other"]"#, &["reader-one", "reader-two"]);
    let packages = load(&root);

    let own = resolved(&packages, "game-with-own");
    assert_eq!(reader_of(&own, "pak").fixture("an answer").as_deref(), Some("game-with-own.stub"));
    assert_eq!(reader_of(&own, "bundle").fixture("an answer").as_deref(), Some("reader-one.stub"));

    let both = resolved(&packages, "game-with-both");
    let error = reader_of(&both, "pak").expect_err("two dependencies read it").to_string();
    assert!(error.contains("reader-one.stub") && error.contains("reader-two.stub"), "{error}");
    assert_eq!(reader_of(&both, "bundle").fixture("an answer").as_deref(), Some("reader-one.stub"));
    remove_fixture_tree(&root);
}
