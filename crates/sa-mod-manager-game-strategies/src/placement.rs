//! Placement strategy: how a run resolves a target kind to a destination
//! folder, selected by the variant's `StrategySelection.placement` id.

/// The placement policy a variant's `StrategySelection.placement` names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
// strategy-selection-type: PlacementStrategy
pub enum PlacementStrategy
{
    /// Route each content kind through the package's destination map and
    /// overlay rules.
    DestinationMap,
}

impl PlacementStrategy
{
    pub const ALL: [PlacementStrategy; 1] = [PlacementStrategy::DestinationMap];

    pub fn id(self) -> &'static str
    {
        return match self
        {
            PlacementStrategy::DestinationMap => "destination-map",
        };
    }

    pub fn from_id(id: &str) -> Option<Self>
    {
        return Self::ALL.into_iter().find(|strategy| strategy.id() == id);
    }
}
