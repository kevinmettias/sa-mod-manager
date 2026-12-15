#![cfg_attr(not(test), allow(dead_code))]
//! The map tile cache: content-addressed by the image source identity under
//! `<game>/.sa-mod-manager/cache/map/<source identity>/`.

use crate::prelude::*;

/// Content identity of an owner-supplied image file.
pub(crate) fn source_identity_for_file(path: &Path) -> Result<String, AppError>
{
    return sa_mod_manager_content_identity::sha256_file(path)
        .with_context(|| format!("hash map source {}", path.display()));
}

/// A tile cache rooted at one source identity.
#[derive(Clone, Debug)]
pub(crate) struct TileCache
{
    root: PathBuf,
    source_identity: String,
}

impl TileCache
{
    pub(crate) fn new(game_root: &Path, source_identity: &str) -> Self
    {
        let root = game_root
            .join(".sa-mod-manager")
            .join("cache")
            .join("map")
            .join(safe_component(source_identity));
        return Self {
            root,
            source_identity: source_identity.to_string(),
        };
    }

    /// Build the cache for an owner-supplied image file; its content identity
    /// changes whenever the file changes.
    pub(crate) fn for_source_file(game_root: &Path, source_file: &Path) -> Result<Self, AppError>
    {
        let identity = source_identity_for_file(source_file)?;
        return Ok(Self::new(game_root, &identity));
    }

    pub(crate) fn root(&self) -> &Path
    {
        return &self.root;
    }

    pub(crate) fn source_identity(&self) -> &str
    {
        return &self.source_identity;
    }

    pub(crate) fn tile_path(&self, level: u32, x: u32, y: u32) -> PathBuf
    {
        return self
            .root
            .join(level.to_string())
            .join(format!("{x}-{y}.png"));
    }

    pub(crate) fn store_tile(&self, level: u32, x: u32, y: u32, png_bytes: &[u8]) -> Result<PathBuf, AppError>
    {
        let path = self.tile_path(level, x, y);
        if let Some(parent) = path.parent()
        {
            fs::create_dir_all(parent)
                .with_context(|| format!("create tile cache directory {}", parent.display()))?;
        }
        write_bytes_atomic(&path, png_bytes)?;
        return Ok(path);
    }

    pub(crate) fn load_tile(&self, level: u32, x: u32, y: u32) -> Result<Option<Vec<u8>>, AppError>
    {
        let path = self.tile_path(level, x, y);
        if !path.is_file()
        {
            return Ok(None);
        }
        return fs::read(&path)
            .map(Some)
            .with_context(|| format!("read cached tile {}", path.display()));
    }
}

fn safe_component(identity: &str) -> String
{
    let mut safe = String::with_capacity(identity.len());
    for character in identity.chars()
    {
        if character.is_ascii_alphanumeric() || character == '-' || character == '_' || character == '.'
        {
            safe.push(character);
        }
        else
        {
            safe.push('_');
        }
    }
    if safe.is_empty()
    {
        return "source".to_string();
    }
    return safe;
}
