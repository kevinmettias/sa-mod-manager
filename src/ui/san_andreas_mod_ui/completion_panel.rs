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
    source: Option<CompletionSource>,
}

impl CompletionPanelState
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
                self.source = None;
                self.report = None;
                self.error = Some(format!("read save file {}: {err}", path_buf.display()));
                self.message = None;
                return;
            }
        };
        let codecs = CodecSet::new();
        let codec_root = crate::workspace::active_environment_root(install_root);
        match load_progress_for_save(&path_buf, &bytes, &codecs, &codec_root)
        {
            Ok(Some((annotated, progress))) =>
            {
                let report = evaluate_progress(&progress, &annotated, &self.marks);
                self.source = Some(CompletionSource { annotated, progress });
                self.report = Some(report);
                self.error = None;
                self.message = Some(format!("loaded {trimmed}"));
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
