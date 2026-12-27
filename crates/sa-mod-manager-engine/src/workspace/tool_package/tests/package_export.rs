//! Tests of exporting a package scaffold: content selection, path and output-folder refusals, and reading an export back.

use super::*;

fn rpf() -> Vec<String>
{
    return vec!["rpf".to_string()];
}

fn test_extensions() -> Vec<String>
{
    return [
        "asi", "dll", "wdr", "wdd", "wtd", "wft", "dff", "txd", "col", "ide", "ipl",
        "dat", "tbl", "xtbl", "gxt", "lua", "cs", "sco", "ini", "xml", "json", "wpl",
    ]
    .iter()
    .map(|extension| extension.to_string())
    .collect();
}

#[test]
fn builds_assembly_and_copies_content_files_only()
{
    let root = test_root("build");
    let source = root.join("source");
    fs::create_dir_all(source.join("models")).expect("create fixture");
    fs::write(source.join("models/car.wdr"), b"wdr").expect("write fixture");
    fs::write(source.join("README.txt"), b"readme").expect("write fixture");
    let output = root.join("pkg");

    build_tool_package(ToolPackageBuildRequest {
        format: &shipped_format(),
        source_dir: &source,
        archive: "update/update.rpf",
        destination: "common/data",
        output: &output,
        includes: &[],
        all_files: false,
        target: "GTAIV",
        game_name: "GTA IV",
        extensions: &test_extensions(), archive_extensions: &rpf(),
    })
    .expect("package builds");

    assert!(output.join("files/models/car.wdr").is_file());
    assert!(!output.join("files/README.txt").exists(), "readme is not RPF content");
    let assembly = fs::read_to_string(output.join("assembly.xml")).expect("read assembly");
    assert!(assembly.contains("target=\"GTAIV\""));
    assert!(assembly.contains("<archive path=\"update/update.rpf\">"));
    assert!(assembly.contains("source=\"files/models/car.wdr\">common/data/models/car.wdr<"));
    assert!(!assembly.contains("README.txt"));
    assert!(output.join("plan.json").is_file());
    let scaffold_readme = fs::read_to_string(output.join("README.txt")).expect("read README");
    assert!(scaffold_readme.contains("edit mode for GTA IV"));
    assert!(scaffold_readme.contains("Back up your game's update/update.rpf"));
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn an_export_never_deletes_a_folder_it_did_not_make()
{
    // The export cleared its output folder with a recursive delete,
    // whatever it held: `--output .` in the game folder, a Desktop, or a
    // folder above the mod's own source was wiped.
    let root = test_root("output-kept");
    let source = root.join("source");
    fs::create_dir_all(source.join("models")).expect("create fixture");
    fs::write(source.join("models/car.wdr"), b"wdr").expect("write fixture");
    let output = root.join("out");
    fs::create_dir_all(&output).expect("create fixture");
    fs::write(output.join("keep.txt"), b"mine").expect("write fixture");
    let export = |output: &Path| {
        return build_tool_package(ToolPackageBuildRequest {
        format: &shipped_format(),
            source_dir: &source,
            archive: "update/update.rpf",
            destination: "common/data",
            output,
            includes: &[],
            all_files: false,
        target: "GTAIV",
        game_name: "GTA IV",
        extensions: &test_extensions(), archive_extensions: &rpf(),
        });
    };

    assert!(export(&output).is_err(), "a folder of other files is refused");
    assert_eq!(fs::read(output.join("keep.txt")).expect("read"), b"mine", "and kept");
    assert!(export(&root).is_err(), "a folder holding the source is refused");
    assert!(source.join("models/car.wdr").is_file(), "the source is kept");

    // A previous export is replaced.
    let previous = root.join("pkg");
    export(&previous).expect("first export");
    export(&previous).expect("export again over it");
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn a_folder_that_only_shares_an_export_name_is_not_deleted()
{
    // An output folder was taken for an earlier export when every name in
    // it was one an export writes, so a folder holding nothing but the
    // owner's own `files` folder (or a README.txt) passed, and the
    // recursive delete took everything in it. An earlier export always
    // wrote its assembly.xml.
    let root = test_root("output-shares-a-name");
    let source = root.join("source");
    fs::create_dir_all(source.join("models")).expect("create fixture");
    fs::write(source.join("models/car.wdr"), b"wdr").expect("write fixture");
    let output = root.join("out");
    fs::create_dir_all(output.join("files")).expect("create fixture");
    fs::write(output.join("files").join("thesis.docx"), b"mine").expect("write fixture");

    let exported = build_tool_package(ToolPackageBuildRequest {
        format: &shipped_format(),
        source_dir: &source,
        archive: "update/update.rpf",
        destination: "common/data",
        output: &output,
        includes: &[],
        all_files: false,
        target: "GTAIV",
        game_name: "GTA IV",
        extensions: &test_extensions(), archive_extensions: &rpf(),
    });

    assert!(exported.is_err(), "a folder no export wrote is refused");
    assert_eq!(
        fs::read(output.join("files").join("thesis.docx")).expect("the owner's file is kept"),
        b"mine"
    );
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn all_files_includes_non_content()
{
    let root = test_root("all_files");
    let source = root.join("source");
    fs::create_dir_all(&source).expect("create fixture");
    fs::write(source.join("notes.txt"), b"notes").expect("write fixture");
    let output = root.join("pkg");
    build_tool_package(ToolPackageBuildRequest { format: &shipped_format(), source_dir: &source, archive: "update/update.rpf", destination: "data", output: &output, includes: &[], all_files: true, target: "GTAIV", game_name: "GTA IV", extensions: &test_extensions(), archive_extensions: &rpf() })
        .expect("package builds");
    assert!(output.join("files/notes.txt").is_file());
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn rejects_non_rpf_archive_and_traversal_paths()
{
    let root = test_root("reject");
    let source = root.join("source");
    fs::create_dir_all(&source).expect("create fixture");
    fs::write(source.join("a.txt"), b"a").expect("write fixture");

    let non_rpf = build_tool_package(ToolPackageBuildRequest { format: &shipped_format(), source_dir: &source, archive: "update/update.img", destination: "data", output: &root.join("p1"), includes: &[], all_files: false, target: "GTAIV", game_name: "GTA IV", extensions: &test_extensions(), archive_extensions: &rpf() })
        .expect_err("non-rpf archive refused")
        .to_string();
    assert!(non_rpf.contains(".rpf"));
    let img = ["img".to_string()];
    build_tool_package(ToolPackageBuildRequest { format: &shipped_format(), source_dir: &source, archive: "update/update.img", archive_extensions: &img, destination: "data", output: &root.join("p0"), includes: &[], all_files: true, target: "Crate", game_name: "Crate Game", extensions: &[] })
        .expect("the game's own archive kind is accepted");

    let escape = build_tool_package(ToolPackageBuildRequest { format: &shipped_format(), source_dir: &source, archive: "../outside.rpf", destination: "data", output: &root.join("p2"), includes: &[], all_files: false, target: "GTAIV", game_name: "GTA IV", extensions: &test_extensions(), archive_extensions: &rpf() })
        .expect_err("archive escape refused")
        .to_string();
    assert!(escape.contains("invalid archive path"));

    let escape_dest = build_tool_package(ToolPackageBuildRequest { format: &shipped_format(), source_dir: &source, archive: "update/update.rpf", destination: "../data", output: &root.join("p3"), includes: &[], all_files: false, target: "GTAIV", game_name: "GTA IV", extensions: &test_extensions(), archive_extensions: &rpf() })
        .expect_err("destination escape refused")
        .to_string();
    assert!(escape_dest.contains("invalid destination"));
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn exported_package_reads_back_with_unescaped_names()
{
    let root = test_root("roundtrip");
    let source = root.join("source");
    fs::create_dir_all(source.join("models")).expect("create fixture");
    fs::write(source.join("models/car&co.wdr"), b"wdr").expect("write fixture");
    let output = root.join("pkg");

    build_tool_package(ToolPackageBuildRequest {
        format: &shipped_format(),
        source_dir: &source,
        archive: "update/update.rpf",
        destination: "common/data",
        output: &output,
        includes: &[],
        all_files: false,
        target: "GTAIV",
        game_name: "GTA IV",
        extensions: &test_extensions(), archive_extensions: &rpf(),
    })
    .expect("package builds");
    let summary = inspect_tool_package(&output).expect("exported package reads back");
    assert_eq!(summary.targets.len(), 1);
    let target = summary.targets.first().expect("one target");
    assert_eq!(target.source, "files/models/car&co.wdr");
    assert_eq!(
        target.destination,
        "common/data/models/car&co.wdr"
    );
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn a_target_says_which_archive_it_is_in()
{
    assert_eq!(tool_package_target_label("", "Loose.asi"), "Loose.asi");
    assert_eq!(
        tool_package_target_label("update/update.rpf", "common/data/ai/weapons.meta"),
        "update/update.rpf::common/data/ai/weapons.meta"
    );
}

/// The tool package the repository's own packages describe.
fn shipped_format() -> ToolPackageSpec
{
    return tool_package_specs().into_iter().next().expect("a loaded package describes a tool's packages");
}

#[test]
fn a_module_may_only_write_the_files_its_package_names()
{
    let root = test_root("other-files");
    let source = root.join("source");
    fs::create_dir_all(&source).expect("create fixture");
    fs::write(source.join("car.wdr"), b"wdr").expect("write fixture");
    let output = root.join("pkg");
    let mut format = shipped_format();
    format.other_files.clear();
    let error = build_tool_package(ToolPackageBuildRequest {
        format: &format,
        source_dir: &source,
        archive: "update/update.rpf",
        destination: "common/data",
        output: &output,
        includes: &[],
        all_files: false,
        target: "GTAIV",
        game_name: "GTA IV",
        extensions: &test_extensions(),
        archive_extensions: &rpf(),
    })
    .expect_err("a file nobody declared is refused")
    .to_string();
    assert!(error.contains("is not a file its tool-package.toml names"), "{error}");
    assert!(!output.exists(), "nothing is written for a refused answer");
    fs::remove_dir_all(&root).expect("remove fixture");
}

fn test_root(name: &str) -> PathBuf
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-tool-package-{name}-{}-{}",
        std::process::id(),
        unix_now()
    ));
    if root.exists()
    {
        fs::remove_dir_all(&root).expect("create fixture");
    }
    fs::create_dir_all(&root).expect("create fixture");
    return root;
}
