//! The folder a game's priority loader reads its mods from, and where a game
//! path lies in it.

use super::Path;
use crate::game::GameContext;
use crate::model::RuntimeCapability;
use std::collections::BTreeSet;
use std::path::PathBuf;

/// The label of files that lie directly in the loader's folder, in no mod's.
const NO_MOD_FOLDER: &str = "(root)";

/// What the loader is called when no package names it.
const UNNAMED_LOADER: &str = "Loader";

/// Where one game keeps the mods it loads folder by folder: the folder of the
/// runtime its package declares with `folder-priorities`. Every folder right
/// below it is one mod. A game without such a runtime has none.
///
/// These are folders of the game. An unpacked archive is recognised by the
/// component rules instead (`constants::loader_component_words`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct LoaderFolders
{
    /// The game whose plugin is asked about a folder.
    game_root: PathBuf,
    /// Game-relative, with `/` between the segments.
    folders: Vec<String>,
    label: String,
}

impl Default for LoaderFolders
{
    fn default() -> Self
    {
        return Self { game_root: PathBuf::new(), folders: Vec::new(), label: UNNAMED_LOADER.to_string() };
    }
}

impl LoaderFolders
{
    pub(crate) fn of_game(game_root: &Path) -> Self
    {
        return Self::of_context(game_root, &GameContext::resolve(game_root));
    }

    /// The folder of the context's game. For a folder no package claims, the
    /// component words stand in: its game, and so its loader, is unknown.
    pub(crate) fn of_context(game_root: &Path, context: &GameContext) -> Self
    {
        let runtime = context
            .infrastructure_spec()
            .and_then(|spec| return spec.runtime_with(RuntimeCapability::FolderPriorities));
        let folders = match runtime
        {
            Some(runtime) => vec![runtime.folder.clone()],
            None if context.has_resolved_game() => Vec::new(),
            None => crate::constants::loader_component_words(),
        };
        let label = runtime.map(|runtime| return runtime.name.clone()).or_else(|| {
            return context
                .content_category_rules()
                .into_iter()
                .find(|rule| return rule.capabilities.contains(&RuntimeCapability::FolderPriorities))
                .map(|rule| return rule.label);
        });
        return Self {
            game_root: game_root.to_path_buf(),
            folders: folders.iter().map(|folder| return slash_path(folder)).filter(|folder| return !folder.is_empty()).collect(),
            label: label.unwrap_or_else(|| return UNNAMED_LOADER.to_string()),
        };
    }

    pub(crate) fn game_root(&self) -> &Path
    {
        return &self.game_root;
    }

    /// What the game's package calls the loader.
    pub(crate) fn label(&self) -> &str
    {
        return &self.label;
    }

    /// The loader's folder as the package spells it.
    pub(crate) fn folder(&self) -> Option<&str>
    {
        return self.folders.first().map(String::as_str);
    }

    /// Whether a game-relative path is the loader's folder or lies in it.
    pub(crate) fn holds(&self, path: &str) -> bool
    {
        return self.locate(path).is_some();
    }

