//! The notice shown on the Saves, Completion and Map tabs when no game package
//! is loaded: without one the manager cannot read any save, not even list it.

use eframe::egui;
use super::super::san_andreas_mod_ui::SanAndreasModUi;
use super::CARD_VERTICAL_GAP;
use crate::capabilities::PackageOutcome;
use crate::capabilities::package_store::platform_packages;
use crate::settings::config_file_path;

/// The setting that names the package folders.
const PACKAGE_ROOTS_SETTING: &str = "package_roots";

/// What the notice needs to say about the packages on disk.
struct MissingPackages
{
    /// Packages that were found but refused, each with its reason.
    refused: Vec<String>,
}

/// `None` when at least one package is loaded.
fn missing_packages() -> Option<MissingPackages>
{
    let packages = platform_packages();
    let records = packages.as_ref().map_or(&[][..], |packages| return packages.records());
    if records.iter().any(|record| return matches!(record.outcome, PackageOutcome::Loaded(_)))
    {
        return None;
    }
    let refused = records
        .iter()
        .map(|record| match &record.outcome
        {
            PackageOutcome::Rejected { reason } => format!("{}: {reason}", record.id),
            PackageOutcome::Skew { package_contract, host_contract } => format!(
                "{}: made for contract {package_contract}, this manager has {host_contract}",
                record.id
            ),
            PackageOutcome::Loaded(_) => record.id.clone(),
        })
        .collect();
    return Some(MissingPackages { refused });
}

impl SanAndreasModUi
{
    /// Show the notice when no package is loaded. Returns whether it was shown;
    /// the tab then has nothing else to draw.
    pub(super) fn package_notice(&mut self, ui: &mut egui::Ui) -> bool
    {
        let Some(missing) = missing_packages() else
        {
            return false;
        };
        let mut chosen = None;
        egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.strong("No game packages are loaded");
            ui.add_space(CARD_VERTICAL_GAP);
            ui.label(
                "The manager reads saves, checklists and maps with the data in game packages. \
                 Without them it cannot open the saves of any game.",
            );
            ui.add_space(CARD_VERTICAL_GAP);
            ui.horizontal_wrapped(|ui| {
                ui.label("To fix it, set");
                ui.monospace(PACKAGE_ROOTS_SETTING);
                ui.label("in the settings file to the folder that holds the packages, then start the manager again:");
            });
            if let Some(path) = config_file_path()
            {
                ui.monospace(path.display().to_string());
            }
            ui.monospace(format!("\"{PACKAGE_ROOTS_SETTING}\": [\"D:\\\\sa-mod-manager\\\\packages\"]"));
            ui.add_space(CARD_VERTICAL_GAP);
            if ui.button("Choose the packages folder...").clicked()
            {
                chosen = rfd::FileDialog::new().set_title("Select the folder that holds the game packages").pick_folder();
            }
            if !missing.refused.is_empty()
            {
                ui.add_space(CARD_VERTICAL_GAP);
                ui.label("These packages were found but refused:");
                for refused in &missing.refused
                {
                    ui.monospace(refused);
                }
            }
        });
        if let Some(folder) = chosen
        {
            self.store_package_root(&folder);
        }
        return true;
    }

    fn store_package_root(&mut self, folder: &std::path::Path)
    {
        let updates = serde_json::json!({ PACKAGE_ROOTS_SETTING: [folder.display().to_string()] });
        match crate::settings::update_user_config(updates)
        {
            Ok(path) =>
            {
                self.last_error = None;
                self.status = format!("saved {}; start the manager again to load the packages", path.display());
            }
            Err(err) => self.record_error(err),
        }
    }
}
