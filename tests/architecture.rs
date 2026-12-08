//! Architectural boundaries that are easy to erode and cheap to check:
//! the engine modules must not depend on the UI or CLI layers, and the
//! extracted XVPE crates must not depend on the application.

use std::fs;
use std::path::{Path, PathBuf};

fn rust_files(root: &Path) -> Vec<PathBuf>
{
    let mut files = Vec::new();
    let Ok(entries) = fs::read_dir(root)
    else
    {
        return files;
    };
    for entry in entries.flatten()
    {
        let path = entry.path();
        if path.is_dir()
        {
            files.extend(rust_files(&path));
        }
        else if path.extension().and_then(|extension| extension.to_str()) == Some("rs")
        {
            files.push(path);
        }
    }
    return files;
}

fn assert_no_token(directory: &str, token: &str)
{
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    for file in rust_files(&root.join(directory))
    {
        let text = fs::read_to_string(&file).expect("read source file");
        assert!(
            !text.contains(token),
            "{} references `{token}`; engine code must not depend on that layer",
            file.display()
        );
    }
}

#[test]
fn engine_modules_do_not_depend_on_the_ui()
{
    for directory in ["src/workspace", "src/planning", "src/parsing", "src/model"]
    {
        assert_no_token(directory, "crate::ui");
        assert_no_token(directory, "use eframe");
        assert_no_token(directory, "eframe::");
        assert_no_token(directory, "use egui");
        assert_no_token(directory, "egui::");
    }
}

#[test]
fn engine_modules_do_not_depend_on_the_cli()
{
    for directory in ["src/workspace", "src/planning", "src/parsing", "src/model"]
    {
        assert_no_token(directory, "crate::cli");
    }
}

#[test]
fn project_local_crates_do_not_depend_on_the_application()
{
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let workspace = fs::read_to_string(root.join("Cargo.toml")).expect("read Cargo.toml");
    for name in [
        "sa-mod-manager-content-identity",
        "sa-mod-manager-file-system",
        "sa-mod-manager-record-log",
    ]
    {
        let member = format!("crates/{name}");
        assert!(
            workspace.contains(&member),
            "{member} is not a workspace member"
        );
        let manifest = fs::read_to_string(root.join(&member).join("Cargo.toml"))
            .expect("read crate manifest");
        assert!(
            !manifest.lines().any(|line| {
                let line = line.trim_start();
                line == "sa-mod-manager"
                    || line == "[dependencies.sa-mod-manager]"
                    || line.starts_with("sa-mod-manager = ")
            }),
            "{name} must not depend on the application crate"
        );
    }
    assert!(
        !workspace.contains("sa-mod-manager-subprocess-execution"),
        "the subprocess primitive moved into src/platform/process.rs and must not remain a workspace dependency"
    );
}
