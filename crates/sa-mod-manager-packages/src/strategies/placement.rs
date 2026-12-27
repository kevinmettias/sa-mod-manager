//! How the files of a mod find their folder in a game.

#[derive(Clone, Debug, PartialEq, Eq)]
// strategy-selection-type: PlacementStrategy
pub enum PlacementStrategy
{
    DestinationMap,
    Custom(String),
}

impl PlacementStrategy
{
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
