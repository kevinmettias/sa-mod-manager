
/// GTA IV/V have no ModLoader, so an unrecognised top-level payload folder
/// keeps its own name under the game root (`menyooStuff/` for Menyoo). Without
/// this its contents would be flattened into the root.
fn adapter_unknown_folder_target(
    game_root: &Path,
    source: &str,
    candidate: &InstallCandidate,
) -> Option<PathBuf>
{
    let source = normalize_path(source);
    let source_is_file = candidate
        .file_paths
        .iter()
        .any(|path| normalize_path(path).eq_ignore_ascii_case(&source));
    let shape = if source_is_file
    {
        SourceShape::File
    }
    else
    {
        SourceShape::Folder
    };
    return plan_adapter(game_root).unknown_folder_target(game_root, &source, shape);
}

/// A payload that contains a runtime loader/proxy DLL or a game executable is
/// a bootstrap action as a whole: copying it as ordinary mod content would
/// replace the runtime layer without approval.
fn is_bootstrap_payload_candidate(candidate: &InstallCandidate) -> bool
{
    let loaders = crate::constants::loader_proxy_file_names();
    let executables = crate::constants::game_executable_names();
    return candidate.file_paths.iter().any(|path| {
        let name = path
            .rsplit('/')
            .next()
            .unwrap_or(path)
            .to_ascii_lowercase();
        loaders.iter().any(|known| *known == name) || executables.iter().any(|known| *known == name)
    });
}

fn adapter_overlay_target(game_root: &Path, source: &str) -> Option<PathBuf>
{
    // Overlay recognition is the adapter's strategy: each game knows which
    // tree prefixes its install already carries.
    return plan_adapter(game_root).overlay_target(game_root, source);
}

fn make_install_plan(
    report: &PackageReport,
    options: &CommandOptions,
    parts: CompletedPlanParts,
) -> InstallPlan
{
    let mut operations = parts.operations;
    let mut warnings = parts.warnings;
    drop_user_data_operations(report, options, &mut operations, &mut warnings);
    let reshade_shader_operations_value = crate::planning::graphics_overlay::reshade_shader_operations(
        report,
        &options.game_root,
    );
    operations.extend(reshade_shader_operations_value);
    crate::planning::plan_dedupe::collapse_covered_operations(&mut operations, report);
    crate::planning::plan_dedupe::split_enclosing_operations(&mut operations, report);
    dedupe_operations(&mut operations);
    retarget_option_overlays(&mut operations, report);
    warnings.extend(
        crate::planning::plan_dedupe::selected_option_collisions(&operations, report)
            .iter()
            .map(crate::planning::plan_dedupe::option_collision_message),
    );
    order_overlay_operations(&mut operations);
    let includes = includes_with_recorded_choices(report, &operations, &options.includes);
    return InstallPlan {
        package_id: parts.package_id,
        package: report.package.clone(),
        game_root: options.game_root.clone(),
        profile: options.profile.clone(),
        operations,
        skipped_options: skipped_options(report, &includes),
        included_options: includes.into_iter().collect(),
        warnings,
        selection_warnings: Vec::new(),
    };
}

/// A package of game saves and the user-profile files written beside them has
/// nothing to install into the game; the save folder (and the save commands)
/// own that data. Drop such operations so the plan is empty and the manual
/// payloads explain what to do instead. A stray save in a real mod package is
/// not enough: the source must contain a save *and* no non-document file that
/// is not user data.
fn drop_user_data_operations(
    report: &PackageReport,
    options: &CommandOptions,
    operations: &mut Vec<InstallOperation>,
    warnings: &mut Vec<String>,
)
{
    let Some(adapter) = discover_install_at(&options.game_root).map(|install| install.adapter) else {
        return;
    };
    operations.retain(|operation| {
        let source = normalize_path(&operation.source_root).to_ascii_lowercase();
        let names: Vec<&str> = report
            .entries
            .iter()
            .filter(|entry| !entry.is_dir)
            .filter(|entry| {
                let path = normalize_path(&entry.path).to_ascii_lowercase();
                source == "."
                    || path == source
                    || path.starts_with(&format!("{source}/"))
            })
            .filter_map(|entry| entry.path.rsplit('/').next())
            .filter(|name| !is_documentation_file_name(name))
            .collect();
        let has_save = names.iter().any(|name| adapter.is_save_file_name(name));
        let user_data_only = has_save
            && names
                .iter()
                .all(|name| adapter.is_user_data_file_name(name));
        if user_data_only
        {
            warnings.push(format!(
                "user-data source skipped: {} (use the save folder, not the game root)",
                operation.source_root
            ));
        }
        return !user_data_only;
    });
}

fn is_documentation_file_name(name: &str) -> bool
{
    let lower = name.to_ascii_lowercase();
    if is_readme_name(&lower)
    {
        return true;
    }
    let Some((_, extension)) = lower.rsplit_once('.') else {
        return false;
    };
    return matches!(
        extension,
        "txt" | "md" | "html" | "htm" | "url" | "lnk" | "jpg" | "jpeg" | "png" | "nfo"
    );
}

