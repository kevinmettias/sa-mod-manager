//! Previewing a run plan, creating and checking the baseline, and the profile preflight.

use super::super::super::san_andreas_mod_ui::SanAndreasModUi;
use super::{RunPlan, human_bytes, BaselineDiff, PreflightOutcome, collect_run_plan, acquire_run_lock, create_baseline, diff_baseline, preflight_profile, ForceMode};

pub(in crate::ui::actions) const PATH_LIST_LIMIT: usize = 10;

impl SanAndreasModUi
{

    /// Summarize the files a run would copy and what it would overwrite.
    pub(in crate::ui::actions) fn show_run_plan(&mut self, plan: &RunPlan)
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

impl SanAndreasModUi
{

    /// Summarize the baseline difference, listing the first changed and missing paths.
    pub(in crate::ui::actions) fn show_baseline_diff(&mut self, diff: &BaselineDiff)
    {
        self.last_error = None;
        let mut text = format!(
            "baseline: {} unchanged, {} changed, {} missing",
            diff.unchanged,
            diff.changed.len(),
            diff.missing.len()
        );
        for path in diff.changed.iter().take(PATH_LIST_LIMIT)
        {
            text.push_str(&format!("\nchanged {path}"));
        }
        for path in diff.missing.iter().take(PATH_LIST_LIMIT)
        {
            text.push_str(&format!("\nmissing {path}"));
        }
        self.summaries.baseline = Some(text);

    }
}

impl SanAndreasModUi
{

    /// Summarize a profile preflight for the health panel.
    pub(in crate::ui::actions) fn show_preflight(&mut self, profile: &str, outcome: &PreflightOutcome)
    {
        let blocked = outcome.is_blocked();
        let mut text = if outcome.blockers.is_empty()
        {
            if outcome.warnings.is_empty()
            {
                format!("preflight clear for `{profile}`")
            }
            else
            {
                format!(
                    "preflight clear for `{profile}` ({} warning(s))",
                    outcome.warnings.len()
                )
            }
        }
        else
        {
            format!("{} blocker(s) for `{profile}`", outcome.blockers.len())
        };
        for blocker in &outcome.blockers
        {
            text.push_str("\n- ");
            text.push_str(blocker);
        }
        for warning in &outcome.warnings
        {
            text.push_str("\nwarning: ");
            text.push_str(warning);
        }
        self.last_error = None;
        self.preflight_blocked = blocked;
        self.summaries.preflight = Some(text);

    }
}

impl SanAndreasModUi
{

    pub(in crate::ui) fn preview_run_plan(&mut self)
    {
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match collect_run_plan(&game_root, &profile)
        {
            Ok(plan)=> self.show_run_plan(&plan),
            Err(err) => self.record_error(err),
        }
    }
}

impl SanAndreasModUi
{

    pub(in crate::ui) fn create_baseline_now(&mut self)
    {
        let game_root = self.game_root();
        let result = acquire_run_lock(&game_root)
            .and_then(|_lock| create_baseline(&game_root));
        match result
        {
            Ok((path, count)) => {
                self.last_error = None;
                self.summaries.baseline =
                    Some(format!("baseline captured: {count} file(s) ({})", path.display()));
                self.status = "baseline captured".to_string();
            }
            Err(err) => self.record_error(err),
        }
    }
}

impl SanAndreasModUi
{

    pub(in crate::ui) fn check_baseline_now(&mut self)
    {
        let game_root = self.game_root();
        let result = acquire_run_lock(&game_root)
            .and_then(|_lock| diff_baseline(&game_root));
        match result
        {
            Ok(Some(diff))=> self.show_baseline_diff(&diff),
            Ok(None) => {
                self.summaries.baseline = Some("no baseline yet".to_string());
            }
            Err(err) => self.record_error(err),
        }
    }
}

impl SanAndreasModUi
{

    pub(in crate::ui) fn check_preflight(&mut self)
    {
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match preflight_profile(&game_root, &profile, ForceMode::Unforced)
        {
            Ok(outcome)=> self.show_preflight(&profile, &outcome),
            Err(err) => {
                self.summaries.preflight = None;
                self.preflight_blocked = false;
                self.record_error(err);
            }
        }
    }
}
