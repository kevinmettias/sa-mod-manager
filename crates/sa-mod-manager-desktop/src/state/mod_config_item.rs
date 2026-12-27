use crate::prelude::*;

#[derive(Clone)]
pub(crate) struct ModConfigItem
{
    pub path: PathBuf,
    pub config: ModConfigJson,
    pub(crate) in_selected_profile: bool,
}
