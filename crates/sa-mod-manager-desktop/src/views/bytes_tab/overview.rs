//! Beside the bytes: how full each stretch of the file is, and which bytes it has most of. Packed and
//! encrypted parts are full, texts and tables are not, and what is empty is seen at once.

use eframe::egui::{self, Align2, CornerRadius, FontId, Rect, Sense, Shape, Stroke, pos2, vec2};
use super::super::super::window::{BytesPanelState, SurveyedFile};
use super::super::hint::Explained;
use super::super::hints::bytes as hints;
use super::super::icons::{Icon, Weight, labeled_button};
use super::super::page_parts::{notice, thousands, told};
use super::beside::mono;
use crate::byte_editing::survey::EntropyBlock;
use crate::byte_editing::values::hex;
use crate::prelude::AppError;
use crate::theme::{self, colors};

const CHART_HEIGHT: f32 = 130.0;
/// No byte can hold more than its eight bits.
const FULLEST: f64 = 8.0;
/// From here on a stretch is most likely packed or encrypted.
const PACKED: f64 = 7.5;
const NAMED_BYTES: usize = 8;
const BAR_HEIGHT: f32 = 12.0;

pub(super) fn show(ui: &mut egui::Ui, panel: &mut BytesPanelState) -> Result<(), AppError>
{
    panel.follow_survey(ui.ctx())?;
    let Some(survey) = &panel.survey.found else
    {
        ui.horizontal(|ui| {
            ui.spinner();
            told(ui, "The file is read");
        });
        return Ok(());
    };
    let mut goes_to = None;
    let mut is_read_again = false;
    let mut opens = false;
    egui::ScrollArea::vertical().id_salt("bytes_overview").auto_shrink([false, false]).show(ui, |ui| {
        ui.label(theme::strong(ui, hints::HOW_FULL.name, theme::BODY_SIZE)).explained(&hints::HOW_FULL);
        told(ui, &format!("{:.1} of 8 bits in each byte. {}", survey.counts.entropy(), in_words(survey)));
        if let Some(key) = &survey.key
        {
            ui.add_space(6.0);
            let words = format!("A key of {} bytes lies over it: {}", key.key.len(), shown_key(&key.key));
            notice(ui, Icon::Lock, colors(ui).accent, &words);
            opens = labeled_button(ui, Icon::LockOpen, "Open without the key", Weight::Main).explained(&hints::WITHOUT_KEY).clicked();
            ui.add_space(6.0);
        }
        goes_to = fullness(ui, survey);
        ui.add_space(12.0);
        ui.label(theme::strong(ui, hints::MOST_BYTES.name, theme::BODY_SIZE)).explained(&hints::MOST_BYTES);
        most_common(ui, survey);
        ui.add_space(12.0);
        is_read_again = labeled_button(ui, Icon::Reload, "Read again", Weight::Plain).explained(&hints::READ_AGAIN).clicked();
    });
    if is_read_again
    {
        panel.survey.found = None;
    }
    if let Some(at) = goes_to
    {
        panel.go_to(at, 1);
    }
    return if opens { panel.open_without_key() } else { Ok(()) };
}

/// The key, or its beginning when it is long.
fn shown_key(key: &[u8]) -> String
{
    const SHOWN: usize = 16;
    let shown = hex(key.get(..SHOWN).unwrap_or(key));
    return if key.len() > SHOWN { format!("{shown} \u{2026}") } else { shown };
}

/// What the graph shows, for those who do not see it or have not seen one before.
fn in_words(survey: &SurveyedFile) -> String
{
    if survey.key.is_some()
    {
        return "It is hidden below a key that repeats".to_string();
    }
    let packed = survey.blocks.iter().filter(|block| return block.entropy >= PACKED).count();
    return match packed
    {
        0 => "No part of it looks packed or encrypted".to_string(),
        all if all == survey.blocks.len() => "All of it looks packed or encrypted".to_string(),
        some => format!("{} of {} parts look packed or encrypted", thousands(some), thousands(survey.blocks.len())),
    };
}

