//! What the window says about game packages: a line under the toolbar while a
//! package on disk is not loaded, and a notice on the Saves, Completion and Map
//! tabs when no game package is, because no save can be read without one.

use eframe::egui;
use super::cards::fold;
use super::failure_card::lone_card;
use super::hint::Explained;
use super::hints;
use super::icons::{Icon, Weight, labeled_button};
use super::super::theme::{self, Colors, colors};
use super::super::window::ManagerWindow;
use crate::settings::config_file_path;
use crate::workspace::package_problems::{PackageProblem, PackageProblemKind, collect_package_problems};

/// The setting that names the package folders.
const PACKAGE_ROOTS_SETTING: &str = "package_roots";

/// Room for the reasons of the packages that did not load.
const REASONS_MAX_HEIGHT: f32 = 160.0;

/// The packages on disk that did not load.
fn unloaded_packages(problems: &[PackageProblem]) -> Vec<&PackageProblem>
{
    return problems
        .iter()
        .filter(|problem| return matches!(problem.kind, PackageProblemKind::Refused | PackageProblemKind::TooNew))
        .collect();
}

/// The same with the command line or the settings file.
fn by_hand(ui: &mut egui::Ui)
{
    ui.add(egui::Label::new(theme::muted(ui, "Install a package with this command:")).wrap());
    ui.monospace("packages install <folder or zip>");
    ui.add(egui::Label::new(theme::muted(ui, "Or name the folder that holds the packages in the settings file, and start the manager again:")).wrap());
    if let Some(path) = config_file_path()
    {
        ui.monospace(path.display().to_string());
    }
    ui.monospace(format!("\"{PACKAGE_ROOTS_SETTING}\": [\"D:\\\\sa-mod-manager\\\\packages\"]"));
}

impl ManagerWindow
{
    /// The line under the toolbar that names every package on disk that is not
    /// loaded. It opens to the reasons and stays until the packages load.
    pub(crate) fn unloaded_packages_banner(&self, ctx: &egui::Context)
    {
        let problems = collect_package_problems(&[]);
        let unloaded = unloaded_packages(&problems);
        if unloaded.is_empty()
        {
            return;
        }
        let names: Vec<&str> = unloaded.iter().filter_map(|problem| return problem.package.as_deref()).collect();
        let color = Colors::of(&ctx.style().visuals).danger;
        let heading = egui::RichText::new(format!("Game packages that are not loaded: {}", names.join(", "))).color(color);
        egui::TopBottomPanel::top("unloaded_packages").show(ctx, |ui| {
            let folded = fold(heading).id_salt("unloaded_packages_reasons").show(ui, |ui| {
                egui::ScrollArea::vertical().max_height(REASONS_MAX_HEIGHT).show(ui, |ui| {
                    for problem in &unloaded
                    {
                        ui.label(problem.line());
                    }
                });
            });
            folded.header_response.explained(&hints::window::PACKAGES_REFUSED);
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
        let warning = colors(ui).warning;
        lone_card(ui, Icon::Warning, warning, "No game packages are loaded", |ui| {
            let about = "The manager reads saves, checklists and maps with the data in game packages. Without them it cannot open the saves of any game.";
            ui.add(egui::Label::new(about).wrap());
            if labeled_button(ui, Icon::Folder, "Choose the packages folder\u{2026}", Weight::Main).explained(&hints::window::PACKAGES_FOLDER).clicked()
            {
                chosen = rfd::FileDialog::new().set_title("Select the folder that holds the game packages").pick_folder();
            }
            if !unloaded.is_empty()
            {
                ui.label(theme::strong(ui, "Found, but not loaded", theme::BODY_SIZE));
                for problem in &unloaded
                {
                    ui.add(egui::Label::new(theme::muted(ui, problem.line())).wrap());
                }
            }
            let folded = fold("Do it by hand").id_salt("packages_by_hand").show(ui, by_hand);
            folded.header_response.explained(&hints::window::PACKAGES_BY_HAND);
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
