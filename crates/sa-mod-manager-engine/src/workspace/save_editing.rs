//! Reading and editing a save by the layout its package declares: which layout
//! fits, what a field shows, changing fields and marking checklist items.

pub mod beside;
pub mod change_plan;
pub(crate) mod codec_edit;
pub mod display;
pub mod edit;
pub mod marks;
pub mod route;
pub mod running_session;
mod settling;
pub mod taking_back;
