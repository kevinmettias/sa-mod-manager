
impl SanAndreasModUi
{

    /// Set (or clear, with `None`) a mod's color label and persist.
    pub(super) fn set_mod_color(&mut self, mod_id: &str, color: Option<String>)
    {
        self.mod_meta.entry(mod_id.to_string()).or_default().color = color;
        self.persist_mod_meta();
    }
}