/// Within one destination, a smaller operation is an overlay (a settings
/// variant beside the full tree) and must copy after the larger one so its
/// files win. Readme operations and candidate operations are mixed here, so
/// this ordering is applied to the finished plan rather than to candidates.
fn order_overlay_operations(operations: &mut [InstallOperation])
{
    // An option routed onto the tree it overlays copies after that tree, also
    // when it lands in a folder inside the tree's destination.
    let mut overlays: BTreeSet<String> = operations
        .iter()
        .filter(|operation| operation.notes.iter().any(|note| note.starts_with("overlay of `")))
        .map(|operation| operation.source_root.clone())
        .collect();
    for (index, operation) in operations.iter().enumerate()
    {
        for other in operations.iter().skip(index + 1)
        {
            if !is_same_target_root(&operation.target_root, &other.target_root)
                || operation.file_count == other.file_count
            {
                continue;
            }
            let smaller = if operation.file_count < other.file_count
            {
                &operation.source_root
            }
            else
            {
                &other.source_root
            };
            overlays.insert(smaller.clone());
        }
    }
    if overlays.is_empty()
    {
        return;
    }
    operations.sort_by(|left, right| {
        let left_overlay = overlays.contains(&left.source_root);
        let right_overlay = overlays.contains(&right.source_root);
        return left_overlay.cmp(&right_overlay);
    });
}

/// The option groups the plan leaves out, judged by the same rule that
/// decides whether it installs them: an include in any case, or one of a
/// parent folder, selects an option.
/// The caller's includes, and for a wrap the options its recorded roots
/// install: the wrap carries the choice the exporting game made as roots,
/// not as includes, and an imported mod must still list it as chosen.
fn includes_with_recorded_choices(
    report: &PackageReport,
    operations: &[InstallOperation],
    includes: &BTreeSet<String>,
) -> BTreeSet<String>
{
    let mut chosen = includes.clone();
    if report.manifest_roots.is_empty()
    {
        return chosen;
    }
    for option in &report.option_groups
    {
        let option_key = normalize_path(option).to_ascii_lowercase();
        let installed = operations.iter().any(|operation| {
            let source = normalize_path(&operation.source_root).to_ascii_lowercase();
            return source == option_key || source.starts_with(&format!("{option_key}/"));
        });
        if installed
        {
            chosen.insert(option.clone());
        }
    }
    return chosen;
}

fn skipped_options(report: &PackageReport, includes: &BTreeSet<String>) -> Vec<String>
{
    return report
        .option_groups
        .iter()
        .filter(|option| !is_option_selected(includes, option, &report.option_groups))
        .cloned()
        .collect();
}

/// Whether the user selected an option, or a parent folder of it. Choosing a
/// language or option container selects its subtree; requiring every nested
/// path to be listed separately makes a container include impossible.
fn is_option_selected(includes: &BTreeSet<String>, source: &str, option_groups: &[String]) -> bool
{
    let source = normalize_path(source);
    let source_key = source.to_ascii_lowercase();
    return includes.iter().any(|include| {
        let include = normalize_path(include);
        let include_key = include.to_ascii_lowercase();
        let selects = source_key == include_key
            || source_key.starts_with(&(include_key.clone() + "/"));
        if !selects
        {
            return false;
        }
        // A nested option group is its own choice: selecting the parent
        // language must not pull in every settings variant under it.
        return !option_groups.iter().any(|option| {
            let option_key = normalize_path(option).to_ascii_lowercase();
            return option_key.starts_with(&(include_key.clone() + "/"))
                && option_key != source_key
                && source_key.starts_with(&(option_key.clone() + "/"));
        });
    });
}

