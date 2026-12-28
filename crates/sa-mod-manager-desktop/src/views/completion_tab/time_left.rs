//! How long the rest of the game's own 100% takes, at the pace of the player.

use eframe::egui;
use super::super::fact_table::HINT_WIDTH;
use super::super::moments::lasting;
use super::super::super::theme;
use crate::capabilities::progress::ProgressReport;
use crate::workspace::{PlayPace, SessionProgress};

/// From so many hours on the figure goes in steps of five: it is a guess.
const COARSE_FROM: f64 = 10.0;

/// `About 35 h to 100% at your pace`, below the game's own percentage.
pub(super) fn time_left_line(ui: &mut egui::Ui, report: &ProgressReport, sessions: &[SessionProgress])
{
    let percent = report.game_percent.as_ref().and_then(serde_json::Value::as_f64);
    let Some((percent, pace)) = percent.zip(PlayPace::of(sessions)) else
    {
        return;
    };
    let Some(hours) = rough_hours(pace.hours_for(100.0 - percent)) else
    {
        return;
    };
    ui.label(theme::muted(ui, format!("{hours} to 100% at your pace"))).on_hover_ui(|ui| {
        ui.set_max_width(HINT_WIDTH);
        ui.label(format!("In the last {} you played and saved, the game's percentage went up by {:.1}%.", lasting(pace.seconds), pace.points));
        ui.label(theme::muted(ui, "The rest at that speed is a rough guess. The last things to find can take much longer."));
    });
}

/// `About 35 h`; nothing when nothing is left.
fn rough_hours(hours: f64) -> Option<String>
{
    if hours <= 0.0
    {
        return None;
    }
    let step = if hours < COARSE_FROM { 1.0 } else { 5.0 };
    return Some(match (hours / step).round() * step
    {
        rough if rough < 1.0 => "Less than an hour".to_string(),
        rough => format!("About {rough:.0} h"),
    });
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn a_guess_does_not_look_like_a_measurement()
    {
        assert_eq!(rough_hours(36.8).as_deref(), Some("About 35 h"));
        assert_eq!(rough_hours(6.4).as_deref(), Some("About 6 h"));
        assert_eq!(rough_hours(0.3).as_deref(), Some("Less than an hour"));
        assert_eq!(rough_hours(0.0), None);
    }
}
