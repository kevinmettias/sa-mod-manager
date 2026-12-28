//! Choosing packages by dialog or by dropping paths on the window.

use super::super::super::window::ManagerWindow;
use super::{PathBuf, game_executable_path};
use crate::state::UiTab;

impl ManagerWindow
{
    pub(crate) fn browse_package_files(&mut self)
    {
        let dialog = rfd::FileDialog::new()
            .set_title("Choose the packages of mods")
            .add_filter("Packages of mods", &["zip", "wrap", "7z", "rar"]);
        if let Some(paths) = dialog.pick_files()
        {
            self.bring_packages(paths);
        }
    }

    pub(crate) fn browse_package_folder(&mut self)
    {
        if let Some(path) = rfd::FileDialog::new()
            .set_title("Choose the folder of a mod")
            .pick_folder()
        {
            self.bring_packages(vec![path]);
        }
    }

    /// Choose the folder whose packages are listed.
    pub(crate) fn browse_downloads_folder(&mut self)
    {
        if let Some(path) = rfd::FileDialog::new()
            .set_title("Choose the folder that your downloads are saved into")
            .pick_folder()
        {
            self.import.downloads.folder = Some(path);
            self.import.downloads.renew();
        }
    }

    /// What was dropped on the window: the folder of a game is opened, anything else
    /// is a package to import.
    pub(crate) fn handle_dropped_paths(&mut self, paths: Vec<PathBuf>)
    {
        if let [path] = paths.as_slice()
            && path.is_dir()
            && game_executable_path(path).is_some()
        {
            self.inputs.game_root = path.display().to_string();
            self.status = format!("set game folder: {}", path.display());
            self.refresh();
            return;
        }
        self.bring_packages(paths);
    }

    /// Put packages on the Import page, where each is read by itself, and look at the
    /// first of them.
    pub(crate) fn bring_packages(&mut self, paths: Vec<PathBuf>)
    {
        self.import.follow_game(self.game_root());
        let first = paths.first().cloned();
        for path in paths
        {
            self.import.bring(path);
        }
        self.import.picked = first.or_else(|| return self.import.picked.take());
        self.tab = UiTab::Import;
    }
}
