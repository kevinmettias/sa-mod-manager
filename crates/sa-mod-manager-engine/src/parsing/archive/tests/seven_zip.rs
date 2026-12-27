//! Tests of 7-Zip listings, entry reads and the errors that name the 7-Zip and password routes.

use crate::prelude::FixtureValue;
use super::super::{missing_7zip_error_for_package, read_package_text_file, seven_zip_extract_error, validate_archive_entry_paths};
use super::super::seven_zip_preflight::collect_listing_name;
use crate::prelude::*;
use super::*;

#[test]
fn a_seven_zip_listing_marks_its_folders()
{
    // 7-Zip states a folder with `Folder = +` (zip, rar) or a `D` in the
    // attribute letters (7z). The listing's names are checked for two
    // spellings of one entry before extraction, so a folder must be told
    // from a file there too. A file's attribute value can carry a hex mode
    // with a `D` digit after the letters, which is not a folder mark.
    let mut names = Vec::new();
    for line in a_seven_zip_listing_marks_its_folders_cases()
    {
        collect_listing_name(line, &mut names);
    }

    assert_eq!(
        names,
        ["Mod/", "Mod\\CLEO/", "Mod\\cleo/", "Mod\\CLEO\\first.cs", "Mod\\cleo\\second.cs"],
    );
    let package = Path::new("folders.7z");
    assert!(validate_archive_entry_paths(package, names.iter().map(String::as_str)).is_ok());
}

/// Cases for `a_seven_zip_listing_marks_its_folders`, declared apart from the logic that reads them.
pub(super) fn a_seven_zip_listing_marks_its_folders_cases() -> Vec<&'static str>
{
    return vec!["Path = Mod", "Attributes = D", "Path = Mod\\CLEO", "Folder = +", "Attributes = DvPUM 41A40000", "Path = Mod\\cleo", "Folder = +", "Path = Mod\\CLEO\\first.cs", "Folder = -", "Attributes =  81ED0000", "Path = Mod\\cleo\\second.cs", "Attributes = AvPM 81A40000",];
}

#[test]
fn a_7z_entry_named_like_a_switch_is_still_read()
{
    // 7-Zip parses any argument starting with `-` as a switch. A root
    // readme named `-=README=-.txt` failed as "unsupported switch", and
    // with stderr discarded the readme was silently ignored.
    let Some(seven_zip) = crate::reporting::find_seven_zip() else {
        return;
    };
    let root = test_root("seven_zip_dash_entry");
    let content = root.join("content");
    fs::create_dir_all(&content).fixture("create fixture");
    fs::write(content.join("-=README=-.txt"), "Install with Mod Loader.").fixture("write fixture");
    let package = root.join("package.7z");
    let status = std::process::Command::new(&seven_zip)
        .current_dir(&content)
        .args(["a", "-t7z", "--"])
        .arg(&package)
        .arg("-=README=-.txt")
        .stdout(std::process::Stdio::null())
        .status()
        .fixture("run 7-Zip");
    assert!(status.success(), "build the fixture archive");

    let readme = read_package_text_file(&package, "-=README=-.txt", SAMPLE_READ_LIMIT)
        .fixture("read")
        .fixture("a dash-named entry is read, not parsed as a switch");
    assert!(readme.contains("Mod Loader"));
    remove_directory_if_exists(&root).fixture("remove fixture");
}

#[test]
fn missing_7zip_message_explains_native_and_external_backends()
{
    let message = missing_7zip_error_for_package(Path::new("mod.rar")).to_string();

    assert!(message.contains(".zip and .wrap"));
    assert!(message.contains(".7z and .rar"));
    assert!(message.contains("SA_MOD_MANAGER_7Z"));
}

#[test]
fn encrypted_archive_error_names_the_password_route()
{
    let error = seven_zip_extract_error(
        Path::new("locked.zip"),
        b"ERROR: The archive is encrypted",
    )
    .to_string();
    assert!(error.contains("password-protected"), "{error}");
    assert!(error.contains("--password-file"), "{error}");
    assert!(error.contains("--password-env"), "{error}");
}
