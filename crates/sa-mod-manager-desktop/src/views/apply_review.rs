//! "Apply to save": the last look at everything that is about to be written, with
//! what stands against it. The button here is the only one that writes.

use eframe::egui::{self, CornerRadius, Margin, Stroke, vec2};
use super::super::window::{ApplyReview, ManagerWindow, ReviewRow};
use super::cards::{fold, overline};
use super::icons::{ICON_SIDE, Icon, Weight, icon_button, labeled_button};
use super::page_parts::{fact_line, notice, told};
use super::save_editor::changes;
use super::save_questions::dialog;
use crate::capabilities::progress::{ChangeFinding, FindingLevel};
use crate::theme::{self, colors};
use std::collections::BTreeSet;

#[cfg(test)]
mod tests;

const REVIEW_WIDTH: f32 = 760.0;

/// The list scrolls beyond this share of the window's height.
const LIST_SHARE: f32 = 0.5;

/// What the user did in the dialog.
enum ReviewAnswer
{
    Apply,
    GoOn,
    LeaveOut(Box<ReviewRow>),
    LeaveOutStopped,
}

impl ManagerWindow
{
    pub(crate) fn apply_review_dialog(&mut self, context: &egui::Context)
    {
        let Some(review) = &mut self.apply_review else
        {
            return;
        };
        review.watch_the_game();
        let title = if review.output.is_some() { "Save a changed copy" } else { "Apply to save" };
        let (answer, is_left) = dialog(context, ("apply_review", REVIEW_WIDTH), (Icon::Saves, title), |ui| return draw_review(ui, review));
        match answer
        {
            Some(ReviewAnswer::Apply) => self.apply_reviewed(),
            Some(ReviewAnswer::LeaveOut(row)) => self.leave_out(&row),
            Some(ReviewAnswer::LeaveOutStopped) => self.leave_out_stopped(),
            Some(ReviewAnswer::GoOn) => self.go_on_changing(),
            None if is_left => self.go_on_changing(),
            None => {}
        }
    }

    /// Leave the review with everything as it was staged.
    fn go_on_changing(&mut self)
    {
        self.apply_review = None;
        self.leaving.stay();
    }
}

fn draw_review(ui: &mut egui::Ui, review: &mut ApplyReview) -> Option<ReviewAnswer>
{
    let mut answer = None;
    fact_line(ui, "Written", &review.target_words());
    fact_line(ui, "Backup", &review.backup_words());
    if review.output.is_none()
    {
        fact_line(ui, "The game", if review.running.is_some() { "It is running, and has to be closed first" } else { "It must be closed, and it is" });
    }
    let [danger, warning] = [colors(ui).danger, colors(ui).warning];
    if let Some(root) = &review.running
    {
        let text = format!("The game in {} is running. It would write its own save over this one, so nothing is written before you close it.", root.display());
        notice(ui, Icon::Warning, danger, &text);
    }
    for reason in [&review.refusal, &review.error].into_iter().flatten()
    {
        notice(ui, Icon::Warning, danger, reason);
    }
    if review.stopped() > 0
    {
        notice(ui, Icon::Warning, danger, "Something here would break the save or the game, so it cannot be written. Leave it out to write the rest.");
        if review.can_leave_out_stopped() && labeled_button(ui, Icon::Close, "Leave out what cannot be written", Weight::Plain).clicked()
        {
            answer = Some(ReviewAnswer::LeaveOutStopped);
        }
    }
    let height = ui.ctx().screen_rect().height() * LIST_SHARE;
    egui::ScrollArea::vertical().max_height(height).auto_shrink([false, true]).show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 6.0;
        answer = draw_changes(ui, review).or(answer.take());
        draw_consequences(ui, review);
    });
    let risks = review.risky().count();
    if risks > 1
    {
        let mut agrees = review.open_risks() == 0;
        let text = format!("I know that all {risks} risky changes above can break something, and want them written");
        if ui.checkbox(&mut agrees, text).changed()
        {
            review.agreed = if agrees { review.risky().map(|finding| return finding.id.clone()).collect() } else { BTreeSet::new() };
        }
    }
    let why_not = review.why_not();
    ui.horizontal(|ui| {
        let words = if review.output.is_some() { "Save the copy" } else { "Apply to save" };
        let button = ui.add_enabled_ui(why_not.is_none(), |ui| return labeled_button(ui, Icon::Saves, words, Weight::Main)).inner;
        if button.on_disabled_hover_text(why_not.as_deref().unwrap_or_default()).clicked()
        {
            answer = Some(ReviewAnswer::Apply);
        }
        if labeled_button(ui, Icon::Edit, "Go on changing", Weight::Plain).on_hover_text("Nothing is written, and the changes stay staged").clicked()
        {
            answer = Some(ReviewAnswer::GoOn);
        }
        if let Some(why_not) = &why_not
        {
            ui.label(egui::RichText::new(format!("{why_not}.")).size(theme::SMALL_SIZE).color(warning));
        }
        else
        {
            ui.label(theme::muted(ui, format!("Writes {}.", changes(review.rows.len()))));
        }
    });
    return answer;
}

