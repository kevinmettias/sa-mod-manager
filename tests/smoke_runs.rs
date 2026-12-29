//! End-to-end smoke tests for the mutating run path. They use the real binary
//! against temporary game folders, so activation/journal/cleanup regressions are
//! caught without touching a real install.

mod harness;

use harness::*;

// A test crate root resolves `mod` like a `mod.rs`, from `tests/`; each child
// names its file under `smoke_runs/` so cargo does not build it as a test crate
// of its own.
#[path = "smoke_runs/byte_patches.rs"]
#[allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]
mod byte_patches;
#[path = "smoke_runs/cleanup_run.rs"]
mod cleanup_run;
#[path = "smoke_runs/deploy_history.rs"]
mod deploy_history;
#[path = "smoke_runs/external_tool_conflicts.rs"]
mod external_tool_conflicts;
#[path = "smoke_runs/file_selection.rs"]
mod file_selection;
#[path = "smoke_runs/game_folder.rs"]
mod game_folder;
#[path = "smoke_runs/gta_iv.rs"]
mod gta_iv;
#[path = "smoke_runs/gta_v.rs"]
mod gta_v;
#[path = "smoke_runs/package_manifests.rs"]
mod package_manifests;
#[path = "smoke_runs/profile_editing.rs"]
mod profile_editing;
#[path = "smoke_runs/refused_runs.rs"]
mod refused_runs;
