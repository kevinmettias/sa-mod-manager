//! Provider artifacts on save-set revisions: importing a snapshot directory, linking and unlinking artifacts.

use super::super::super::san_andreas_mod_ui::SanAndreasModUi;
use super::{SaveSetRevision, read_save_set_index, Path, unlink_save_artifact, SaveRevisionTarget, SaveArtifactKey, import_save_revision, ImportSaveRevision, link_save_artifact, SaveArtifactLink};

impl SanAndreasModUi
{

    /// Show a save snapshot imported from the Health tab.
    pub(in crate::ui::actions) fn show_save_revision_imported(&mut self, provider: &str, set: &str, revision: &SaveSetRevision)
    {
        self.status = format!(
            "imported {provider} snapshot as revision {} ({} file(s))",
            revision.id, revision.file_count
        );
        self.last_error = None;
        self.save_panel.diff_report = None;
        if let Ok(index) = read_save_set_index(&self.game_root(), set)
        {
            self.save_panel.detail = Some(index);
        }

    }
}

impl SanAndreasModUi
{

    pub(in crate::ui) fn unlink_artifact_from_ui(
        &mut self,
        set: &str,
        revision: &str,
        provider: &str,
        path: &Path,
    )
    {
        match unlink_save_artifact(
            &SaveRevisionTarget {
                game_root: &self.game_root(),
                set,
                revision_id: revision,
            },
            &SaveArtifactKey { provider, path },
        )
        {
            Ok(_) =>
            {
                self.status = format!("unlinked {provider} artifact from {revision}");
                self.last_error = None;
                if let Ok(index) = read_save_set_index(&self.game_root(), set)
                {
                    self.save_panel.detail = Some(index);
                }
            }
            Err(err) => self.record_error(err),
        }
    }
}

impl SanAndreasModUi
{

    pub(in crate::ui) fn import_snapshot_from_ui(&mut self, set: &str)
    {
        let provider = self.inputs.artifact_provider.trim().to_string();
        if provider.is_empty()
        {
            self.status = "enter a provider (for example input-lab or emulator)".to_string();
            return;
        }
        let Some(directory) = rfd::FileDialog::new()
            .set_title("Import snapshot directory")
            .pick_folder()
        else {
            return;
        };
        let format = self.inputs.artifact_format.trim();
        let format = (!format.is_empty()).then_some(format);
        match import_save_revision(ImportSaveRevision {
            game_root: &self.game_root(),
            save_set: set,
            source_root: &directory,
            reason: "imported from the Health tab",
            source_label: &provider,
            label: None,
            tags: &[],
            provider: Some(&provider),
            format,
            make_active: true,
        })
        {
            Ok(revision)=> self.show_save_revision_imported(&provider, set, &revision),
            Err(err) => self.record_error(err),
        }
    }
}

impl SanAndreasModUi
{

    pub(in crate::ui) fn link_artifact_from_ui(&mut self, set: &str, revision: &str)
    {
        let provider = self.inputs.artifact_provider.trim().to_string();
        if provider.is_empty()
        {
            self.status = "enter an artifact provider (for example input-lab)".to_string();
            return;
        }
        let Some(path) = rfd::FileDialog::new()
            .set_title("Link experiment artifact")
            .pick_file()
        else {
            return;
        };
        let format = self.inputs.artifact_format.trim();
        let format = (!format.is_empty()).then_some(format);
        match link_save_artifact(
            &SaveRevisionTarget {
                game_root: &self.game_root(),
                set,
                revision_id: revision,
            },
            &SaveArtifactLink {
                provider: &provider,
                format,
                path: &path,
            },
        )
        {
            Ok(artifact) =>
            {
                self.status = format!(
                    "linked {} artifact to {revision} ({})",
                    artifact.provider, artifact.sha256
                );
                self.last_error = None;
                if let Ok(index) = read_save_set_index(&self.game_root(), set)
                {
                    self.save_panel.detail = Some(index);
                }
            }
            Err(err) => self.record_error(err),
        }
    }
}
