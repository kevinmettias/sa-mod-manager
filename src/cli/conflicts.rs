//! `conflicts`, `explain`, `overwrites` and `conflict-prefer`: which mod wins each shared file and why.

use crate::prelude::{AppError, BootstrapCollision, collect_bootstrap_collisions, collect_conflict_differences, collect_cross_kind_collisions, collect_manual_step_collisions, collect_manual_step_targets, collect_mod_conflict_summary, collect_overwrite_states, collect_profile_conflicts, collect_profile_modloader_conflicts, ConflictDifferenceReport, ConflictPreference, CrossKindCollision, DifferenceDetail, discover_install_at, explain_target_with_diff, group_conflicts_by_asset_family, LineAt, LinePair, ModConflictReport, pair_lines_by_key, pair_winners, patch_template_for_target, PathBuf, prefer_conflict_copy, read_active_profile, safe_name};
use super::{default_game_root_path, usage_error, GAME_FLAG, GAME_FLAG_REQUIRES_PATH, PROFILE_FLAG, PROFILE_FLAG_REQUIRES_NAME, CliArguments, game_root_from_cli_arguments, print_json_report};

mod report;
mod line_evidence;
mod explain;
mod prefer;
mod mod_summary;
mod overwrites;
mod modloader_assets;
mod non_file_targets;

pub(super) use self::report::handle_conflicts_command;
pub(super) use self::line_evidence::parse_line_limit;
pub(super) use self::line_evidence::print_conflict_differences;
pub(super) use self::line_evidence::print_line_differences;
pub(super) use self::explain::handle_explain_command;
pub(super) use self::prefer::handle_conflict_prefer_command;
pub(super) use self::mod_summary::CROSS_KIND_ROWS_SHOWN;
pub(super) use self::mod_summary::print_mod_conflict_summary;
pub(super) use self::overwrites::handle_overwrites_command;
pub(crate) use self::modloader_assets::print_modloader_asset_conflicts;
pub(crate) use self::non_file_targets::print_shared_non_file_conflicts;
pub(super) use self::non_file_targets::apply_suffix;
