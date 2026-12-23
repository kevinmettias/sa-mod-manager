//! CLEO runtime state for a game folder: which runtime version is installed,
//! where its scripts/plugins live, and the blacklist/text-key/script health
//! findings. The host supplies the package-declared layout paths.

use sa_mod_manager_cleo_deps::{analyze_script, load_opcode_db};
use sa_mod_manager_cleo_diagnostics::{parse_text_keys, plugin_blacklist};
use sa_mod_manager_file_system::sandbox_fs as fs;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

thread_local! {
    static INVENTORY_OUTPUT: RefCell<Option<String>> = const { RefCell::new(None) };
}

pub(crate) fn inventory_write(args: std::fmt::Arguments<'_>)
{
    INVENTORY_OUTPUT.with(|slot| {
        if let Some(output) = slot.borrow_mut().as_mut()
        {
            let _ = output.write_fmt(args);
        }
    });
}

macro_rules! inventory_println {
    () => {{
        crate::inventory_write(format_args!("\n"));
    }};
    ($($arg:tt)*) => {{
        crate::inventory_write(format_args!("{}\n", format_args!($($arg)*)));
    }};
}

pub mod script_inventory;

/// Package- and placement-resolved CLEO paths and runtime metadata.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct CleoLayout
{
    pub game_root: PathBuf,
    pub folder: PathBuf,
    pub plugins: PathBuf,
    pub modules: PathBuf,
    pub text: Option<PathBuf>,
    pub saves: Option<PathBuf>,
    pub config_file: Option<PathBuf>,
    pub opcode_database: Option<PathBuf>,
    pub log: Option<PathBuf>,
    pub asi_names: Vec<String>,
    pub cleo5_markers: Vec<String>,
    pub cleo5_plugin_prefix: Option<String>,
    pub cleo5_plugin_extension: Option<String>,
    pub blacklisted_plugins: Vec<String>,
    pub bundled_plugins: Vec<String>,
    pub script_extensions: Vec<String>,
    pub config_highlights: BTreeMap<String, String>,
    pub script_version_labels: BTreeMap<String, String>,
    pub script_version_default: Option<String>,
}

/// Which CLEO runtime, if any, is installed. CLEO5 renamed the plugin folder
/// (`cleo_modules` → `cleo_plugins`) and added a `.cleo_config.ini`, so the
/// on-disk layout distinguishes the two even though both hijack the same loader.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CleoRuntime
{
    Absent,
    /// Installed, but the version could not be determined from the layout.
    Present,
    Cleo4,
    Cleo5,
}

impl fmt::Display for CleoRuntime
{
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result
    {
        return match self
        {
            CleoRuntime::Absent => formatter.write_str("not installed"),
            CleoRuntime::Present => formatter.write_str("installed (version unknown)"),
            CleoRuntime::Cleo4 => formatter.write_str("CLEO 4"),
            CleoRuntime::Cleo5 => formatter.write_str("CLEO 5"),
        };
    }
}

fn has_any_asi(layout: &CleoLayout) -> bool
{
    return layout
        .asi_names
        .iter()
        .any(|name| fs::exists(&layout.game_root.join(name)));
}

pub fn detect_cleo_runtime(layout: Option<&CleoLayout>) -> CleoRuntime
{
    let Some(layout) = layout else
    {
        return CleoRuntime::Absent;
    };
    let installed = fs::is_dir(&layout.folder) || has_any_asi(layout);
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
        .any(|marker| fs::exists(&layout.folder.join(marker)));
    let has_cleo5_plugin_folder = match (
        layout.cleo5_plugin_prefix.as_deref(),
        layout.cleo5_plugin_extension.as_deref(),
    )
    {
        (Some(prefix), Some(extension)) =>
        {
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
    if fs::is_dir(&layout.modules)
    {
        return CleoRuntime::Cleo4;
    }
    return CleoRuntime::Present;
}

/// Whether a plugin folder holds one of the bundled plugins a package's
/// `cleo5_plugin_prefix`/`cleo5_plugin_extension` declares.
pub fn has_bundled_cleo5_plugin(folder: &Path, prefix: &str, extension: &str) -> bool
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
pub fn is_legacy_cleo_runtime(layout: Option<&CleoLayout>) -> bool
{
    let Some(layout) = layout else
    {
        return false;
    };
    let has_cleo_asi = has_any_asi(layout);
    let runtime = detect_cleo_runtime(Some(layout));
    return runtime == CleoRuntime::Cleo4 || (has_cleo_asi && runtime == CleoRuntime::Present);
}

pub(crate) fn list_matching<Predicate>(dir: &Path, predicate: Predicate) -> Vec<PathBuf>
where
    Predicate: Fn(&Path) -> bool,
{
    let mut matches = Vec::new();
    if !fs::exists(dir)
    {
        return matches;
    }
    let Ok(entries) = fs::read_dir(dir) else
    {
        return matches;
    };
    for entry in entries.flatten()
    {
        let path = entry.path();
        if entry.metadata().map(|metadata| metadata.is_file()).unwrap_or(false)
            && predicate(&path)
        {
            matches.push(path);
        }
    }
    return matches;
}

pub(crate) fn collect_files_recursive(root: &Path) -> Vec<PathBuf>
{
    let mut files = Vec::new();
    if fs::is_file(root)
    {
        files.push(root.to_path_buf());
        return files;
    }
    collect_files_recursive_inner(root, &mut files);
    files.sort();
    return files;
}

fn collect_files_recursive_inner(dir: &Path, files: &mut Vec<PathBuf>)
{
    let Ok(entries) = fs::read_dir(dir) else
    {
        return;
    };
    for entry in entries.flatten()
    {
        let path = entry.path();
        let Ok(metadata) = entry.metadata() else
        {
            continue;
        };
        if metadata.is_dir()
        {
            collect_files_recursive_inner(&path, files);
        }
        else if metadata.is_file()
        {
            files.push(path);
        }
    }
}

pub(crate) fn has_extension_equal_to(path: &Path, extension: &str) -> bool
{
    return path
        .extension()
        .and_then(|value| value.to_str())
        .map(|value| value.eq_ignore_ascii_case(extension))
        .unwrap_or(false);
}

/// CLEO scripts live directly in the CLEO folder: `.cs` (CLEO5) and the
/// `.cs4`/`.cs3` compatibility-mode scripts, per the package extension list.
pub fn collect_cleo_scripts(layout: Option<&CleoLayout>) -> Vec<PathBuf>
{
    let Some(layout) = layout else
    {
        return Vec::new();
    };
    return list_matching(&layout.folder, |path| {
        layout
            .script_extensions
            .iter()
            .any(|ext| has_extension_equal_to(path, ext))
    });
}

/// CLEO5 plugin modules load from the package-declared plugin folder. Some
/// also sit loose in the CLEO root on older setups, so scan both.
pub fn collect_cleo_plugins(layout: Option<&CleoLayout>) -> Vec<PathBuf>
{
    let Some(layout) = layout else
    {
        return Vec::new();
    };
    let Some(extension) = layout.cleo5_plugin_extension.as_deref() else
    {
        return Vec::new();
    };
    let mut plugins = list_matching(&layout.plugins, |path| {
        has_extension_equal_to(path, extension)
    });
    let mut loose = list_matching(&layout.folder, |path| {
        has_extension_equal_to(path, extension)
    });
    plugins.append(&mut loose);
    return plugins;
}

/// Lowercased file stem of a plugin path (`.../SA.Audio.cleo` → `sa.audio`).
pub fn plugin_stem_lower(path: &Path) -> String
{
    return path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
}

/// A GXT text key defined by more than one `.fxt` file (last loaded wins).
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct TextKeyConflict
{
    pub key: String,
    pub files: Vec<String>,
}

/// A CLEO script with something worth flagging: bundled plugins it needs that are
/// not installed, and/or elevated capabilities it exercises.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct CleoScriptIssue
{
    pub script: String,
    pub missing_plugins: Vec<String>,
    pub capabilities: Vec<String>,
}

/// The CLEO health findings for an installed game folder, computed once (during a
/// content scan) so the UI can render them without touching disk per frame.
#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct CleoDiagnostics
{
    pub blacklisted_plugins: Vec<String>,
    pub fxt_conflicts: Vec<TextKeyConflict>,
    pub script_issues: Vec<CleoScriptIssue>,
}

impl CleoDiagnostics
{
    pub fn is_empty(&self) -> bool
    {
        return self.blacklisted_plugins.is_empty()
            && self.fxt_conflicts.is_empty()
            && self.script_issues.is_empty();
    }
}

/// Gather the CLEO diagnostics for an installed game folder: blacklisted
/// plugins, FXT text-key conflicts, and per-script missing-plugin issues.
pub fn collect_cleo_diagnostics(layout: Option<&CleoLayout>) -> CleoDiagnostics
{
    let plugins = collect_cleo_plugins(layout);
    let blacklisted_plugins = blacklisted_plugin_paths(layout, &plugins)
        .iter()
        .filter_map(|path| path.file_name().and_then(|name| name.to_str()).map(String::from))
        .collect();
    return CleoDiagnostics {
        blacklisted_plugins,
        fxt_conflicts: collect_text_key_conflicts(layout),
        script_issues: collect_script_issues(layout),
    };
}

/// Per-script issues (missing bundled plugins, elevated capabilities), keyed off
/// the installed `sa.json` opcode_bytes DB. Empty when not CLEO5 or the DB is absent.
pub fn collect_script_issues(layout: Option<&CleoLayout>) -> Vec<CleoScriptIssue>
{
    let Some(layout) = layout else
    {
        return Vec::new();
    };
    if detect_cleo_runtime(Some(layout)) != CleoRuntime::Cleo5
    {
        return Vec::new();
    }
    let Some(sa_json) = layout.opcode_database.as_deref() else
    {
        return Vec::new();
    };
    let Some(db) = load_opcode_db(sa_json) else
    {
        return Vec::new();
    };
    let installed: BTreeSet<String> = collect_cleo_plugins(Some(layout))
        .iter()
        .map(|path| plugin_stem_lower(path))
        .collect();
    let mut issues = Vec::new();
    for script in collect_cleo_scripts(Some(layout))
    {
        let Ok(bytes) = fs::read(&script) else
        {
            continue;
        };
        let deps = analyze_script(&bytes, &db);
        let missing: Vec<String> = deps
            .plugins
            .iter()
            .filter(|plugin| !installed.contains(&plugin.to_ascii_lowercase()))
            .cloned()
            .collect();
        let capabilities: Vec<String> = deps
            .capabilities
            .iter()
            .map(|cap| cap.to_string())
            .collect();
        if missing.is_empty() && capabilities.is_empty()
        {
            continue;
        }
        let name = script
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("<script>")
            .to_string();
        issues.push(CleoScriptIssue {
            script: name,
            missing_plugins: missing,
            capabilities,
        });
    }
    return issues;
}

/// Read the package-declared CLEO config file, if present.
pub fn read_cleo_config_text(layout: Option<&CleoLayout>) -> Option<String>
{
    let path = layout?.config_file.as_ref()?;
    return fs::read_to_string(path).ok();
}

/// The installed `.cleo` plugins CLEO5 blacklists — package-declared legacy
/// modules plus any names in the config's `PluginBlacklist`.
pub fn blacklisted_plugin_paths(layout: Option<&CleoLayout>, cleo_plugins: &[PathBuf]) -> Vec<PathBuf>
{
    let Some(layout) = layout else
    {
        return Vec::new();
    };
    let config = read_cleo_config_text(Some(layout));
    let blacklist = plugin_blacklist(config.as_deref(), &layout.blacklisted_plugins);
    return cleo_plugins
        .iter()
        .filter(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .map(|name| blacklist.contains(&name.to_ascii_lowercase()))
                .unwrap_or(false)
        })
        .cloned()
        .collect();
}

/// GXT keys defined by more than one `.fxt` file in the package text folder.
pub fn collect_text_key_conflicts(layout: Option<&CleoLayout>) -> Vec<TextKeyConflict>
{
    let Some(text_dir) = layout.and_then(|layout| layout.text.as_deref()) else
    {
        return Vec::new();
    };
    let files = list_matching(text_dir, |path| has_extension_equal_to(path, "fxt"));
    let mut by_key: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for file in &files
    {
        let Ok(text) = fs::read_to_string(file) else
        {
            continue;
        };
        let name = file
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("<fxt>")
            .to_string();
        for key in parse_text_keys(&text)
        {
            let providers = by_key.entry(key).or_default();
            if providers.last() != Some(&name)
            {
                providers.push(name.clone());
            }
        }
    }
    return by_key
        .into_iter()
        .filter(|(_, files)| files.len() > 1)
        .map(|(key, files)| TextKeyConflict { key, files })
        .collect();
}
