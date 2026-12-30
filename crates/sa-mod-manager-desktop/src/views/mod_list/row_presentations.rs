//! Each row's name, summary and thumbnail, resolved before the list draws.

use eframe::egui;
use super::super::super::window::ManagerWindow;
use super::{ProfileModEntry, BTreeSet, EffectiveDisplay, PathBuf};
use crate::prelude::{effective_display, state_directory};

impl ManagerWindow
{

    /// Presentation (name, summary, thumbnail) for every mod row that is drawn,
    /// resolved before the list borrows the content caches immutably. Rows hidden
    /// by the filter or folded away are left out, so their pictures are not read
    /// for nothing.
    pub(in crate::views) fn mod_row_presentations(
        &mut self,
        ctx: &egui::Context,
        entries: &[ProfileModEntry],
        visible: Option<&BTreeSet<String>>,
        folded: &BTreeSet<usize>,
    ) -> Vec<Option<(EffectiveDisplay, Option<egui::TextureId>, Option<PathBuf>)>>
    {
        // Looked at once for the whole list, not a linear search of the mods for each row.
        let state_root = state_directory(&self.game_root());
        let by_id: std::collections::HashMap<&str, usize> = self.state.mods.iter().enumerate().map(|(index, item)| return (item.config.id.as_str(), index)).collect();
        return entries
            .iter()
            .enumerate()
            .map(|(rank, entry)| {
                if folded.contains(&rank) || visible.is_some_and(|visible| return !visible.contains(&entry.id))
                {
                    return None;
                }
                let display = match by_id.get(entry.id.as_str()).and_then(|index| return self.state.mods.get(*index))
                {
                    Some(item) => effective_display(&state_root, &item.config, self.display_records.get(&entry.id), self.mod_meta.get(&entry.id)),
                    None => EffectiveDisplay::default(),
                };
                let path = display.thumbnail_path.clone();
                let texture = path
                    .as_deref()
                    .and_then(|path| self.thumbnails.get_or_load(ctx, path))
                    .map(|texture| texture.id());
                return Some((display, texture, path));
            })
            .collect();
    }
}
