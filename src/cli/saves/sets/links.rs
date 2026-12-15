//! `saves set link|unlink|bind`: link a revision to a captured artifact, and bind a profile to a set.

use super::{SaveSetCommandOptions, AppError, TWO_ARGUMENTS, usage_error, link_save_artifact, SaveRevisionTarget, SaveArtifactLink, print_json_report, unlink_save_artifact, SaveArtifactKey, is_save_set_present, set_profile_save_set, safe_name};

/// One `saves set link` invocation.
pub(in crate::cli) fn save_set_link(options: SaveSetCommandOptions) -> Result<(), AppError>
{
    let capture_provider = options.capture_provider;
    let capture_format = options.capture_format;
    let artifact_path = options.artifact_path;
    let _revision = options.revision;
    let positional = options.positional;
    let game_root = options.game_root;
    let json = options.json;

            let Some([set, revision_id]) = positional.as_array::<TWO_ARGUMENTS>()
            else
            {
                return Err(usage_error(
                    "saves set link needs <set> <revision> --provider <kind> --artifact <path>",
                ));
            };
            let provider = capture_provider.as_deref().ok_or_else(|| {
                usage_error("saves set link needs --provider (e.g. input-lab)")
            })?;
            let artifact_path = artifact_path.as_deref().ok_or_else(|| {
                usage_error("saves set link needs --artifact <path>")
            })?;
            let artifact = link_save_artifact(
                &SaveRevisionTarget {
                    game_root: &game_root,
                    set,
                    revision_id,
                },
                &SaveArtifactLink {
                    provider,
                    format: capture_format.as_deref(),
                    path: artifact_path,
                },
            )?;
            if json
            {
                print_json_report(&artifact)?;
                return Ok(());
            }
            println!(
                "linked {} artifact {} ({}) to revision {}",
                artifact.provider,
                artifact.path,
                artifact.sha256,
                revision_id
            );
            return Ok(());

}

/// One `saves set unlink` invocation.
pub(in crate::cli) fn save_set_unlink(options: SaveSetCommandOptions) -> Result<(), AppError>
{
    let capture_provider = options.capture_provider;
    let artifact_path = options.artifact_path;
    let _revision = options.revision;
    let positional = options.positional;
    let game_root = options.game_root;
    let json = options.json;

            let Some([set, revision_id]) = positional.as_array::<TWO_ARGUMENTS>()
            else
            {
                return Err(usage_error(
                    "saves set unlink needs <set> <revision> --provider <kind> --artifact <path>",
                ));
            };
            let provider = capture_provider.as_deref().ok_or_else(|| {
                usage_error("saves set unlink needs --provider (e.g. input-lab)")
            })?;
            let artifact_path = artifact_path.as_deref().ok_or_else(|| {
                usage_error("saves set unlink needs --artifact <path>")
            })?;
            unlink_save_artifact(
                &SaveRevisionTarget {
                    game_root: &game_root,
                    set,
                    revision_id,
                },
                &SaveArtifactKey {
                    provider,
                    path: artifact_path,
                },
            )?;
            if json
            {
                print_json_report(&serde_json::json!({
                    "unlinked": true,
                    "revision": revision_id,
                    "provider": provider,
                }))?;
                return Ok(());
            }
            println!(
                "unlinked {provider} artifact {} from revision {}",
                artifact_path.display(),
                revision_id
            );
            return Ok(());

}

/// One `saves set bind` invocation.
pub(in crate::cli) fn save_set_bind(options: SaveSetCommandOptions) -> Result<(), AppError>
{
    let _profile = options.profile;
    let positional = options.positional;
    let game_root = options.game_root;

            let Some([profile, set]) = positional.as_array::<TWO_ARGUMENTS>()
            else
            {
                return Err(usage_error("saves set bind needs <profile> <set>"));
            };
            if !is_save_set_present(&game_root, set)
            {
                return Err(usage_error(&format!(
                    "save set `{set}` does not exist"
                )));
            }
            set_profile_save_set(
                &game_root,
                &safe_name(profile),
                Some(set),
            )?;
            println!("{profile} now uses save set {set}");
            return Ok(());

}
