
impl SanAndreasModUi
{

    /// Show a created profile and select it.
    fn show_profile_created(&mut self, name: String, variant_id: &str)
    {
        self.last_error = None;
        self.status = format!("created profile {name} bound to variant {variant_id}");
        self.inputs.profiles.new.clear();
        self.inputs.variant = variant_id.to_string();
        self.selected_profile = name;
        self.refresh();
    
    }
}

