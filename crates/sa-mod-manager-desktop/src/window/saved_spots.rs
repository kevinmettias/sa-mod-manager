//! Where the player was when each save of a list was made.

use eframe::egui;
use super::known_saves::KnownSaves;
use super::map_panel::ShownMap;
use super::save_source::SavePlace;
use crate::capabilities::progress::{SaveToCheck, load_checklist};
use crate::capabilities::world_map::PlayerPlace;
use crate::workspace::active_environment_root;
use std::path::Path;
use std::sync::Arc;

/// The places read so far, on the map of the game that is shown.
#[derive(Default)]
pub(crate) struct SavedSpots
{
    saves: KnownSaves<Option<PlayerPlace>>,
}

impl SavedSpots
{
    /// Where the save was made. `None` until that was read, and nothing inside where the save
    /// does not tell.
    pub(crate) fn of(&self, place: &SavePlace, written_unix: u64) -> Option<Option<&PlayerPlace>>
    {
        return self.saves.of(place, written_unix).map(Option::as_ref);
    }

    pub(crate) fn is_loading(&self) -> bool
    {
        return self.saves.is_loading();
    }

    /// Read what the lists of this frame asked for.
    pub(crate) fn read_wanted(&mut self, context: &egui::Context, install_root: &Path, map: &Arc<ShownMap>)
    {
        let codec_root = active_environment_root(install_root);
        let map = Arc::clone(map);
        self.saves.read_wanted(context, move |place| return spot_of(place, &codec_root, &map));
    }
}

/// Of several characters it is the one who was played.
fn spot_of(place: &SavePlace, codec_root: &Path, map: &ShownMap) -> Option<PlayerPlace>
{
    let bytes = place.read().ok()?;
    let path = place.path();
    let beside = |name: &str| return place.read_beside(name);
    let checklist = load_checklist(&SaveToCheck { path: &path, bytes: &bytes, beside: &beside }, codec_root).ok()??;
    return map.model.players_in(&checklist.progress, &checklist.annotated).into_iter().next();
}
