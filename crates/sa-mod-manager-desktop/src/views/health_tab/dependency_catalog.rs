//! The package-dependency catalog's present/missing rows and the two-click fetch confirmation.

use eframe::egui;
use super::super::super::window::ManagerWindow;
use super::super::hint::Explained;
use super::super::hints;
use super::super::icons::{Icon, Weight, labeled_button};
use super::super::page_parts::{ListLine, told};
use crate::theme::colors;
use super::{collect_dependency_status, DependencyStatus, fetch_dependency, DependencyFetch};

/// Everything that is known about it: how it stands, who asks for it, and where it was found.
fn all_about(status: &DependencyStatus, about: &str) -> String
{
    let mut lines = vec![about.to_string()];
    if !status.required_by.is_empty()
    {
        lines.push(format!("Needed by {}", status.required_by.join(", ")));
    }
    if !status.evidence.is_empty()
    {
        lines.push(format!("Found: {}", status.evidence.join(", ")));
    }
    lines.push(status.notes.clone());
    lines.retain(|line| return !line.trim().is_empty());
    return lines.join("\n");
}

impl ManagerWindow
{

    /// The dependency catalog's present/missing rows.
    pub(in crate::views) fn dependency_catalog_panel(&mut self, ui: &mut egui::Ui)
    {
        let statuses = collect_dependency_status(&self.game_root());
        if statuses.is_empty()
        {
            told(ui, "Neither the package nor your settings name any.");
            return;
        }
        for status in statuses
        {
            self.dependency_row_ui(ui, &status);
        }
    }
}

impl ManagerWindow
{

    pub(in crate::views) fn dependency_row_ui(&mut self, ui: &mut egui::Ui, status: &DependencyStatus)
    {
        let colors = colors(ui);
        let about = match (status.found, status.optional, status.has_source)
        {
            (true, _, _) => "Present",
            (false, true, true) => "Missing, and the game works without it",
            (false, false, true) => "Missing",
            (false, true, false) => "Missing, and the game works without it. The catalog names no place to fetch it from",
            (false, false, false) => "Missing. The catalog names no place to fetch it from",
        };
        let line = ListLine {
            icon: if status.found { Icon::Check } else { Icon::Warning },
            color: if status.found { colors.done } else if status.optional { colors.faint } else { colors.warning },
            title: &status.name,
            told: about,
            is_chosen: false,
        };
        let confirming = self.pending_fetch.as_deref() == Some(status.id.as_str());
        let mut is_asked = false;
        let response = line.show(ui, |ui| {
            if status.found || !status.has_source
            {
                return;
            }
            let (hint, weight) = if confirming { (&hints::health::CONFIRM_FETCH, Weight::Main) } else { (&hints::health::FETCH, Weight::Plain) };
            is_asked = labeled_button(ui, Icon::Import, hint.name, weight).explained(hint).clicked();
        });
        response.explained(hints::health::DEPENDENCY.named(&status.name).now(all_about(status, about)));
        if is_asked
        {
            self.confirm_dependency_fetch(
                status,
                if confirming
                {
                    FetchConfirmation::Download
                }
                else
                {
                    FetchConfirmation::Arm
                },
            );
        }
    }
}

/// Whether the fetch button is being armed or confirmed.
#[derive(Clone, Copy)]
pub(in crate::views) enum FetchConfirmation
{
    Arm,
    Download,
}

impl FetchConfirmation
{
    pub(in crate::views) fn is_armed(self) -> bool
    {
        return matches!(self, FetchConfirmation::Arm);
    }
}

impl ManagerWindow
{

    /// The two-click fetch confirmation: the first click arms the second.
    pub(in crate::views) fn confirm_dependency_fetch(
        &mut self,
        status: &DependencyStatus,
        confirmation: FetchConfirmation,
    )
    {
        if confirmation.is_armed()
        {
            self.pending_fetch = Some(status.id.clone());
            self.status = format!("click Confirm fetch to download {}", status.name);
            return;
        }
        self.pending_fetch = None;
        let game_root = self.game_root();
        match fetch_dependency(
            &game_root,
            &status.id,
            DependencyFetch {
                confirmed: true,
                allow_unverified: false,
                url_override: None,
                sha_override: None,
            },
        )
        {
            Ok(path) =>
            {
                self.last_error = None;
                self.status = format!("fetched {}", path.display());
            }
            Err(err) => self.record_error(err),
        }
    }
}
