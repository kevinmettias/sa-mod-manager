use crate::prelude::*;

pub struct InfrastructureItem
{
    pub label: String,
    pub path: PathBuf,
    pub present: bool,
    pub is_game_executable: bool,
}
