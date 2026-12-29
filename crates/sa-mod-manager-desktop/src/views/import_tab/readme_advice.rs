//! What the texts of a package say about where its files go.

use eframe::egui::{self, Align, Layout};
use super::super::chips::badge;
use super::super::clip_text;
use super::super::hint::Explained;
use super::super::hints;
use super::super::icons::{Icon, Weight, labeled_button};
use super::super::compact_text::as_sentence;
use super::super::page_parts::{LongList, counted, fold_card, told};
use super::PERCENT_SCALE;
use crate::prelude::ReadmeAction;
use crate::theme::{self, colors};
use crate::window::{ReadmeProposal, ReadmeProposalState};

const README_EVIDENCE_CLIP: usize = 160;

/// How many proposals are shown before somebody asks for all of them.
const FIRST_PROPOSALS: usize = 12;

/// Each proposal with the line it is from, and under them what was made of them.
/// Gives the one that was accepted, which needs the mod to be in the library.
pub(super) fn readme_advice<'a>(ui: &mut egui::Ui, proposals: &'a [ReadmeProposal], notes: &[String], is_imported: bool) -> Option<&'a ReadmeProposal>
{
    let mut accepted = None;
    told(ui, "The author's words on where the files go, and how the manager reads them.");
    let list = LongList::new(ui, "readme_proposals", [proposals.len(), FIRST_PROPOSALS]);
    for proposal in proposals.iter().take(list.shown(ui))
    {
        if is_readme_proposal_accepted(ui, proposal, is_imported)
        {
            accepted = Some(proposal);
        }
    }
    list.more_button(ui);
    if !notes.is_empty()
    {
        fold_card(Icon::Eye, &hints::import::HOW_FOLLOWED, &counted(notes.len(), "note", "notes")).show(ui, |ui| {
            for note in notes
            {
                told(ui, &as_sentence(note));
            }
        });
    }
    return accepted;
}

fn is_readme_proposal_accepted(ui: &mut egui::Ui, proposal: &ReadmeProposal, is_imported: bool) -> bool
{
    let mut is_accepted = false;
    let colors = colors(ui);
    let color = match (&proposal.action, proposal.review_state)
    {
        (ReadmeAction::Conflict | ReadmeAction::DoNotInstall, _) | (_, ReadmeProposalState::WarningOnly) => colors.warning,
        (_, ReadmeProposalState::AutoSelected) => colors.done,
        (_, ReadmeProposalState::NeedsReview) => colors.accent,
    };
    let ground = egui::Frame::new().fill(colors.sunken).corner_radius(egui::CornerRadius::same(theme::CONTROL_CORNER)).inner_margin(egui::Margin::symmetric(12, 9));
    ground.show(ui, |ui| {
        ui.set_min_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 5.0;
        ui.horizontal(|ui| {
            let mut now = format!("Read with {:.0}% certainty", proposal.confidence * PERCENT_SCALE);
            for reason in &proposal.reasons
            {
                now.push('\n');
                now.push_str(&as_sentence(reason));
            }
            let action = action_in_words(&proposal.action);
            badge(ui, action, color).explained(hints::import::ADVICE_KIND.named(action).now(now));
            if let (Some(source), Some(target)) = (&proposal.source, &proposal.target)
            {
                ui.label(theme::strong(ui, format!("{source}  \u{2192}  {target}"), theme::BODY_SIZE)).explained(&hints::import::ADVICE_MOVE);
            }
            // It is written into the settings of the mod, which there are after the import.
            if is_imported && is_readme_proposal_actionable(proposal)
            {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    is_accepted = labeled_button(ui, Icon::Plus, "Follow this", Weight::Plain).explained(&hints::import::FOLLOW).clicked();
                });
            }
        });
        let quote = format!("\u{201c}{}\u{201d}", clip_text(proposal.evidence.trim(), README_EVIDENCE_CLIP));
        ui.add(egui::Label::new(quote).wrap()).explained(hints::import::ADVICE_QUOTE.now(proposal.evidence.trim()));
        let place = theme::muted(ui, format!("{}, line {}", proposal.source_readme, proposal.line_number));
        ui.add(egui::Label::new(place).wrap()).explained(&hints::import::ADVICE_PLACE);
    });
    return is_accepted;
}

fn action_in_words(action: &ReadmeAction) -> &'static str
{
    return match action
    {
        ReadmeAction::Copy => "Copy",
        ReadmeAction::ConditionalCopy => "Copy, where it applies",
        ReadmeAction::Requires => "Needs",
        ReadmeAction::Optional => "If you like",
        ReadmeAction::Conflict => "Does not go with",
        ReadmeAction::LoadAfter => "Load after",
        ReadmeAction::LoadBefore => "Load before",
        ReadmeAction::DoNotInstall => "Leave out",
    };
}

/// Only a copy with a known place to copy from and to can be written into the
/// settings of the mod; the others are to be read.
fn is_readme_proposal_actionable(proposal: &ReadmeProposal) -> bool
{
    return matches!(proposal.action, ReadmeAction::Copy) && proposal.source.is_some() && proposal.target.is_some();
}
