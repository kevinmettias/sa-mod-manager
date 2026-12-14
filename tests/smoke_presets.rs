//! Preset smoke tests: ReShade/ENB-style config inspection, mixing, recipes and
//! profile-level remixing, run through the real binary against temp folders.

mod harness;

#[path = "smoke_presets/preset_mix.rs"]
mod preset_mix;
#[path = "smoke_presets/profile_mix.rs"]
mod profile_mix;
#[path = "smoke_presets/option_selection.rs"]
mod option_selection;
#[path = "smoke_presets/profile_online_policy.rs"]
mod profile_online_policy;
#[path = "smoke_presets/archive_packages.rs"]
mod archive_packages;
#[path = "smoke_presets/steam_workshop.rs"]
mod steam_workshop;
#[path = "smoke_presets/enb_engine_files.rs"]
mod enb_engine_files;
#[path = "smoke_presets/reshade_shaders.rs"]
mod reshade_shaders;
#[path = "smoke_presets/readme_refinement.rs"]
mod readme_refinement;

use harness::*;
