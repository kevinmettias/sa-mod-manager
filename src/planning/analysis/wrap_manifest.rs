//! Reads and validates a `.wrap` manifest's install roots before the package is classified.

use crate::prelude::{
    AppError, BTreeMap, Deserialize, DestinationId, ManifestInstallRoot, PackageKind, PackageReport,
    Path, TargetKind, normalize_path, path_from_package_root, read_package_text_file,
    refuse_content_for_another_game,
};

pub(super) const MANIFEST_README_MAX_BYTES: usize = 64 * 1024;

/// Parse a `.wrap` manifest before classification. Its entry is then removed
/// from the package content: the manifest is metadata, never a payload or
/// manual step, and a later export writes a fresh one.
pub(super) fn collect_wrap_manifest_roots(report: &mut PackageReport) -> Result<(), AppError>
{
    let Some(manifest_path) = wrap_manifest_path(report) else {
        if matches!(report.kind, PackageKind::Wrap)
        {
            return Err(AppError::Usage(
                ".wrap package must contain wrap.json, manifest.json, or package.wrap.json"
                    .to_string(),
            ));
        }
        return Ok(());
    };
    let Some(text) =
        read_package_text_file(&report.package, &manifest_path, MANIFEST_README_MAX_BYTES)?
    else {
        return Ok(());
    };
    let parsed = serde_json::from_str::<WrapManifestFile>(&text);
    // Outside a .wrap package, `manifest.json` is as often another tool's
    // metadata (a Thunderstore package's, for one). One that declares no
    // install roots is not a .wrap manifest and stays package content; a
    // .wrap package must carry a valid one.
    let declares_roots = parsed
        .as_ref()
        .is_ok_and(|manifest| !manifest.install_roots.is_empty());
    if !matches!(report.kind, PackageKind::Wrap) && !declares_roots
    {
        return Ok(());
    }
    let manifest = parsed
        .map_err(|err| AppError::Usage(format!("invalid .wrap manifest {manifest_path}: {err}")))?;
    let context = crate::game::GameContext::resolve(&report.game_root);
    let aliases = context.placement_spec().map(|spec| return &spec.destination_aliases);
    validate_wrap_manifest(report, &manifest_path, &manifest, aliases)?;
    refuse_content_for_another_game(manifest.game.as_deref(), &report.game_root, ".wrap package")?;
    if matches!(report.kind, PackageKind::Wrap)
    {
        // The manifest is the wrapper's own metadata, not mod content. Leaving
        // it in the entry list made it a manual placement step and made a
        // re-export refuse because the source already held a `wrap.json`.
        report.entries.retain(|entry| {
            entry.is_dir || !normalize_path(&entry.path).eq_ignore_ascii_case(&manifest_path)
        });
    }
    let roots = manifest
        .install_roots
        .into_iter()
        .map(|root| return manifest_install_root_from_json(root, aliases))
        .collect();
    report.manifest_roots = roots;
    if !report.manifest_roots.is_empty()
    {
        report
            .context_hints
            .insert(format!("using explicit .wrap manifest: {manifest_path}"));
    }
    return Ok(());
}

pub(super) fn wrap_manifest_path(report: &PackageReport) -> Option<String>
{
    let known = ["wrap.json", "manifest.json", "package.wrap.json"];
    return report.entries.iter().find_map(|entry| {
        if entry.is_dir
        {
            return None;
        }
        let normalized = normalize_path(&entry.path);
        let lower = normalized.to_ascii_lowercase();
        if known
            .iter()
            .any(|name| lower == *name || lower.ends_with(&format!("/{name}")))
        {
            Some(normalized)
        }
        else
        {
            None
        }
    });
}

pub(super) fn validate_wrap_manifest(
    report: &PackageReport,
    manifest_path: &str,
    manifest: &WrapManifestFile,
    aliases: Option<&BTreeMap<String, DestinationId>>,
) -> Result<(), AppError>
{
    if manifest.install_roots.is_empty()
    {
        return Err(AppError::Usage(format!(
            ".wrap manifest {manifest_path} must define at least one install_roots entry"
        )));
    }
    for (idx, root) in manifest.install_roots.iter().enumerate()
    {
        validate_wrap_install_root(report, manifest_path, idx, root, aliases)?;
    }
    return Ok(());
}

