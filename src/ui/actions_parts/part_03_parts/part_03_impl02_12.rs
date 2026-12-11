
impl SanAndreasModUi
{

    /// Record the form's chosen settings from the losing provider as profile
    /// patches (an empty selector list takes every shared differing setting).
    pub(super) fn mix_preset_from_inputs(&mut self)
    {
        let selectors: Vec<String> = self
            .inputs
            .preset
            .only
            .split(',')
            .map(str::trim)
            .filter(|selector| !selector.is_empty())
            .map(str::to_string)
            .collect();
        self.mix_preset_selectors(&selectors);
    }
}

