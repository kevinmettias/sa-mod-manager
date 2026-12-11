
impl SanAndreasModUi
{

    pub(super) fn set_mod_note(&mut self, mod_id: &str, note: String)
    {
        self.mod_meta.entry(mod_id.to_string()).or_default().note = note;
        self.persist_mod_meta();
    }
}

