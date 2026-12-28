//! The sign of the program in the title bar, the taskbar and the list of open windows.

use eframe::egui::{IconData, ViewportBuilder};

/// Larger than Windows shows it anywhere: it is made smaller for each place.
const SIDE: u16 = 256;

/// The window that this describes, with the sign of the program.
pub(crate) fn with_program_icon(window: ViewportBuilder) -> ViewportBuilder
{
    let side = u32::from(SIDE);
    return window.with_icon(IconData { rgba: sa_mod_manager_logo::pixels(SIDE), width: side, height: side });
}

#[cfg(test)]
mod tests
{
    use super::*;
    use super::super::super::theme;
    use eframe::egui::{self, Color32};

    #[test]
    fn the_window_has_the_sign_that_its_first_line_shows()
    {
        let window = with_program_icon(ViewportBuilder::default());
        let icon = window.icon.expect("there is one");
        assert_eq!(icon.rgba.len(), 256 * 256 * 4);
        let context = egui::Context::default();
        let _ = context.run(egui::RawInput::default(), |context| {
            egui::CentralPanel::default().show(context, |ui| {
                ui.visuals_mut().dark_mode = true;
                let colors = theme::colors(ui);
                let of = |[red, green, blue]: [u8; 3]| return Color32::from_rgb(red, green, blue);
                assert_eq!((colors.accent, colors.on_accent), (of(sa_mod_manager_logo::GROUND), of(sa_mod_manager_logo::INK)));
            });
        });
    }
}