/// The install root an accepted readme proposal adds: resolved exactly as the
/// automatic import resolves the same instruction, so the two cannot differ.
pub(crate) fn readme_copy_install_root(request: ReadmeCopyInstallRoot<'_>) -> ModInstallRootJson
{
    let source = normalize_path(request.source);
    let target = normalize_path(request.target);
    let Ok(resolved) = resolve_readme_target(request.game_root, request.package_id, &target) else
    {
        // A target that leaves the game: kept as written, so the install-root
        // validation the caller runs refuses it.
        return ModInstallRootJson {
            source,
            kind: readme_target_kind(&target).to_string(),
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
fn resolve_readme_target(game_root: &Path, package_id: &str, target: &str) -> Result<ReadmeTarget, AppError>
{
    let target_kind = readme_target_kind(target);
    let target_root = if is_canonical_readme_target(target)
    {
        let root = target_root_for(&target_kind, game_root, package_id);
        if is_package_gta3_img_target(target)
        {
            root.join("gta3.img")
        }
        else
        {
            root
        }
    }
    else
    {
        let path = path_from_package_root(target)?;
        game_root.join(path)
    };
    return Ok(overlay_readme_target(OverlayReadmeTarget {
        game_root,
        package_id,
        target,
        target_kind,
        target_root,
    }));
}

/// Target words that name a destination kind rather than a literal path, so
/// they resolve through the adapter's placement strategy.
fn is_canonical_readme_target(target: &str) -> bool
{
    if is_package_gta3_img_target(target)
    {
        return true;
    }
    return matches!(
        normalize_path(target).to_ascii_lowercase().as_str(),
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
    );
}

fn overlay_readme_target(
    request: OverlayReadmeTarget<'_>,
) -> ReadmeTarget
{
    let OverlayReadmeTarget {
        game_root,
        package_id,
        target,
        target_kind,
        target_root,
    } = request;
    let adapter = plan_adapter(game_root);
    if target_kind != TargetKind::DirectManaged || !adapter.is_modloader_overlay_target(target)
    {
        return ReadmeTarget { kind: target_kind, root: target_root };
    }
    let Ok(relative) = path_from_package_root(target) else
    {
        return ReadmeTarget { kind: target_kind, root: target_root };
    };
    let loader = target_root_for(&TargetKind::ModLoader, game_root, package_id);
    return ReadmeTarget { kind: TargetKind::ModLoader, root: loader.join(relative) };
}
/// Order a plan for apply: required operations before optional ones, then by
/// target kind. The sort is stable and has no further key, so operations that
/// tie keep the planner's order; that order puts an overlay after the tree it
/// overlays, and re-sorting by source name would let the tree win again.
 // literal: allow UI tuning threshold is local to this control
pub(crate) fn sort_operations_for_apply(plan: &mut InstallPlan)
{
    plan.operations.sort_by(|left, right| {
        left.optional
            .cmp(&right.optional)
            .then_with(|| target_order(&left.target_kind).cmp(&target_order(&right.target_kind)))
    });
}

struct ReadmeTarget
{
    kind: TargetKind,
    root: PathBuf,
}

/// A ModLoader game keeps a readme's copy of a game asset folder in its
/// virtual tree: `models/` becomes `modloader/<package>/models/`, never a copy
/// over the vanilla game files.
/// A readme-declared target to resolve against the adapter's overlay rules.
struct OverlayReadmeTarget<'a>
{
    game_root: &'a Path,
    package_id: &'a str,
    target: &'a str,
    target_kind: TargetKind,
    target_root: PathBuf,
}

/// Whether a caller's include selection names this source (an exact path or a
/// folder containing it).
fn is_include_naming_source(includes: &BTreeSet<String>, source: &str) -> bool
{
    let source = normalize_path(source).to_ascii_lowercase();
    return includes.iter().any(|include| {
        let include = normalize_path(include).to_ascii_lowercase();
        return source == include || source.starts_with(&format!("{include}/"));
    });
}

fn is_source_file(source: &str, entries: &[PackageEntry]) -> bool
{
    let source = normalize_path(source);
    return entries
        .iter()
        .any(|entry| !entry.is_dir && normalize_path(&entry.path) == source);
}

/// A readme target meaning "the gta3.img folder inside this mod's own
/// ModLoader folder". Analysis cannot name that folder (it may be reading a
/// library copy, and the mod's id is decided at plan time), so the plan
/// resolves the token like the other canonical target words.
pub(crate) const PACKAGE_GTA3_IMG_TARGET: &str = "modloader/gta3.img";

fn target_root_for(kind: &TargetKind, game_root: &Path, package_id: &str) -> PathBuf
{
    // Placement is the adapter's strategy: GTA IV/V loader layouts, Saints Row's
    // game-root content, and the SA ModLoader/CLEO layout live in `game.rs`.
    return plan_adapter(game_root).target_root(kind, game_root, package_id);
}

/// The adapter that owns a plan target. Detection is local and read-only; an
/// undetected root keeps the historical SA placement so existing behaviour is
/// unchanged.
fn plan_adapter(game_root: &Path) -> GameAdapterId
{
    return discover_install_at(game_root)
        .map(|install| install.adapter)
        .unwrap_or(GameAdapterId::GtaSa);
}

fn is_package_gta3_img_target(target: &str) -> bool
{
    return normalize_path(target).eq_ignore_ascii_case(PACKAGE_GTA3_IMG_TARGET);
}

fn readme_target_kind(target: &str) -> TargetKind
{
    if is_package_gta3_img_target(target)
    {
        return TargetKind::ModLoader;
    }
    return match normalize_path(target).to_ascii_lowercase().as_str()
    {
        "cleo" => TargetKind::Cleo,
        "cleo_text" | "cleo/cleo_text" => TargetKind::CleoText,
        "cleo_plugins" | "cleo_plugin" | "cleo/cleo_plugins" => TargetKind::CleoPlugin,
        "cleo_modules" | "cleo_module" | "cleo/cleo_modules" => TargetKind::CleoModules,
        "cleo_saves" | "cleo_save" | "cleo/cleo_saves" => TargetKind::CleoSaves,
        "scripts" | "script" => TargetKind::Scripts,
        "modloader" => TargetKind::ModLoader,
        "." => TargetKind::DirectManaged,
        _ => TargetKind::DirectManaged,
    };
}
