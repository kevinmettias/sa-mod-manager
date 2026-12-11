
impl SanAndreasModUi
{

    pub(super) fn reconstruct_from_save_input(&mut self)
    {
        let typed = self.inputs.save.query.trim().to_string();
        let query = if typed.is_empty() {
            self.save_panel.files
                .first()
                .map(|save| save.path.clone())
                .unwrap_or_default()
        } else {
            typed
        };
        if query.is_empty()
        {
            self.status = "enter a save path or name to reconstruct".to_string();
            return;
        }
        let roots = crate::settings::default_mod_roots();
        if roots.is_empty()
        {
            self.status = "no mod roots configured; set mod_roots in the config".to_string();
            return;
        }
        let game_root = self.game_root();
        match reconstruct_save(&game_root, &query, &roots)
        {
            Ok(reconstruction)=> self.show_reconstruction(&reconstruction),
            Err(err) => {
                self.summaries.reconstruction = None;
                self.record_error(err);
            }
        }
    }
}

