//! Launch strategy: how a game is started, selected by the variant's
//! `StrategySelection.launch` id.

#[cfg(test)]
use crate::game::GameAdapterId;

/// The launch policy a variant's `StrategySelection.launch` names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LaunchStrategy
{
    /// Start the variant's resolved executable directly.
    Exe,
}

impl LaunchStrategy
{
    pub(crate) const ALL: [LaunchStrategy; 1] = [LaunchStrategy::Exe];

    pub(crate) fn id(self) -> &'static str
    {
        return match self
        {
            LaunchStrategy::Exe => "exe",
        };
    }

    pub(crate) fn from_id(id: &str) -> Option<Self>
    {
        return Self::ALL.into_iter().find(|strategy| strategy.id() == id);
    }
}

#[cfg(test)]
impl GameAdapterId
{
    /// The launch strategy this adapter's selected
    /// `StrategySelection.launch` names.
    pub(crate) fn launch_strategy(self) -> LaunchStrategy
    {
        let selected = self.strategy_selection().launch;
        return LaunchStrategy::from_id(&selected).unwrap_or_else(|| {
            crate::logging::log_warn!(
                "adapter {} selects unknown launch strategy `{selected}`; using `exe`",
                self.as_str()
            );
            return LaunchStrategy::Exe;
        });
    }
}
