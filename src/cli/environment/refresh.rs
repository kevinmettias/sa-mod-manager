//! `environment refresh`: re-render the environment's `ModLoader` profile without rebuilding content.

use super::{EnvironmentCommandContext, AppError, refresh_environment_modloader, print_json_report, human_bytes};

pub(in crate::cli) fn environment_refresh_command(context: EnvironmentCommandContext<'_>) -> Result<(), AppError>
{
    let refreshed = refresh_environment_modloader(context.game_root, context.profile)?;
    if context.json
    {
        print_json_report(&refreshed)?;
        return Ok(());
    }
    let loader_label = crate::model::ContentCategory::viewer_label(
        crate::model::ContentViewerKind::LoaderFolders,
        "Loader",
    );
    println!("environment {}: refreshed {loader_label} profile", context.profile);
    println!("{} ({})", refreshed.entry.path, human_bytes(refreshed.entry.bytes));
    match &refreshed.rebuild_reason
    {
        Some(reason) => println!("rebuild needed: {reason}"),
        None => println!("the environment matches the profile"),
    }
    return Ok(());
}
