//! The CLEO health findings for an installed game folder (blacklisted plugins, text key conflicts, per-script issues), gathered once for the UI.

use sa_mod_manager_cleo_deps::{analyze_script, load_opcode_db};
use crate::workspace::cleo_diagnostics::{parse_text_keys, plugin_blacklist};
use super::{Path, collect_cleo_plugins, detect_cleo_runtime, CleoRuntime, BTreeSet, plugin_stem_lower, collect_cleo_scripts, fs, PathBuf, list_matching, has_extension_equal_to, BTreeMap, cleo_runtime::cleo_layout};

/// A GXT text key defined by more than one `.fxt` file (last loaded wins).
#[derive(Clone)]
pub(crate) struct TextKeyConflict
{
    pub(crate) key: String,
    pub(crate) files: Vec<String>,
}

/// A CLEO script with something worth flagging: bundled plugins it needs that are
/// not installed, and/or elevated capabilities it exercises.
#[derive(Clone)]
pub(crate) struct CleoScriptIssue
{
    pub(crate) script: String,
    pub(crate) missing_plugins: Vec<String>,
    pub(crate) capabilities: Vec<String>,
}

/// The CLEO health findings for an installed game folder, computed once (during a
/// content scan) so the UI can render them without touching disk per frame.
#[derive(Clone, Default)]
pub(crate) struct CleoDiagnostics
{
    pub(crate) blacklisted_plugins: Vec<String>,
    pub(crate) fxt_conflicts: Vec<TextKeyConflict>,
    pub(crate) script_issues: Vec<CleoScriptIssue>,
}

impl CleoDiagnostics
{
    pub(crate) fn is_empty(&self) -> bool
    {
        return self.blacklisted_plugins.is_empty()
            && self.fxt_conflicts.is_empty()
            && self.script_issues.is_empty();
    }
}

/// Gather the CLEO diagnostics for an installed game folder: blacklisted plugins,
/// FXT text-key conflicts, and per-script missing-plugin / capability issues.
pub(crate) fn collect_cleo_diagnostics(game_root: &Path) -> CleoDiagnostics
{
    let plugins = collect_cleo_plugins(game_root);
    let blacklisted_plugins = blacklisted_plugin_paths(game_root, &plugins)
        .iter()
        .filter_map(|path| path.file_name().and_then(|name| name.to_str()).map(String::from))
        .collect();
    return CleoDiagnostics {
        blacklisted_plugins,
        fxt_conflicts: collect_text_key_conflicts(game_root),
        script_issues: collect_script_issues(game_root),
    };
}

/// Per-script issues (missing bundled plugins, elevated capabilities), keyed off
/// the installed `sa.json` opcode_bytes DB. Empty when not CLEO5 or the DB is absent.
pub(super) fn collect_script_issues(game_root: &Path) -> Vec<CleoScriptIssue>
{
    if detect_cleo_runtime(game_root) != CleoRuntime::Cleo5
    {
        return Vec::new();
    }
    let Some(sa_json) = cleo_layout(game_root).and_then(|layout| layout.opcode_database) else {
        return Vec::new();
    };
    let Some(db) = load_opcode_db(&sa_json) else {
        return Vec::new();
    };
    let installed: BTreeSet<String> = collect_cleo_plugins(game_root)
        .iter()
        .map(|path| plugin_stem_lower(path))
        .collect();
    let mut issues = Vec::new();
    for script in collect_cleo_scripts(game_root)
    {
        let Ok(bytes) = fs::read(&script) else {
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

/// Read `CLEO/.cleo_config.ini` text, if present — shared by the blacklist check
/// and the config viewer.
pub(super) fn read_cleo_config_text(game_root: &Path) -> Option<String>
{
    let config_file = cleo_layout(game_root)?.config_file?;
    return fs::read_to_string(config_file).ok();
}

/// The installed `.cleo` plugins CLEO5 blacklists — superseded legacy CLEO4
/// modules plus any names in the config's `PluginBlacklist`.
pub(super) fn blacklisted_plugin_paths(game_root: &Path, cleo_plugins: &[PathBuf]) -> Vec<PathBuf>
{
    let config = read_cleo_config_text(game_root);
    let context = crate::game::GameContext::resolve(game_root);
    let package_blacklist: Vec<String> = context
        .infrastructure_spec()
        .and_then(|spec| spec.runtimes.iter().find(|runtime| runtime.kind == "cleo"))
        .map(|runtime| runtime.blacklisted_plugins.clone())
        .unwrap_or_default();
    let blacklist = plugin_blacklist(config.as_deref(), &package_blacklist);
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

/// GXT keys defined by more than one `.fxt` file in `cleo_text/`.
pub(super) fn collect_text_key_conflicts(game_root: &Path) -> Vec<TextKeyConflict>
{
    let Some(text_dir) = cleo_layout(game_root).and_then(|layout| layout.text) else {
        return Vec::new();
    };
    let files = list_matching(&text_dir, |path| has_extension_equal_to(path, "fxt")).unwrap_or_default();
    let mut by_key: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for file in &files
    {
        let Ok(text) = fs::read_to_string(file) else {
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
