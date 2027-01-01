//! Where a world is read from: the module of the game's package, which reads the files of
//! one install.

use std::path::{Path, PathBuf};

use sa_mod_manager_content_identity::sha256_file;
use sa_mod_manager_plugin_contract::CodecOperation;
use sa_mod_manager_world_scene::{PackedTexture, Shape, World};

use crate::adapter_codecs::CodecSet;
use crate::prelude::AppError;

/// What is asked for by names comes back in their order; `None` when the files have none.
pub(super) trait WorldFiles: Send + Sync
{
    fn world(&self) -> Result<Option<World>, AppError>;
    /// Triangles that are smaller than `least` can be left out.
    fn shapes(&self, names: &[&str], least: f32) -> Result<Option<Vec<Shape>>, AppError>;
    /// Sizes with a side longer than `longest` can be left out.
    fn textures(&self, names: &[&str], longest: Option<u32>) -> Result<Option<Vec<Vec<PackedTexture>>>, AppError>;
}

pub(super) struct PackageWorld
{
    codecs: CodecSet,
    codec: String,
    install_root: PathBuf,
}

impl PackageWorld
{
    pub(super) fn new(codecs: CodecSet, codec: &str, install_root: &Path) -> Self
    {
        return Self { codecs, codec: codec.to_string(), install_root: install_root.to_path_buf() };
    }

    /// Another text when the files or the module that reads them are others.
    pub(super) fn identity(&self) -> Result<String, AppError>
    {
        let files = self.codecs.source_identity(&self.codec, &self.install_root, None, None)?;
        let files = files.ok_or_else(|| return AppError::Usage(format!("codec `{}` finds no world in this install", self.codec)))?;
        let module = self.codecs.find(&self.codec, CodecOperation::World, &self.install_root).map(|codec| return sha256_file(codec.module)).transpose()?;
        return Ok(format!("{files} {module:?}"));
    }
}

impl WorldFiles for PackageWorld
{
    fn world(&self) -> Result<Option<World>, AppError>
    {
        return self.codecs.world(&self.codec, &self.install_root);
    }

    fn shapes(&self, names: &[&str], least: f32) -> Result<Option<Vec<Shape>>, AppError>
    {
        return self.codecs.world_shapes(&self.codec, &self.install_root, (names, least));
    }

    fn textures(&self, names: &[&str], longest: Option<u32>) -> Result<Option<Vec<Vec<PackedTexture>>>, AppError>
    {
        return self.codecs.world_textures(&self.codec, &self.install_root, (names, longest));
    }
}
