
impl SanAndreasModUi
{

    /// Take one setting from the previewed losing provider immediately.
    pub(super) fn take_preset_setting(&mut self, identity: &str)
    {
        self.mix_preset_selectors(&[identity.to_string()]);
    }
}

