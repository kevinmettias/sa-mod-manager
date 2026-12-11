/// The run progress bar reserves 140 px.
const PROGRESS_BAR_WIDE: f32 = 140.0;

/// Returns `true` when the user clicked "Add to config" for this proposal.
enum ReadmeImportState
{
    Imported,
    NotImported,
}

impl ReadmeImportState
{
    fn is_imported(self) -> bool
    {
        return matches!(self, Self::Imported);
    }
}

fn should_show_readme_proposal_panel(ui: &mut egui::Ui, proposal: &ReadmeProposal, import_state: ReadmeImportState) -> bool
{
    let mut accepted = false;
    let evidence = format!(
        "{} line {}: {}",
        proposal.source_readme, proposal.line_number, proposal.evidence
    );
    ui.group(|ui| {
        // Header: title, confidence, state â€” and the action button, so a proposal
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
        ui.label(format!("â†’ {}", proposal.proposed_install));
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

fn readme_proposal_title(proposal: &ReadmeProposal) -> String
{
    return match proposal.review_state
    {
        ReadmeProposalState::AutoSelected => format!("Ready {}", proposal.action),
        ReadmeProposalState::NeedsReview => format!("Review {}", proposal.action),
        ReadmeProposalState::WarningOnly => format!("Warning {}", proposal.action),
    };
}

/// Only a `copy` proposal with a concrete source and target maps to an install
/// root; relationship hints (requires/conflict/â€¦) are informational only.
fn is_readme_proposal_actionable(proposal: &ReadmeProposal) -> bool
{
    return proposal.action == "copy" && proposal.source.is_some() && proposal.target.is_some();
}

/// One preset difference as a single line: identity plus both values with
/// their source line numbers, `(absent)` where only one side has the setting.
fn preset_difference_label(setting: &PresetDifference) -> String
{
    let value_label = |value: Option<&PresetValueAt>| match value
    {
        Some(value) => format!("{} (L{})", value.value, value.line),
        None => "(absent)".to_string(),
    };
    return format!(
        "{}: base {} / overlay {}",
        setting.identity,
        value_label(setting.base.as_ref()),
        value_label(setting.overlay.as_ref())
    );
}
include!("part_09_impl01_01.rs");
include!("part_09_impl01_02.rs");
include!("part_09_impl01_03.rs");
include!("part_09_impl01_04.rs");
include!("part_09_impl01_05.rs");
include!("part_09_impl01_06.rs");
include!("part_09_impl01_07.rs");
