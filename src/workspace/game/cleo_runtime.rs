//! Which CLEO runtime a game folder has installed, read from its on-disk layout.

use super::{fmt, Path, fs};

/// Which CLEO runtime, if any, is installed. CLEO5 renamed the plugin folder
/// (`cleo_modules` → `cleo_plugins`) and added a `.cleo_config.ini`, so the
/// on-disk layout distinguishes the two even though both hijack the same loader.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CleoRuntime
{
    Absent,
    /// Installed, but the version could not be determined from the layout.
    Present,
    Cleo4,
    Cleo5,
}

impl fmt::Display for CleoRuntime
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result
    {
        return match self
        {
            CleoRuntime::Absent => write!(f, "not installed"),
            CleoRuntime::Present => write!(f, "installed (version unknown)"),
            CleoRuntime::Cleo4 => write!(f, "CLEO 4"),
            CleoRuntime::Cleo5 => write!(f, "CLEO 5"),
        };
    }
}

pub(crate) fn detect_cleo_runtime(game_root: &Path) -> CleoRuntime
{
    let cleo_dir = game_root.join("CLEO");
    let installed = cleo_dir.is_dir()
        || game_root.join("CLEO.asi").exists()
        || game_root.join("cleo.asi").exists();
    if !installed
    {
        return CleoRuntime::Absent;
    }
    // CLEO5-only markers: the config file, a bundled `SA.*.cleo` plugin in its
    // plugin folder, the opcode_bytes DB. The folder alone is no marker: the
    // manager once put CLEO 4's own plugins there too.
    let has_cleo5_config = cleo_dir.join(".cleo_config.ini").exists();
    let has_cleo5_plugin_folder = has_bundled_cleo5_plugin(&cleo_dir.join("cleo_plugins"));
    let has_cleo5_opcode_db = cleo_dir.join(".config").join("sa.json").exists();
    // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
    if has_cleo5_config || has_cleo5_plugin_folder || has_cleo5_opcode_db
    {
        return CleoRuntime::Cleo5;
    }
    // With none of the CLEO5 markers present, an install that still has a
    // cleo_modules folder (or a bare CLEO.asi) is treated as CLEO4-era.
    if cleo_dir.join("cleo_modules").is_dir()
    {
        return CleoRuntime::Cleo4;
    }
    return CleoRuntime::Present;
}

/// Whether a plugin folder holds one of the plugins CLEO 5 ships (`SA.*.cleo`).
pub(super) fn has_bundled_cleo5_plugin(folder: &Path) -> bool
{
    let Ok(entries) = fs::read_dir(folder) else {
        return false;
    };
    return entries.flatten().any(|entry| {
        let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
        return name.starts_with("sa.") && Path::new(&name).extension().is_some_and(|extension| extension.eq_ignore_ascii_case("cleo"));
    });
}

/// Whether the game's CLEO loads `.cleo` plugins from `CLEO/` only: CLEO 4, or
/// a CLEO runtime (its `CLEO.asi`) with none of CLEO 5's markers. CLEO 5 keeps
/// plugins in `CLEO/cleo_plugins` and still reads `CLEO/` as its legacy
/// location; a `CLEO/` folder without `CLEO.asi` is only a mod's scripts.
pub(crate) fn is_legacy_cleo_runtime(game_root: &Path) -> bool
{
    let has_cleo_asi = game_root.join("CLEO.asi").exists() || game_root.join("cleo.asi").exists();
    let runtime = detect_cleo_runtime(game_root);
    return runtime == CleoRuntime::Cleo4 || (has_cleo_asi && runtime == CleoRuntime::Present);
}
