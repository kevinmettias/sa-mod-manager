//! The pictures a package brings, opened in the viewer of the system.

use eframe::egui;
use super::super::super::state::ModConfigItem;
use super::super::super::window::ManagerWindow;
use super::super::hint::Explained;
use super::super::hints;
use super::super::icons::{Icon, Weight, labeled_button};
use super::log_warn;

impl ManagerWindow
{
    /// A button for each picture that is there.
    pub(super) fn mod_details_screenshots(ui: &mut egui::Ui, item: &ModConfigItem)
    {
        let Some(source_root) = &item.config.source_root else
        {
            return;
        };
        for metadata in &item.config.package_metadata
        {
            let Some(screenshot) = metadata.screenshot.as_deref() else
            {
                continue;
            };
            let folder = metadata.source.rsplit_once('/').map_or("", |(folder, _)| return folder);
            let path = source_root.join(folder).join(screenshot);
            if !path.is_file()
            {
                continue;
            }
            let button = labeled_button(ui, Icon::Eye, "Its picture", Weight::Plain).explained(hints::mods::ITS_PICTURE.now(path.display().to_string()));
            if button.clicked()
                && let Err(err) = std::process::Command::new("explorer").arg(&path).spawn()
            {
                log_warn!("could not open screenshot {}: {err}", path.display());
            }
        }
    }
}
