//! Which executable a launch runs: an explicit launcher or the selected package variant's executable.

use super::{Path, PathBuf, AppError, GameVariant};

pub(crate) fn game_executable_path(game_root: &Path) -> Option<PathBuf>
{
    return game_executable_path_for_variant(game_root, crate::settings::selected_variant())
        .ok()
        .flatten();
}

/// Resolve the executable to launch, honoring an explicit launcher preference.
/// A launcher name is searched under the install root first, then the selected
/// game root; an absolute path must exist as given.
pub(crate) fn game_executable_path_for_launch(
    game_root: &Path,
    variant: Option<&str>,
    launcher: Option<&str>,
) -> Result<Option<PathBuf>, AppError>
{
    let context = crate::game::GameContext::resolve(game_root);
    if matches!(
        context.launch_strategy(),
        Some(crate::game::LaunchStrategy::Custom(_))
    )
    {
        return Ok(Some(super::custom_launch_executable(
            &context, game_root, variant, launcher,
        )?));
    }
    if let Some(launcher) = launcher.map(str::trim).filter(|value| !value.is_empty())
    {
        let as_path = Path::new(launcher);
        if as_path.is_absolute()
        {
            if as_path.is_file()
            {
                return Ok(Some(as_path.to_path_buf()));
            }
            return Err(AppError::Usage(format!(
                "configured launcher does not exist: {}",
                as_path.display()
            )));
        }
        let mut roots = vec![game_root.to_path_buf()];
        let context = crate::game::GameContext::resolve(game_root);
        if let Some(install) = context.install.as_ref()
        {
            let install_root = PathBuf::from(&install.root);
            if install_root != game_root
            {
                roots.insert(0, install_root);
            }
        }
        for root in roots
        {
            let candidate = root.join(launcher);
            if candidate.is_file()
            {
                return Ok(Some(candidate));
            }
        }
        return Err(AppError::Usage(format!(
            "configured launcher `{launcher}` was not found under {}",
            game_root.display()
        )));
    }
    return game_executable_path_for_variant(game_root, variant);
}

/// Resolve the executable for a specific variant. When `variant` is given but
/// the install does not expose it, this is an error naming the available ids
/// rather than a silent fallback to a different executable.
pub(crate) fn game_executable_path_for_variant(
    game_root: &Path,
    variant: Option<&str>,
) -> Result<Option<PathBuf>, AppError>
{
    return game_executable_path_for_variant_impl(game_root, variant);
}

fn game_executable_path_for_variant_impl(
    game_root: &Path,
    variant: Option<&str>,
) -> Result<Option<PathBuf>, AppError>
{
    let context = crate::game::GameContext::resolve(game_root);
    if matches!(
        context.launch_strategy(),
        Some(crate::game::LaunchStrategy::Custom(_))
    )
    {
        return Ok(Some(super::custom_launch_executable(
            &context, game_root, variant, None,
        )?));
    }
    if let Some(install) = context.install.as_ref()
        && context.launch_strategy() == Some(crate::game::LaunchStrategy::Exe)
    {
        let install_root = PathBuf::from(&install.root);
        let selected: Vec<&GameVariant> = match variant
        {
            Some(id) => {
                let matched: Vec<&GameVariant> = install
                    .variants
                    .iter()
                    .filter(|candidate| candidate.id == id)
                    .collect();
                if matched.is_empty()
                {
                    let available: Vec<&str> = install
                        .variants
                        .iter()
                        .map(|candidate| candidate.id.as_str())
                        .collect();
                    return Err(AppError::Usage(format!(
                        "variant `{id}` is not available for {} (known: {})",
                        install.display_name,
                        available.join(", ")
                    )));
                }
                matched
            }
            None => install.variants.iter().collect(),
        };
        if let Some(path) = first_existing_executable(&install_root, &selected)
        {
            return Ok(Some(path));
        }
        if variant.is_some()
        {
            return Err(AppError::Usage(format!(
                "variant `{}` has no executable under {}",
                variant.unwrap_or_default(),
                install_root.display()
            )));
        }
    }
    if let Some(external) = context.external_install()
        && context.launch_strategy() == Some(crate::game::LaunchStrategy::Exe)
    {
        let selected: Vec<&crate::game::ExternalVariant> = match variant
        {
            Some(id) =>
            {
                let matched: Vec<&crate::game::ExternalVariant> = external
                    .variants
                    .iter()
                    .filter(|candidate| candidate.id == id)
                    .collect();
                if matched.is_empty()
                {
                    let available: Vec<&str> = external
                        .variants
                        .iter()
                        .map(|candidate| candidate.id.as_str())
                        .collect();
                    return Err(AppError::Usage(format!(
                        "variant `{id}` is not available for {} (known: {})",
                        external.game,
                        available.join(", ")
                    )));
                }
                matched
            }
            None => external.variants.iter().collect(),
        };
        for candidate in &selected
        {
            if let Some(path) = first_executable_named(&external.root, &candidate.executables)
            {
                return Ok(Some(path));
            }
        }
        if let Some(id) = variant
        {
            return Err(AppError::Usage(format!(
                "variant `{id}` has no executable under {}",
                external.root.display()
            )));
        }
    }
    return Ok(None);
}

/// The first executable one of the candidate variants names under `root`.
fn first_existing_executable(
    root: &Path,
    candidates: &[&GameVariant],
) -> Option<PathBuf>
{
    for candidate in candidates
    {
        if let Some(path) = first_executable_named(root, &candidate.executables)
        {
            return Some(path);
        }
    }
    return None;
}

/// The first of `names` that exists under `root`.
fn first_executable_named(root: &Path, names: &[String]) -> Option<PathBuf>
{
    for name in names
    {
        let path = root.join(name);
        if path.exists()
        {
            return Some(path);
        }
    }
    return None;
}
