//! Package-driven CLEO layout resolution and the runtime/detection facade over
//! the extracted CLEO runtime crate.
//!
//! With the default `cleo-runtime` feature the crate evaluates the layout and
//! diagnostics. A generic core build without it reports no CLEO runtime
//! instead of compiling the game runtime crate.

use super::{Path, PathBuf};
use crate::model::RuntimeKind;

#[cfg(feature = "cleo-runtime")]
pub(crate) use sa_mod_manager_cleo_runtime::CleoRuntime;
#[cfg(feature = "cleo-runtime")]
pub(crate) use sa_mod_manager_cleo_runtime::CleoLayout;

#[cfg(not(feature = "cleo-runtime"))]
mod unavailable
{
    use std::collections::BTreeMap;
    use std::fmt;
    use std::path::PathBuf;

    /// Package- and placement-resolved CLEO paths and runtime metadata.
    pub(crate) struct CleoLayout
    {
        pub(crate) game_root: PathBuf,
        pub(crate) folder: PathBuf,
        pub(crate) plugins: PathBuf,
        pub(crate) modules: PathBuf,
        pub(crate) text: Option<PathBuf>,
        pub(crate) saves: Option<PathBuf>,
        pub(crate) config_file: Option<PathBuf>,
        pub(crate) opcode_database: Option<PathBuf>,
        pub(crate) log: Option<PathBuf>,
        pub(crate) asi_names: Vec<String>,
        pub(crate) cleo5_markers: Vec<String>,
        pub(crate) cleo5_plugin_prefix: Option<String>,
        pub(crate) cleo5_plugin_extension: Option<String>,
        pub(crate) blacklisted_plugins: Vec<String>,
        pub(crate) bundled_plugins: Vec<String>,
        pub(crate) script_extensions: Vec<String>,
        pub(crate) config_highlights: BTreeMap<String, String>,
        pub(crate) script_version_labels: BTreeMap<String, String>,
        pub(crate) script_version_default: Option<String>,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub(crate) enum CleoRuntime
    {
        Absent,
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
}

#[cfg(not(feature = "cleo-runtime"))]
pub(crate) use self::unavailable::{CleoLayout, CleoRuntime};

#[cfg(feature = "cleo-runtime")]
pub(crate) fn cleo_layout(game_root: &Path) -> Option<CleoLayout>
{
    let context = crate::game::GameContext::resolve(game_root);
    let spec = context.infrastructure_spec()?;
    let runtime = spec.runtimes.iter().find(|runtime| runtime.kind == RuntimeKind::Cleo)?;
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
        game_root: game_root.to_path_buf(),
        folder,
        plugins,
        modules,
        text,
        saves,
        config_file,
        opcode_database,
        log,
        asi_names,
        cleo5_markers: runtime.cleo5_markers.clone(),
        cleo5_plugin_prefix: runtime.cleo5_plugin_prefix.clone(),
        cleo5_plugin_extension: runtime.cleo5_plugin_extension.clone(),
        blacklisted_plugins: runtime.blacklisted_plugins.clone(),
        bundled_plugins: runtime.bundled_plugins.clone(),
        script_extensions: crate::constants::script_extensions(),
        config_highlights: runtime.config_highlights.clone(),
        script_version_labels: runtime.script_version_labels.clone(),
        script_version_default: runtime.script_version_default.clone(),
    });
}

#[cfg(not(feature = "cleo-runtime"))]
pub(crate) fn cleo_layout(_game_root: &Path) -> Option<CleoLayout>
{
    return None;
}

#[cfg(feature = "cleo-runtime")]
pub(crate) fn detect_cleo_runtime(game_root: &Path) -> CleoRuntime
{
    let layout = cleo_layout(game_root);
    return sa_mod_manager_cleo_runtime::detect_cleo_runtime(layout.as_ref());
}

#[cfg(not(feature = "cleo-runtime"))]
pub(crate) fn detect_cleo_runtime(_game_root: &Path) -> CleoRuntime
{
    return CleoRuntime::Absent;
}

#[cfg(feature = "cleo-runtime")]
pub(crate) fn is_legacy_cleo_runtime(game_root: &Path) -> bool
{
    let layout = cleo_layout(game_root);
    return sa_mod_manager_cleo_runtime::is_legacy_cleo_runtime(layout.as_ref());
}

#[cfg(not(feature = "cleo-runtime"))]
pub(crate) fn is_legacy_cleo_runtime(_game_root: &Path) -> bool
{
    return false;
}
