//! The Import tab: the archive import form and readme install proposals.

use eframe::egui;
use super::super::san_andreas_mod_ui::{
    ROW_HEIGHT,
    ReadmeProposal, ReadmeProposalState, SanAndreasModUi,
};
use super::{MEDIUM_FIELD_WIDTH, stat_inline, CARD_VERTICAL_GAP, clip_text};

pub(super) const DETAILS_PANEL_MAX_HEIGHT: f32 = 360.0;

pub(super) const IMPORT_PATH_FIELD_WIDTH: f32 = 470.0;

pub(super) const PERCENT_SCALE: f32 = 100.0;

pub(super) const README_EVIDENCE_CLIP: usize = 100;

pub(super) const CONFIDENCE_PERCENT: f32 = 100.0;

impl SanAndreasModUi
{

    pub(in crate::ui) fn import_panel(&mut self, ui: &mut egui::Ui)
    {
        ui.heading("Import Mod");
        ui.label("Review first, then import. Medium-confidence readme matches stay visible for human judgment.");
        ui.separator();
        ui.horizontal(|ui| {
            if ui
                .button("Discover installed game")
                .on_hover_text(
                    "List detected mod folders, bootstrap files and direct changes without copying",
                )
                .clicked()
            {
                self.refresh_adopt();
            }
            if self.adopt_report.is_some()
            {
                ui.label("Adopt view refreshed");
            }
        });
        if let Some(report) = &self.adopt_report
        {
            ui.collapsing(
                format!("Installed state: {} mod folder(s)", report.candidates.len()),
                |ui| {
                    for candidate in &report.candidates
                    {
                        let matched = candidate
                            .matched_mod
                            .as_deref()
                            .unwrap_or("unmatched");
                        ui.monospace(format!(
                            "{} -> {matched} ({:.0}%) {} files",
                            candidate.folder,
                            candidate.confidence * CONFIDENCE_PERCENT,
                            candidate.files
                        ));
                    }
                    ui.label(format!("Bootstrap entries: {}", report.bootstrap.len()));
                    ui.label(format!("Root ASIs: {}", report.root_plugins.len()));
                    ui.label(format!("Direct candidates: {}", report.direct_changes.len()));
                },
            );
            ui.horizontal(|ui| {
                ui.label("Adopt profile name");
                ui.add_sized(
                    [MEDIUM_FIELD_WIDTH, ROW_HEIGHT],
                    egui::TextEdit::singleline(&mut self.inputs.profiles.adopt)
                        .hint_text("adopted"),
                );
                ui.checkbox(&mut self.inputs.adopt_activate, "Activate");
                ui.checkbox(&mut self.inputs.adopt_merge, "Merge")
                    .on_hover_text(
                        "Add missing folders to the named profile instead of requiring a new one \
                         (the CLI's `adopt --merge`)",
                    );
                if ui
                    .button("Adopt as profile")
                    .on_hover_text(
                        "Create a profile from detected mod folders; unmatched folders become local packages that reference the live game folder",
                    )
                    .clicked()
                {
                    self.adopt_installed_state();
                }
            });
        }
        ui.separator();
        ui.horizontal(|ui| {
            ui.label("Package or folder");
            let package_editor = egui::TextEdit::singleline(&mut self.inputs.import_path);
            let package_response =
                ui.add_sized([IMPORT_PATH_FIELD_WIDTH, ROW_HEIGHT], package_editor);
            if package_response.changed()
            {
                // Editing the path invalidates proposals from the last review, so
                // "Add to config" can never target a different package.
                self.clear_readme_review();
            }
            if ui
                .button("File…")
                .on_hover_text("Pick a .zip / .wrap / .7z / .rar package")
                .clicked()
            {
                self.browse_package_file();
            }
            if ui
                .button("Folder…")
                .on_hover_text("Pick an already-extracted mod folder")
                .clicked()
            {
                self.browse_package_folder();
            }
        });
        ui.label("Tip: you can also drag a package or your game folder onto this window.");
        ui.checkbox(
            &mut self.inputs.deep_inspect,
            "Deep inspect nested archives",
        )
        .on_hover_text("List archives inside the package and report their shapes (bounded by depth and size)");
        ui.horizontal(|ui| {
            ui.label("Password");
            ui.add_sized(
                [MEDIUM_FIELD_WIDTH, ROW_HEIGHT],
                egui::TextEdit::singleline(&mut self.inputs.archive_password)
                    .password(true)
                    .hint_text("encrypted archive (7-Zip backend)"),
            );
            ui.weak("stays in memory only");
        });
        ui.checkbox(
            &mut self.inputs.include_all_options,
            "Include all detected option groups",
        )
        .on_hover_text("Import optional/language/settings folders too; leaves the choice recorded in mod.json");
        let idle = !self.is_busy();
        ui.horizontal(|ui| {
            if ui
                .add_enabled(idle, egui::Button::new("Review package"))
                .on_hover_text("List entries and readmes without writing anything")
                .on_disabled_hover_text("A background task is running")
                .clicked()
            {
                self.analyze_package(ui.ctx());
            }
            if ui
                .add_enabled(idle, egui::Button::new("Import to library"))
                .on_hover_text("Extract the package into the managed library")
                .clicked()
            {
                self.import_package(ui.ctx());
            }
            // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
            if self.reviewed_mod_config_path().is_some()
                // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
                && ui
                    .button("Approve review")
                    .on_hover_text(
                        "Set review=approved in this mod's mod.json so a direct/IMG/installer-shaped package can run",
                    )
                    .clicked()
            {
                self.approve_reviewed_mod();
            }
        });
        ui.separator();
        ui.label("Supported: folders, .zip, .wrap, .7z, .rar.");
        if self.summaries.analysis.is_none()
        {
            ui.label("Use Review package to inspect files, readmes, and proposed install roots before committing it to the library.");
        }
        self.readme_proposals_panel(ui);
    }
}

