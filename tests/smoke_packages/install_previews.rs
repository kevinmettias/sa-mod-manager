//! Previews of an import or install: `import --dry-run --as-id` and `dry-install` of an inner archive.

use std::fs;
use super::*;

/// `import --dry-run --as-id` previewed the plan under the package's own name,
/// not the id the import would use: another ModLoader folder, and stored
/// option choices looked up under the wrong mod.
#[test]
fn an_import_preview_plans_under_the_requested_id()
{
    let root = temp_root("preview-as-id");
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write exe");
    let game = root.display().to_string();
    run(&root, &["init", "--game", &game]);
    let package = root.join("SkyGFX-4.2b");
    fs::create_dir_all(package.join("CLEO")).expect("create package");
    fs::write(package.join("CLEO").join("sky.cs"), b"script").expect("write package");

    let preview = run(
        &root,
        &[
            "import",
            &package.display().to_string(),
            "--game",
            &game,
            "--as-id",
            "skygfx",
            "--dry-run",
        ],
    );

    let preview = String::from_utf8_lossy(&preview.stdout);
    assert!(
        preview.lines().any(|line| line.trim_end() == "id      : skygfx"),
        "{preview}"
    );
    fs::remove_dir_all(&root).expect("remove fixture");
}

/// `dry-install` previews what `install` copies. A package carrying its
/// content in an inner archive (`Nested Car v1.zip` holding `Nested Car.zip`)
/// was previewed from the carrier's own listing, one opaque archive, so the
/// preview showed no operations while the install unpacks the inner archive
/// and installs its content.
#[test]
fn an_install_preview_shows_the_content_of_an_inner_archive()
{
    let root = temp_root("preview-inner-archive");
    fs::write(root.join("gta_sa.exe"), b"exe").expect("write exe");
    let game = root.display().to_string();
    run(&root, &["init", "--game", &game]);
    let inner = root.join("Nested Car.zip");
    write_zip(
        &inner,
        &[
            ("modloader/Nested Car/infernus.dff", b"dff"),
            ("modloader/Nested Car/infernus.txd", b"txd"),
        ],
    );
    let inner_bytes = fs::read(&inner).expect("read inner archive");
    let package = root.join("Nested Car v1.zip");
    write_zip(&package, &[("Nested Car.zip", &inner_bytes)]);

    let preview = run(&root, &["dry-install", &package.display().to_string(), "--game", &game]);

    let preview = String::from_utf8_lossy(&preview.stdout);
    assert!(
        preview.lines().any(|line| line.contains("kind: modloader, files: 2")),
        "the preview plans the inner archive's ModLoader folder: {preview}"
    );
    let scratch = root.join(".sa-mod-manager").join("tmp");
    let leftovers: Vec<String> = fs::read_dir(&scratch)
        .map(|entries| {
            entries
                .filter_map(Result::ok)
                .map(|entry| entry.file_name().to_string_lossy().to_string())
                .collect()
        })
        .unwrap_or_default();
    assert!(leftovers.is_empty(), "a preview leaves no unpacked scratch: {leftovers:?}");
    fs::remove_dir_all(&root).expect("remove fixture");
}
