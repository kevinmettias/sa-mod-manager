//! Which things of a page explain themselves under the pointer, and which do not. It
//! is kept only while a developer asks for it, with a picture of a page or in a test.

use eframe::egui::{self, Id, Rect, Shape};
use std::collections::BTreeSet;

const LOG: &str = "hint_log";
const IS_KEPT: &str = "hint_log_is_kept";

/// A bar to scroll with, or an edge to pull, is no wider than this. Everybody knows them.
const THIN: f32 = 13.0;

#[derive(Clone, Copy, Debug)]
struct Noted
{
    id: Id,
    area: Rect,
    /// It says what it is good for, and not just what it is called.
    is_whole: bool,
}

#[derive(Clone, Debug, Default)]
struct Log
{
    pass: u64,
    noted: Vec<Noted>,
}

/// From now on every thing with a hint is noted.
pub(crate) fn keep(context: &egui::Context)
{
    context.data_mut(|data| data.insert_temp(Id::new(IS_KEPT), true));
}

/// This thing says something about itself.
pub(super) fn note(thing: &egui::Response, is_whole: bool)
{
    let context = &thing.ctx;
    if !context.data(|data| return data.get_temp(Id::new(IS_KEPT))).unwrap_or(false)
    {
        return;
    }
    let pass = context.cumulative_pass_nr();
    let noted = Noted { id: thing.id, area: thing.interact_rect, is_whole };
    context.data_mut(|data| {
        let log: &mut Log = data.get_temp_mut_or_default(Id::new(LOG));
        if log.pass != pass
        {
            *log = Log { pass, noted: Vec::new() };
        }
        log.noted.push(noted);
    });
}

/// What the frame that was just drawn shows without an explanation, a line each:
/// first what can be clicked, then what only has a name, then the words and figures
/// that stand on the page.
pub(crate) fn unexplained(context: &egui::Context, shapes: &[egui::epaint::ClippedShape]) -> String
{
    let log: Log = context.data(|data| return data.get_temp(Id::new(LOG))).unwrap_or_default();
    let texts = texts_of(shapes);
    let mut told = BTreeSet::new();
    let mut controls = Vec::new();
    context.viewport(|viewport| {
        let widgets = &viewport.prev_pass.widgets;
        for widget in widgets.layers().flat_map(|(_, widgets)| return widgets)
        {
            let area = widget.interact_rect;
            // Words that can be marked with the pointer are clicked too, but no key reaches them.
            let is_control = widget.sense.senses_click() && widget.sense.is_focusable();
            if !is_control || !area.is_positive() || area.width().min(area.height()) < THIN
            {
                continue;
            }
            controls.push(area);
            let noted: Vec<&Noted> = log.noted.iter().filter(|noted| return noted.id == widget.id).collect();
            let kind = match (noted.is_empty(), noted.iter().any(|noted| return noted.is_whole))
            {
                (_, true) => continue,
                (true, _) => "1 silent control",
                (false, _) => "2 only a name  ",
            };
            let named = widgets.info(widget.id).and_then(|info| return info.label.clone()).filter(|name| return !name.is_empty());
            let name = named.unwrap_or_else(|| {
                let inside = texts.iter().filter(|(_, at)| return area.contains(at.center()));
                return inside.map(|(text, _)| return text.as_str()).collect::<Vec<_>>().join(" | ");
            });
            told.insert(line(kind, &name, area));
        }
    });
    let is_told = |at: &Rect| return log.noted.iter().any(|noted| return noted.area.contains(at.center()));
    let words = texts.iter().filter(|(_, at)| return !is_told(at) && !controls.iter().any(|area| return area.contains(at.center())));
    told.extend(words.map(|(text, at)| return line("3 words         ", text, *at)));
    return told.into_iter().collect::<Vec<_>>().join("\n");
}

fn line(kind: &str, name: &str, area: Rect) -> String
{
    let name = name.replace(['\n', '\r'], " ");
    return format!("{kind}  {name:?}  at {:.0},{:.0}  {:.0}x{:.0}", area.left(), area.top(), area.width(), area.height());
}

/// Every text that can be seen, with its place.
fn texts_of(shapes: &[egui::epaint::ClippedShape]) -> Vec<(String, Rect)>
{
    fn collect(shape: &Shape, seen: Rect, texts: &mut Vec<(String, Rect)>)
    {
        match shape
        {
            Shape::Text(text) =>
            {
                let area = text.visual_bounding_rect();
                if seen.contains(area.center()) && !text.galley.text().trim().is_empty()
                {
                    texts.push((text.galley.text().to_string(), area));
                }
            }
            Shape::Vec(shapes) => shapes.iter().for_each(|shape| return collect(shape, seen, texts)),
            _ => {}
        }
    }
    let mut texts = Vec::new();
    for shape in shapes
    {
        collect(&shape.shape, shape.clip_rect, &mut texts);
    }
    return texts;
}

#[cfg(test)]
mod tests
{
    use super::*;
    use super::super::{Explained, Hint};

    const FIT: Hint = Hint { name: "Fit", what: "Shows all.", why: "To see all.", when: "When lost.", keys: "" };

    #[test]
    fn what_says_nothing_about_itself_is_listed()
    {
        let context = egui::Context::default();
        keep(&context);
        let mut told = String::new();
        for _ in 0..3
        {
            let output = context.run(egui::RawInput::default(), |context| {
                egui::CentralPanel::default().show(context, |ui| {
                    let _ = ui.button("Whole").explained(&FIT);
                    let _ = ui.button("Named").explained("Only its name");
                    let _ = ui.button("Silent");
                    ui.label("12 left").explained(&FIT);
                    ui.label("19.25%");
                });
            });
            told = unexplained(&context, &output.shapes);
        }
        let kinds: Vec<&str> = told.lines().filter_map(|line| return line.split("  at ").next()).collect();
        assert_eq!(kinds, ["1 silent control  \"Silent\"", "2 only a name    \"Named\"", "3 words           \"19.25%\""], "{told}");
    }

    #[test]
    fn nothing_is_kept_unasked()
    {
        let context = egui::Context::default();
        let _ = context.run(egui::RawInput::default(), |context| {
            egui::CentralPanel::default().show(context, |ui| ui.label("12 left").explained(&FIT));
        });
        assert!(context.data(|data| return data.get_temp::<Log>(Id::new(LOG))).is_none());
    }
}
