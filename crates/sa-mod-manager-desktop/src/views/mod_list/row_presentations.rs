//! Each row's name, summary and thumbnail, resolved before the list draws.

use eframe::egui;
use super::super::super::window::ManagerWindow;
use super::{ProfileModEntry, BTreeMap, BTreeSet, EffectiveDisplay, PathBuf};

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
    ) -> BTreeMap<String, (EffectiveDisplay, Option<egui::TextureId>, Option<PathBuf>)>
    {
        return entries
            .iter()
            .enumerate()
            .filter(|(rank, entry)| return !folded.contains(rank) && visible.is_none_or(|visible| return visible.contains(&entry.id)))
            .map(|(_, entry)| {
                let display = self.mod_display(&entry.id);
                let path = display.thumbnail_path.clone();
                let texture = path
                    .as_deref()
                    .and_then(|path| self.thumbnails.get_or_load(ctx, path))
                    .map(|texture| texture.id());
                (entry.id.clone(), (display, texture, path))
            })
            .collect();
    }
}
