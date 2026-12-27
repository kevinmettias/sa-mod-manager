use crate::prelude::*;

use super::{InfrastructureItem, ModConfigItem};

#[derive(Default)]
pub(crate) struct UiState
{
    pub profiles: Vec<String>,
    pub(crate) profile_displays: BTreeMap<String, ProfileDisplay>,
    pub(crate) selected_profile: Option<ProfileJson>,
    pub mods: Vec<ModConfigItem>,
    pub infrastructure: Vec<InfrastructureItem>,
    /// Whether a program of the game is in its folder.
    pub(crate) has_game_program: bool,
}
