//! What a dialog shows and what a click on one of its buttons does, for tests.

use eframe::egui::{Context, Event, Modifiers, PointerButton, Pos2, RawInput, Rect, Shape, vec2};

const SCREEN: eframe::egui::Vec2 = vec2(1400.0, 1000.0);

/// Every text of one frame with its place, once everything has its size.
fn texts(context: &Context, draw: &mut dyn FnMut(&Context)) -> Vec<(String, Rect)>
{
    fn collect(shape: &Shape, texts: &mut Vec<(String, Rect)>)
    {
        match shape
        {
            Shape::Text(text) => texts.push((text.galley.text().to_string(), text.visual_bounding_rect())),
            Shape::Vec(shapes) => shapes.iter().for_each(|shape| return collect(shape, texts)),
            _ => {}
        }
    }
    let mut texts = Vec::new();
    // The first frames only measure.
    for _ in 0..3
    {
        let output = context.run(input(Vec::new()), |context| draw(context));
        texts.clear();
        output.shapes.iter().for_each(|shape| return collect(&shape.shape, &mut texts));
    }
    return texts;
}

fn input(events: Vec<Event>) -> RawInput
{
    return RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, SCREEN)), events, ..RawInput::default() };
}

/// Every word that is shown, one text a line.
pub(super) fn shown_words(mut draw: impl FnMut(&Context)) -> String
{
    let texts = texts(&Context::default(), &mut draw);
    return texts.into_iter().map(|(text, _)| return text).collect::<Vec<_>>().join("\n");
}

/// Every word that is shown once the pointer has rested on these words for a while.
pub(super) fn pointed_words(mut draw: impl FnMut(&Context), words: &str) -> String
{
    let context = Context::default();
    let before = texts(&context, &mut draw);
    let found = before.iter().rev().find(|(text, _)| return text == words);
    let (_, area) = found.unwrap_or_else(|| panic!("nothing says {words:?} in {before:?}"));
    let _ = context.run(input(vec![Event::PointerMoved(area.center())]), |context| draw(context));
    context.style_mut(|style| style.interaction.tooltip_delay = 0.0);
    return texts(&context, &mut draw).into_iter().map(|(text, _)| return text).collect::<Vec<_>>().join("\n");
}

/// Click on the last thing that shows exactly these words.
pub(super) fn press(mut draw: impl FnMut(&Context), words: &str)
{
    let context = Context::default();
    let texts = texts(&context, &mut draw);
    let found = texts.iter().rev().find(|(text, _)| return text == words);
    let (_, area) = found.unwrap_or_else(|| panic!("nothing says {words:?} in {texts:?}"));
    let place = area.center();
    let button = |pressed: bool| return Event::PointerButton { pos: place, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
    for events in [vec![Event::PointerMoved(place)], vec![button(true)], vec![button(false)]]
    {
        let _ = context.run(input(events), |context| draw(context));
    }
}
