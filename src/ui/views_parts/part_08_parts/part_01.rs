/// Thumbnail size and panel-rows used by the mod-details window.
const THUMBNAIL_WIDTH: f32 = 220.0;
const THUMBNAIL_HEIGHT: f32 = 150.0;
const MOD_CONFIG_ROWS: usize = 6;
const MIN_PROVIDERS: usize = 2;
const CONFIDENCE_PERCENT: f32 = 100.0;
const HALF: f32 = 2.0;

/// Option groups the import detected: the content is installed only when a
/// group is chosen at import, so the mod's roots alone can look incomplete.
fn mod_details_option_groups(ui: &mut egui::Ui, options: &[String])
{
    if options.is_empty()
    {
        return;
    }
    ui.separator();
    ui.strong("Option groups");
    ui.weak("Choose one at import (--include); their content is not installed otherwise.");
    for line in option_tree_lines(options)
    {
        ui.monospace(line);
    }
}

/// Readme load-after constraints the solver consumes, with their evidence.
fn mod_details_readme_order(ui: &mut egui::Ui, order: &[ReadmeOrderEntry])
{
    if order.is_empty()
    {
        return;
    }
    ui.separator();
    ui.strong("Readme load order");
    for entry in order
    {
        ui.monospace(format!("{} `{}`", entry.kind, entry.target))
            .on_hover_text(&entry.evidence);
    }
}

/// Notes recorded at import: risks, context hints and readme insights.
fn mod_details_analysis_notes(ui: &mut egui::Ui, notes: &[String])
{
    if notes.is_empty()
    {
        return;
    }
    ui.separator();
    egui::CollapsingHeader::new(format!("Analysis notes ({})", notes.len()))
        .id_salt("mod_analysis_notes")
        .default_open(false)
        .show(ui, |ui| {
            egui::ScrollArea::vertical()
                .max_height(ANALYSIS_NOTES_MAX_HEIGHT)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    for note in notes
                    {
                        ui.monospace(note);
                    }
                });
        });
}

struct StepChoice
{
    provider: Option<String>,
    cleared: bool,
}
include!("part_08_impl_01.rs");
include!("part_08_impl_02.rs");
include!("part_08_impl_03.rs");
include!("part_08_impl_04.rs");
include!("part_08_impl_05.rs");
include!("part_08_impl_06.rs");
include!("part_08_impl_07.rs");
include!("part_08_impl_08.rs");
include!("part_08_impl_09.rs");
include!("part_08_impl_10.rs");
include!("part_08_impl_11.rs");
include!("part_08_impl_12.rs");
include!("part_08_impl_13.rs");
include!("part_08_impl_14.rs");

impl SanAndreasModUi
{
    fn readme_proposals_panel(&mut self, ui: &mut egui::Ui)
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

// folder-organization: coherent: these ordinal files are include! fragments of one module; the flat level is the include order itself, and subfolders would hide that order
