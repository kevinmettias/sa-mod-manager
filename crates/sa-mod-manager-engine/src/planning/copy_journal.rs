use crate::prelude::*;

mod install_root_layout;
mod copy_policy;
mod deployment;
mod ledger;
mod archive_replacement;
mod tree_copy;
mod single_file_copy;
mod protected_files;
mod path_patterns;
mod destination_directories;
mod records;
mod original_backup;
mod staged_copy;
mod generated_file;
mod content_hash;

pub(crate) use self::install_root_layout::{install_root_destination, install_root_relative};
pub use self::copy_policy::WinnerClaims;
pub(crate) use self::copy_policy::{
    CopyPolicy, WinnerFiles, WinnerProvides, destination_key, has_destination_winner_allowance,
    winner_claims, winner_destination_key,
};
pub use self::deployment::DeploymentExecution;
pub(crate) use self::deployment::{ArchiveReplacement, DeployAction};
pub(crate) use self::ledger::{ArchiveEdits, DeploymentLedger, OwedArchiveEdit, OwedArchiveEdits};
pub(super) use self::archive_replacement::apply_owed_archive_edits;
pub(super) use self::tree_copy::apply_copy_tree_with_journal_and_policy;
#[cfg(test)]
use self::tree_copy::{PARALLEL_COPY_TEST_FILE_COUNT, PARALLEL_COPY_TEST_NESTING_MODULUS, apply_copy_tree_with_journal};
use self::single_file_copy::apply_single_file_with_journal;
pub(crate) use self::protected_files::{is_runtime_layer_file, is_save_file};
use self::protected_files::protected_file_kind;
#[cfg(test)]
use self::protected_files::{ProtectedFileKind, is_protected_runtime_file};
pub use self::path_patterns::is_winner_pattern_match;
pub(crate) use self::path_patterns::{pattern_identity, should_skip_file};
use self::destination_directories::{DestinationPlan, JournalContext, prepare_contained_parent, prepare_destination_dirs};
pub(crate) use self::records::{BACKUP_READ_ONLY_MARKER, DIRECTORIES_JOURNALED, GAME_ROOT_RECORD, write_journal_preamble};
pub(super) use self::records::sync_journal;
use self::records::{SharedJournal, sync_shared_journal, write_backup_line, write_copy_line, write_new_line};
use self::original_backup::journal_destination_state;
#[cfg(test)]
use self::original_backup::backup_original;
pub(crate) use self::staged_copy::temporary_sibling;
use self::staged_copy::replace_destination;
pub(super) use self::generated_file::apply_generated_bytes_with_journal;
pub(crate) use self::content_hash::destination_is_identical;
pub(super) use self::content_hash::{file_hash, file_hashes};
use self::content_hash::{FNV_OFFSET, FNV_PRIME, HASH_BUFFER_BYTES};

#[cfg(test)]
mod tests;