impl SanAndreasModUi
{
    pub(super) fn readme_proposals_panel(&mut self, ui: &mut egui::Ui)
    {
        ui.separator();
        ui.heading("Readme Review");
        if let Some(summary) = &self.summaries.analysis
        {
            ui.label(summary);
        }
        if self.readme_proposals.is_empty()
        {
            ui.label("No readme proposals yet.");
            return;
        }
        let auto_selected = self
            .readme_proposals
            .iter()
            .filter(|proposal| proposal.review_state == ReadmeProposalState::AutoSelected)
            .count();
        let needs_review = self
            .readme_proposals
            .iter()
            .filter(|proposal| proposal.review_state == ReadmeProposalState::NeedsReview)
            .count();
        let warnings = self
            .readme_proposals
            .iter()
            .filter(|proposal| proposal.review_state == ReadmeProposalState::WarningOnly)
            .count();
        ui.horizontal_wrapped(|ui| {
            stat_inline(ui, "Auto-selected", auto_selected);
            stat_inline(ui, "Needs review", needs_review);
            stat_inline(ui, "Warnings", warnings);
        });
        // A Copy proposal can only be written into a config that already exists,
        // i.e. after the package has been imported. Surface that state once so
        // each row's button can explain itself instead of failing on click.
        let imported = self
            .reviewed_mod_config_path()
            .map(|path| path.exists())
            .unwrap_or(false);
        if !imported
        {
            ui.label(
                "Import this package to the library to enable applying a proposal to its config.",
            );
        }
        let proposals = self.readme_proposals.to_vec();
        let mut accepted = None;
        egui::ScrollArea::vertical()
            .max_height(DETAILS_PANEL_MAX_HEIGHT)
            .show(ui, |ui| {
                for proposal in &proposals
                {
                    let import_state = if imported {
                        ReadmeImportState::Imported
                    } else {
                        ReadmeImportState::NotImported
                    };
                    if should_show_readme_proposal_panel(ui, proposal, import_state)
                    {
                        accepted = Some(proposal.clone());
                    }
                    ui.add_space(CARD_VERTICAL_GAP);
                }
            });
        if let Some(proposal) = accepted
        {
            self.accept_readme_proposal(&proposal);
        }
    }
}

/// Returns `true` when the user clicked "Add to config" for this proposal.
pub(super) enum ReadmeImportState
{
    Imported,
    NotImported,
}

impl ReadmeImportState
{
    pub(super) fn is_imported(self) -> bool
    {
        return matches!(self, Self::Imported);
    }
}

pub(super) fn should_show_readme_proposal_panel(ui: &mut egui::Ui, proposal: &ReadmeProposal, import_state: ReadmeImportState) -> bool
{
    let mut accepted = false;
    let evidence = format!(
        "{} line {}: {}",
        proposal.source_readme, proposal.line_number, proposal.evidence
    );
    ui.group(|ui| {
        // Header: title, confidence, state — and the action button, so a proposal
        // is one compact row plus its evidence, not a five-line stack.
        ui.horizontal(|ui| {
            ui.strong(readme_proposal_title(proposal));
            ui.weak(format!("{:.0}%", proposal.confidence * PERCENT_SCALE));
            ui.weak(proposal.review_state.to_string());
            if is_readme_proposal_actionable(proposal)
            {
                accepted = ui
                    .add_enabled(import_state.is_imported(), egui::Button::new("Add to config"))
                    .on_hover_text(
                        "Append this copy as an install root on the imported mod's config",
                    )
                    .on_disabled_hover_text("Import this package to the library first")
                    .clicked();
            }
        });
        ui.label(format!("→ {}", proposal.proposed_install));
        let clipped_evidence = clip_text(&evidence, README_EVIDENCE_CLIP);
        ui.small(clipped_evidence).on_hover_text(format!(
            "{evidence}\nNormalized: {}",
            proposal.normalized_text
        ));
        if !proposal.reasons.is_empty()
        {
            ui.small(format!("Why: {}", proposal.reasons.join("; ")));
        }
    });
    return accepted;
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
