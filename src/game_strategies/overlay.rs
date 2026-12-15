//! Overlay strategy: recognizing a package tree an adapter's install already uses, and where that tree lands.

use crate::game::GameAdapterId;
use crate::prelude::normalize_path;
use std::path::{Path, PathBuf};

/// Overlay strategy: whether a package source already carries a tree this
/// game's install uses (`common/...`, `update/...`, `Mods/<mod>`, ...) and
/// where that tree lands. `None` means the source is ordinary payload.
impl GameAdapterId
{
    pub(crate) fn overlay_target(self, game_root: &Path, source: &str) -> Option<PathBuf>
    {
        return match self
        {
            GameAdapterId::GtaIv => gta_iv_overlay_target(game_root, source),
            GameAdapterId::GtaV => gta_v_overlay_target(game_root, source),
            GameAdapterId::SaintsRow2
            | GameAdapterId::SaintsRow3
            | GameAdapterId::SaintsRow3Remastered =>
            {
                saints_row_overlay_target(game_root, source)
            }
            GameAdapterId::GtaSa => None,
        };
    }
}

/// A Saints Row package that carries a `Mods/`, `packfiles/` or (Remastered)
/// `cache/` tree keeps that tree; `Mods/<mod>` is how SR2's Juiced patch
/// discovers its mods, and Remastered keeps its `.vpp_pc` archives in `cache/`.
/// The tree may sit under a release wrapper folder, as GTA IV and V trees do.
pub(super) fn saints_row_overlay_target(game_root: &Path, source: &str) -> Option<PathBuf>
{
    return nested_overlay_target(game_root, source, &[], &SAINTS_ROW_OVERLAY_FOLDERS);
}

/// A package that already carries a GTA V tree (`update/`, `common/`, `mods/`,
/// `lml/`, ...) keeps the whole overlay-relative prefix, whether the tree sits
/// at the archive root or under an author/locale wrapper folder.
pub(super) const GTA_V_OVERLAY_FOLDERS: [&str; 9] =
    ["update", "common", "platform", "mods", "lml", "scripts", "plugins", "x64", "battleye"];

pub(super) const GTA_V_ROOT_ALIASES: [&str; 4] = ["gtav", "gta v", "gta 5", "grand theft auto v"];

pub(super) fn gta_v_overlay_target(game_root: &Path, source: &str) -> Option<PathBuf>
{
    return nested_overlay_target(
        game_root,
        source,
        &GTA_V_ROOT_ALIASES,
        &GTA_V_OVERLAY_FOLDERS,
    );
}

/// A package that already carries a GTA IV game-folder tree (`update/`,
/// `common/`, `plugins/`, ...) keeps that tree: its contents are copied into the
/// matching folder rather than flattened into the game root.
///
/// `GTAIV`, `IV` and `EFLC` are *container* names for the install itself (or an
/// episode set stored at the install root), so they are stripped: `GTAIV/pc`
/// means `pc`, and `EFLC/TBoGT/common` means `TBoGT/common`. Wrapper prefixes
/// before either kind of folder (`Some Mod/Main Files/common`) do not matter;
/// the tree is found at any depth.
pub(super) const GTA_IV_OVERLAY_FOLDERS: [&str; 8] = [
    "update", "common", "pc", "plugins", "scripts", "platform", "TLAD", "TBoGT",
];

pub(super) const GTA_IV_ROOT_ALIASES: [&str; 4] = ["gtaiv", "iv", "eflc", "gta 4"];

pub(super) fn gta_iv_overlay_target(game_root: &Path, source: &str) -> Option<PathBuf>
{
    return nested_overlay_target(
        game_root,
        source,
        &GTA_IV_ROOT_ALIASES,
        &GTA_IV_OVERLAY_FOLDERS,
    );
}

pub(super) const SA_OVERLAY_FOLDERS: [&str; 7] =
    ["modloader", "cleo", "data", "models", "text", "anim", "audio"];

pub(super) const SA_ROOT_ALIASES: [&str; 3] = ["gta san andreas", "gta sa", "san andreas"];

pub(super) const SAINTS_ROW_OVERLAY_FOLDERS: [&str; 3] = ["mods", "packfiles", "cache"];

/// Find the first path segment that names an overlay folder or a root alias.
/// An overlay folder keeps everything from that segment onward; a root alias is
/// dropped, leaving the install-relative suffix. Wrapper segments before the
/// match are ignored, so `Author/Main Files/common` is the `common` tree.
pub(super) fn nested_overlay_target(
    game_root: &Path,
    source: &str,
    root_aliases: &[&str],
    overlay_folders: &[&str],
) -> Option<PathBuf>
{
    let normalized = normalize_path(source);
    let parts: Vec<&str> = normalized
        .split('/')
        .filter(|part| !part.is_empty())
        .collect();
    let mut remaining = parts.as_slice();
    while let Some((part, rest)) = remaining.split_first()
    {
        let lower = part.to_ascii_lowercase();
        if root_aliases
            .iter()
            .any(|alias| alias.eq_ignore_ascii_case(&lower))
        {
            let suffix = rest.join("/");
            if suffix.is_empty()
            {
                return Some(game_root.to_path_buf());
            }
            return Some(game_root.join(suffix));
        }
        if overlay_folders
            .iter()
            .any(|folder| folder.eq_ignore_ascii_case(&lower))
        {
            return Some(game_root.join(remaining.join("/")));
        }
        remaining = rest;
    }
    return None;
}
