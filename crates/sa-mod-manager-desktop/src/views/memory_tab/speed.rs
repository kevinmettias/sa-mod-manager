//! How fast time goes for the running game.

use eframe::egui;
use super::super::chips::choice;
use super::super::hint::Explained;
use super::super::hints::memory as hints;
use super::super::icons::{Icon, Weight, labeled_button};
use super::super::page_parts::{titled_card, told};
use super::super::super::window::{KeeperAsk, MemoryPanelState};

const SPEEDS: [(f64, &str); 7] = [(0.25, "¼×"), (0.5, "½×"), (1.0, "1×"), (1.5, "1½×"), (2.0, "2×"), (5.0, "5×"), (10.0, "10×")];

pub(super) fn card(ui: &mut egui::Ui, panel: &MemoryPanelState, speed: f64, stands_still: bool)
{
    titled_card(ui, Icon::Clock, &hints::SPEED, |ui| {
        ui.horizontal_wrapped(|ui| {
            // Close enough to be the one that was chosen: the game keeps it in small steps.
            let now = SPEEDS.iter().position(|(factor, _)| return (speed - factor).abs() < 0.001);
            let mut chosen = now;
            for (index, (_, words)) in SPEEDS.iter().enumerate()
            {
                choice(ui, &mut chosen, Some(index), words, None).explained(hints::SPEED_STEP.named(*words));
            }
            if chosen != now && let Some((factor, _)) = chosen.and_then(|index| return SPEEDS.get(index))
            {
                panel.ask(KeeperAsk::Speed(*factor));
            }
            let (icon, words) = if stands_still { (Icon::Play, "Go on") } else { (Icon::Lock, "Stand still") };
            let weight = if stands_still { Weight::Main } else { Weight::Plain };
            if labeled_button(ui, icon, words, weight).explained(hints::STAND_STILL.named(words)).clicked()
            {
                panel.ask(KeeperAsk::Stand { is_still: !stands_still });
            }
        });
        told(ui, "Slow for a hard jump, fast for a long drive. The game is at its usual speed again after it was started anew");
    });
}
