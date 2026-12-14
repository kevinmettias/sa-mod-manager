//! Plain-text rendering of the Special K status and log reports for the CLI.

use super::{SpecialKInstanceStatus, SpecialKStatus, SpecialKGameLogs};

/// Format one instance row for the text report.
pub(crate) fn special_k_status_line(status: &SpecialKInstanceStatus) -> String
{
    let profile = status
        .profile
        .as_deref()
        .map(|profile| format!("profile: {profile}"))
        .unwrap_or_else(|| "no local profile".to_string());
    let blocked = if status.blacklist_matches.is_empty()
    {
        String::new()
    }
    else
    {
        format!(" BLACKLISTED by {}", status.blacklist_matches.join(", "))
    };
    let allowed = if status.whitelist_matches.is_empty()
    {
        String::new()
    }
    else
    {
        format!(" whitelisted by {}", status.whitelist_matches.join(", "))
    };
    let crashed = if status.crash_log.is_some()
    {
        " CRASH LOG"
    }
    else
    {
        ""
    };
    return format!("{}: {profile}{blocked}{allowed}{crashed}", status.instance_id);
}

/// Text rendering for `sk status`; the CLI handles only JSON.
pub(crate) fn render_special_k_status(status: &SpecialKStatus) -> String
{
    let mut rows = vec![format!(
        "Special K: {} ({} blacklist, {} whitelist entry(ies), {} profile(s))",
        status.root,
        status.blacklist_entries,
        status.whitelist_entries,
        status.profile_games.len()
    )];
    for instance in &status.instances
    {
        rows.push(format!("  {}", special_k_status_line(instance)));
    }
    return rows.join("
");
}

/// Text rendering for `sk logs`; the CLI handles only JSON.
pub(crate) fn render_special_k_logs(games: &[SpecialKGameLogs]) -> String
{
    if games.is_empty()
    {
        return "no Special K game logs for registered installs".to_string();
    }
    let mut rows = Vec::new();
    for game in games
    {
        rows.push(format!(
            "{}: profile \"{}\" logs at {}",
            game.instance_id, game.profile, game.log_folder
        ));
        for file in &game.files
        {
            rows.push(format!(
                "  {}: {} byte(s), modified unix {}",
                file.name, file.bytes, file.modified_unix
            ));
        }
        if !game.crash_tail.is_empty()
        {
            rows.push("  crash.log tail:".to_string());
            for line in &game.crash_tail
            {
                rows.push(format!("    {line}"));
            }
        }
    }
    return rows.join("
");
}
