//! The installed `.cleo` plugin modules: where they sit, which CLEO5 blacklists, and which bundled CLEO5 plugins are present.

use crate::{
    CleoLayout, CleoRuntime, blacklisted_plugin_paths, detect_cleo_runtime, plugin_stem_lower,
};
use std::collections::BTreeSet;
use std::path::PathBuf;

/// Warn about installed `.cleo` plugins that CLEO5 blacklists — the superseded
/// legacy CLEO4 modules, plus any names in the config's `PluginBlacklist`. These
/// are present on disk but will not be loaded.
pub(super) fn print_cleo_blacklisted_plugins(layout: Option<&CleoLayout>, cleo_plugins: &[PathBuf])
{
    let blocked = blacklisted_plugin_paths(layout, cleo_plugins);
    if blocked.is_empty()
    {
        return;
    }
    inventory_println!(
        "  WARNING: {} installed plugin(s) are blacklisted by CLEO5 (legacy, superseded by SA.* — will not load):",
        blocked.len()
    );
    for path in blocked
    {
        inventory_println!("    {}", path.display());
    }
}

pub(super) fn print_cleo_plugins(layout: Option<&CleoLayout>, cleo_plugins: &[PathBuf])
{
    inventory_println!("CLEO plugins   : {}", cleo_plugins.len());
    let Some(layout) = layout else
    {
        return;
    };
    let cleo_plugins_dir = &layout.plugins;
    for path in cleo_plugins
    {
        inventory_println!("  {}", path.display());
    }
    // CLEO5 still loads .cleo modules from the CLEO/ root as a *legacy* location,
    // but plugins in cleo_plugins/ load last and win, so cleo_plugins/ is
    // preferred. Point out loose modules as a tidy-up suggestion, not an error.
    let loose = cleo_plugins
        .iter()
        .filter(|path| path.parent() != Some(cleo_plugins_dir.as_path()))
        .count();
    if loose > 0 && detect_cleo_runtime(Some(layout)) == CleoRuntime::Cleo5
    {
        inventory_println!(
            "  NOTE: {loose} .cleo plugin(s) sit in CLEO/ (legacy location); CLEO5 prefers CLEO/cleo_plugins/"
        );
    }
}

/// The plugin modules the package declares the runtime ships. Scripts
/// frequently depend on one of these (e.g. a script calling INI opcodes needs
/// `SA.IniFiles`), so showing which are installed is the practical stand-in
/// for a per-script dependency graph — the compiled bytecode references plugin
/// opcodes by number, not name, so a true graph would need a disassembler plus
/// the `sa.json` opcode_bytes table.
pub(super) fn print_cleo_bundled_plugin_checklist(layout: Option<&CleoLayout>, cleo_plugins: &[PathBuf])
{
    let Some(layout) = layout else
    {
        return;
    };
    // The bundled set is a CLEO5 concept; the checklist is noise on CLEO4/none.
    if detect_cleo_runtime(Some(layout)) != CleoRuntime::Cleo5
    {
        return;
    }
    let installed: BTreeSet<String> = cleo_plugins
        .iter()
        .map(|path| plugin_stem_lower(path))
        .collect();
    inventory_println!("CLEO5 bundled plugins:");
    for (name, present) in bundled_plugin_status(&installed, &layout.bundled_plugins)
    {
        inventory_println!("  [{}] {name}", if present { "x" } else { " " });
    }
}

/// For each packaged bundled plugin, whether a matching module is installed.
/// Keyed on the lowercased file stem (`SA.Audio.cleo` → `sa.audio`).
pub fn bundled_plugin_status<'a>(
    installed_stems: &BTreeSet<String>,
    bundled: &'a [String],
) -> Vec<(&'a str, bool)>
{
    return bundled
        .iter()
        .map(|name| {
            (
                name.as_str(),
                installed_stems.contains(&name.to_ascii_lowercase()),
            )
        })
        .collect();
}
