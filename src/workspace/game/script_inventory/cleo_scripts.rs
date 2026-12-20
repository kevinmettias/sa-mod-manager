//! The CLEO scripts in `CLEO/`: their compatibility mode, and scripts stranded in subfolders CLEO never scans.

use super::{Path, collect_files_recursive, PathBuf, cleo_script_extensions, has_extension_equal_to};

/// Warn about `.cs`/`.cs4`/`.cs3` scripts sitting in an arbitrary subfolder of
/// `CLEO/`. CLEO scans only the CLEO root non-recursively, so such scripts never
/// load — a common packaging mistake. Scripts under the known module/config
/// folders are intentional and excluded.
pub(in crate::workspace::game) fn print_cleo_subfolder_scripts(game_root: &Path)
{
    let cleo_dir = game_root.join("CLEO");
    let Ok(all) = collect_files_recursive(&cleo_dir) else {
        return;
    };
    let extensions = cleo_script_extensions();
    let stray: Vec<PathBuf> = all
        .into_iter()
        .filter(|path| {
            extensions
                .iter()
                .any(|ext| has_extension_equal_to(path, ext))
                && is_script_in_stray_subfolder(&cleo_dir, path)
        })
        .collect();
    if stray.is_empty()
    {
        return;
    }
    println!(
        "  WARNING: {} CLEO script(s) are in CLEO subfolders and will NOT load (CLEO scans CLEO/ non-recursively):",
        stray.len()
    );
    for path in stray
    {
        println!("    {}", path.display());
    }
}

/// True when `path` is a `.cs*` file below `cleo_dir` whose first path segment
/// under CLEO is a real (non-module, non-config) subfolder.
pub(in crate::workspace::game) fn is_script_in_stray_subfolder(cleo_dir: &Path, path: &Path) -> bool
{
    let Ok(relative) = path.strip_prefix(cleo_dir) else {
        return false;
    };
    let mut segments = relative.components();
    let Some(first) = segments.next() else {
        return false;
    };
    // A file directly in CLEO/ has no further component after the first — that is
    // the file name itself, so it is a top-level script (fine).
    if segments.next().is_none()
    {
        return false;
    }
    let first = first.as_os_str().to_string_lossy().to_ascii_lowercase();
    return !CLEO_NON_SCRIPT_SUBDIRS.contains(&first.as_str());
}

/// The folders directly under `CLEO/` that legitimately hold `.cs*` files which
/// are not top-level scripts (modules, or the CLEO config folder).
pub(in crate::workspace::game) const CLEO_NON_SCRIPT_SUBDIRS: [&str; 5] = [
    "cleo_modules",
    "cleo_plugins",
    "cleo_text",
    "cleo_saves",
    ".config",
];

pub(in crate::workspace::game) fn print_cleo_scripts(cleo_scripts: &[PathBuf])
{
    println!("CLEO scripts   : {}", cleo_scripts.len());
    for path in cleo_scripts
    {
        println!("  {} [{}]", path.display(), cleo_script_version(path));
    }
    let compat = cleo_scripts
        .iter()
        .filter(|path| cleo_script_version(path).contains("compat"))
        .count();
    if compat > 0
    {
        println!(
            "  NOTE: {compat} script(s) run in CLEO3/CLEO4 compatibility mode (.cs4/.cs3); they need a CLEO build that still supports that mode"
        );
    }
}

/// The CLEO version a script's extension targets: `.cs` runs as CLEO5,
/// `.cs4`/`.cs3` run in CLEO4/CLEO3 compatibility mode.
pub(in crate::workspace::game) fn cleo_script_version(path: &Path) -> &'static str
{
    return match path
        .extension()
        .and_then(|ext| ext.to_str())
        .map(|ext| ext.to_ascii_lowercase())
        .as_deref()
    {
        Some("cs") => "CLEO5",
        Some("cs4") => "CLEO4 compat",
        Some("cs3") => "CLEO3 compat",
        _ => "CLEO",
    };
}
