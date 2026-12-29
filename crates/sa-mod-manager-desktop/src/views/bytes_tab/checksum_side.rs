//! Beside the bytes: the checksum that the file itself carries, and those of the marked part.

use eframe::egui;
use super::super::super::window::BytesPanelState;
use super::super::hint::Explained;
use super::super::hints::bytes as hints;
use super::super::icons::{Icon, Weight, labeled_button};
use super::super::page_parts::told;
use super::super::page_parts::fact_line;
use crate::byte_editing::checksum_rule::{Anchor, ChecksumRule, OwnBytes};
use crate::prelude::AppError;
use crate::theme;

/// A rule in words: `crc32, kept at 4, of 8 to the end`.
fn words_of(rule: &ChecksumRule) -> String
{
    let place = |anchor: Anchor| return match anchor
    {
        Anchor::FromStart(at) => format!("{at:X}"),
        Anchor::FromEnd(0) => "the end".to_string(),
        Anchor::FromEnd(before) => format!("{before:X} before the end"),
    };
    let own = match rule.own_bytes
    {
        OwnBytes::Outside => "",
        OwnBytes::AsZero => ", itself taken as zeros",
        OwnBytes::LeftOut => ", itself left out",
    };
    return format!("{}, kept at {}, of {:X} to {}{own}", rule.way.id(), place(rule.stored), rule.from, place(rule.to));
}

pub(super) fn show(ui: &mut egui::Ui, panel: &mut BytesPanelState) -> Result<(), AppError>
{
    let mut done = panel.follow_checksum();
    ui.label(theme::strong(ui, "The one that the file carries", theme::SMALL_SIZE));
    if let Some(job) = &panel.checksum.looking
    {
        ui.add(egui::ProgressBar::new(job.part_done()).desired_height(6.0));
        told(ui, "Every usual checksum is tried at every usual place");
    }
    else if labeled_button(ui, Icon::Search, "Find it", Weight::Plain).explained(&hints::FIND_CHECKSUM).clicked()
    {
        done = panel.look_for_checksum(ui.ctx());
    }
    let kept = panel.open.as_ref().and_then(|open| return open.file.checksum_rule().copied());
    let mut wish = None;
    match &panel.checksum.found
    {
        Some(found) if found.is_empty() => told(ui, "None of the usual ones fits. Compare the file with another of its kind and look again: then short checksums are tried too"),
        Some(found) =>
        {
            for rule in found
            {
                let mut is_kept = kept == Some(*rule);
                if ui.checkbox(&mut is_kept, words_of(rule)).explained(hints::KEEP_CHECKSUM.now(rule.to_string())).changed()
                {
                    wish = Some(is_kept.then_some(*rule));
                }
            }
            told(ui, if kept.is_some() { "It is set anew each time the file is written" } else { "Tick it to have it set anew each time the file is written" });
        }
        None => {}
    }
    if let Some(rule) = wish
    {
        done = panel.keep_checksum(rule);
    }
    ui.separator();
    ui.label(theme::strong(ui, "Of what is marked, or of the whole file", theme::SMALL_SIZE));
    if labeled_button(ui, Icon::Reload, "Compute", Weight::Plain).explained(&hints::COMPUTE).clicked()
    {
        done = panel.sum_up();
    }
    if let Some(open) = &panel.open
    {
        egui::ScrollArea::vertical().id_salt("bytes_checksums").auto_shrink([false, false]).show(ui, |ui| {
            for (kind, text) in &open.checksums
            {
                fact_line(ui, hints::A_CHECKSUM.named(kind.id()), text);
            }
        });
    }
    return done;
}
