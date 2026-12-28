//! How much graphics memory the window takes. A game runs beside it, so it asks for
//! memory in small blocks, and is not drawn while nobody can see it.

use std::sync::Arc;

use eframe::egui;
use eframe::egui_wgpu::{WgpuConfiguration, WgpuSetup, WgpuSetupCreateNew};
use eframe::wgpu::{DeviceDescriptor, MemoryHints};
use crate::game_launch::is_behind_front_window;

/// A window side shorter than this shows nothing.
const LEAST_SIDE: f32 = 1.0;

/// The usual setup, but with memory in small blocks: the usual ones hold up to
/// 508 MB, and are kept once they were needed.
pub(super) fn sparing_graphics() -> WgpuConfiguration
{
    let mut setup = WgpuSetupCreateNew::default();
    let usual = Arc::clone(&setup.device_descriptor);
    setup.device_descriptor = Arc::new(move |adapter| {
        return DeviceDescriptor { memory_hints: MemoryHints::MemoryUsage, ..usual(adapter) };
    });
    return WgpuConfiguration { wgpu_setup: WgpuSetup::CreateNew(setup), ..WgpuConfiguration::default() };
}

/// Give back the memory of what was drawn and never shown. The drawing library loads
/// every picture onto the graphics card before it knows whether the window can show
/// it, and frees that memory only with the next one that was shown.
pub(super) fn give_back_unshown(frame: &eframe::Frame)
{
    if let Some(graphics) = frame.wgpu_render_state()
    {
        graphics.queue.submit(std::iter::empty());
    }
}

/// Whether nothing of the window can be seen, as when it is minimised. Then there is
/// nothing to draw either.
pub(super) fn is_out_of_sight(context: &egui::Context) -> bool
{
    return context.input(|input| {
        let window = input.viewport();
        let has_no_area = |area: egui::Rect| return area.width() < LEAST_SIDE || area.height() < LEAST_SIDE;
        return window.minimized == Some(true) || window.inner_rect.is_some_and(has_no_area);
    });
}

/// Whether another window lies over all of this one, as a game that fills the screen does.
pub(super) fn is_covered(context: &egui::Context) -> bool
{
    let (is_focused, area) = context.input(|input| return (input.viewport().focused, input.viewport().inner_rect));
    let Some(area) = area.filter(|_| return is_focused != Some(true)) else
    {
        return false;
    };
    let scale = context.pixels_per_point();
    return is_behind_front_window([area.min.x, area.min.y, area.max.x, area.max.y].map(|side| return f64::from(side * scale)));
}

/// Where the focus is kept while the window is out of sight.
fn focus_place() -> egui::Id
{
    return egui::Id::new("focus_out_of_sight");
}

/// Remember which field has the focus: one that is not drawn loses it.
pub(super) fn keep_focus(context: &egui::Context)
{
    if let Some(focused) = context.memory(|memory| return memory.focused())
    {
        context.data_mut(|data| data.insert_temp(focus_place(), Some(focused)));
    }
}

/// Give that field the focus again once the window is drawn.
pub(super) fn give_focus_back(context: &egui::Context)
{
    if let Some(focused) = context.data_mut(|data| return data.remove_temp::<Option<egui::Id>>(focus_place())).flatten()
    {
        context.memory_mut(|memory| memory.request_focus(focused));
    }
}

#[cfg(test)]
mod tests
{
    use super::*;
    use eframe::egui::{Rect, ViewportInfo, pos2};

    fn is_hidden(window: ViewportInfo) -> bool
    {
        let context = egui::Context::default();
        let mut input = egui::RawInput::default();
        input.viewports.insert(egui::ViewportId::ROOT, window);
        let mut found = false;
        drop(context.run(input, |context| found = is_out_of_sight(context)));
        return found;
    }

    #[test]
    fn a_field_has_the_focus_again_when_the_window_comes_back()
    {
        let context = egui::Context::default();
        let field = egui::Id::new("note");
        let mut text = String::new();
        let mut frame = |is_seen: bool, wants_focus: bool| {
            drop(context.run(egui::RawInput::default(), |context| {
                if !is_seen
                {
                    keep_focus(context);
                    return;
                }
                give_focus_back(context);
                egui::CentralPanel::default().show(context, |ui| {
                    let shown = ui.add(egui::TextEdit::singleline(&mut text).id(field));
                    if wants_focus
                    {
                        shown.request_focus();
                    }
                });
            }));
            return context.memory(|memory| return memory.focused());
        };
        frame(true, true);
        assert_eq!(frame(true, false), Some(field));
        for _ in 0..3
        {
            frame(false, false);
        }
        frame(true, false);
        assert_eq!(frame(true, false), Some(field));
    }

    #[test]
    fn a_window_that_is_minimised_or_has_no_area_is_out_of_sight()
    {
        let of_size = |width: f32, height: f32| {
            let area = Rect::from_min_max(pos2(10.0, 10.0), pos2(10.0 + width, 10.0 + height));
            return ViewportInfo { inner_rect: Some(area), minimized: Some(false), ..ViewportInfo::default() };
        };
        assert!(!is_hidden(of_size(900.0, 600.0)));
        assert!(!is_hidden(ViewportInfo::default()), "nothing is known about it yet");
        assert!(is_hidden(of_size(0.0, 0.0)));
        assert!(is_hidden(ViewportInfo { minimized: Some(true), ..of_size(900.0, 600.0) }));
    }
}
