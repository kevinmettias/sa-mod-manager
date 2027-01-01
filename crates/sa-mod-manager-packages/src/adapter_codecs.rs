//! The codecs a package may use, and asking them.
//!
//! A codec reads one of a game's own file formats: its map, its texts, its
//! encrypted saves. It is code of the package that declares it, run in the
//! sandbox, and it answers for the packages that depend on that one too. There
//! is no list of codecs for the whole program, so packages of different games
//! cannot get in each other's way.

mod sandbox;

use crate::package_store::{CodecSpec, ExternalPluginSpec, LoadedPackage, PackageSet};
use crate::world_map::drawing::MapDrawing;
use crate::world_map::icons::Icons;
use crate::world_map::roads::Road;
use crate::world_map::{MapImage, MarkerPosition, NamedArea};
use crate::prelude::{AppError, CodecId, Path, PathBuf};
use sa_mod_manager_foundation::state::state_directory;
use sa_mod_manager_plugin_contract::{CodecOperation, decode_hex, encode_hex};
use sa_mod_manager_plugin_host::Codec;
use sa_mod_manager_world_scene::{PackedTexture, Shape, World};
pub use sa_mod_manager_plugin_host::{LaidOver, ReadableFolder};

/// The folder inside a game's state folder where the answers of codecs are kept.
const KEPT_ANSWERS: [&str; 2] = ["cache", "answers"];

/// Where the answers about the game in `install_root` are kept: with the other state of
/// the game, also when the folder is the game as a profile has it, which lies in there.
/// Nothing is kept for a folder that the manager has no state of.
fn kept_answers_of(install_root: &Path) -> Option<PathBuf>
{
    let state = install_root.ancestors().map(state_directory).find(|state| return state.is_dir())?;
    let is_its_own = state.parent() == Some(install_root) || install_root.starts_with(&state);
    return is_its_own.then(|| return KEPT_ANSWERS.iter().fold(state, |folder, name| return folder.join(name)));
}

/// The codecs of one package and of the packages it depends on.
#[derive(Clone, Debug, Default)]
pub struct CodecSet
{
    codecs: Vec<CodecSpec>,
}

impl PackageSet
{
    /// The codecs the package `id` may use.
    pub fn codecs_of(&self, id: &str) -> CodecSet
    {
        return self.resolved(id).map_or_else(CodecSet::default, |package| return CodecSet::of_package(&package));
    }
}

impl CodecSet
{
    /// The codecs of a package that was resolved with its dependencies.
    pub(crate) fn of_package(package: &LoadedPackage) -> Self
    {
        return Self {
            codecs: package.codecs.as_ref().map(|spec| return spec.codecs.clone()).unwrap_or_default(),
        };
    }

