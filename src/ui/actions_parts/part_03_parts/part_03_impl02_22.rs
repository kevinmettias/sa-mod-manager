
impl SanAndreasModUi
{

    fn profile_patches_removed(&mut self, profile: &str, target: &str, removed: usize)
    {
        self.inputs.patch.target = target.to_string();
        self.last_error = None;
        self.status = format!("{profile}: removed {removed} patch op(s) for {target}");
        self.refresh();
    }
}

