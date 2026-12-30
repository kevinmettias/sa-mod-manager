//! The card about the map on a phone: the switch, the address as a code for the camera and
//! in letters, and whether a phone looks.

use eframe::egui::{self, Align, Color32, CornerRadius, Layout, Rect, RichText, Sense, Vec2, pos2, vec2};
use sa_mod_manager_phone_map::QrCode;

use super::cards::{floating_frame, heading};
use super::game_facts::GameFacts;
use super::hint::Explained;
use super::hints;
use super::icons::{Icon, icon_button};
use super::switch::switch_line;
use super::super::theme::{self, colors};
use super::super::window::ManagerWindow;

const WIDTH: f32 = 330.0;

/// The code with its empty rim, which is four squares wide on each side.
const CODE_SIDE: f32 = 216.0;
const RIM: usize = 4;

/// What it is for, and what it opens, before anybody switches it on.
const ABOUT: &str = "See this map on a phone or tablet while a game fills your screen: where you are, what is left and the way to it. Nothing can be changed from there.";
const OPENS: &str = "This opens a page of this PC in your home network until you switch it off or close the manager. Whoever is in the same network and has the address can see the map.";
const NOT_YET: &str = "No phone has asked for it yet. It has to be in the same Wi-Fi as this PC. If Windows asks whether the manager can be reached in private networks, allow it there.";

fn draw_code(ui: &mut egui::Ui, code: &QrCode)
{
    ui.vertical_centered(|ui| {
        let (area, response) = ui.allocate_exact_size(Vec2::splat(CODE_SIDE), Sense::hover());
        response.explained(&hints::map::PHONE_CODE);
        // A camera needs dark squares on light ground, however the window looks.
        ui.painter().rect_filled(area, CornerRadius::same(8), Color32::WHITE);
        // cast: allow a code has some dozens of squares along each side
        let square = CODE_SIDE / code.side().saturating_add(RIM.saturating_mul(2)) as f32;
        for place in code.dark_squares()
        {
            // cast: allow as above
            let [left, top] = place.map(|at| return at.saturating_add(RIM) as f32 * square);
            // A little larger, so that no light line shows between two of them.
            let corner = pos2(area.left() + left, area.top() + top);
            ui.painter().rect_filled(Rect::from_min_size(corner, Vec2::splat(square + 0.3)), CornerRadius::ZERO, Color32::BLACK);
        }
    });
}

impl ManagerWindow
{
    pub(crate) fn name_of_game(&self, context: &egui::Context) -> String
    {
        return GameFacts::of(context, &self.inputs.game_root).name.clone();
    }

    /// The card over whatever page is open.
    pub(crate) fn phone_card(&mut self, context: &egui::Context)
    {
        if !self.phone_map.is_card_open
        {
            return;
        }
        let screen = context.screen_rect();
        let width = WIDTH.min(screen.width() - 40.0);
        let area = egui::Area::new(egui::Id::new("phone_card")).order(egui::Order::Foreground).default_pos(pos2(screen.center().x - width / 2.0, screen.top() + 70.0));
        let mut is_closed = context.input_mut(|input| return input.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
        area.constrain_to(screen.shrink(8.0)).show(context, |ui| {
            floating_frame(ui).show(ui, |ui| {
                ui.set_width(width);
                ui.spacing_mut().item_spacing = vec2(8.0, 9.0);
                ui.horizontal(|ui| {
                    heading(ui, Icon::Phone, &hints::map::ON_A_PHONE);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        is_closed |= icon_button(ui, Icon::Close, &hints::map::CLOSE_PHONE).clicked();
                    });
                });
                let mut is_on = self.phone_map.is_on();
                if switch_line(ui, &mut is_on, hints::map::PHONE_SWITCH.name).explained(&hints::map::PHONE_SWITCH).changed()
                {
                    self.phone_map.turn(is_on);
                }
                self.phone_lines(ui);
            });
        });
        if is_closed
        {
            self.phone_map.is_card_open = false;
        }
    }

    fn phone_lines(&self, ui: &mut egui::Ui)
    {
        if let Some(error) = &self.phone_map.error
        {
            ui.label(RichText::new(error).color(theme::ink(ui, colors(ui).danger)));
        }
        let Some((address, code)) = self.phone_map.address() else
        {
            ui.label(ABOUT);
            ui.label(theme::muted(ui, OPENS));
            return;
        };
        if let Some(code) = code
        {
            draw_code(ui, code);
        }
        let letters = RichText::new(&address).monospace().color(theme::ink(ui, colors(ui).accent));
        let line = ui.vertical_centered(|ui| return ui.add(egui::Label::new(letters).wrap().sense(Sense::click()))).inner;
        if line.on_hover_cursor(egui::CursorIcon::PointingHand).explained(&hints::map::PHONE_ADDRESS).clicked()
        {
            ui.ctx().copy_text(address);
        }
        let (has_asked, is_looking) = self.phone_map.has_been_seen();
        let told = match (has_asked, is_looking)
        {
            (_, true) => "A phone looks at the map now.",
            (true, false) => "No phone looks at the map now. One has before.",
            (false, false) => NOT_YET,
        };
        let ink = if is_looking { theme::ink(ui, colors(ui).done) } else { colors(ui).muted };
        ui.label(RichText::new(told).color(ink)).explained(&hints::map::PHONE_LOOKS);
        ui.label(theme::muted(ui, "Whoever is in your network and has this address can see the map. It ends with the switch or with the manager."));
    }
}
