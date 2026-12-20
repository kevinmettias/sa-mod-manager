//! The installed `.cleo` plugin modules: where they sit, which CLEO5 blacklists, and which bundled CLEO5 plugins are present.

use super::{Path, PathBuf, blacklisted_plugin_paths, detect_cleo_runtime, CleoRuntime, BTreeSet, plugin_stem_lower, cleo_layout};

/// Warn about installed `.cleo` plugins that CLEO5 blacklists — the superseded
/// legacy CLEO4 modules, plus any names in the config's `PluginBlacklist`. These
/// are present on disk but will not be loaded.
pub(in crate::workspace::game) fn print_cleo_blacklisted_plugins(game_root: &Path, cleo_plugins: &[PathBuf])
{
    let blocked = blacklisted_plugin_paths(game_root, cleo_plugins);
    if blocked.is_empty()
    {
        return;
    }
    println!(
        "  WARNING: {} installed plugin(s) are blacklisted by CLEO5 (legacy, superseded by SA.* — will not load):",
        blocked.len()
    );
    for path in blocked
    {
        println!("    {}", path.display());
    }
}

pub(in crate::workspace::game) fn print_cleo_plugins(game_root: &Path, cleo_plugins: &[PathBuf])
{
    println!("CLEO plugins   : {}", cleo_plugins.len());
    let Some(layout) = cleo_layout(game_root) else
    {
        return;
    };
    let cleo_plugins_dir = layout.plugins;
    for path in cleo_plugins
    {
        println!("  {}", path.display());
    }
    // CLEO5 still loads .cleo modules from the CLEO/ root as a *legacy* location,
    // but plugins in cleo_plugins/ load last and win, so cleo_plugins/ is
    // preferred. Point out loose modules as a tidy-up suggestion, not an error.
    let loose = cleo_plugins
        .iter()
        .filter(|path| path.parent() != Some(cleo_plugins_dir.as_path()))
        .count();
    if loose > 0 && detect_cleo_runtime(game_root) == CleoRuntime::Cleo5
    {
        println!(
            "  NOTE: {loose} .cleo plugin(s) sit in CLEO/ (legacy location); CLEO5 prefers CLEO/cleo_plugins/"
        );
    }
}

/// The plugin modules bundled with CLEO5. Scripts frequently depend on one of
/// these (e.g. a script calling INI opcodes needs `SA.IniFiles`), so showing
/// which are installed is the practical stand-in for a per-script dependency
/// graph — the compiled bytecode references plugin opcodes by number, not name,
/// so a true graph would need a disassembler plus the `sa.json` opcode_bytes table.
pub(in crate::workspace::game) const BUNDLED_CLEO5_PLUGINS: [&str; 9] = [
    "SA.Audio",
    "SA.DebugUtils",
    "SA.FileSystemOperations",
    "SA.GameEntities",
    "SA.IniFiles",
    "SA.Input",
    "SA.Math",
    "SA.MemoryOperations",
    "SA.Text",
];

pub(in crate::workspace::game) fn print_cleo_bundled_plugin_checklist(game_root: &Path, cleo_plugins: &[PathBuf])
{
    // The bundled set is a CLEO5 concept; the checklist is noise on CLEO4/none.
    if detect_cleo_runtime(game_root) != CleoRuntime::Cleo5
    {
        return;
    }
    let installed: BTreeSet<String> = cleo_plugins
        .iter()
        .map(|path| plugin_stem_lower(path))
        .collect();
    println!("CLEO5 bundled plugins:");
    for (name, present) in bundled_plugin_status(&installed)
    {
        println!("  [{}] {name}", if present { "x" } else { " " });
    }
}

/// For each bundled CLEO5 plugin, whether a matching module is installed. Keyed
/// on the lowercased file stem (`SA.Audio.cleo` → `sa.audio`).
pub(in crate::workspace::game) fn bundled_plugin_status(installed_stems: &BTreeSet<String>) -> Vec<(&'static str, bool)>
{
    return BUNDLED_CLEO5_PLUGINS
        .iter()
        .map(|name| (*name, installed_stems.contains(&name.to_ascii_lowercase())))
        .collect();
}
