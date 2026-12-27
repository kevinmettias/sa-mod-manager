//! What the window says about game packages: a line under the toolbar while a
//! package on disk is not loaded, and a notice on the Saves, Completion and Map
//! tabs when no game package is, because no save can be read without one.

use eframe::egui;
use super::super::san_andreas_mod_ui::SanAndreasModUi;
use super::CARD_VERTICAL_GAP;
use super::error_banner::{ERROR_BANNER_BLUE, ERROR_BANNER_GREEN, ERROR_BANNER_RED};
use crate::settings::config_file_path;
use crate::workspace::package_problems::{PackageProblem, PackageProblemKind, collect_package_problems};

/// The setting that names the package folders.
const PACKAGE_ROOTS_SETTING: &str = "package_roots";

/// Room for the reasons of the packages that did not load.
const REASONS_MAX_HEIGHT: f32 = 160.0;

/// The packages on disk that did not load.
fn unloaded_packages(problems: &[PackageProblem]) -> Vec<&PackageProblem>
{
    return problems.iter().filter(|problem| return problem.package.is_some()).collect();
}

impl SanAndreasModUi
{
    /// The line under the toolbar that names every package on disk that is not
    /// loaded. It opens to the reasons and stays until the packages load.
    pub(in crate::ui) fn unloaded_packages_banner(&self, ctx: &egui::Context)
    {
        let problems = collect_package_problems(&[]);
        let unloaded = unloaded_packages(&problems);
        if unloaded.is_empty()
        {
            return;
        }
        let names: Vec<&str> = unloaded.iter().filter_map(|problem| return problem.package.as_deref()).collect();
        let color = egui::Color32::from_rgb(ERROR_BANNER_RED, ERROR_BANNER_GREEN, ERROR_BANNER_BLUE);
        let heading = egui::RichText::new(format!("Game packages that are not loaded: {}", names.join(", "))).color(color);
        egui::TopBottomPanel::top("unloaded_packages").show(ctx, |ui| {
            egui::CollapsingHeader::new(heading).id_salt("unloaded_packages_reasons").show(ui, |ui| {
                egui::ScrollArea::vertical().max_height(REASONS_MAX_HEIGHT).show(ui, |ui| {
                    for problem in &unloaded
                    {
                        ui.label(problem.line());
                    }
                });
            });
        });
    }

    /// Show the notice when no game package is loaded. Returns whether it was
    /// shown; the tab then has nothing else to draw.
    pub(super) fn package_notice(&mut self, ui: &mut egui::Ui) -> bool
    {
        let problems = collect_package_problems(&[]);
        if !problems.iter().any(|problem| return problem.kind == PackageProblemKind::NoGamePackage)
        {
            return false;
        }
        let unloaded = unloaded_packages(&problems);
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
                ui.label("To fix it, install a package with");
                ui.monospace("packages install <folder or zip>");
                ui.label("or set");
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
            if !unloaded.is_empty()
            {
                ui.add_space(CARD_VERTICAL_GAP);
                ui.label("These packages were found but not loaded:");
                for problem in &unloaded
                {
                    ui.label(problem.line());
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