    /// The codec that answers this operation for the id, when there is one.
    pub fn find<'a>(&'a self, codec_id: &'a str, operation: CodecOperation, install_root: &'a Path) -> Option<Codec<'a>>
    {
        let id = CodecId::parse(codec_id).ok()?;
        return self
            .codecs
            .iter()
            .find(|codec| return codec.ids.contain(&id) && codec.operations.contains(&operation))
            .map(|codec| {
                return Codec {
                    id: codec_id,
                    module: &codec.module_path,
                    contract: &codec.contract,
                    install_root,
                    kept_in: kept_answers_of(install_root),
                };
            });
    }

    fn require<'a>(&'a self, codec_id: &'a str, operation: CodecOperation, install_root: &'a Path)
    -> Result<Codec<'a>, AppError>
    {
        return self.find(codec_id, operation, install_root).ok_or_else(|| {
            return AppError::Usage(format!(
                "neither the package nor one it depends on declares a codec `{codec_id}` with the operation `{operation}`"
            ));
        });
    }

    /// The names a file of the game gives its items, as pairs of key and name.
    pub fn item_names(&self, codec_id: &str, install_root: &Path, file: &str, prefix: &str)
    -> Result<Option<Vec<(String, String)>>, AppError>
    {
        let codec = self.require(codec_id, CodecOperation::ItemNames, install_root)?;
        return codec.item_names(file, prefix).map_err(sandbox::failure);
    }

    /// A value that changes when the files the codec reads change. Nothing for
    /// a codec that does not offer one.
    pub fn source_identity(
        &self,
        codec_id: &str,
        install_root: &Path,
        grid: Option<[usize; 2]>,
        name: Option<&str>,
    ) -> Result<Option<String>, AppError>
    {
        let Some(codec) = self.find(codec_id, CodecOperation::SourceIdentity, install_root) else
        {
            return Ok(None);
        };
        return codec.source_identity(grid, name).map_err(sandbox::failure);
    }

    /// The game's map, from the install's own files.
    pub fn map_image(
        &self,
        codec_id: &str,
        install_root: &Path,
        grid: Option<[usize; 2]>,
        name: Option<&str>,
    ) -> Result<Option<MapImage>, AppError>
    {
        let codec = self.require(codec_id, CodecOperation::MapImage, install_root)?;
        let image = codec.map_image(grid, name).map_err(sandbox::failure)?;
        return Ok(image.map(sandbox::picture));
    }

    /// The game's map as shapes, in the coordinates of the game.
    pub fn map_drawing(&self, codec_id: &str, install_root: &Path) -> Result<Option<MapDrawing>, AppError>
    {
        let codec = self.require(codec_id, CodecOperation::MapDrawing, install_root)?;
        return codec.map_drawing().map_err(sandbox::failure);
    }

    /// What stands where in the game's world.
    pub fn world(&self, codec_id: &str, install_root: &Path) -> Result<Option<World>, AppError>
    {
        return self.require(codec_id, CodecOperation::World, install_root)?.world().map_err(sandbox::failure);
    }

    /// The shapes of the world with these names, in their order. Triangles that are smaller
    /// than `least` can be left out.
    pub fn world_shapes(&self, codec_id: &str, install_root: &Path, (names, least): (&[&str], f32)) -> Result<Option<Vec<Shape>>, AppError>
    {
        return self.require(codec_id, CodecOperation::WorldShapes, install_root)?.world_shapes(names, least).map_err(sandbox::failure);
    }

    /// The textures of the world with these names, in their order. Sides longer than `longest`
    /// can be left out.
    pub fn world_textures(&self, codec_id: &str, install_root: &Path, (names, longest): (&[&str], Option<u32>)) -> Result<Option<Vec<Vec<PackedTexture>>>, AppError>
    {
        return self.require(codec_id, CodecOperation::WorldTextures, install_root)?.world_textures(names, longest).map_err(sandbox::failure);
    }

    /// The marks the game puts on its own map: those of `names` that it has, or
    /// all of them.
    pub fn map_icons(&self, codec_id: &str, install_root: &Path, names: Option<&[&str]>) -> Result<Option<Icons>, AppError>
    {
        let codec = self.require(codec_id, CodecOperation::MapIcons, install_root)?;
        let icons = codec.map_icons(names).map_err(sandbox::failure)?;
        return Ok(icons.map(|icons| {
            return icons.into_iter().map(|(name, icon)| return (name, sandbox::picture(icon))).collect();
        }));
    }

    /// The plain bytes of a save the game encrypts or packs.
    pub fn decrypt_save(&self, codec_id: &str, install_root: &Path, bytes: &[u8])
    -> Result<Option<Vec<u8>>, AppError>
    {
        let codec = self.require(codec_id, CodecOperation::DecryptSave, install_root)?;
        return codec.decrypt_save(bytes).map_err(sandbox::failure);
    }

    /// The save file for what [`Self::decrypt_save`] returned, with values
    /// changed in place.
    pub fn encrypt_save(&self, codec_id: &str, install_root: &Path, bytes: &[u8])
    -> Result<Option<Vec<u8>>, AppError>
    {
        let codec = self.require(codec_id, CodecOperation::EncryptSave, install_root)?;
        return codec.encrypt_save(bytes).map_err(sandbox::failure);
    }

    /// The named districts of the game's world.
    pub fn areas(&self, codec_id: &str, install_root: &Path) -> Result<Option<Vec<NamedArea>>, AppError>
    {
        let codec = self.require(codec_id, CodecOperation::Areas, install_root)?;
        let areas = codec.areas().map_err(sandbox::failure)?;
        return Ok(areas.map(sandbox::districts));
    }

    /// The roads of the game's world.
    pub fn roads(&self, codec_id: &str, install_root: &Path) -> Result<Option<Vec<Road>>, AppError>
    {
        let codec = self.require(codec_id, CodecOperation::Roads, install_root)?;
        let roads = codec.roads().map_err(sandbox::failure)?;
        return Ok(roads.map(sandbox::roads));
    }

    /// Where the items of one checklist category are.
    pub fn marker_positions(&self, codec_id: &str, install_root: &Path)
    -> Result<Option<Vec<MarkerPosition>>, AppError>
    {
        let codec = self.require(codec_id, CodecOperation::MarkerPositions, install_root)?;
        let positions = codec.marker_positions().map_err(sandbox::failure)?;
        return Ok(positions.map(sandbox::places));
    }

    /// Ask a package's plugin to answer `operation` for the game at
    /// `install_root`.
    pub fn invoke_plugin(
        plugin: &ExternalPluginSpec,
        install_root: &Path,
        operation: &str,
        payload: &serde_json::Value,
    ) -> Result<serde_json::Value, AppError>
    {
        return sandbox::invoke_plugin(plugin, ReadableFolder::plain(install_root), operation, payload);
    }

    /// The same about a folder that has files laid over it: a game as it is
    /// during a run.
    pub fn invoke_plugin_in(
        plugin: &ExternalPluginSpec,
        folder: ReadableFolder<'_>,
        operation: &str,
        payload: &serde_json::Value,
    ) -> Result<serde_json::Value, AppError>
    {
        return sandbox::invoke_plugin(plugin, folder, operation, payload);
    }

    /// Bytes as a plugin's request holds them.
    pub fn encode_plugin_hex(bytes: &[u8]) -> String
    {
        return encode_hex(bytes);
    }

    pub fn decode_plugin_hex(text: &str) -> Result<Vec<u8>, String>
    {
        return decode_hex(text);
    }
}

/// The reason a codec gave, without the names of the parts it came through.
pub fn own_words(error: &AppError) -> String
{
    let text = error.to_string();
    return text.rsplit_once("execution failed: ").map_or(text.clone(), |(_, reason)| return reason.to_string());
}

#[cfg(test)]
mod tests;
