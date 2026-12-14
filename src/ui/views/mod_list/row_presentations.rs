//! Each row's name, summary and thumbnail, resolved before the list draws.

use eframe::egui;
use super::super::super::san_andreas_mod_ui::SanAndreasModUi;
use super::{ProfileModEntry, BTreeMap, EffectiveDisplay, PathBuf};

impl SanAndreasModUi
{

    /// Presentation (name, summary, thumbnail) for every mod row, resolved
    /// before the list borrows the content caches immutably.
    pub(in crate::ui::views) fn mod_row_presentations(
        &mut self,
        ctx: &egui::Context,
        entries: &[ProfileModEntry],
    ) -> BTreeMap<String, (EffectiveDisplay, Option<egui::TextureId>, Option<PathBuf>)>
    {
        return entries
            .iter()
            .map(|entry| {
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
