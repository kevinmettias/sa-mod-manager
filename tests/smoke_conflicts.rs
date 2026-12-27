//! Conflict smoke tests: the line evidence the conflict diff reports, which
//! mod wins a contested target, the targets a run never copies, and the
//! assets two modloader folders both replace.

mod harness;

#[path = "smoke_conflicts/line_diff.rs"]
mod line_diff;
#[path = "smoke_conflicts/winner_choice.rs"]
mod winner_choice;
#[path = "smoke_conflicts/protected_targets.rs"]
mod protected_targets;
#[path = "smoke_conflicts/folder_loader_assets.rs"]
mod folder_loader_assets;
