//! What concerns the open profile as a whole: its name, all of its mods at once, how it
//! starts the game, and copying, passing on and deleting it.

use eframe::egui::{self, vec2};
use crate::views::switch::switch_line;
use super::super::window::ManagerWindow;
use super::chips::{Segment, segments};
use super::hint::{Explained, Hint};
use super::hints;
use super::icons::{Icon, Weight, labeled_button};
use super::page_columns::{PageColumn, columns_from};
use super::page_parts::{left_label, text_field, titled_card, told_line};
use super::{OnlinePolicy, ProfileModActivation, is_profile_online_risk_acknowledged};
use crate::theme::colors;

/// The least a column of the drawer takes.
const LEAST_COLUMN: f32 = 340.0;
const LABEL_WIDTH: f32 = 84.0;
/// What the button beside a changed field takes.
const SAVE_ROOM: f32 = 84.0;
/// What the button beside a name takes.
const NAME_ACT_ROOM: f32 = 104.0;

/// One setting that is typed: its name, its field, and a button to keep it as soon as it is
/// another than what the profile has. Returns whether to keep it.
pub(super) fn typed_setting(ui: &mut egui::Ui, [name, keep]: [&'static Hint; 2], text: &mut String, [saved, example]: [&str; 2]) -> bool
{
    return ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        left_label(ui, name, LABEL_WIDTH);
        let is_changed = text.trim() != saved;
        let room = ui.available_width() - if is_changed { SAVE_ROOM } else { 0.0 };
        let height = ui.spacing().interact_size.y;
        let field = ui.add_sized(vec2(room, height), text_field(text).hint_text(example));
        let is_entered = field.lost_focus() && ui.input(|input| return input.key_pressed(egui::Key::Enter));
        field.explained(name.now(if saved.is_empty() { "Nothing is kept".to_string() } else { format!("Kept: {saved}") }));
        return is_changed && (labeled_button(ui, Icon::Check, "Save", Weight::Main).explained(keep).clicked() || is_entered);
    }).inner;
}

impl ManagerWindow
{
    /// The cards of the drawer, in two columns where there is the room.
    pub(super) fn profile_settings(&mut self, ui: &mut egui::Ui)
    {
        columns_from(LEAST_COLUMN, ui, self, [
            PageColumn::new(1.0, |window, ui| {
                window.name_card(ui);
                window.all_mods_card(ui);
                window.profile_compare_card(ui);
            }),
            PageColumn::new(1.0, |window, ui| {
                window.start_card(ui);
                window.copies_card(ui);
            }),
        ]);
    }

    /// What the profile is called, what it is for, and whether Steam starts it.
    fn name_card(&mut self, ui: &mut egui::Ui)
    {
        titled_card(ui, Icon::Text, &hints::profiles::NAME_CARD, |ui| {
            let kept = self.state.profile_displays.get(&self.selected_profile).cloned().unwrap_or_default();
            let [title, description] = [kept.title.unwrap_or_default(), kept.description.unwrap_or_default()];
            let panel = &mut self.profile_panel;
            let keeps_title = typed_setting(ui, [&hints::profiles::PROFILE_TITLE, &hints::profiles::SAVE_TITLE], &mut panel.title_edit, [&title, "Shown in place of its short name"]);
            let words = [&hints::profiles::PROFILE_DESCRIPTION, &hints::profiles::SAVE_DESCRIPTION];
            let keeps_words = typed_setting(ui, words, &mut panel.description_edit, [&description, "What this profile is for"]);
            if keeps_title || keeps_words
            {
                self.save_profile_display();
            }
            if self.profile_panel.is_active
            {
                told_line(ui, "Steam starts this profile.").explained(&hints::profiles::IS_ACTIVE);
            }
            else if labeled_button(ui, Icon::Play, hints::profiles::SET_ACTIVE.name, Weight::Plain).explained(&hints::profiles::SET_ACTIVE).clicked()
            {
                self.set_active_selected_profile();
            }
        });
    }

