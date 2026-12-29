//! Changing the running game so that it can be taken back.

use crate::prelude::AppError;
use sa_mod_manager_live_memory::recording::{Recording, TakenBack};
use sa_mod_manager_live_memory::space::Space;
use sa_mod_manager_live_memory::system::pause::StandStill;
use sa_mod_manager_live_memory::things::Things;
use super::GameMemory;
use super::kept::{keep_steps, kept_steps};

/// So many changes can be taken back, one after the other.
const MOST_STEPS: usize = 50;

impl GameMemory
{
    /// Do what writes to the game, and note what was there before. `what` is said when it is taken back.
    pub fn change<Done>(&self, what: &str, write: impl FnOnce(&dyn Space) -> Result<Done, AppError>) -> Result<Done, AppError>
    {
        let recording = Recording::of(&self.program);
        let done = write(&recording);
        let step = recording.step(what);
        if !step.written.is_empty()
        {
            // Also of a change that stopped half way: what it wrote is there.
            let mut steps = kept_steps(&self.game_root, self.run);
            steps.push(step);
            let too_many = steps.len().saturating_sub(MOST_STEPS);
            steps.drain(..too_many);
            keep_steps(&self.game_root, self.run, steps)?;
        }
        return done;
    }

    /// Put the person who plays beside one thing of a list, all at once and as one change.
    pub fn go_beside(&self, things: &Things, slot: u64) -> Result<(), AppError>
    {
        /// So far beside it nobody stands in a car.
        const BESIDE: f64 = 3.0;
        let still = StandStill::of(&self.program).map_err(AppError::Usage)?;
        let gone = self.change(&format!("go to one of {}", things.name), |program| return things.go_to(program, slot, BESIDE).map_err(AppError::Usage));
        drop(still);
        return gone;
    }

    /// What the last change was that can be taken back.
    #[must_use]
    pub fn last_change(&self) -> Option<String>
    {
        return kept_steps(&self.game_root, self.run).pop().map(|step| return step.what);
    }

    /// Take the last change back. Where the game has written since, its own value stays, unless `is_forced`. When that
    /// is everywhere, the change is still there to be taken back.
    pub fn take_back(&self, is_forced: bool) -> Result<(String, TakenBack), AppError>
    {
        let mut steps = kept_steps(&self.game_root, self.run);
        let step = steps.pop().ok_or_else(|| return AppError::Usage("nothing was changed in this run of the game, or all of it was taken back".to_string()))?;
        let taken = step.take_back(&self.program, is_forced).map_err(AppError::Usage)?;
        if taken.restored > 0
        {
            keep_steps(&self.game_root, self.run, steps)?;
        }
        return Ok((step.what, taken));
    }

    /// Leave the last change as it is, and have the one before it be the next to be taken back.
    pub fn forget_last_change(&self) -> Result<(), AppError>
    {
        let mut steps = kept_steps(&self.game_root, self.run);
        steps.pop();
        return keep_steps(&self.game_root, self.run, steps);
    }
}