pub(super) fn validate_wrap_install_root(
    report: &PackageReport,
    manifest_path: &str,
    idx: usize,
    root: &WrapInstallRootFile,
    aliases: Option<&BTreeMap<String, DestinationId>>,
) -> Result<(), AppError>
{
    let source = normalize_path(&root.source);
    let target = normalize_path(&root.target);
    validate_wrap_relative_path(WrapRelativePathField { manifest_path, idx, field: "source", value: &source })?;
    validate_wrap_relative_path(WrapRelativePathField { manifest_path, idx, field: "target", value: &target })?;
    validate_wrap_kind(manifest_path, idx, &root.kind, aliases)?;
    path_from_package_root(&target).map_err(|err| {
        AppError::Usage(format!(
            ".wrap manifest {manifest_path} install_roots[{idx}].target is invalid: {err}"
        ))
    })?;
    if !has_wrap_source(report, &source)
    {
        return Err(AppError::Usage(format!(
            ".wrap manifest {manifest_path} install_roots[{idx}].source does not exist in package: {source}"
        )));
    }
    return Ok(());
}

pub(super) struct WrapRelativePathField<'a>
{
    pub(super) manifest_path: &'a str,
    pub(super) idx: usize,
    pub(super) field: &'a str,
    pub(super) value: &'a str,
}

pub(super) fn validate_wrap_relative_path(path_field: WrapRelativePathField<'_>) -> Result<(), AppError>
{
    let manifest_path = path_field.manifest_path;
    let idx = path_field.idx;
    let field = path_field.field;
    let value = path_field.value;
    if value.trim().is_empty()
    {
        return Err(AppError::Usage(format!(
            ".wrap manifest {manifest_path} install_roots[{idx}].{field} must not be empty"
        )));
    }
    let path = Path::new(value);
    // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
    if path.is_absolute() || value.starts_with('/') || has_parent_segment(value)
    {
        return Err(AppError::Usage(format!(
            ".wrap manifest {manifest_path} install_roots[{idx}].{field} must be a relative package path: {value}"
        )));
    }
    return Ok(());
}

pub(super) fn has_parent_segment(value: &str) -> bool
{
    return value.split('/').any(|part| part == "..");
}

pub(super) fn validate_wrap_kind(
    manifest_path: &str,
    idx: usize,
    kind: &str,
    aliases: Option<&BTreeMap<String, DestinationId>>,
) -> Result<(), AppError>
{
    return if target_kind_from_manifest(kind, aliases).is_some()
    {
        Ok(())
    }
    else
    {
        Err(AppError::Usage(format!(
            ".wrap manifest {manifest_path} install_roots[{idx}].kind is unsupported: {kind}"
        )))
    };
}

pub(super) fn has_wrap_source(report: &PackageReport, source: &str) -> bool
{
    if source == "."
    {
        return true;
    }
    return report.entries.iter().any(|entry| {
        let path = normalize_path(&entry.path);
        path == source || path.starts_with(&format!("{source}/"))
    });
}

pub(super) fn default_manifest_kind() -> String
{
    return TargetKind::DIRECT_MANAGED.key().to_string();
}

#[derive(Deserialize)]
pub(super) struct WrapManifestFile
{
    #[serde(default, alias = "install")]
    pub(super) install_roots: Vec<WrapInstallRootFile>,
    /// The game the roots were made for, when the manager wrote the wrap.
    #[serde(default)]
    pub(super) game: Option<String>,
}

#[derive(Deserialize)]
pub(super) struct WrapInstallRootFile
{
    pub(super) source: String,
    pub(super) target: String,
    #[serde(default = "default_manifest_kind")]
    pub(super) kind: String,
    #[serde(default)]
    pub(super) optional: bool,
    #[serde(default = "is_default_manifest_enabled")]
    pub(super) enabled: bool,
    #[serde(default)]
    pub(super) notes: Vec<String>,
}

pub(super) fn is_default_manifest_enabled() -> bool
{
    return true;
}

pub(super) fn manifest_install_root_from_json(
    root: WrapInstallRootFile,
    aliases: Option<&BTreeMap<String, DestinationId>>,
) -> ManifestInstallRoot
{
    return ManifestInstallRoot {
        source: normalize_path(&root.source),
        target: normalize_path(&root.target),
        kind: target_kind_from_manifest(&root.kind, aliases)
            .unwrap_or(TargetKind::DIRECT_MANAGED),
        optional: root.optional,
        enabled: root.enabled,
        notes: root.notes,
    };
}

pub(super) fn target_kind_from_manifest(
    kind: &str,
    aliases: Option<&BTreeMap<String, DestinationId>>,
) -> Option<TargetKind>
{
    let lower = kind.trim().to_ascii_lowercase().replace('\\', "/");
    let canonical = aliases
        .and_then(|map| return map.get(&lower))
        .map(|destination| return destination.as_str().to_string())
        .unwrap_or(lower);
    return DestinationId::parse(&canonical)
        .ok()
        .map(TargetKind::custom);
}
