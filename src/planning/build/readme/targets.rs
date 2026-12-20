//! Where a readme copy instruction's target lands, and the install root an accepted readme proposal adds.

use super::{Path, ModInstallRootJson, normalize_path, target_template, AppError, target_root_for, path_from_package_root, PlanPlacement, TargetKind, PathBuf};

/// Build the `mod.json` install root a readme "copy source -> target" instruction
/// implies, using the exact kind/target mapping the automatic import path uses so
/// a hand-accepted proposal is indistinguishable from an auto-detected one.
pub(crate) struct ReadmeCopyInstallRoot<'a>
{
    pub(crate) source: &'a str,
    pub(crate) target: &'a str,
    pub(crate) package_id: &'a str,
    /// The install the root is for: placement is the game's own strategy.
    pub(crate) game_root: &'a Path,
}

/// The install root an accepted readme proposal adds: resolved exactly as the
/// automatic import resolves the same instruction, so the two cannot differ.
pub(crate) fn readme_copy_install_root(request: ReadmeCopyInstallRoot<'_>) -> ModInstallRootJson
{
    let source = normalize_path(request.source);
    let target = normalize_path(request.target);
    let placement = PlanPlacement::resolve(request.game_root);
    let Ok(resolved) = resolve_readme_target(&placement, request.package_id, &target) else
    {
        // A target that leaves the game: kept as written, so the install-root
        // validation the caller runs refuses it.
        return ModInstallRootJson {
            source,
            kind: readme_target_kind(&placement, &target).to_string(),
            target,
            enabled: true,
            optional: false,
        };
    };
    let target = match resolved.root.strip_prefix(request.game_root)
    {
        Ok(relative) if relative.as_os_str().is_empty() => ".".to_string(),
        Ok(relative) => normalize_path(&relative.display().to_string()),
        Err(_) => target_template(&resolved.kind, request.package_id),
    };
    return ModInstallRootJson {
        source,
        target,
        kind: resolved.kind.to_string(),
        enabled: true,
        optional: false,
    };
}

// literal: allow UI tuning threshold is local to this control
/// Where a readme copy to `target` lands. A canonical loader word resolves
/// through the game's placement strategy, so a bare "modloader" is the
/// manager's own package folder, the same target the detector candidates use;
/// a literal path stays under the game root; and on a ModLoader game a game
/// asset folder goes into the package's own ModLoader folder.
pub(in crate::planning::build) fn resolve_readme_target(placement: &PlanPlacement, package_id: &str, target: &str) -> Result<ReadmeTarget, AppError>
{
    let game_root = placement.game_root();
    let archive_target = placement
        .readme_target("gta3_img")
        .filter(|archive| normalize_path(target).eq_ignore_ascii_case(archive));
    let target_kind = if archive_target.is_some()
    {
        TargetKind::MODLOADER
    }
    else
    {
        readme_target_kind(placement, target)
    };
    let target_root = if let Some(archive) = archive_target
    {
        let archive_name = archive.rsplit('/').next().unwrap_or(archive);
        target_root_for(placement, &target_kind, package_id).join(archive_name)
    }
    else if is_canonical_readme_target(placement, target)
    {
        target_root_for(placement, &target_kind, package_id)
    }
    else
    {
        let path = path_from_package_root(target)?;
        game_root.join(path)
    };
    return Ok(overlay_readme_target(OverlayReadmeTarget {
        placement,
        package_id,
        target,
        target_kind,
        target_root,
    }));
}

/// Target words that name a destination kind rather than a literal path, so
/// they resolve through the placement strategy: the host's canonical words or
/// a destination key the loaded package's placement map declares.
pub(in crate::planning::build) fn is_canonical_readme_target(placement: &PlanPlacement, target: &str) -> bool
{
    let normalized = normalize_path(target).to_ascii_lowercase();
    if matches!(
        normalized.as_str(),
        "cleo"
            | "cleo_text"
            | "cleo_plugins"
            | "cleo_plugin"
            | "cleo_modules"
            | "cleo_module"
            | "cleo_saves"
            | "cleo_save"
            | "cleo/cleo_text"
            | "cleo/cleo_plugins"
            | "cleo/cleo_modules"
            | "cleo/cleo_saves"
            | "scripts"
            | "script"
            | "modloader"
            | "."
    )
    {
        return true;
    }
    return placement.has_destination(&normalized);
}

pub(in crate::planning::build) fn overlay_readme_target(
    request: OverlayReadmeTarget<'_>,
) -> ReadmeTarget
{
    let OverlayReadmeTarget {
        placement,
        package_id,
        target,
        target_kind,
        target_root,
    } = request;
    if target_kind != TargetKind::DIRECT_MANAGED || !placement.is_modloader_overlay_target(target)
    {
        return ReadmeTarget { kind: target_kind, root: target_root };
    }
    let Ok(relative) = path_from_package_root(target) else
    {
        return ReadmeTarget { kind: target_kind, root: target_root };
    };
    let loader = target_root_for(placement, &TargetKind::MODLOADER, package_id);
    return ReadmeTarget { kind: TargetKind::MODLOADER, root: loader.join(relative) };
}

pub(in crate::planning::build) struct ReadmeTarget
{
    pub(in crate::planning::build) kind: TargetKind,
    pub(in crate::planning::build) root: PathBuf,
}

/// A ModLoader game keeps a readme's copy of a game asset folder in its
/// virtual tree: `models/` becomes `modloader/<package>/models/`, never a copy
/// over the vanilla game files.
/// A readme-declared target to resolve against the adapter's overlay rules.
pub(in crate::planning::build) struct OverlayReadmeTarget<'a>
{
    pub(in crate::planning::build) placement: &'a PlanPlacement,
    pub(in crate::planning::build) package_id: &'a str,
    pub(in crate::planning::build) target: &'a str,
    pub(in crate::planning::build) target_kind: TargetKind,
    pub(in crate::planning::build) target_root: PathBuf,
}

/// A readme target meaning "the gta3.img folder inside this mod's own
/// ModLoader folder", used by tests that check the GTA SA package's declared
/// `gta3_img` target. Production resolution reads the package placement data.
#[cfg(test)]
pub(crate) const PACKAGE_GTA3_IMG_TARGET: &str = "modloader/gta3.img";

pub(in crate::planning::build) fn readme_target_kind(
    placement: &PlanPlacement,
    target: &str,
) -> TargetKind
{
    let normalized = normalize_path(target).to_ascii_lowercase();
    return match normalized.as_str()
    {
        "cleo" => TargetKind::CLEO,
        "cleo_text" | "cleo/cleo_text" => TargetKind::CLEO_TEXT,
        "cleo_plugins" | "cleo_plugin" | "cleo/cleo_plugins" => TargetKind::CLEO_PLUGIN,
        "cleo_modules" | "cleo_module" | "cleo/cleo_modules" => TargetKind::CLEO_MODULES,
        "cleo_saves" | "cleo_save" | "cleo/cleo_saves" => TargetKind::CLEO_SAVES,
        "scripts" | "script" => TargetKind::SCRIPTS,
        "modloader" => TargetKind::MODLOADER,
        "." => TargetKind::DIRECT_MANAGED,
        _ =>
        {
            if placement.has_destination(&normalized)
                && let Ok(id) = crate::prelude::DestinationId::parse(&normalized)
            {
                return TargetKind::custom(id);
            }
            TargetKind::DIRECT_MANAGED
        }
    };
}
