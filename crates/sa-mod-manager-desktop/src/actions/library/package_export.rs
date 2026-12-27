//! Exporting a library mod as a .wrap package or as a package for the game's modding tool.

use super::super::super::window::ManagerWindow;
use super::{safe_name, export_wrap, PathBuf, ToolPackageExportRequest, export_tool_package};

impl ManagerWindow
{

    /// Write a mod's library contents and install roots into a `.wrap` package
    /// that re-analyzes with the same layout (the CLI's `wrap export`).
    pub(crate) fn export_mod_wrap(&mut self, mod_id: &str)
    {
        let Some(mut path) = rfd::FileDialog::new()
            .set_title("Export mod as .wrap package")
            .set_file_name(format!("{}.wrap", safe_name(mod_id)))
            .add_filter("wrap package", &["wrap", "zip"])
            .save_file()
        else {
            return;
        };
        if path.extension().is_none()
        {
            path.set_extension("wrap");
        }
        let game_root = self.game_root();
        match export_wrap(&game_root, mod_id, Some(&path))
        {
            Ok(path) => {
                self.last_error = None;
                self.status = format!("exported wrap package {}", path.display());
            }
            Err(err) => self.record_error(err),
        }
    }
}

impl ManagerWindow
{

    /// Build a package for the game's modding tool from a mod (the CLI's
    /// `tool-package export`). The manager never edits the archive itself:
    /// the user applies the package in the tool.
    pub(crate) fn export_tool_package_from_ui(&mut self)
    {
        let mod_id = self.inputs.tool_package.mod_id.trim().to_string();
        if mod_id.is_empty()
        {
            self.status = "pick a mod for the package".to_string();
            return;
        }
        let mut archive = self.inputs.tool_package.archive.trim().to_string();
        let destination = self.inputs.tool_package.destination.trim().to_string();
        let game_root = self.game_root();
        // Accept an absolute archive path under the install; the package assembly
        // needs the archive relative to the game root.
        let typed = PathBuf::from(&archive);
        if typed.is_absolute()
            && let Ok(relative) = typed.strip_prefix(&game_root)
        {
            archive = relative.display().to_string().replace('\\', "/");
        }
        let request = ToolPackageExportRequest {
            game_root: &game_root,
            mod_id: &mod_id,
            archive: &archive,
            destination: &destination,
            source_subdir: None,
            output: None,
            includes: &[],
            all_files: self.inputs.tool_package.all_files,
        };
        match export_tool_package(request)
        {
            Ok(path) => {
                self.last_error = None;
                let context = crate::game::GameContext::resolve(&game_root);
                let tool = context.tool_package().map_or("the modding tool", |format| return format.tool.as_str());
                self.status = format!("package: {} (apply it yourself in {tool})", path.display());
            }
            Err(err) => self.record_error(err),
        }
    }
}
