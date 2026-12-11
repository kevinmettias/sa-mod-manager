
impl SanAndreasModUi
{

    pub(super) fn create_save_set_from_live(&mut self)
    {
        let name = self.inputs.save.new_set.trim().to_string();
        if name.is_empty()
        {
            self.status = "enter a name for the new save set".to_string();
            return;
        }
        let profile = self.selected_profile.clone();
        let (roots, _adapter) = match self.resolve_save_roots_for_ui(&profile)
        {
            Ok(resolved) => resolved,
            Err(err) =>
            {
                self.record_error(err);
                return;
            }
        };
        let sources: Vec<SaveRootSource<'_>> = roots
            .iter()
            .map(|(label, path)| SaveRootSource {
                label: label.as_str(),
                path: path.as_path(),
            })
            .collect();
        match create_save_set(
            &self.game_root(),
            &name,
            None,
            NewSaveSetSource::Live(&sources),
        )
        {
            Ok(created)=> self.show_save_set_created(&created),
            Err(err) => self.record_error(err),
        }
    }
}

