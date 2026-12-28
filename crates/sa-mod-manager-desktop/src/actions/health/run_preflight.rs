//! Previewing a run plan, creating and checking the baseline, and the profile preflight.

use super::super::super::window::ManagerWindow;
use super::{BaselineDiff, collect_run_plan, acquire_run_lock, create_baseline, diff_baseline, preflight_profile, ForceMode};

pub(in crate::actions) const PATH_LIST_LIMIT: usize = 10;

/// Whether a letter next to an id makes it a part of a longer one.
fn goes_on(letter: Option<char>) -> bool
{
    return letter.is_some_and(|letter| return letter.is_alphanumeric() || letter == '_' || letter == '-');
}

/// What a check told, with the title of each mod for its id. A command keeps the id: it
/// stands between backticks.
fn with_titles(told: &str, names: &[[String; 2]]) -> String
{
    let parts = told.split('`').enumerate().map(|(index, part)| {
        let mut words = part.to_string();
        if index % 2 == 1
        {
            return words;
        }
        for [id, title] in names
        {
            let found: Vec<usize> = words.match_indices(id.as_str()).map(|(at, _)| return at).collect();
            for at in found.into_iter().rev()
            {
                let Some((before, rest)) = words.split_at_checked(at) else
                {
                    continue;
                };
                let Some(after) = rest.strip_prefix(id.as_str()) else
                {
                    continue;
                };
                if !goes_on(before.chars().next_back()) && !goes_on(after.chars().next())
                {
                    words = format!("{before}{title}{after}");
                }
            }
        }
        return words;
    });
    return parts.collect::<Vec<String>>().join("`");
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn a_check_names_the_mods_by_their_titles_but_keeps_the_commands()
    {
        let names = [["birds-v1.2".to_string(), "Birds".to_string()], ["birds".to_string(), "Old Birds".to_string()]];
        let told = with_titles("birds-v1.2 needs birds; `mod info birds` tells more of birds-too", &names);
        assert_eq!(told, "Birds needs Old Birds; `mod info birds` tells more of birds-too");
        assert_eq!(with_titles("nothing to name", &names), "nothing to name");
    }
}

impl ManagerWindow
{

    /// Summarize the baseline difference, listing the first changed and missing paths.
    pub(in crate::actions) fn show_baseline_diff(&mut self, diff: &BaselineDiff)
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

impl ManagerWindow
{

    pub(crate) fn preview_run_plan(&mut self)
    {
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match collect_run_plan(&game_root, &profile)
        {
            Ok(plan) =>
            {
                self.last_error = None;
                self.summaries.run_plan = Some(plan);
            }
            Err(err) => self.record_error(err),
        }
    }
}

impl ManagerWindow
{

    pub(crate) fn create_baseline_now(&mut self)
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

impl ManagerWindow
{

    pub(crate) fn check_baseline_now(&mut self)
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

impl ManagerWindow
{

    pub(crate) fn check_preflight(&mut self)
    {
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match preflight_profile(&game_root, &profile, ForceMode::Unforced)
        {
            Ok(mut outcome) =>
            {
                self.last_error = None;
                let mut names: Vec<[String; 2]> = self.state.mods.iter().map(|item| return [item.config.id.clone(), self.title_of_mod(&item.config.id)]).collect();
                // The longest first: an id can be the start of another one.
                names.sort_by_key(|[id, _]| return std::cmp::Reverse(id.len()));
                for told in outcome.blockers.iter_mut().chain(&mut outcome.warnings)
                {
                    *told = with_titles(told, &names);
                }
                self.summaries.preflight = Some(outcome);
            }
            Err(err) => {
                self.summaries.preflight = None;
                self.record_error(err);
            }
        }
    }
}
