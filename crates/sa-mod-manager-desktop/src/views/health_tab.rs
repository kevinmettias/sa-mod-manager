//! The Health tab: doctor findings, dependency catalog, save sets and update status.

use eframe::egui;
use super::hint::{Explained, Said};
use super::{BootstrapInstallStatus, WIDE_FIELD_WIDTH, collect_local_packages, human_bytes, local_datetime, collect_dependency_status, DependencyStatus, fetch_dependency, DependencyFetch, MEDIUM_FIELD_WIDTH, COMPACT_FIELD_WIDTH, SaveSession, read_save_set_index, diff_save_revisions, SaveSetIndex, SaveSetDiff, nexus_api_key, UpdateCheckItem};

mod dashboard;
mod findings;
mod verdict;
mod setup_facts;
mod loader_files;
mod completion_gate;
mod dev_links;
mod update_retention;
mod trash;
mod state_backups;
mod dependency_catalog;
mod save_sets;
mod update_status;

pub(super) const HEALTH_LIST_LIMIT: usize = 20;

/// Draw a line of several words and say the same about all of them. Only for lines
/// without a control: what is explained lies over everything that was drawn.
fn explained_whole<'a>(ui: &mut egui::Ui, said: impl Into<Said<'a>>, draw: impl FnOnce(&mut egui::Ui))
{
    let drawn = ui.scope(draw).response;
    ui.interact(drawn.rect, drawn.id.with("explained"), egui::Sense::hover()).explained(said);
}
