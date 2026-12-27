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
}
