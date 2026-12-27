//! An installed game whose shipped package declares a priority loader.

use super::{remove_fixture_tree, test_fixture_root};
use crate::planning::{LoaderProfiles, LoaderRules};
use crate::prelude::*;

/// A San Andreas folder and the rules of its loader. The folder is removed with
/// the value.
pub(crate) struct LoaderGame
{
    root: PathBuf,
    pub(crate) rules: LoaderRules,
}

impl LoaderGame
{
    pub(crate) fn installed(name: &str) -> Self
    {
        let root = test_fixture_root(name);
        fs::write(root.join("gta_sa.exe"), b"exe").fixture("write the game");
        let rules = LoaderRules::of_game(&root);
        return Self { root, rules };
    }

    pub(crate) fn root(&self) -> &Path
    {
        return &self.root;
    }

    pub(crate) fn profiles(&self) -> LoaderProfiles<'_>
    {
        return self.rules.profiles().fixture("the loader keeps profiles");
    }
}

impl Drop for LoaderGame
{
    fn drop(&mut self)
    {
        remove_fixture_tree(&self.root);
    }
}
