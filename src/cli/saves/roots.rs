//! The live save roots a profile or an explicit root resolves to.

use super::{PathBuf, Path, AppError, safe_name, read_active_profile, resolve_save_policy, SavePolicyOverrides, usage_error, SaveRootSource};
use crate::prelude::discover_save_root_for_policy;

/// Resolve the live save roots for a profile or an explicit root. Save sets are
/// single-root for now, but the manifest format already carries a root list.
pub(in crate::cli) type ResolvedSaveRoots = (Vec<(String, PathBuf)>, Option<String>, String);

pub(in crate::cli) fn save_roots_for_command(
    game_root: &Path,
    profile: Option<&str>,
    save_roots: &[PathBuf],
) -> Result<ResolvedSaveRoots, AppError>
{
    let profile_name = profile
        .map(safe_name)
        .unwrap_or_else(|| read_active_profile(game_root));
    let policy = resolve_save_policy(game_root, &profile_name, &SavePolicyOverrides::default());
    let adapter = policy.adapter.as_ref().map(|adapter| adapter.as_str().to_string());
    if !save_roots.is_empty()
    {
        // Roots are positional; labels are stable and only used for evidence.
        let roots = save_roots
            .iter()
            .enumerate()
            .map(|(index, path)| {
                (
                    if index == 0
                    {
                        "saves".to_string()
                    }
                    else
                    {
                        format!("saves-{}", index.saturating_add(1))
                    },
                    path.clone(),
                )
            })
            .collect();
        return Ok((roots, adapter, profile_name));
    }
    let root = policy
        .save_root
        .clone()
        .or_else(|| discover_save_root_for_policy(&policy, None).ok())
        .ok_or_else(|| {
            usage_error(
                "no save root resolved; pass --save-root or configure the save policy",
            )
        })?;
    return Ok((vec![("saves".to_string(), root)], adapter, profile_name));
}

pub(in crate::cli) fn save_root_sources(roots: &[(String, PathBuf)]) -> Vec<SaveRootSource<'_>>
{
    return roots
        .iter()
        .map(|(label, path)| SaveRootSource {
            label: label.as_str(),
            path: path.as_path(),
        })
        .collect();
}
