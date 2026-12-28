//! The Import tab: the archive import form and readme install proposals.

use eframe::egui;
use crate::views::switch::switch_line;
use super::cards::CARD_GAP;
use super::chips::{badge, toggle};
use super::icons::{Icon, Weight, labeled_button};
use super::page_parts::{Figure, LongList, counted, fact_line, figure_tiles, fold_card, left_label, page_head, titled_card, told, text_field};
use super::super::window::{
    ROW_HEIGHT,
    ReadmeProposal, ReadmeProposalState, ManagerWindow,
};
use super::{MEDIUM_FIELD_WIDTH, clip_text};
use crate::theme::{self, colors};

pub(super) const PERCENT_SCALE: f32 = 100.0;

pub(super) const README_EVIDENCE_CLIP: usize = 160;

/// The names of the fields stand in a column this wide.
const FIELD_NAME: f32 = 90.0;

/// The room for the two buttons beside the path.
const PATH_BUTTONS: f32 = 210.0;

/// How many proposals are shown before somebody asks for all of them.
const FIRST_PROPOSALS: usize = 12;

impl ManagerWindow
{
    pub(crate) fn import_panel(&mut self, ui: &mut egui::Ui)
    {
        ui.spacing_mut().item_spacing.y = CARD_GAP;
        page_head(ui, "Import", "Bring a mod into the library. Nothing of the game is changed until you play", |_| {});
        self.package_card(ui);
        self.readme_proposals_panel(ui);
        let state = match &self.adopt_report
        {
            None => "For a game that was modded by hand".to_string(),
            Some(report) if report.candidates.len() == 1 => "1 mod folder found".to_string(),
            Some(report) => format!("{} mod folders found", report.candidates.len()),
        };
        fold_card(Icon::Search, "Mods that are already in the game folder", &state).keyed("adopt").show(ui, |ui| self.adopt_section(ui));
    }

    /// The package to import, how it is read, and the two things to do with it.
    fn package_card(&mut self, ui: &mut egui::Ui)
    {
        titled_card(ui, Icon::Import, "A package or a folder", |ui| {
            ui.horizontal(|ui| {
                let width = (ui.available_width() - PATH_BUTTONS).max(MEDIUM_FIELD_WIDTH);
                let field = text_field(&mut self.inputs.import_path).hint_text("Choose or drop a file");
                if ui.add_sized([width, ROW_HEIGHT], field).changed()
                {
                    // Editing the path invalidates proposals from the last review, so
                    // "Add to config" can never target a different package.
                    self.clear_readme_review();
                }
                if labeled_button(ui, Icon::Import, "File…", Weight::Plain).on_hover_text("Pick a mod archive").clicked()
                {
                    self.browse_package_file();
                }
                if labeled_button(ui, Icon::Folder, "Folder…", Weight::Plain).on_hover_text("Pick an already-extracted mod folder").clicked()
                {
                    self.browse_package_folder();
                }
            });
            told(ui, "Folders, .zip, .wrap, .7z and .rar. The folder of a whole game can be dropped here too.");
            ui.horizontal_wrapped(|ui| {
                toggle(ui, &mut self.inputs.deep_inspect, Icon::Search, "Look into archives in it")
                    .on_hover_text("List archives inside the package and report their shapes (bounded by depth and size)");
                toggle(ui, &mut self.inputs.include_all_options, Icon::OpenAll, "Take all of its options")
                    .on_hover_text("Import optional/language/settings folders too; leaves the choice recorded in mod.json");
            });
            ui.horizontal(|ui| {
                left_label(ui, "Password", FIELD_NAME);
                ui.add_sized(
                    [MEDIUM_FIELD_WIDTH, ROW_HEIGHT],
                    text_field(&mut self.inputs.archive_password).password(true).hint_text("if it is encrypted"),
                )
                .on_hover_text("Read by the 7-Zip backend. It stays in memory and is never written down");
            });
            self.import_buttons(ui);
        });
    }

