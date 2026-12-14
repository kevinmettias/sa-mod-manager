//! Preset smoke tests: mixing ReShade/ENB-style configs and saved mix plans,
//! profile-level remixing, and routing ENB engine files and ReShade shader
//! trees at install, run through the real binary against temp folders.

mod harness;

#[path = "smoke_presets/preset_mix.rs"]
mod preset_mix;
#[path = "smoke_presets/profile_mix.rs"]
mod profile_mix;
#[path = "smoke_presets/profile_online_policy.rs"]
mod profile_online_policy;
#[path = "smoke_presets/enb_engine_files.rs"]
mod enb_engine_files;
#[path = "smoke_presets/reshade_shaders.rs"]
mod reshade_shaders;

use harness::*;
