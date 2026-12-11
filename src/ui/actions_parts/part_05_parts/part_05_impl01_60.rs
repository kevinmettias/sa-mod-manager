
impl SanAndreasModUi
{

    pub(super) fn import_snapshot_from_ui(&mut self, set: &str)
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

