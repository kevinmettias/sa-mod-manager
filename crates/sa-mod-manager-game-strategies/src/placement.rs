//! Placement strategy: how a run resolves a target kind to a destination
//! folder, selected by the variant's `StrategySelection.placement` id.

/// The placement policy a variant's `StrategySelection.placement` names.
/// Built-in strategies are host-executed; `Custom` names a strategy a package
/// contributes through its `strategies.toml` and plugin operations.
#[derive(Clone, Debug, PartialEq, Eq)]
// strategy-selection-type: PlacementStrategy
pub enum PlacementStrategy
{
    /// Route each content kind through the package's destination map and
    /// overlay rules.
    DestinationMap,
    /// A package-contributed placement strategy executed by a plugin.
    Custom(String),
}

impl PlacementStrategy
{
    /// The built-in strategies; `Custom` ids come from package data.
    pub const ALL: [PlacementStrategy; 1] = [PlacementStrategy::DestinationMap];

    pub fn id(&self) -> &str
    {
        return match self
        {
            PlacementStrategy::DestinationMap => "destination-map",
            PlacementStrategy::Custom(id) => id.as_str(),
        };
    }

    pub fn from_id(id: &str) -> Option<Self>
    {
        return Self::ALL.iter().find(|strategy| strategy.id() == id).cloned();
    }
}
