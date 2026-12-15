//! The Map view's state: the loaded world-map model, search and marker selection.

use eframe::egui;
use super::{Path, PathBuf, fs};
use crate::adapter_codecs::CodecSet;
use crate::capabilities::progress::ManualMarks;
use crate::capabilities::world_map::{WorldMapModel, load_world_map_model};

#[derive(Default)]
pub(in crate::ui) struct MapPanelState
{
    pub(in crate::ui) save_path: String,
    pub(in crate::ui) search: String,
    pub(in crate::ui) only_missing: bool,
    pub(in crate::ui) selected: Option<usize>,
    pub(in crate::ui) model: Option<WorldMapModel>,
    pub(in crate::ui) error: Option<String>,
    pub(in crate::ui) message: Option<String>,
    pub(in crate::ui) texture: Option<egui::TextureHandle>,
}

impl MapPanelState
{
    pub(in crate::ui) fn load(&mut self, path: &str, install_root: &Path)
    {
        let trimmed = path.trim();
        if trimmed.is_empty()
        {
            self.error = Some("enter a save path".to_string());
            self.message = None;
            return;
        }
        let path_buf = PathBuf::from(trimmed);
        let bytes = match fs::read(&path_buf)
        {
            Ok(bytes) => bytes,
            Err(err) =>
            {
                self.model = None;
                self.error = Some(format!("read save file {}: {err}", path_buf.display()));
                self.message = None;
                return;
            }
        };
        let codecs = CodecSet::new();
        let marks = ManualMarks::default();
        let codec_root = crate::workspace::active_environment_root(install_root);
        let request = crate::capabilities::world_map::model::WorldMapLoadRequest {
            path: &path_buf,
            bytes: &bytes,
            codecs: &codecs,
            install_root: &codec_root,
            marks: &marks,
        };
        match load_world_map_model(&request)
        {
            Ok(Some(model)) =>
            {
                self.model = Some(model);
                self.selected = None;
                self.texture = None;
                self.error = None;
                self.message = Some(format!("loaded {trimmed}"));
            }
            Ok(None) =>
            {
                self.model = None;
                self.selected = None;
                self.texture = None;
                self.error = Some(format!(
                    "no loaded package save layout matches {}",
                    path_buf.display()
                ));
                self.message = None;
            }
            Err(err) =>
            {
                self.model = None;
                self.selected = None;
                self.texture = None;
                self.error = Some(err.to_string());
                self.message = None;
            }
        }
    }
}
