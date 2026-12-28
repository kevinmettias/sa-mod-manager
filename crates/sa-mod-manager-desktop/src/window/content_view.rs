//! The cached content/conflict index for the selected profile, with its overwrite, compatibility and update badges.

use super::{ContentIndex, BTreeMap, ModOverwriteState, GameCompatEvaluation, ContentCategory};
use super::file_tree::{FileOrder, ListedFiles};
use super::loader_ladder::LoaderLadder;
use super::panel_load::PanelLoad;
use crate::actions::ContentScan;
use crate::prelude::ModContentFlags;
use std::path::PathBuf;

#[derive(Default)]
pub(crate) struct UiContentView
{
    /// The files of the mods that are on. The last ones stay while they are
    /// read again, and go when another game or profile is opened.
    pub(crate) index: Option<ContentIndex>,
    /// What the index says of each mod, for the lists that are drawn from it.
    pub(crate) flags: Option<BTreeMap<String, ModContentFlags>>,
    /// The names of the mods whose files these are, by their ids.
    pub(crate) names: BTreeMap<String, String>,
    /// The files with their pictures, of the mods that have one.
    pub(crate) pictures: BTreeMap<String, PathBuf>,
    /// The game folder and the profile that all of this is about.
    pub(crate) subject: Option<[String; 2]>,
    pub(crate) scan: PanelLoad<ContentScan>,
    /// Why the files could not be read.
    pub(crate) failure: Option<String>,
    /// Effective overwrite state per mod (profile winners applied); absent until
    /// the content scan runs.
    pub(crate) overwrite: Option<BTreeMap<String, ModOverwriteState>>,
    /// Effective game-version compatibility per mod, computed with the content
    /// scan from the currently installed version.
    pub(crate) game_compat: Option<BTreeMap<String, GameCompatEvaluation>>,
    /// Own and dependency update badges, read from the last `update check`.
    pub(crate) updates: Option<BTreeMap<String, UiUpdateBadge>>,
    pub(crate) category: Option<ContentCategory>,
    pub(crate) search: String,
    pub(crate) conflicts_only: bool,
    /// Whether the files stand below their folders or below their mods.
    pub(crate) order: FileOrder,
    /// The files as they are listed now. Made again when others are wanted, and
    /// when the mods were read again.
    pub(crate) listed: Option<ListedFiles>,
    /// The folders of the game's loader in the order of their numbers. Made again
    /// when a number was changed, and when the mods were read again.
    pub(crate) ladder: Option<LoaderLadder>,
    /// The folder of it that is looked at.
    pub(crate) ladder_pick: Option<String>,
    /// The folders and mods of the whole list that somebody opened or closed.
    pub(crate) folds: BTreeMap<String, bool>,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct UiUpdateBadge
{
    pub(crate) own: bool,
    pub(crate) latest: Option<String>,
    pub(crate) dependencies: Vec<String>,
}