    fn import_buttons(&mut self, ui: &mut egui::Ui)
    {
        let is_free = !self.is_busy();
        let has_package = !self.inputs.import_path.trim().is_empty();
        let why_not = if is_free { "Choose a package first" } else { "A background task is running" };
        ui.horizontal_wrapped(|ui| {
            ui.scope(|ui| {
                if !(is_free && has_package)
                {
                    ui.disable();
                }
                if labeled_button(ui, Icon::Import, "Import to library", Weight::Main)
                    .on_hover_text("Extract the package into the managed library")
                    .on_disabled_hover_text(why_not)
                    .clicked()
                {
                    self.import_package(ui.ctx());
                }
                if labeled_button(ui, Icon::Eye, "Look at it first", Weight::Plain)
                    .on_hover_text("List entries and readmes without writing anything")
                    .on_disabled_hover_text(why_not)
                    .clicked()
                {
                    self.analyze_package(ui.ctx());
                }
            });
            if self.reviewed_mod_config_path().is_some()
                && labeled_button(ui, Icon::Check, "Approve review", Weight::Plain)
                    .on_hover_text(
                        "Set review=approved in this mod's mod.json so a direct/IMG/installer-shaped package can run",
                    )
                    .clicked()
            {
                self.approve_reviewed_mod();
            }
        });
    }

    /// The mod folders somebody put into the game folder by hand, and the way to
    /// make a profile of them.
    fn adopt_section(&mut self, ui: &mut egui::Ui)
    {
        told(ui, "Lists the mod folders, loaders and changed files of the game folder without copying anything. A profile can then be made of them.");
        if labeled_button(ui, Icon::Search, "Discover installed mods", Weight::Plain)
            .on_hover_text("List detected mod folders, bootstrap files and direct changes without copying")
            .clicked()
        {
            self.refresh_adopt();
        }
        let Some(report) = &self.adopt_report else
        {
            return;
        };
        figure_tiles(ui, &[
            Figure::new("Mod folders", report.candidates.len()),
            Figure::new("Loader files", report.bootstrap.len()),
            Figure::new("Plugins at the root", report.root_plugins.len()),
            Figure::new("Changed files", report.direct_changes.len()),
        ]);
        for candidate in &report.candidates
        {
            let matched = match &candidate.matched_mod
            {
                Some(name) => format!("{name} ({:.0}% sure)", candidate.confidence * PERCENT_SCALE),
                None => "not in the library".to_string(),
            };
            fact_line(ui, &candidate.folder, &format!("{matched}  ·  {}", counted(candidate.files, "file", "files")));
        }
        ui.horizontal_wrapped(|ui| {
            ui.add_sized(
                [MEDIUM_FIELD_WIDTH, ROW_HEIGHT],
                text_field(&mut self.inputs.profiles.adopt).hint_text("name of the profile: adopted"),
            );
            switch_line(ui, &mut self.inputs.adopt_activate, "Activate");
            switch_line(ui, &mut self.inputs.adopt_merge, "Merge").on_hover_text(
                "Add missing folders to the named profile instead of requiring a new one \
                 (the CLI's `adopt --merge`)",
            );
            if labeled_button(ui, Icon::Plus, "Make a profile of them", Weight::Main)
                .on_hover_text(
                    "Create a profile from detected mod folders; unmatched folders become local packages that reference the live game folder",
                )
                .clicked()
            {
                self.adopt_installed_state();
            }
        });
    }

