
impl SanAndreasModUi
{

    /// Summarize the files a run would copy and what it would overwrite.
    fn show_run_plan(&mut self, plan: &RunPlan)
    {
        let mut text = format!(
            "{} file(s), {} across {} root(s)",
            plan.files.total,
            human_bytes(plan.total_bytes),
            plan.roots.len()
        );
        if !plan.overwrites.is_empty()
        {
            text.push_str(&format!(
                "\n{} destination(s) are overwritten by later load order",
                plan.overwrites.len()
            ));
        }
        if !plan.missing_sources.is_empty()
        {
            text.push_str(&format!(
                "\n{} missing source(s)",
                plan.missing_sources.len()
            ));
        }
        if plan.files.skipped > 0 || plan.files.suppressed > 0
        {
            text.push_str(&format!(
                "\nnot copied: {} file(s) by skip_files pattern(s), {} by winner override(s)",
                plan.files.skipped, plan.files.suppressed
            ));
        }
        if plan.files.already_present > 0
        {
            text.push_str(&format!(
                "\nalready in place: {} file(s) from adopted identity root(s)",
                plan.files.already_present
            ));
        }
        if !plan.option_choices.is_empty()
        {
            text.push_str(&format!(
                "\n{} mod(s) offer option groups; their content is included only when chosen at import",
                plan.option_choices.len()
            ));
        }
        self.last_error = None;
        self.summaries.run_plan = Some(text);
    
    }
}

