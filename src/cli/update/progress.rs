//! The text progress printer `update all` and `update apply` report through.

use super::UpdateApplyProgress;

pub(in crate::cli) const PROGRESS_PERCENT: u64 = 100;

pub(in crate::cli) const PROGRESS_DECILE: u64 = 10;

/// A text progress printer: one line per stage change and per 10% of a
/// download. JSON output stays clean.
pub(in crate::cli) fn update_progress_printer(json: bool) -> impl Fn(UpdateApplyProgress)
{
    // the counter is only touched inside this closure and never re-entered, so a runtime cell is a local guarantee
    let last_decile = std::cell::Cell::new(u64::MAX);
    // the string is only borrowed inside this closure and never re-entered, so a runtime cell is a local guarantee
    let last_stage = std::cell::RefCell::new(String::new());
    return move |progress: UpdateApplyProgress| {
        if json
        {
            return;
        }
        if let Some(total) = progress.total
        {
            let percent = progress
                .received
                .saturating_mul(PROGRESS_PERCENT)
                .checked_div(total)
                .unwrap_or(PROGRESS_PERCENT);
            if percent / PROGRESS_DECILE != last_decile.get() / PROGRESS_DECILE
            {
                last_decile.set(percent);
                last_stage.borrow_mut().clone_from(&progress.stage);
                println!("progress: {} ({}%)", progress.stage, percent);
            }
        }
        else if *last_stage.borrow() != progress.stage
        {
            last_stage.borrow_mut().clone_from(&progress.stage);
            last_decile.set(u64::MAX);
            println!("progress: {}", progress.stage);
        }
    };
}
