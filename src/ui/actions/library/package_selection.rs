//! Choosing the package to import by dialog or by dropping a path on the window.

use super::super::super::san_andreas_mod_ui::SanAndreasModUi;
use super::{PathBuf, game_executable_path};

impl SanAndreasModUi
{
    pub(in crate::ui) fn browse_package_file(&mut self)
    {
        let dialog = rfd::FileDialog::new()
            .set_title("Select a mod package")
            .add_filter("Mod packages", &["zip", "wrap", "7z", "rar"]);
        if let Some(path) = dialog.pick_file()
        {
            self.set_import_path(path);
        }
    }

    pub(in crate::ui) fn browse_package_folder(&mut self)
    {
        if let Some(path) = rfd::FileDialog::new()
            .set_title("Select a mod folder")
            .pick_folder()
        {
            self.set_import_path(path);
        }
    }

    /// Drop analysis results tied to a previously reviewed package. Called
    /// whenever the package path changes so a stale proposal can never be applied
    /// to a different package's config.
    pub(in crate::ui) fn clear_readme_review(&mut self)
    {
        self.readme_proposals.clear();
        self.summaries.analysis = None;
    }

    /// Route a path dropped onto the window: a real GTA install folder fills the
    /// game-folder field; anything else fills the package field and jumps to Import.
    pub(in crate::ui) fn handle_dropped_path(&mut self, path: PathBuf)
    {
        let dropped_path_is_game_folder = game_executable_path(&path).is_some();
        if path.is_dir() && dropped_path_is_game_folder
        {
            self.inputs.game_root = path.display().to_string();
            self.status = format!("set game folder: {}", path.display());
            self.refresh();
        }
        else
        {
            let display = path.display().to_string();
            self.set_import_path(path);
            self.status = format!("loaded package: {display}");
        }
    }

    pub(in crate::ui::actions) fn set_import_path(&mut self, path: PathBuf)
    {
        self.inputs.import_path = path.display().to_string();
        self.clear_readme_review();
        self.tab = crate::ui::state::UiTab::Import;
    }
}
