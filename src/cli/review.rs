//! `review` and `review-queue`: a mod's review state and the packages awaiting review.

use crate::prelude::{AppError, collect_review_queue, MAX_CONTROL_FILE_BYTES, Path, PathBuf, read_active_profile, read_capped, safe_name, set_mod_config_review, state_directory};
use super::{default_game_root_path, GAME_FLAG, usage_error, GAME_FLAG_REQUIRES_PATH, CliArguments, game_root_from_cli_arguments};

pub(super) fn handle_review_queue_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut json = false;
    let mut game_root = default_game_root_path();
    let mut profile: Option<String> = None;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            GAME_FLAG => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?;
                game_root = PathBuf::from(value);
            }
            other if other.starts_with('-') => {
                return Err(usage_error(&format!("unexpected argument `{other}`")));
            }
            other => {
                if profile.is_some()
                {
                    return Err(usage_error("review-queue takes at most one profile name"));
                }
                profile = Some(safe_name(other));
            }
        }
    }
    let profile = profile.unwrap_or_else(|| read_active_profile(&game_root));
    let report = collect_review_queue(&game_root, &profile)?;
    if json
    {
        let text = serde_json::to_string_pretty(&report)
            .map_err(|err| AppError::Tool(format!("serialize review queue: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    println!("profile: {}", report.profile);
    if report.entries.is_empty()
    {
        println!("no packages awaiting review");
        return Ok(());
    }
    println!("{} package(s) awaiting review", report.entries.len());
    for entry in &report.entries
    {
        println!();
        let shadow_note = match &entry.shadowed_by
        {
            Some(winner) =>
            {
                format!(" [fully shadowed by {winner}: approving installs nothing]")
            }
            None => String::new(),
        };
        println!(
            "{} ({}, {} root(s), {} step(s)){shadow_note}",
            entry.id,
            entry.shape.as_ref().map(|shape| shape.as_str()).unwrap_or("unknown shape"),
            entry.roots.len(),
            entry.manual_steps
        );
        for root in &entry.roots
        {
            let note = if root.runtime_file
            {
                " [runtime-layer file: a run never copies it]"
            }
            else
            {
                ""
            };
            println!(
                "  {} -> {} ({}){note}",
                root.source, root.target, root.kind
            );
        }
        println!("  approve: sa-mod-manager {}", entry.approve);
    }
    return Ok(());
}

pub(super) fn handle_review_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut cursor = CliArguments::new(arguments);
    let mod_id = cursor.required("mod id")?;
    let state = cursor.required("review state (approved, needs-review, or auto)")?;
    let game_root = game_root_from_cli_arguments(cursor)?;
    let review = match state.to_ascii_lowercase().as_str()
    {
        "approved" | "approve" => crate::model::ReviewState::Approved,
        "needs-review" | "needs_review" | "review" => crate::model::ReviewState::NeedsReview,
        "auto" => review_state_for_shape(&game_root, &mod_id),
        other => {
            return Err(usage_error(&format!(
                "unknown review state `{other}`; use approved, needs-review, or auto"
            )));
        }
    };
    let path = set_mod_config_review(&game_root, &mod_id, review)?;
    println!("review: {review}");
    println!("mod json: {}", path.display());
    return Ok(());
}

/// The review state a fresh import would have written, based on the recorded
/// shape. A shape requiring review restores `needs-review`; anything else is
/// `auto`.
pub(super) fn review_state_for_shape(game_root: &Path, mod_id: &str) -> crate::model::ReviewState
{
    let path = state_directory(game_root)
        .join("mods")
        .join(safe_name(mod_id))
        .join("mod.json");
    let Ok(text) = read_capped(&path, MAX_CONTROL_FILE_BYTES) else {
        return crate::model::ReviewState::NeedsReview;
    };
    let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) else {
        return crate::model::ReviewState::NeedsReview;
    };
    let shape = value
        .get("shape")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("");
    return match shape
    {
        "direct-game-tree" | "img-pack" | "installer-payload" => crate::model::ReviewState::NeedsReview,
        _ => crate::model::ReviewState::Auto,
    };
}
