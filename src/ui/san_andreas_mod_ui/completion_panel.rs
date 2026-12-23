//! The Completion panel's state: the loaded save's report and manual marks
//! for items the save does not record, kept apart from save-derived state.

use super::{Path, PathBuf, fs};
use crate::adapter_codecs::CodecSet;
use crate::capabilities::AnnotatedLayout;
use crate::capabilities::progress::{
    ManualMarks, ProgressLayout, ProgressReport, evaluate_progress, load_progress_for_save,
};

struct CompletionSource
{
    annotated: AnnotatedLayout,
    progress: ProgressLayout,
}

#[derive(Default)]
pub(in crate::ui) struct CompletionPanelState
{
    pub(in crate::ui) save_path: String,
    pub(in crate::ui) report: Option<ProgressReport>,
    pub(in crate::ui) marks: ManualMarks,
    pub(in crate::ui) error: Option<String>,
    pub(in crate::ui) message: Option<String>,
    auto_loaded: bool,
    using_default: bool,
    source: Option<CompletionSource>,
}

impl CompletionPanelState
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
                self.source = None;
                self.report = None;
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
                self.source = None;
                self.report = None;
                self.error = Some("no default save was found".to_string());
                self.message = None;
            }
            Err(err) =>
            {
                self.source = None;
                self.report = None;
                self.error = Some(err.to_string());
                self.message = None;
            }
        }
    }

    pub(in crate::ui) fn refresh_after_save_change(&mut self, install_root: &Path)
    {
        if !self.auto_loaded && self.report.is_none() && self.error.is_none()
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

    pub(in crate::ui) fn loaded_source(&self) -> Option<&str>
    {
        return self.message.as_deref();
    }

    fn load_bytes(&mut self, path_buf: &Path, bytes: Vec<u8>, install_root: &Path, label: String)
    {
        let catalogs = crate::capabilities::PackageCatalogs::from_platform();
        let codecs = CodecSet::from_catalogs(&catalogs);
        let codec_root = crate::workspace::active_environment_root(install_root);
        match load_progress_for_save(path_buf, &bytes, &codecs, &codec_root)
        {
            Ok(Some((annotated, progress))) =>
            {
                let report = evaluate_progress(&progress, &annotated, &self.marks);
                self.source = Some(CompletionSource { annotated, progress });
                self.report = Some(report);
                self.error = None;
                self.message = Some(label);
            }
            Ok(None) =>
            {
                self.source = None;
                self.report = None;
                self.error = Some(format!(
                    "no loaded package save layout matches {}",
                    path_buf.display()
                ));
                self.message = None;
            }
            Err(err) =>
            {
                self.source = None;
                self.report = None;
                self.error = Some(err.to_string());
                self.message = None;
            }
        }
    }

    pub(in crate::ui) fn mark(&mut self, category: &str, item: &str, done: bool)
    {
        self.marks.mark(category, item, done);
        if let Some(source) = &self.source
        {
            self.report = Some(evaluate_progress(
                &source.progress,
                &source.annotated,
                &self.marks,
            ));
        }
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
            "sa-mod-manager-completion-panel-{name}-{}-{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&root).expect("create completion panel fixture");
        return root;
    }

    #[test]
    fn completion_panel_loads_the_package_fixture_report()
    {
        let root = temp_root("gta-sa");
        let save = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("packages")
            .join("gta-sa")
            .join("fixtures")
            .join("progress_fixture.b");
        let mut panel = CompletionPanelState::default();
        panel.load(&save.display().to_string(), &root);
        assert!(panel.error.is_none(), "{:?}", panel.error);
        let report = panel.report.as_ref().expect("package progress report");
        assert_eq!(report.categories.len(), 5);
        let category = |id: &str| {
            return report
                .categories
                .iter()
                .find(|category| return category.id == id)
                .expect("category present");
        };
        assert_eq!(category("snapshots").count, Some(12));
        assert_eq!(category("horseshoes").count, Some(7));
        assert_eq!(category("tags").done, 3);
        assert_eq!(category("unique_stunt_jumps").done, 2);
        assert!(report.game_percent.is_some());
        assert!(panel.loaded_source().is_some_and(|label| return label.contains("loaded")));
        fs::remove_dir_all(&root).expect("remove completion panel fixture");
    }
}
