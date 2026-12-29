//! The games that were played on save sets: what each brought, and whether one was cut off.

use eframe::egui;
use super::{SetWish, heading};
use super::super::SaveSession;
use super::super::super::hint::Explained;
use super::super::super::hints;
use super::super::super::icons::{Icon, Weight, labeled_button};
use super::super::super::moments::{lasting, when};
use super::super::super::page_parts::{ListLine, list_lines, notice_with, told_line};
use crate::theme::colors;

/// So many of the last games are listed.
const LISTED: usize = 8;

/// The state of one that has ended as it should.
const ENDED: &str = "finalized";

pub(super) fn past_games(ui: &mut egui::Ui, sessions: &[SaveSession], wish: &mut Option<SetWish>)
{
    heading(ui, &hints::health::PAST_GAMES);
    if let Some(played) = sessions.iter().find(|session| return session.is_in_play())
    {
        told_line(ui, &format!("The game plays on {} now. Its saves are kept when it closes.", played.save_set)).explained(&hints::health::IN_PLAY);
    }
    let cut_off = |session: &&SaveSession| return session.state != ENDED && !session.is_in_play();
    let interrupted: Vec<&SaveSession> = sessions.iter().filter(cut_off).collect();
    if !interrupted.is_empty()
    {
        let warning = colors(ui).warning;
        notice_with(ui, Icon::Warning, warning, |ui| {
            for session in &interrupted
            {
                let words = format!("The game on {} from {} was cut off before its saves were kept.", session.save_set, when(session.started_unix));
                ui.add(egui::Label::new(words).wrap()).explained(&hints::health::INTERRUPTED);
            }
            if labeled_button(ui, Icon::Undo, hints::health::RECOVER.name, Weight::Plain).explained(&hints::health::RECOVER).clicked()
            {
                *wish = Some(SetWish::Recover);
            }
        });
    }
    let ended: Vec<&SaveSession> = sessions.iter().filter(|session| return session.state == ENDED).take(LISTED).collect();
    if ended.is_empty()
    {
        told_line(ui, "No game was played on a set yet.").explained(&hints::health::NOTHING_PLAYED);
        return;
    }
    list_lines(ui, |ui| {
        for session in ended
        {
            let (title, about) = (when(session.started_unix), in_words(session));
            let line = ListLine { icon: Icon::Clock, color: colors(ui).muted, title: &title, told: &about, is_chosen: false };
            let now = format!("{about}\nIts number is {}", session.session_id);
            line.show(ui, |_| return).explained(hints::health::PAST_GAME.named(&title).now(now));
        }
    });
}

/// `july · 12 min · 1 save is new, 2 changed`.
fn in_words(session: &SaveSession) -> String
{
    let length = session.updated_unix.saturating_sub(session.started_unix);
    let result = match &session.result_diff
    {
        None => None,
        Some(diff) if diff.added.saturating_add(diff.changed).saturating_add(diff.removed) == 0 => Some("nothing was saved".to_string()),
        Some(diff) =>
        {
            let part = |count: usize, word: &str| return (count > 0).then(|| return format!("{count} {word}"));
            let parts = [part(diff.added, "new"), part(diff.changed, "changed"), part(diff.removed, "gone")];
            Some(format!("save files: {}", parts.into_iter().flatten().collect::<Vec<String>>().join(", ")))
        }
    };
    let code = session.game.exit_code.filter(|code| return *code != 0).map(|code| return format!("the game closed with the error {code}"));
    let parts = [Some(session.save_set.clone()), Some(lasting(length)), result, code];
    return parts.into_iter().flatten().collect::<Vec<String>>().join("  \u{b7}  ");
}
