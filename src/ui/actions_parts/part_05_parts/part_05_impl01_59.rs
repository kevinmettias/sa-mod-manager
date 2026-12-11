
impl SanAndreasModUi
{

    pub(super) fn unlink_artifact_from_ui(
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

