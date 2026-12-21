use crate::prelude::*;

pub(crate) struct InfrastructureItem
{
    pub(crate) label: String,
    pub(crate) path: PathBuf,
    pub(crate) present: bool,
    pub(crate) is_game_executable: bool,
}
