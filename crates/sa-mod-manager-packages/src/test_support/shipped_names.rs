//! Names the shipped packages give their components, categories and shapes.
//!
//! Only tests that load those packages write one down. The program meets such a
//! name in package data and never in its own code.

use crate::model::{Component, ContentCategory, PackageShape};

impl Component
{
    pub const MODLOADER: Self = Self::named("modloader");
    pub const MODLOADER_CONTENT: Self = Self::named("modloader-content");
    pub const CLEO: Self = Self::named("cleo");
    pub const CLEO_TEXT: Self = Self::named("cleo-text");
    pub const CLEO_PLUGIN: Self = Self::named("cleo-plugin");
    pub const CLEO_MODULES: Self = Self::named("cleo-module");
    pub const CLEO_SAVES: Self = Self::named("cleo-save");
    pub const ASI: Self = Self::named("asi");
    pub const SCRIPTS: Self = Self::named("scripts");
    pub const IMG_REPLACEMENT: Self = Self::named("img-replacement");
    pub const SCRIPT_DATA: Self = Self::named("script-data");
}

#[allow(non_upper_case_globals)]
impl ContentCategory
{
    pub const ModLoader: Self = Self::named("modloader");
    pub const Cleo: Self = Self::named("cleo");
    pub const Asi: Self = Self::named("asi");
    pub const Text: Self = Self::named("text");
    pub const Data: Self = Self::named("data");
}

#[allow(non_upper_case_globals)]
impl PackageShape
{
    pub const CleoPackage: Self = Self::named("cleo-package");
    pub const WrapperFolder: Self = Self::named("wrapper-folder");
    pub const Mixed: Self = Self::named("mixed");
    pub const ModLoaderArchiveRoot: Self = Self::named("modloader-archive-root");
    pub const ImgPack: Self = Self::named("img-pack");
}
