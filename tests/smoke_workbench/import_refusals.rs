//! Packages refused at import: documentation-only archives and standalone tools.

use std::fs;
use super::*;

#[test]
fn documentation_only_packages_are_refused_as_empty_imports()
{
    let root = temp_root("empty-import");
    fs::write(root.join("GTA5.exe"), b"exe").expect("write exe");
    let package = root.join("link-only.zip");
    write_zip(
        &package,
        &[(
            "LINK.txt",
            b"Download the real package from https://example.invalid/mod".as_slice(),
        )],
    );
    let failed = run_expect_failure(
        &root,
        &[
            "import",
            package.to_str().expect("package path"),
            "--game",
            root.to_str().expect("fixture path"),
        ],
    );
    let message = format!(
        "{}{}",
        String::from_utf8_lossy(&failed.stdout),
        String::from_utf8_lossy(&failed.stderr)
    );
    assert!(
        message.contains("no installable content"),
        "the refusal explains the package is empty: {message}"
    );
    assert!(!root.join(".sa-mod-manager/mods").exists());
    fs::remove_dir_all(&root).expect("remove fixture");
}

#[test]
fn standalone_tool_packages_are_refused_with_tool_guidance()
{
    let root = temp_root("tool-package");
    fs::write(root.join("GTAIV.exe"), b"exe").expect("write exe");
    let package = root.join("downgrader.zip");
    write_zip(
        &package,
        &[
            ("IVDowngrader.exe", b"exe".as_slice()),
            ("IVDowngrader.exe.config", b"<config/>".as_slice()),
            ("Data/bin/ClonksCodingLib.dll", b"dll".as_slice()),
        ],
    );
    let failed = run_expect_failure(
        &root,
        &[
            "import",
            package.to_str().expect("package path"),
            "--game",
            root.to_str().expect("fixture path"),
        ],
    );
    let message = format!(
        "{}{}",
        String::from_utf8_lossy(&failed.stdout),
        String::from_utf8_lossy(&failed.stderr)
    );
    assert!(
        message.contains("standalone tool"),
        "the refusal names the tool: {message}"
    );
    assert!(!root.join(".sa-mod-manager/mods").exists());
    fs::remove_dir_all(&root).expect("remove fixture");
}
