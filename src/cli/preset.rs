//! `preset inspect|diff|mix|mix-plan|export-patches|diff-profile|mix-profile`.

use crate::prelude::{AppError, diff_presets, diff_profile_preset, encode_text_strict, inspect_preset, mix_preset_plan, mix_presets, mix_profile_preset, mix_profile_preset_plan, MixProfilePresetPlanRequest, MixProfilePresetRequest, Path, PathBuf, preset_mix_plan_document, preset_patch_document, PresetMixPlanPick, PresetProfileDiffRequest, PresetProfileMixPlan, read_active_profile, read_preset_document, read_preset_mix_plan, safe_name, write_bytes_atomic, write_text_atomic};
use super::{OutputMode, usage_error, default_game_root_path, GAME_FLAG, GAME_FLAG_REQUIRES_PATH, PROFILE_FLAG, PROFILE_FLAG_REQUIRES_NAME};

mod inspect;
mod diff;
mod export;
mod mix;
mod mix_profile;
mod output_guard;
use self::output_guard::refuse_output_over_input;

pub(super) use self::inspect::handle_preset_inspect;
pub(super) use self::diff::handle_preset_diff;
pub(super) use self::diff::PresetProfileRequest;
pub(super) use self::diff::handle_preset_diff_profile;
pub(super) use self::export::PresetExportRequest;
pub(super) use self::export::handle_preset_export;
pub(super) use self::mix::handle_preset_mix;
pub(super) use self::mix::PresetMixRequest;
pub(super) use self::mix::handle_preset_mix_plan;
pub(super) use self::mix::PresetMixPlanRequest;
pub(super) use self::mix_profile::PresetProfileMixRequest;
pub(super) use self::mix_profile::handle_preset_mix_profile;

/// These verbs take at least a set and a revision.
pub(super) const MIN_POSITIONALS: usize = 2;

pub(super) fn handle_preset_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut iter = arguments.into_iter();
    let subcommand = iter
        .next()
        .ok_or_else(|| usage_error("preset needs a subcommand: inspect or mix"))?;
    let mut json = false;
    let mut dry_run = false;
    let mut output: Option<PathBuf> = None;
    let mut target: Option<String> = None;
    let mut overlay_from: Option<String> = None;
    let mut plan: Option<PathBuf> = None;
    let mut save_plan: Option<PathBuf> = None;
    let mut profile: Option<String> = None;
    let mut game_root = default_game_root_path();
    let mut only: Vec<String> = Vec::new();
    let mut positional: Vec<String> = Vec::new();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--dry-run" => dry_run = true,
            "--output" => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error("--output needs a path"))?;
                output = Some(PathBuf::from(value));
            }
            "--target" => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error("--target needs a game-relative path"))?;
                target = Some(value);
            }
            "--from" => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error("--from needs a mod id"))?;
                overlay_from = Some(value);
            }
            "--plan" => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error("--plan needs a path"))?;
                plan = Some(PathBuf::from(value));
            }
            "--save-plan" => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error("--save-plan needs a path"))?;
                save_plan = Some(PathBuf::from(value));
            }
            GAME_FLAG => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?;
                game_root = PathBuf::from(value);
            }
            PROFILE_FLAG => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(PROFILE_FLAG_REQUIRES_NAME))?;
                profile = Some(safe_name(&value));
            }
            "--only" => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error("--only needs a selector"))?;
                only.push(value);
            }
            other if other.starts_with('-') => {
                return Err(AppError::CommandLine(format!("unexpected argument `{other}`")));
            }
            other => positional.push(other.to_string()),
        }
    }
    return match subcommand.as_str()
    {
        "inspect" => handle_preset_inspect(&positional, OutputMode::from_json(json)),
        "diff" => handle_preset_diff(&positional, OutputMode::from_json(json)),
        "mix" => handle_preset_mix(
            &positional,
            PresetMixRequest {
                output,
                only,
                dry_run,
                save_plan,
            },
        ),
        "mix-plan" => handle_preset_mix_plan(
            &positional,
            PresetMixPlanRequest {
                plan,
                output,
                dry_run,
                json,
            },
        ),
        "export-patches" => handle_preset_export(
            &positional,
            PresetExportRequest {
                output,
                target,
                only,
                dry_run,
            },
        ),
        "diff-profile" => {
            let profile = profile.unwrap_or_else(|| read_active_profile(&game_root));
            handle_preset_diff_profile(PresetProfileRequest {
                game_root: &game_root,
                profile: &profile,
                target,
                overlay_from,
                json,
            })
        }
        "mix-profile" => {
            let profile = profile.unwrap_or_else(|| read_active_profile(&game_root));
            handle_preset_mix_profile(PresetProfileMixRequest {
                game_root: &game_root,
                profile: &profile,
                target,
                overlay_from,
                only: &only,
                plan: plan.as_deref(),
                save_plan: save_plan.as_deref(),
                dry_run,
                json,
            })
        }
        other => Err(AppError::CommandLine(format!(
            "unknown preset subcommand `{other}`; expected inspect, diff, mix, export-patches or mix-profile"
        ))),
    };
}
