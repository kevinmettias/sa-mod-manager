//! The mod id an import uses, and the refusal of a derived id that already belongs to a differently named package.

use super::{Path, package_id, OsStr, state_directory, read_mod_config_json, AppError};

/// The id an import of `package` uses when it is given none: the id its mod
/// was imported under before names in other scripts were read, when there is
/// one, else today's reading of its name. What looks up a package's mod (the
/// UI's review and readme proposals) must find the mod an import updates.
pub(crate) fn import_mod_id(game_root: &Path, package: &Path) -> String
{
    return earlier_reading_id(game_root, package).unwrap_or_else(|| package_id(package));
}

/// The id this package's mod was imported under before names in other
/// scripts were read, when it differs from today's and the mod there is
/// this package's.
pub(super) fn earlier_reading_id(game_root: &Path, package: &Path) -> Option<String>
{
    let stem = package.file_stem().and_then(OsStr::to_str).unwrap_or("package");
    let earlier = crate::reporting::ascii_only_safe_name(stem);
    if earlier == package_id(package)
    {
        return None;
    }
    let config_path = state_directory(game_root).join("mods").join(&earlier).join("mod.json");
    let config = read_mod_config_json(&config_path).ok()?;
    let same_package = package_identity_name(&config.package) == package_identity_name(package);
    return same_package.then_some(earlier);
}

/// Refuse an import whose derived id already belongs to a differently named
/// package. Ids are `safe_name` of the package name, which is lossy: a name in
/// a script ids cannot read keeps only its ASCII part (`Αυτοκίνητα v2` and
/// `Όπλα v2` are both `v2`), and accented letters drop out (`Café`, `Cafè`).
/// Importing under an existing id is an update of that mod (its
/// library source is swapped and its mod.json merged), so a second, unrelated
/// package would silently replace the first and inherit its settings. An
/// explicit `--as-id` id skips this check: the caller has said which mod it is.
pub(super) fn refuse_foreign_id_takeover(
    game_root: &Path,
    package: &Path,
    package_id: &str,
) -> Result<(), AppError>
{
    let config_path = state_directory(game_root)
        .join("mods")
        .join(package_id)
        .join("mod.json");
    let Ok(existing) = read_mod_config_json(&config_path) else {
        return Ok(());
    };
    if package_identity_name(&existing.package) == package_identity_name(package)
    {
        return Ok(());
    }
    return Err(AppError::Usage(format!(
        "mod id `{package_id}` already belongs to {}, and {} is a different package; import it under its own id with --as-id <id>, or pass --as-id {package_id} if it is an update of that mod",
        existing.package.display(),
        package.display()
    )));
}

/// A package's name for identity: an archive loses its archive extension, a
/// folder keeps every dot (`HD.Weapons` is not `HD.Vehicles`). Case and runs
/// of separators are ignored, so `My Mod.zip` and `my_mod.zip` are one package,
/// while non-ASCII letters are kept, so two Cyrillic names stay distinct.
pub(super) fn package_identity_name(path: &Path) -> String
{
    let file_name = path
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_default();
    let is_archive = path
        .extension()
        .and_then(|extension| extension.to_str())
        .map(|extension| {
            // extension-vocabulary: allow: generic archive container formats the host imports
            matches!(
                extension.to_ascii_lowercase().as_str(),
                "zip" | "7z" | "rar" | "wrap"
            )
        })
        .unwrap_or(false);
    let name = if is_archive
    {
        path.file_stem()
            .map(|stem| stem.to_string_lossy().to_string())
            .unwrap_or(file_name)
    }
    else
    {
        file_name
    };
    let mut identity = String::new();
    let mut separator = false;
    for ch in name.chars().flat_map(char::to_lowercase)
    {
        if ch.is_alphanumeric()
        {
            if separator && !identity.is_empty()
            {
                identity.push('_');
            }
            separator = false;
            identity.push(ch);
        }
        else
        {
            separator = true;
        }
    }
    return identity;
}