/// Every change under the heading it belongs to.
fn draw_changes(ui: &mut egui::Ui, review: &mut ApplyReview) -> Option<ReviewAnswer>
{
    let mut answer = None;
    let mut agreed = std::mem::take(&mut review.agreed);
    let mut group = None;
    // Those of one group stand together, in the order in which it was met.
    let mut rows: Vec<&ReviewRow> = Vec::with_capacity(review.rows.len());
    for row in &review.rows
    {
        let place = rows.iter().rposition(|known| return known.group == row.group).map_or(rows.len(), |place| return place.saturating_add(1));
        rows.insert(place, row);
    }
    for row in rows
    {
        if group != Some(&row.group)
        {
            ui.add_space(4.0);
            overline(ui, &row.group);
            group = Some(&row.group);
            if let Some(note) = review.note_of_all(&row.group)
            {
                draw_finding(ui, note, &mut agreed);
            }
        }
        let findings: Vec<&ChangeFinding> = review.own_findings_of(row).collect();
        let worst = findings.iter().map(|finding| return finding.level).max();
        let is_left_out = change_frame(ui, worst).show(ui, |ui| {
            let is_left_out = change_line(ui, row);
            for finding in findings
            {
                draw_finding(ui, finding, &mut agreed);
            }
            return is_left_out;
        });
        if is_left_out.inner
        {
            answer = Some(ReviewAnswer::LeaveOut(Box::new(row.clone())));
        }
    }
    let beside: Vec<&ChangeFinding> = review.findings_beside().collect();
    if !beside.is_empty()
    {
        ui.add_space(4.0);
        overline(ui, "What follows from it");
        for finding in beside
        {
            change_frame(ui, Some(finding.level)).show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.label(theme::strong(ui, &finding.what, theme::BODY_SIZE));
                draw_finding(ui, finding, &mut agreed);
            });
        }
    }
    review.agreed = agreed;
    return answer;
}

/// The change itself: its name, what the save has and what it is to have, and the
/// cross that leaves it out.
fn change_line(ui: &mut egui::Ui, row: &ReviewRow) -> bool
{
    let is_left_out = ui.horizontal(|ui| {
        ui.set_min_width(ui.available_width());
        return ui
            .with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let is_left_out = icon_button(ui, Icon::Close, &format!("Leave {} out", row.name)).clicked();
                ui.label(theme::strong(ui, &row.new, theme::BODY_SIZE));
                ui.label(theme::muted(ui, "\u{2192}"));
                ui.label(theme::muted(ui, row.old.as_str()));
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    ui.add(egui::Label::new(&row.name).truncate()).on_hover_text(&row.name);
                });
                return is_left_out;
            })
            .inner;
    });
    return is_left_out.inner;
}

/// Why a change matters. A risky one is ticked here.
fn draw_finding(ui: &mut egui::Ui, finding: &ChangeFinding, agreed: &mut BTreeSet<String>)
{
    let (icon, color, word) = look(ui, finding.level);
    ui.horizontal_top(|ui| {
        icon.show(ui, ICON_SIDE, color);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 3.0);
            ui.add(egui::Label::new(egui::RichText::new(format!("{word}: {}", finding.why.join(" "))).size(theme::SMALL_SIZE)).wrap());
            if finding.level == FindingLevel::Risky
            {
                let mut agrees = agreed.contains(&finding.id);
                // On the tinted ground the box of the theme can hardly be seen.
                ui.visuals_mut().widgets.inactive.bg_stroke = Stroke::new(1.0_f32, color);
                if ui.checkbox(&mut agrees, "I know, and want it written").changed()
                {
                    if agrees
                    {
                        agreed.insert(finding.id.clone());
                    }
                    else
                    {
                        agreed.remove(&finding.id);
                    }
                }
            }
        });
    });
}

fn look(ui: &egui::Ui, level: FindingLevel) -> (Icon, egui::Color32, &'static str)
{
    let colors = colors(ui);
    return match level
    {
        FindingLevel::Stops => (Icon::Warning, colors.danger, "Cannot be written"),
        FindingLevel::Risky => (Icon::Warning, colors.warning, "Risky"),
        FindingLevel::Note => (Icon::Text, colors.muted, "Good to know"),
    };
}

fn change_frame(ui: &egui::Ui, worst: Option<FindingLevel>) -> egui::Frame
{
    let ground = colors(ui);
    let frame = egui::Frame::new().corner_radius(CornerRadius::same(theme::CONTROL_CORNER)).inner_margin(Margin::symmetric(10, 5));
    return match worst.filter(|level| return *level > FindingLevel::Note)
    {
        Some(level) =>
        {
            let (_, color, _) = look(ui, level);
            frame.fill(theme::mixed(ground.raised, color, 0.10)).stroke(Stroke::new(1.0_f32, theme::mixed(ground.line, color, 0.45)))
        }
        None => frame.fill(ground.raised).stroke(Stroke::new(1.0_f32, ground.line)),
    };
}

/// What changes without being asked for.
fn draw_consequences(ui: &mut egui::Ui, review: &ApplyReview)
{
    let items: Vec<String> = review
        .items_that_follow()
        .map(|item| return format!("{}: {} becomes {}", item.category, item.name, if item.is_done { "done" } else { "not done" }))
        .collect();
    if !items.is_empty()
    {
        ui.add_space(4.0);
        overline(ui, "The checklist follows");
        for item in items
        {
            told(ui, &item);
        }
    }
    let fields = review.fields_that_follow();
    if !fields.is_empty()
    {
        ui.add_space(4.0);
        let title = if fields.len() == 1 { "1 value of the save is written for it".to_string() } else { format!("{} values of the save are written for it", fields.len()) };
        fold(title).id_salt("review-fields").show(ui, |ui| {
            for field in fields
            {
                told(ui, &field);
            }
        });
    }
    for note in review.notes()
    {
        told(ui, note);
    }
}
