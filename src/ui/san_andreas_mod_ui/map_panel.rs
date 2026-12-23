//! The Map view's state: the loaded world-map model, search and marker selection.

use eframe::egui;
use super::{BTreeMap, BTreeSet, Path, PathBuf, fs};
use crate::adapter_codecs::CodecSet;
use crate::capabilities::progress::ManualMarks;
use crate::capabilities::world_map::{WorldMapModel, calibration, load_world_map_model};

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
    pub(in crate::ui) zoom: f32,
    pub(in crate::ui) pan: [f32; 2],
    pub(in crate::ui) hidden_categories: BTreeSet<String>,
    pub(in crate::ui) calibration_mode: bool,
    pub(in crate::ui) tile_textures: BTreeMap<(u32, u32, u32), egui::TextureHandle>,
    pub(in crate::ui) installed_root: PathBuf,
    loaded_path: PathBuf,
    loaded_bytes: Vec<u8>,
    loaded_label: String,
    auto_loaded: bool,
    using_default: bool,
}

impl MapPanelState
{
    pub(in crate::ui) fn load(&mut self, path: &str, install_root: &Path)
    {
        self.using_default = false;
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
        self.load_bytes(&path_buf, bytes, install_root, format!("loaded {trimmed}"));
    }

    pub(in crate::ui) fn ensure_default_loaded(&mut self, install_root: &Path)
    {
        if !self.auto_loaded
        {
            self.load_default(install_root);
        }
    }

    pub(in crate::ui) fn load_default(&mut self, install_root: &Path)
    {
        self.auto_loaded = true;
        self.using_default = true;
        match crate::workspace::resolve_default_save(install_root)
        {
            Ok(Some(save)) =>
            {
                let label = match &save.origin
                {
                    crate::workspace::DefaultSaveOrigin::LiveSession =>
                        format!("loaded {} (live save session)", save.path.display()),
                    crate::workspace::DefaultSaveOrigin::Vault { set, revision } =>
                        format!("loaded {} (vault `{set}` revision `{revision}`)", save.path.display()),
                    crate::workspace::DefaultSaveOrigin::LiveRoot =>
                        format!("loaded {} (live save root)", save.path.display()),
                };
                self.save_path = save.path.display().to_string();
                self.load_bytes(&save.path, save.bytes, install_root, label);
            }
            Ok(None) =>
            {
                self.model = None;
                self.error = Some("no default save was found".to_string());
                self.message = None;
            }
            Err(err) =>
            {
                self.model = None;
                self.error = Some(err.to_string());
                self.message = None;
            }
        }
    }

    pub(in crate::ui) fn refresh_after_save_change(&mut self, install_root: &Path)
    {
        if !self.auto_loaded && self.model.is_none() && self.error.is_none()
        {
            return;
        }
        if self.using_default
        {
            self.load_default(install_root);
        }
        else if !self.save_path.trim().is_empty()
        {
            let path = self.save_path.clone();
            self.load(&path, install_root);
        }
    }

    fn load_bytes(&mut self, path_buf: &Path, bytes: Vec<u8>, install_root: &Path, label: String)
    {
        self.installed_root = install_root.to_path_buf();
        self.loaded_path = path_buf.to_path_buf();
        self.loaded_bytes = bytes.clone();
        self.loaded_label = label.clone();
        let catalogs = crate::capabilities::PackageCatalogs::from_platform();
        let codecs = CodecSet::from_catalogs(&catalogs);
        let marks = ManualMarks::default();
        let codec_root = crate::workspace::active_environment_root(install_root);
        let request = crate::capabilities::world_map::model::WorldMapLoadRequest {
            path: path_buf,
            game_root: install_root,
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
                self.tile_textures.clear();
                self.zoom = 1.0;
                self.pan = [0.0, 0.0];
                self.error = None;
                self.message = Some(label);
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

    pub(in crate::ui) fn reload_after_calibration(&mut self)
    {
        if self.loaded_path.as_os_str().is_empty()
        {
            return;
        }
        let path = self.loaded_path.clone();
        let bytes = self.loaded_bytes.clone();
        let root = self.installed_root.clone();
        let label = self.loaded_label.clone();
        let zoom = self.zoom;
        let pan = self.pan;
        self.load_bytes(&path, bytes, &root, label);
        self.zoom = zoom;
        self.pan = pan;
    }

    pub(in crate::ui) fn add_calibration_pair(&mut self, world: [f64; 2], pixel: [f64; 2])
    {
        if self.installed_root.as_os_str().is_empty()
        {
            self.error = Some("load a save before storing map calibration".to_string());
            return;
        }
        let mut pairs = calibration::load(&self.installed_root);
        pairs.push(crate::capabilities::world_map::schema::CalibrationPoint { world, pixel });
        match calibration::store(&self.installed_root, &pairs)
        {
            Ok(_) =>
            {
                self.reload_after_calibration();
                self.message = Some(format!("saved calibration pair; {} pair(s)", pairs.len()));
            }
            Err(err) => self.error = Some(err.to_string()),
        }
    }

    pub(in crate::ui) fn clear_calibration(&mut self)
    {
        if self.installed_root.as_os_str().is_empty()
        {
            self.error = Some("load a save before clearing map calibration".to_string());
            return;
        }
        if let Err(err) = calibration::clear(&self.installed_root)
        {
            self.error = Some(err.to_string());
            return;
        }
        self.reload_after_calibration();
        self.message = Some("cleared user calibration".to_string());
    }

    pub(in crate::ui) fn calibration_pair_count(&self) -> usize
    {
        if self.installed_root.as_os_str().is_empty()
        {
            return 0;
        }
        return calibration::load(&self.installed_root).len();
    }
}

#[cfg(test)]
mod tests
{
    use super::*;

    fn temp_root(name: &str) -> PathBuf
    {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |duration| return duration.as_nanos());
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-map-panel-{name}-{}-{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&root).expect("create map panel fixture");
        return root;
    }

    #[test]
    fn map_panel_saves_and_clears_user_calibration_under_the_game_cache()
    {
        let mut unloaded = MapPanelState::default();
        assert_eq!(unloaded.calibration_pair_count(), 0);
        unloaded.clear_calibration();
        assert!(
            unloaded.error.is_some(),
            "clearing before a save or game root is loaded is refused"
        );
        unloaded.add_calibration_pair([1.0, 2.0], [3.0, 4.0]);
        assert!(
            unloaded.error.is_some(),
            "storing a pair before a save or game root is loaded is refused"
        );

        let root = temp_root("calibration");
        let mut panel = MapPanelState::default();
        panel.installed_root = root.clone();
        assert_eq!(panel.calibration_pair_count(), 0);

        panel.add_calibration_pair([10.0, 20.0], [100.5, 200.25]);
        assert!(panel.error.is_none(), "{:?}", panel.error);
        assert_eq!(panel.calibration_pair_count(), 1);
        assert!(calibration::calibration_path(&root).is_file());
        assert!(
            calibration::calibration_path(&root)
                .starts_with(root.join(".sa-mod-manager").join("cache").join("map"))
        );

        panel.clear_calibration();
        assert!(panel.error.is_none(), "{:?}", panel.error);
        assert_eq!(panel.calibration_pair_count(), 0);
        assert!(!calibration::calibration_path(&root).exists());
        fs::remove_dir_all(&root).expect("remove map panel fixture");
    }
}
