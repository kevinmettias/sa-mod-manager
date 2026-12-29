use crate::prelude::*;

mod patch_map;
mod add_profile_patch;
mod patch_preview;
mod import_export;
mod clearing;

pub use self::patch_map::list_profile_patches;
pub(crate) use self::patch_map::{profile_patch_key, profile_patch_operations};
use self::patch_map::read_profile;
pub use self::add_profile_patch::{AddProfilePatch, add_profile_patch, add_profile_patch_operations};
pub use self::patch_preview::{PatchPreview, preview_profile_patch};
pub use self::import_export::{PatchMerge, export_profile_patches, import_profile_patches};
pub use self::import_export::merge_patch_document;
pub use self::clearing::clear_profile_patches;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod run_base_tests;
