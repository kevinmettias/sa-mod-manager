
impl SanAndreasModUi
{

    pub(super) fn link_artifact_from_ui(&mut self, set: &str, revision: &str)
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