    /// The part of a path below the loader's folder, empty for the folder
    /// itself.
    pub(crate) fn below<'path>(&self, path: &'path str) -> Option<&'path str>
    {
        return self.locate(path).map(|(_, below)| return below);
    }

    /// The mod folder a path is or lies in. `None` for the loader's own state
    /// folders, for its folder itself and for every path outside it.
    pub(crate) fn mod_folder(&self, path: &str) -> Option<String>
    {
        let folder = first_segment(self.below(path)?);
        return (!folder.is_empty() && !self.is_reserved_mod_folder(folder)).then(|| return folder.to_string());
    }

    /// The mod folder a file lies in; the folder itself is not a file in it.
    pub(crate) fn mod_folder_of_file(&self, path: &str) -> Option<String>
    {
        let folder = self.folder_of_file(path)?;
        return (!self.is_reserved_mod_folder(folder)).then(|| return folder.to_string());
    }

    /// The mod folders the files lie in. The package's plugin is asked about
    /// each folder once, not about each file.
    pub(crate) fn mod_folders_of_files<'path>(&self, paths: impl Iterator<Item = &'path str>) -> BTreeSet<String>
    {
        let folders: BTreeSet<&str> = paths.filter_map(|path| return self.folder_of_file(path)).collect();
        return folders
            .into_iter()
            .filter(|folder| return !self.is_reserved_mod_folder(folder))
            .map(str::to_string)
            .collect();
    }

    /// The folder right below the loader's that a file lies in, reserved or not.
    fn folder_of_file<'path>(&self, path: &'path str) -> Option<&'path str>
    {
        let (folder, file) = self.below(path)?.split_once(['/', '\\'])?;
        return (!folder.is_empty() && !without_empty_segments(file).is_empty()).then_some(folder);
    }

    /// The heading a file is listed under where files are grouped by mod folder.
    pub(crate) fn group_label(&self, path: &str) -> String
    {
        let folder = self.below(path).map_or("", first_segment);
        return if folder.is_empty() { NO_MOD_FOLDER } else { folder }.to_string();
    }

    /// The asset the loader takes a file for, by which the files of two mod
    /// folders are compared: the package's plugin leaves out the mod's folder
    /// and any archive folder.
    pub(crate) fn virtual_asset(&self, path: &str) -> Option<String>
    {
        let (folder, below) = self.locate(path)?;
        // The plugin looks for one folder name; it need not know the parents.
        let name = folder.rsplit('/').next().unwrap_or(folder);
        let payload = serde_json::json!({
            "target": format!("{name}/{below}"),
            "loader_words": [name],
            "archive_extensions": crate::settings::archive_extensions(),
            "streamed_extensions": crate::settings::streamed_asset_extensions(),
        });
        let response = super::invoke_modloader_ini(&self.game_root, "sandbox_virtual_asset", payload)?;
        return response
            .get("asset")
            .and_then(serde_json::Value::as_str)
            .map(str::to_string);
    }

    /// The loader's own folders below its folder, never a mod.
    fn is_reserved_mod_folder(&self, folder: &str) -> bool
    {
        let payload = serde_json::json!({ "folder": folder });
        return super::invoke_modloader_ini(&self.game_root, "is_reserved_sandbox", payload)
            .and_then(|response| return response.get("reserved").and_then(serde_json::Value::as_bool))
            .unwrap_or_else(|| return folder.starts_with('.'));
    }

    /// The loader's folder a path lies in, and the rest of the path. Names
    /// compare as the file system does, without case.
    fn locate<'path>(&self, path: &'path str) -> Option<(&str, &'path str)>
    {
        let path = without_empty_segments(path);
        return self.folders.iter().find_map(|folder| {
            let mut rest = path;
            for expected in folder.split('/')
            {
                let (segment, below) = rest.split_once(['/', '\\']).unwrap_or((rest, ""));
                if !segment.eq_ignore_ascii_case(expected)
                {
                    return None;
                }
                rest = without_empty_segments(below);
            }
            return Some((folder.as_str(), rest));
        });
    }
}

fn first_segment(path: &str) -> &str
{
    return path.split(['/', '\\']).next().unwrap_or("");
}

/// `path` without leading separators and `./`, which name no folder.
fn without_empty_segments(path: &str) -> &str
{
    let mut rest = path;
    while let Some(shorter) =
        rest.strip_prefix(['/', '\\']).or_else(|| return rest.strip_prefix("./")).or_else(|| return rest.strip_prefix(".\\"))
    {
        rest = shorter;
    }
    return rest;
}

fn slash_path(folder: &str) -> String
{
    let segments: Vec<&str> = folder
        .split(['/', '\\'])
        .filter(|segment| return !segment.is_empty() && *segment != ".")
        .collect();
    return segments.join("/");
}
