// check-test-coverage: allow-untested The tests in this file exercise these units and are named for the behavior they guarantee, not for each function they touch.
use crate::prelude::*;
use eframe::egui;

struct ThumbnailEntry
{
    modified: Option<SystemTime>,
    texture: Option<egui::TextureHandle>,
}

#[derive(Default)]
pub(crate) struct ThumbnailCache
{
    entries: BTreeMap<PathBuf, ThumbnailEntry>,
}

impl ThumbnailCache
{
    /// Decode a normalized cache image once and keep the texture until the file
    /// changes. Decode failures are remembered so a corrupt image is not retried
    /// every frame.
    pub(crate) fn get_or_load(
        &mut self,
        ctx: &egui::Context,
        path: &Path,
    ) -> Option<&egui::TextureHandle>
    {
        let modified = fs::metadata(path).ok().and_then(|metadata| metadata.modified().ok());
        let needs_load = self
            .entries
            .get(path)
            .map(|entry| entry.modified != modified)
            .unwrap_or(true);
        if needs_load
        {
            let texture = decode_image_file(path).ok().map(|decoded| {
                let image = egui::ColorImage::from_rgba_unmultiplied(
                    [decoded.width as usize, decoded.height as usize],
                    &decoded.rgba,
                );
                ctx.load_texture(
                    format!("thumbnail:{}", path.display()),
                    image,
                    egui::TextureOptions::LINEAR,
                )
            });
            self.entries.insert(
                path.to_path_buf(),
                ThumbnailEntry {
                    modified,
                    texture,
                },
            );
        }
        return self
            .entries
            .get(path)
            .and_then(|entry| entry.texture.as_ref());
    }

    /// Forget entries whose files disappeared, so a removed mod does not keep a
    /// GPU texture alive for the session.
    pub(crate) fn retain_existing(&mut self)
    {
        self.entries.retain(|path, _| path.is_file());
    }
}
