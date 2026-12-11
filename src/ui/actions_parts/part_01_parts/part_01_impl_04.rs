
impl SanAndreasModUi
{

    /// Persist the Overview tab's name/summary/description overrides. Empty
    /// fields fall back to the provider/local metadata.
    pub(super) fn set_mod_presentation(
        &mut self,
        mod_id: &str,
        display_name: String,
        summary: String,
        description: String,
    )
    {
        match set_mod_display_override(
            &self.game_root(),
            mod_id,
            ModDisplayOverride {
                display_name: Some(display_name.as_str()),
                author: None,
                summary: Some(summary.as_str()),
                description: Some(description.as_str()),
                thumbnail: None,
                clear: false,
            },
        )
        {
            Ok(()) =>
            {
                self.status = format!("updated presentation for {mod_id}");
                if let Err(err) = self.reload_state()
                {
                    self.record_error(err);
                }
            }
            Err(err) => self.record_error(err),
        }
    }
}

