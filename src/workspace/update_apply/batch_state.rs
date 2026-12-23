//! Durable update-batch states and the transitions a batch may make between them.

use super::{UpdateBatch, AppError};

/// Durable batch states. `rolled-back` is terminal; every other forward
/// transition (including a re-run of a failed rollback) is allowed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum BatchState
{
    Running,
    Applied,
    PartiallyApplied,
    Failed,
    NothingApplied,
    RollbackRunning,
    RolledBack,
    RollbackIncomplete,
}

impl BatchState
{
    pub(super) fn parse(value: &str) -> Option<Self>
    {
        // dispatch-table: allow: persisted update batch state vocabulary
        return match value
        {
            "running" => Some(Self::Running),
            "applied" => Some(Self::Applied),
            "partially-applied" => Some(Self::PartiallyApplied),
            "failed" => Some(Self::Failed),
            "nothing-applied" => Some(Self::NothingApplied),
            "rollback-running" => Some(Self::RollbackRunning),
            "rolled-back" => Some(Self::RolledBack),
            "rollback-incomplete" => Some(Self::RollbackIncomplete),
            _ => None,
        };
    }

    pub(super) fn as_str(self) -> &'static str
    {
        return match self
        {
            Self::Running => "running",
            Self::Applied => "applied",
            Self::PartiallyApplied => "partially-applied",
            Self::Failed => "failed",
            Self::NothingApplied => "nothing-applied",
            Self::RollbackRunning => "rollback-running",
            Self::RolledBack => "rolled-back",
            Self::RollbackIncomplete => "rollback-incomplete",
        };
    }

    pub(super) fn can_transition_to(self, next: Self) -> bool
    {
        return self != Self::RolledBack || next == Self::RolledBack;
    }
}

impl UpdateBatch
{
    /// Move to `next`, refusing to leave the terminal rolled-back state.
    pub(super) fn transition(&mut self, next: BatchState) -> Result<(), AppError>
    {
        if let Some(current) = BatchState::parse(&self.status)
            && !current.can_transition_to(next)
        {
            return Err(AppError::Tool(format!(
                "invalid update-batch transition {} -> {}",
                current.as_str(),
                next.as_str()
            )));
        }
        self.status = next.as_str().to_string();
        return Ok(());
    }
}
