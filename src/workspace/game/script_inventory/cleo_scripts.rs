//! The CLEO scripts in `CLEO/`: their compatibility mode, and scripts stranded in subfolders CLEO never scans.

use super::{Path, collect_files_recursive, PathBuf, cleo_script_extensions, has_extension_equal_to, cleo_layout, BTreeSet, CleoLayout};

/// Warn about `.cs`/`.cs4`/`.cs3` scripts sitting in an arbitrary subfolder of
/// the CLEO folder. CLEO scans only the CLEO root non-recursively, so such
/// scripts never load — a common packaging mistake. Scripts under the
/// package-declared module/plugin/text/save/config folders are intentional and
/// excluded.
pub(in crate::workspace::game) fn print_cleo_subfolder_scripts(game_root: &Path)
{
    let Some(layout) = cleo_layout(game_root) else
    {
        return;
    };
    let cleo_dir = &layout.folder;
    let Ok(all) = collect_files_recursive(cleo_dir) else
    {
        return;
    };
    let extensions = cleo_script_extensions();
    let known = non_script_subdirs(&layout);
    let stray: Vec<PathBuf> = all
        .into_iter()
        .filter(|path| {
            extensions
                .iter()
                .any(|ext| has_extension_equal_to(path, ext))
                && is_script_in_stray_subfolder(cleo_dir, path, &known)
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

fn relative_subdir(cleo_dir: &Path, path: &Path) -> Option<String> {
    let relative = path.strip_prefix(cleo_dir).ok()?;
    let first = relative.components().next()?;
    return Some(first.as_os_str().to_string_lossy().to_ascii_lowercase());
}

fn non_script_subdirs(layout: &CleoLayout) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    for folder in [
        Some(layout.plugins.as_path()),
        Some(layout.modules.as_path()),
        layout.text.as_deref(),
        layout.saves.as_deref(),
        layout.opcode_database.as_deref(),
        layout.config_file.as_deref(),
    ]
    .into_iter()
    .flatten()
    {
        if let Some(name) = relative_subdir(&layout.folder, folder)
        {
            names.insert(name);
        }
    }
    return names;
}

/// True when `path` is a `.cs*` file below `cleo_dir` whose first path segment
/// under CLEO is a real (non-module, non-config) subfolder.
fn is_script_in_stray_subfolder(cleo_dir: &Path, path: &Path, known: &BTreeSet<String>) -> bool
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
    return !known.contains(&first);
}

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
