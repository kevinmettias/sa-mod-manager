//! The CLEO scripts in the CLEO folder: their compatibility mode, and scripts stranded in subfolders CLEO never scans.

use crate::{CleoLayout, collect_files_recursive, has_extension_equal_to};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// Warn about `.cs`/`.cs4`/`.cs3` scripts sitting in an arbitrary subfolder of
/// the CLEO folder. CLEO scans only the CLEO root non-recursively, so such
/// scripts never load — a common packaging mistake. Scripts under the
/// package-declared module/plugin/text/save/config folders are intentional and
/// excluded.
pub(super) fn print_cleo_subfolder_scripts(layout: Option<&CleoLayout>)
{
    let Some(layout) = layout else
    {
        return;
    };
    let cleo_dir = &layout.folder;
    let all = collect_files_recursive(cleo_dir);
    let extensions = &layout.script_extensions;
    let known = non_script_subdirs(layout);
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
    inventory_println!(
        "  WARNING: {} CLEO script(s) are in CLEO subfolders and will NOT load (CLEO scans CLEO/ non-recursively):",
        stray.len()
    );
    for path in stray
    {
        inventory_println!("    {}", path.display());
    }
}

fn relative_subdir(cleo_dir: &Path, path: &Path) -> Option<String>
{
    let relative = path.strip_prefix(cleo_dir).ok()?;
    let first = relative.components().next()?;
    return Some(first.as_os_str().to_string_lossy().to_ascii_lowercase());
}

fn non_script_subdirs(layout: &CleoLayout) -> BTreeSet<String>
{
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
    let Ok(relative) = path.strip_prefix(cleo_dir) else
    {
        return false;
    };
    let mut segments = relative.components();
    let Some(first) = segments.next() else
    {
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

pub(super) fn print_cleo_scripts(layout: Option<&CleoLayout>, cleo_scripts: &[PathBuf])
{
    inventory_println!("CLEO scripts   : {}", cleo_scripts.len());
    for path in cleo_scripts
    {
        let label = cleo_script_version(path, layout).unwrap_or("unknown");
        inventory_println!("  {} [{label}]", path.display());
    }
    let compat = cleo_scripts
        .iter()
        .filter(|path| {
            cleo_script_version(path, layout).is_some_and(|label| label.contains("compat"))
        })
        .count();
    if compat > 0
    {
        inventory_println!(
            "  NOTE: {compat} script(s) run in CLEO3/CLEO4 compatibility mode (.cs4/.cs3); they need a CLEO build that still supports that mode"
        );
    }
}

/// The runtime label the package declares for a script's extension.
pub fn cleo_script_version<'a>(path: &Path, layout: Option<&'a CleoLayout>) -> Option<&'a str>
{
    let layout = layout?;
    let extension = path
        .extension()
        .and_then(|ext| ext.to_str())
        .map(str::to_ascii_lowercase)?;
    if let Some(label) = layout.script_version_labels.get(extension.as_str())
    {
        return Some(label.as_str());
    }
    return layout.script_version_default.as_deref();
}
