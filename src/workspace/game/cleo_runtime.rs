//! Which CLEO runtime a game folder has installed, read from its on-disk layout.

use super::{fmt, Path, PathBuf, fs};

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

pub(super) struct CleoLayout
{
    pub(super) folder: PathBuf,
    pub(super) plugins: PathBuf,
    pub(super) modules: PathBuf,
    pub(super) text: Option<PathBuf>,
    pub(super) saves: Option<PathBuf>,
    pub(super) config_file: Option<PathBuf>,
    pub(super) opcode_database: Option<PathBuf>,
    pub(super) log: Option<PathBuf>,
    pub(super) bundled_plugins: Vec<String>,
    pub(super) asi_names: Vec<String>,
    cleo5_markers: Vec<String>,
    cleo5_plugin_prefix: Option<String>,
    cleo5_plugin_extension: Option<String>,
}

pub(super) fn cleo_layout(game_root: &Path) -> Option<CleoLayout>
{
    let context = crate::game::GameContext::resolve(game_root);
    let spec = context.infrastructure_spec()?;
    let runtime = spec.runtimes.iter().find(|runtime| runtime.kind == "cleo")?;
    let placement = context.placement_spec();
    let destination = |key: &str| -> Option<String> {
        return placement?
            .destinations
            .iter()
            .find(|(destination, _)| destination.as_str() == key)
            .map(|(_, folder)| folder.clone());
    };
    let folder = game_root.join(&runtime.folder);
    let (Some(plugins_folder), Some(modules_folder)) =
        (runtime.plugins_folder.as_deref(), runtime.modules_folder.as_deref())
    else
    {
        return None;
    };
    let folder_target = |key: &str, relative: Option<&str>| -> Option<PathBuf> {
        if let Some(value) = destination(key)
        {
            return Some(game_root.join(value));
        }
        return relative.map(|relative| folder.join(relative));
    };
    let plugins = destination("cleo_plugins")
        .map_or_else(|| folder.join(plugins_folder), |value| game_root.join(value));
    let modules = destination("cleo_modules")
        .map_or_else(|| folder.join(modules_folder), |value| game_root.join(value));
    let text = folder_target("cleo_text", runtime.text_folder.as_deref());
    let saves = folder_target("cleo_saves", runtime.saves_folder.as_deref());
    let config_file = runtime.config_file.as_deref().map(|file| folder.join(file));
    let opcode_database = runtime
        .opcode_database
        .as_deref()
        .map(|file| folder.join(file));
    let log = runtime.log_file.as_deref().map(|file| folder.join(file));
    let mut asi_names = vec![runtime.asi.clone()];
    let lower = runtime.asi.to_ascii_lowercase();
    if !asi_names.contains(&lower)
    {
        asi_names.push(lower);
    }
    return Some(CleoLayout {
        folder,
        plugins,
        modules,
        text,
        saves,
        config_file,
        opcode_database,
        log,
        bundled_plugins: runtime.bundled_plugins.clone(),
        asi_names,
        cleo5_markers: runtime.cleo5_markers.clone(),
        cleo5_plugin_prefix: runtime.cleo5_plugin_prefix.clone(),
        cleo5_plugin_extension: runtime.cleo5_plugin_extension.clone(),
    });
}

fn has_cleo_asi(game_root: &Path, layout: &CleoLayout) -> bool
{
    return layout
        .asi_names
        .iter()
        .any(|name| game_root.join(name).exists());
}

pub(crate) fn detect_cleo_runtime(game_root: &Path) -> CleoRuntime
{
    let Some(layout) = cleo_layout(game_root) else
    {
        return CleoRuntime::Absent;
    };
    let installed = layout.folder.is_dir() || has_cleo_asi(game_root, &layout);
    if !installed
    {
        return CleoRuntime::Absent;
    }
    // CLEO5-only markers come from the package's infrastructure data: marker
    // files, a bundled plugin in its plugin folder. The folder alone is no
    // marker: the manager once put CLEO 4's own plugins there too.
    let has_marker = layout
        .cleo5_markers
        .iter()
        .any(|marker| layout.folder.join(marker).exists());
    let has_cleo5_plugin_folder = match (
        layout.cleo5_plugin_prefix.as_deref(),
        layout.cleo5_plugin_extension.as_deref(),
    )
    {
        (Some(prefix), Some(extension)) => {
            has_bundled_cleo5_plugin(&layout.plugins, prefix, extension)
        }
        _ => false,
    };
    if has_marker || has_cleo5_plugin_folder
    {
        return CleoRuntime::Cleo5;
    }
    // With none of the CLEO5 markers present, an install that still has a
    // cleo_modules folder (or a bare CLEO.asi) is treated as CLEO4-era.
    if layout.modules.is_dir()
    {
        return CleoRuntime::Cleo4;
    }
    return CleoRuntime::Present;
}

/// Whether a plugin folder holds one of the bundled plugins a package's
/// `cleo5_plugin_prefix`/`cleo5_plugin_extension` declares.
pub(super) fn has_bundled_cleo5_plugin(folder: &Path, prefix: &str, extension: &str) -> bool
{
    let Ok(entries) = fs::read_dir(folder) else
    {
        return false;
    };
    let prefix = prefix.to_ascii_lowercase();
    return entries.flatten().any(|entry| {
        let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
        return name.starts_with(prefix.as_str())
            && Path::new(&name)
                .extension()
                .is_some_and(|value| value.eq_ignore_ascii_case(extension));
    });
}

/// Whether the game's CLEO loads `.cleo` plugins from `CLEO/` only: CLEO 4, or
/// a CLEO runtime (its `CLEO.asi`) with none of CLEO 5's markers. CLEO 5 keeps
/// plugins in `CLEO/cleo_plugins` and still reads `CLEO/` as its legacy
/// location; a `CLEO/` folder without `CLEO.asi` is only a mod's scripts.
pub(crate) fn is_legacy_cleo_runtime(game_root: &Path) -> bool
{
    let Some(layout) = cleo_layout(game_root) else
    {
        return false;
    };
    let has_cleo_asi = has_cleo_asi(game_root, &layout);
    let runtime = detect_cleo_runtime(game_root);
    return runtime == CleoRuntime::Cleo4 || (has_cleo_asi && runtime == CleoRuntime::Present);
}
