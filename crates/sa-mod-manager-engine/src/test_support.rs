//! Shared helpers for unit tests.

// check-test-coverage: allow-untested The tests in this file exercise these units and are named for the behavior they guarantee, not for each function they touch.

pub use sa_mod_manager_foundation::test_support::{FixtureValue, remove_at_exit, remove_fixture_tree};
pub use sa_mod_manager_foundation::test_support::{repository_root, test_fixture_root};

#[cfg(test)]
mod loader_game;
#[cfg(test)]
mod made_up_loaders;
#[cfg(test)]
mod stub_archives;
mod stub_saves;

#[cfg(test)]
pub(crate) use self::loader_game::LoaderGame;
#[cfg(test)]
pub(crate) use self::made_up_loaders::MadeUpGame;
#[cfg(test)]
pub(crate) use self::stub_archives::pack;
#[cfg(test)]
pub(crate) use self::stub_archives::{
    LINKABLE_BYTES, ArchiveGame, COPIES_AND_LISTS, LEAVES_SLOT_OUT, PACK, PUTS_SLOT_IN_PACK, SLOT_FILE,
    StubStrategy,
};
pub use sa_mod_manager_packages::test_support::{AddedPackages, StubGame};
#[cfg(test)]
pub(crate) use sa_mod_manager_packages::test_support::{
    ADAPTER_IV, ADAPTER_ROW_2, ADAPTER_ROW_3, ADAPTER_ROW_3_REMASTERED, ADAPTER_SA, ADAPTER_V, recognised_save,
    stub_plugin,
};
pub use self::stub_saves::SaveGame;
#[cfg(test)]
pub(crate) use self::stub_saves::SAVE_FILE;
