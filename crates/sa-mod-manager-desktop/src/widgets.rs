// check-test-coverage: allow-untested The tests in this file exercise these units and are named for the behavior they guarantee, not for each function they touch.
use crate::prelude::*;

use super::state::UiState;

pub(super) fn selected_profile_entries(
    state: &UiState,
    selected_profile: &str,
) -> Vec<ProfileModEntry>
{
    let Some(profile) = &state.selected_profile else {
        return Vec::new();
    };
    if profile.name != selected_profile
    {
        return Vec::new();
    }
    let mut entries = profile.mods.clone();
    entries.sort_by(|left, right| {
        left.load_order
            .cmp(&right.load_order)
            .then_with(|| left.id.cmp(&right.id))
    });
    return entries;
}