    /// All mods on or off, and back again.
    fn all_mods_card(&mut self, ui: &mut egui::Ui)
    {
        let all = self.state.selected_profile.as_ref().map_or(0, |profile| return profile.mods.len());
        let on = self.mods_on().len();
        titled_card(ui, Icon::Content, &hints::profiles::ALL_MODS_CARD, |ui| {
            told_line(ui, &format!("{on} of {all} are on.")).explained(&hints::profiles::ALL_MODS_CARD);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                let button = |ui: &mut egui::Ui, icon: Icon, hint: &'static Hint, is_there: bool, refused: &str| {
                    let response = ui.add_enabled_ui(is_there, |ui| return labeled_button(ui, icon, hint.name, Weight::Plain)).inner;
                    return response.explained(hint.refused(if is_there { "" } else { refused })).clicked();
                };
                if button(ui, Icon::Minus, &hints::profiles::ALL_OFF, on > 0, "No mod is on.")
                {
                    self.set_all_selected_profile_mods(ProfileModActivation::Disabled);
                }
                if button(ui, Icon::Check, &hints::profiles::ALL_ON, on < all, "Every mod is on already.")
                {
                    self.set_all_selected_profile_mods(ProfileModActivation::Enabled);
                }
                let before = self.mods_to_put_back().map(<[String]>::len);
                if let Some(before) = before
                {
                    let words = format!("Back to the {before} from before");
                    if labeled_button(ui, Icon::Undo, &words, Weight::Main).explained(hints::profiles::MODS_BACK.named(words.as_str())).clicked()
                    {
                        self.put_back_mods();
                    }
                }
            });
        });
    }

    /// How the profile starts the game.
    fn start_card(&mut self, ui: &mut egui::Ui)
    {
        titled_card(ui, Icon::Sliders, &hints::profiles::START_CARD, |ui| {
            let [arguments, program, variant] = self.saved_start();
            let words = [&hints::profiles::LAUNCH_ARGS, &hints::profiles::SAVE_ARGS];
            if typed_setting(ui, words, &mut self.inputs.launch_args, [&arguments, "-nointro -windowed"])
            {
                self.save_launch_args();
            }
            let words = [&hints::profiles::LAUNCHER, &hints::profiles::SAVE_LAUNCHER];
            if typed_setting(ui, words, &mut self.inputs.launch_executable, [&program, "The usual one"])
            {
                self.save_launch_executable();
            }
            let words = [&hints::profiles::VARIANT, &hints::profiles::SAVE_VARIANT];
            if typed_setting(ui, words, &mut self.inputs.profiles.variant, [&variant, "That of the game"])
            {
                self.save_profile_variant();
            }
            self.online_line(ui);
        });
    }

    /// Whether the profile is for playing alone or online.
    fn online_line(&mut self, ui: &mut egui::Ui)
    {
        let kept = self.state.selected_profile.as_ref().and_then(|profile| return profile.extra.get("online_policy")).and_then(serde_json::Value::as_str);
        let kept = kept.and_then(OnlinePolicy::from_name).unwrap_or(OnlinePolicy::Unspecified);
        let is_online = kept == OnlinePolicy::Online;
        let colors = colors(ui);
        let ways = [
            (colors.faint, OnlinePolicy::Unspecified, &hints::profiles::NO_POLICY),
            (colors.done, OnlinePolicy::SinglePlayer, &hints::profiles::SINGLE_PLAYER),
            (colors.warning, OnlinePolicy::Online, &hints::profiles::ONLINE),
        ];
        let mut asked = None;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            left_label(ui, &hints::profiles::ONLINE_POLICY, LABEL_WIDTH);
            let shown = ways.map(|(mark, policy, hint)| return Segment { name: hint.name, mark, is_chosen: policy == kept });
            for (response, (_, policy, hint)) in segments(ui, &shown).into_iter().zip(ways)
            {
                if response.explained(hint).clicked() && policy != kept
                {
                    asked = Some(policy);
                }
            }
        });
        if let Some(policy) = asked
        {
            self.set_profile_online_policy_from_ui(policy);
        }
        if is_online
        {
            let mut is_known = is_profile_online_risk_acknowledged(&self.game_root(), &self.selected_profile);
            if switch_line(ui, &mut is_known, hints::profiles::ONLINE_RISK.name).explained(&hints::profiles::ONLINE_RISK).changed()
            {
                self.acknowledge_online_risk_from_ui(is_known);
            }
        }
    }

    /// Another profile like it, another short name, a file for somebody else, and the end of it.
    fn copies_card(&mut self, ui: &mut egui::Ui)
    {
        titled_card(ui, Icon::Copy, &hints::profiles::COPIES_CARD, |ui| {
            for is_copy in [true, false]
            {
                self.name_line(ui, is_copy);
            }
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                if labeled_button(ui, Icon::Export, hints::profiles::EXPORT_BUNDLE.name, Weight::Plain).explained(&hints::profiles::EXPORT_BUNDLE).clicked()
                {
                    self.export_profile_bundle_from_ui();
                }
                if labeled_button(ui, Icon::Import, hints::profiles::IMPORT_BUNDLE.name, Weight::Plain).explained(&hints::profiles::IMPORT_BUNDLE).clicked()
                {
                    self.import_profile_bundle_from_ui();
                }
                if labeled_button(ui, Icon::Remove, hints::profiles::DELETE_PROFILE.name, Weight::Plain).explained(&hints::profiles::DELETE_PROFILE).clicked()
                {
                    self.request_delete_profile();
                }
            });
        });
    }

    /// A name for a copy of the profile, or for the profile itself.
    fn name_line(&mut self, ui: &mut egui::Ui, is_copy: bool)
    {
        let is_wanted = ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            let ([name, act], icon, text) = if is_copy
            {
                ([&hints::profiles::COPY_TO, &hints::profiles::COPY_PROFILE], Icon::Copy, &mut self.inputs.profiles.copy)
            }
            else
            {
                ([&hints::profiles::RENAME_TO, &hints::profiles::RENAME_PROFILE], Icon::Edit, &mut self.inputs.profiles.rename)
            };
            left_label(ui, name, LABEL_WIDTH);
            let size = vec2(ui.available_width() - NAME_ACT_ROOM, ui.spacing().interact_size.y);
            let field = ui.add_sized(size, text_field(text).hint_text("A name"));
            let is_named = !text.trim().is_empty();
            let is_entered = is_named && field.lost_focus() && ui.input(|input| return input.key_pressed(egui::Key::Enter));
            field.explained(name);
            let button = ui.add_enabled_ui(is_named, |ui| return labeled_button(ui, icon, act.name, Weight::Plain)).inner;
            return button.explained(act.refused(if is_named { "" } else { "Type a name first." })).clicked() || is_entered;
        }).inner;
        match (is_wanted, is_copy)
        {
            (true, true) => self.copy_selected_profile(),
            (true, false) => self.rename_selected_profile(),
            (false, _) => {}
        }
    }
}
