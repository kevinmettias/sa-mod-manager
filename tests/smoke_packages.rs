//! Package-shape smoke tests: imports, adoption and external-tool steps across
//! the supported adapters, run through the real binary against temp folders.

mod harness;

#[path = "smoke_packages/package_formats.rs"]
mod package_formats;
#[path = "smoke_packages/gta_v.rs"]
mod gta_v;
#[path = "smoke_packages/saints_row.rs"]
mod saints_row;
#[path = "smoke_packages/load_order.rs"]
mod load_order;
#[path = "smoke_packages/import_batch.rs"]
mod import_batch;
#[path = "smoke_packages/readme_conflicts.rs"]
mod readme_conflicts;
#[path = "smoke_packages/mod_loader.rs"]
mod mod_loader;
#[path = "smoke_packages/live_folders.rs"]
mod live_folders;
#[path = "smoke_packages/command_arguments.rs"]
mod command_arguments;
#[path = "smoke_packages/install_previews.rs"]
mod install_previews;
#[path = "smoke_packages/game_report.rs"]
mod game_report;
#[path = "smoke_packages/update_choices.rs"]
mod update_choices;
#[path = "smoke_packages/archive_packages.rs"]
mod archive_packages;
#[path = "smoke_packages/readme_refinement.rs"]
mod readme_refinement;
#[path = "smoke_packages/option_selection.rs"]
mod option_selection;
#[path = "smoke_packages/steam_workshop.rs"]
mod steam_workshop;

use harness::*;
