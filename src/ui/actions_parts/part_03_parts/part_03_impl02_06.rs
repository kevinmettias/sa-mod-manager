
impl SanAndreasModUi
{

    fn profile_patch_added(&mut self, profile: &str, operation: &str, target: &str)
    {
        self.inputs.patch.match_text.clear();
        self.inputs.patch.line.clear();
        self.inputs.patch.key.clear();
        self.inputs.patch.value.clear();
        self.inputs.patch.section.clear();
        self.last_error = None;
        self.status = format!("{profile}: added {operation} patch for {target}");
        self.refresh();
    }
}