/// The graph over the length of the file. Returns the place that was clicked.
fn fullness(ui: &mut egui::Ui, survey: &SurveyedFile) -> Option<u64>
{
    let (whole, response) = ui.allocate_exact_size(vec2(ui.available_width(), CHART_HEIGHT), Sense::click());
    response.widget_info(|| return egui::WidgetInfo::labeled(egui::WidgetType::Other, true, in_words(survey)));
    let colors = colors(ui);
    let font = FontId::proportional(theme::SMALL_SIZE);
    let painter = ui.painter_at(whole);
    let area = Rect::from_min_max(pos2(whole.left() + 18.0, whole.top() + 6.0), pos2(whole.right() - 2.0, whole.bottom() - 18.0));
    // cast: allow a graph is some hundred points wide
    let height = |entropy: f64| return area.bottom() - area.height() * (entropy / FULLEST) as f32;
    for bits in [0.0, 4.0, 8.0]
    {
        painter.hline(area.x_range(), height(bits), Stroke::new(1.0_f32, colors.line));
        painter.text(pos2(area.left() - 6.0, height(bits)), Align2::RIGHT_CENTER, format!("{bits}"), font.clone(), colors.muted);
    }
    painter.text(pos2(area.left(), whole.bottom()), Align2::LEFT_BOTTOM, "0", font.clone(), colors.muted);
    painter.text(pos2(area.right(), whole.bottom()), Align2::RIGHT_BOTTOM, format!("{:X}", survey.end), font, colors.muted);
    // cast: allow the survey has a few hundred blocks
    let step = area.width() / survey.blocks.len().max(1) as f32;
    // cast: allow the survey has a few hundred blocks
    let left = |index: usize| return area.left() + step * index as f32;
    let points: Vec<_> = survey.blocks.iter().enumerate().map(|(index, block)| return pos2(left(index) + step / 2.0, height(block.entropy))).collect();
    for (index, block) in survey.blocks.iter().enumerate()
    {
        let column = Rect::from_min_max(pos2(left(index), height(block.entropy)), pos2(left(index) + step, area.bottom()));
        painter.rect_filled(column, CornerRadius::ZERO, colors.accent.gamma_multiply(0.18));
    }
    painter.add(Shape::line(points.clone(), Stroke::new(2.0_f32, colors.accent)));
    let at = response.hover_pos()?;
    // cast: allow the pointer is within the graph
    let index = (((at.x - area.left()) / step).max(0.0) as usize).min(survey.blocks.len().saturating_sub(1));
    let block = survey.blocks.get(index)?;
    painter.vline(left(index) + step / 2.0, area.y_range(), Stroke::new(1.0_f32, colors.muted));
    if let Some(point) = points.get(index)
    {
        painter.circle(*point, 4.0, colors.accent, Stroke::new(2.0_f32, colors.surface));
    }
    let place = block.at;
    let is_clicked = response.clicked();
    let told = told_of(block, end_of(survey, index));
    response.on_hover_cursor(egui::CursorIcon::PointingHand).explained_by(|ui| drop(ui.label(&told)));
    return is_clicked.then_some(place);
}

fn end_of(survey: &SurveyedFile, index: usize) -> u64
{
    return survey.blocks.get(index.saturating_add(1)).map_or(survey.end, |next| return next.at);
}

fn told_of(block: &EntropyBlock, end: u64) -> String
{
    let what = match block.entropy
    {
        bits if bits >= PACKED => "packed or encrypted, most likely",
        bits if bits < 0.5 => "nearly empty",
        _ => "values, texts or code",
    };
    return format!("{:X} to {:X}\n{:.1} bits: {what}", block.at, end.saturating_sub(1), block.entropy);
}

/// A bar for each of the most common bytes, with its share in words.
fn most_common(ui: &mut egui::Ui, survey: &SurveyedFile)
{
    let mut counts: Vec<(usize, u64)> = survey.counts.counts.iter().copied().enumerate().filter(|(_, count)| return *count > 0).collect();
    counts.sort_by_key(|(byte, count)| return (std::cmp::Reverse(*count), *byte));
    let most = counts.first().map_or(1, |(_, count)| return *count);
    // cast: allow a share is shown with one digit behind the point
    let share_of = |count: u64, whole: u64| return count as f64 / whole.max(1) as f64;
    let colors = colors(ui);
    for (byte, count) in counts.into_iter().take(NAMED_BYTES)
    {
        let row = ui.horizontal(|ui| {
            let letter = u8::try_from(byte).ok().filter(u8::is_ascii_graphic).map(char::from);
            ui.add_sized([46.0, 20.0], egui::Label::new(mono(format!("{byte:02X} {}", letter.unwrap_or(' ')))));
            let (area, _) = ui.allocate_exact_size(vec2((ui.available_width() - 70.0).max(40.0), 20.0), Sense::hover());
            // cast: allow a bar is some hundred points wide
            let width = (area.width() * share_of(count, most) as f32).max(2.0);
            let bar = Rect::from_min_size(pos2(area.left(), area.center().y - BAR_HEIGHT / 2.0), vec2(width, BAR_HEIGHT));
            ui.painter().rect_filled(bar, CornerRadius { nw: 0, sw: 0, ne: 4, se: 4 }, colors.accent);
            ui.label(theme::muted(ui, format!("{:.1} %", 100.0 * share_of(count, survey.counts.total))));
        });
        row.response.explained(hints::A_COMMON_BYTE.now(format!("It is there {} times.", thousands(usize::try_from(count).unwrap_or(usize::MAX)))));
    }
}
