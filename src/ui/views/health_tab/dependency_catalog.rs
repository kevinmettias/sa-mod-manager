//! The SA dependency catalog's present/missing rows and the two-click fetch confirmation.

use eframe::egui;
use super::super::super::san_andreas_mod_ui::SanAndreasModUi;
use super::{discover_install_at, collect_dependency_status, DependencyStatus, fetch_dependency, DependencyFetch};

impl SanAndreasModUi
{

    /// The SA dependency catalog's present/missing rows.
    pub(in crate::ui::views) fn dependency_catalog_panel(&mut self, ui: &mut egui::Ui)
    {
        let is_sa = discover_install_at(&self.game_root())
            .map(|install| install.adapter.has_sa_runtime_mechanics())
            .unwrap_or(false);
        if !is_sa
        {
            ui.weak("The dependency catalog covers GTA SA only.");
            return;
        }
        for status in collect_dependency_status(&self.game_root())
        {
            self.dependency_row_ui(ui, &status);
        }
    }
}

impl SanAndreasModUi
{

    pub(in crate::ui::views) fn dependency_row_ui(&mut self, ui: &mut egui::Ui, status: &DependencyStatus)
    {
        let state = if status.found { "present" } else { "missing" };
        let label = format!(
            "[{state}] {}{}",
            status.name,
            if status.optional { " (optional)" } else { "" }
        );
        ui.monospace(label);
        if status.found
        {
            return;
        }
        if !status.has_source
        {
            ui.weak("no fetch source configured in the dependency catalog");
            return;
        }
        let confirming = self.pending_fetch.as_deref() == Some(status.id.as_str());
        let label = if confirming { "Confirm fetch" } else { "Fetch" };
        if ui
            .button(label)
            .on_hover_text("Downloads only after a second click; HTTPS and SHA-256 verified")
            .clicked()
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
pub(in crate::ui::views) enum FetchConfirmation
{
    Arm,
    Download,
}

impl FetchConfirmation
{
    pub(in crate::ui::views) fn is_armed(self) -> bool
    {
        return matches!(self, FetchConfirmation::Arm);
    }
}

impl SanAndreasModUi
{

    /// The two-click fetch confirmation: the first click arms the second.
    pub(in crate::ui::views) fn confirm_dependency_fetch(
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
