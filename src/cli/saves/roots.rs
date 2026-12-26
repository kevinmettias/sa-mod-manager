//! The live save roots a profile or an explicit root resolves to.

use super::{PathBuf, Path, AppError, safe_name, read_active_profile, resolve_save_policy, ResolvedSavePolicy, SavePolicyOverrides, SaveRootSource};

/// Resolve the live save roots for a profile or an explicit root. Save sets are
/// single-root for now, but the manifest format already carries a root list.
pub(in crate::cli) type ResolvedSaveRoots = (Vec<(String, PathBuf)>, Option<String>, String);

/// The live save roots of a command that cannot work without one.
pub(in crate::cli) fn save_roots_for_command(
    game_root: &Path,
    profile: Option<&str>,
    save_roots: &[PathBuf],
) -> Result<ResolvedSaveRoots, AppError>
{
    let (profile_name, policy) = policy_for_command(game_root, profile);
    let roots = if save_roots.is_empty()
    {
        vec![policy.required_save_root()?.to_path_buf()]
    }
    else
    {
        save_roots.to_vec()
    };
    return Ok(labelled_roots(roots, &policy, profile_name));
}

/// The live save roots of a launch, or `None` while the game has no save
/// folder yet: there is nothing to manage, and the launch says so and goes on.
/// A save strategy that cannot say where the saves are is an error instead.
pub(in crate::cli) fn find_save_roots_for_launch(
    game_root: &Path,
    profile: &str,
    save_roots: &[PathBuf],
) -> Result<Option<ResolvedSaveRoots>, AppError>
{
    let (profile_name, policy) = policy_for_command(game_root, Some(profile));
    let roots = if save_roots.is_empty()
    {
        let Some(root) = policy.save_root.folder()? else
        {
            return Ok(None);
        };
        vec![root.to_path_buf()]
    }
    else
    {
        save_roots.to_vec()
    };
    return Ok(Some(labelled_roots(roots, &policy, profile_name)));
}

fn policy_for_command(game_root: &Path, profile: Option<&str>) -> (String, ResolvedSavePolicy)
{
    let profile_name = profile
        .map(safe_name)
        .unwrap_or_else(|| read_active_profile(game_root));
    let policy = resolve_save_policy(game_root, &profile_name, &SavePolicyOverrides::default());
    return (profile_name, policy);
}

/// Roots are positional; labels are stable and only used for evidence.
fn labelled_roots(roots: Vec<PathBuf>, policy: &ResolvedSavePolicy, profile_name: String) -> ResolvedSaveRoots
{
    let labelled = roots
        .into_iter()
        .enumerate()
        .map(|(index, path)| {
            let label = if index == 0
            {
                "saves".to_string()
            }
            else
            {
                format!("saves-{}", index.saturating_add(1))
            };
            return (label, path);
        })
        .collect();
    let adapter = policy.adapter.as_ref().map(|adapter| adapter.as_str().to_string());
    return (labelled, adapter, profile_name);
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
