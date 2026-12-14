//! The `--nexus <game> <id>` flag acquire, fetch and resolve share.

use super::{AppError, usage_error};

/// Read the game domain and numeric mod id that follow `--nexus`.
pub(in crate::cli) fn parse_nexus_flag(
    iter: &mut std::vec::IntoIter<String>,
) -> Result<(String, u64), AppError>
{
    let Some(domain) = iter.next() else {
        return Err(usage_error("--nexus requires a game domain"));
    };
    let Some(id) = iter.next() else {
        return Err(usage_error("--nexus requires a mod id"));
    };
    let id = id
        .parse::<u64>()
        .map_err(|err| usage_error(&format!("--nexus mod id must be an integer: {err}")))?;
    return Ok((domain, id));
}