    /// What the readmes of the package say about installing it.
    pub(super) fn readme_proposals_panel(&mut self, ui: &mut egui::Ui)
    {
        let count = |state: ReadmeProposalState| return self.readme_proposals.iter().filter(|proposal| return proposal.review_state == state).count();
        let [ready, unsure, warnings] = [ReadmeProposalState::AutoSelected, ReadmeProposalState::NeedsReview, ReadmeProposalState::WarningOnly].map(count);
        // A Copy proposal can only be written into a config that already exists,
        // i.e. after the package has been imported. Surface that state once so
        // each row's button can explain itself instead of failing on click.
        let is_imported = self.reviewed_mod_config_path().is_some_and(|path| return path.exists());
        let mut accepted = None;
        titled_card(ui, Icon::Eye, "What its readme says", |ui| {
            if let Some(summary) = &self.summaries.analysis
            {
                ui.add(egui::Label::new(summary).wrap());
            }
            if self.readme_proposals.is_empty()
            {
                told(ui, "Look at a package first: its files, its readmes and where they want to be installed are shown here before anything is written.");
                return;
            }
            let warning = colors(ui).warning;
            figure_tiles(ui, &[
                Figure::new("Clear enough to follow", ready),
                Figure::new("To be looked at", unsure).colored_if(unsure > 0, warning),
                Figure::new("Warnings", warnings).colored_if(warnings > 0, warning),
            ]);
            if !is_imported
            {
                told(ui, "Import the package to add one of these to its config.");
            }
            let list = LongList::new(ui, "readme_proposals", [self.readme_proposals.len(), FIRST_PROPOSALS]);
            for proposal in self.readme_proposals.iter().take(list.shown(ui))
            {
                if is_readme_proposal_accepted(ui, proposal, is_imported)
                {
                    accepted = Some(proposal.clone());
                }
            }
            list.more_button(ui);
        });
        if let Some(proposal) = accepted
        {
            self.accept_readme_proposal(&proposal);
        }
    }
}

/// Draw one proposal. Returns `true` when the user clicked "Add to config".
pub(super) fn is_readme_proposal_accepted(ui: &mut egui::Ui, proposal: &ReadmeProposal, is_imported: bool) -> bool
{
    let mut is_accepted = false;
    let colors = colors(ui);
    let color = match proposal.review_state
    {
        ReadmeProposalState::AutoSelected => colors.done,
        ReadmeProposalState::NeedsReview => colors.accent,
        ReadmeProposalState::WarningOnly => colors.warning,
    };
    let evidence = format!("{} line {}: {}", proposal.source_readme, proposal.line_number, proposal.evidence);
    let ground = egui::Frame::new().fill(colors.sunken).corner_radius(egui::CornerRadius::same(theme::CONTROL_CORNER)).inner_margin(egui::Margin::symmetric(12, 9));
    ground.show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 4.0;
        ui.horizontal(|ui| {
            badge(ui, &readme_proposal_title(proposal), color)
                .on_hover_text(format!("{}, {:.0}% sure", proposal.review_state, proposal.confidence * PERCENT_SCALE));
            ui.label(theme::strong(ui, proposal.proposed_install.as_str(), theme::BODY_SIZE));
            if is_readme_proposal_actionable(proposal)
            {
                ui.scope(|ui| {
                    if !is_imported
                    {
                        ui.disable();
                    }
                    is_accepted = labeled_button(ui, Icon::Plus, "Add to config", Weight::Plain)
                        .on_hover_text("Append this copy as an install root on the imported mod's config")
                        .on_disabled_hover_text("Import this package to the library first")
                        .clicked();
                });
            }
        });
        let shown = clip_text(&evidence, README_EVIDENCE_CLIP);
        let hint = format!("{evidence}\nNormalized: {}", proposal.normalized_text);
        ui.add(egui::Label::new(theme::muted(ui, shown)).wrap()).on_hover_text(hint);
        if !proposal.reasons.is_empty()
        {
            told(ui, &format!("Why: {}", proposal.reasons.join("; ")));
        }
    });
    return is_accepted;
}

pub(super) fn readme_proposal_title(proposal: &ReadmeProposal) -> String
{
    return match proposal.review_state
    {
        ReadmeProposalState::AutoSelected => format!("Ready {}", proposal.action),
        ReadmeProposalState::NeedsReview => format!("Review {}", proposal.action),
        ReadmeProposalState::WarningOnly => format!("Warning {}", proposal.action),
    };
}

/// Only a `copy` proposal with a concrete source and target maps to an install
/// root; relationship hints (requires/conflict/…) are informational only.
pub(super) fn is_readme_proposal_actionable(proposal: &ReadmeProposal) -> bool
{
    return proposal.action == "copy" && proposal.source.is_some() && proposal.target.is_some();
}
