use crate::prelude::*;

mod patch_map;
mod add_profile_patch;
mod patch_preview;
mod import_export;
mod clearing;

pub(crate) use self::patch_map::{list_profile_patches, profile_patch_key, profile_patch_operations};
use self::patch_map::read_profile;
pub(crate) use self::add_profile_patch::{AddProfilePatch, add_profile_patch};
pub(crate) use self::patch_preview::{PatchPreview, preview_profile_patch};
pub(crate) use self::import_export::{
    PatchMerge, export_profile_patches, import_profile_patches, merge_patch_document,
};
pub(crate) use self::clearing::clear_profile_patches;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod run_base_tests;
