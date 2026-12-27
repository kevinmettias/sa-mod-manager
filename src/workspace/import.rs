use crate::prelude::*;

mod preparation;
mod operation_plan;
mod mod_id;
mod execution;
mod library_source;
mod manifest;
mod target_template;

pub(crate) use self::preparation::PreparedImport;
use self::preparation::prepare_import_with_id;
#[cfg(test)]
use self::preparation::{is_installer_payload, prepare_import, refused_package_file};
pub(crate) use self::operation_plan::{
    ImportOperationPreview, authorized_operation_plan, preview_import_operation,
};
pub(crate) use self::mod_id::import_mod_id;
use self::mod_id::{earlier_reading_id, refuse_foreign_id_takeover};
#[cfg(test)]
use self::mod_id::package_identity_name;
use self::execution::{CaptureMode, import_package_with_options_as_inner};
pub(crate) use self::library_source::PendingSourceSwap;
use self::library_source::stage_import_source;
#[cfg(test)]
pub(crate) use self::library_source::replace_import_source;
#[cfg(test)]
use self::library_source::remove_directory_if_exists;
pub(crate) use self::manifest::read_import_manifest;
use self::manifest::{ImportManifestRequest, write_import_manifest};
pub(crate) use self::target_template::target_template;

/// Whether an import includes every detected option group or honours the
/// profile's stored choices.
#[derive(Clone, Copy)]
pub(crate) enum OptionSelection
{
    IncludeAll,
    DeclaredOnly,
}

impl OptionSelection
{
    pub(crate) fn has_all_inclusions(self) -> bool
    {
        return matches!(self, OptionSelection::IncludeAll);
    }
}

/// Whether an import refreshes the profile's install roots from the package.
#[derive(Clone, Copy)]
pub(crate) enum RootRefresh
{
    Refresh,
    Keep,
}

impl RootRefresh
{
    pub(crate) fn is_refreshing(self) -> bool
    {
        return matches!(self, RootRefresh::Refresh);
    }
}

/// Preview the roots an import would plan, without touching the library, the
/// profile or the game. Uses the same analysis, refusals and plan builder as a
/// real import, so adopting it later (`--refresh-roots`) cannot surprise the
/// user with different destinations.
pub(crate) fn preview_import(
    package: &Path,
    options: &CommandOptions,
    include_all_options: OptionSelection,
    as_id: Option<&str>,
) -> Result<(), AppError>
{
    // The plan the import would write: under `--as-id`, that id's ModLoader
    // folder and its stored option choices.
    let prepared = prepare_import_with_id(package, options, include_all_options, as_id)?;
    let live = super::live_package::is_package_live_inside_game(
        &options.game_root,
        &prepared.plan.package,
    );
    if live
    {
        crate::progressln!(
            "note: this is a live folder; the fresh analysis below is not applied automatically"
        );
    }
    print_install_plan(&prepared.plan);
    super::live_package::print_root_drift(
        &prepared.plan,
        &prepared.report.option_groups,
        &options.game_root,
    );
    print_recovered_manual_steps(&prepared.report, &prepared.plan);
    if live
    {
        crate::progressln!(
            "dry run: nothing extracted or written; this is a live folder, so a run deploys it in place and import never copies it"
        );
        return Ok(());
    }
    crate::progressln!(
        "dry run: nothing imported or written; run `import \"{}\" --refresh-roots` to adopt these roots",
        package.display()
    );
    return Ok(());
}

/// Import a package, optionally selecting every detected option group. The
/// chosen roots are persisted in `mod.json`, so the option decision survives.
pub(crate) fn import_package_with_options(
    package: &Path,
    options: &CommandOptions,
    include_all_options: OptionSelection,
    refresh_roots: RootRefresh,
) -> Result<(), AppError>
{
    return import_package_with_options_as(ImportRequest {
        package,
        options,
        include_all_options: include_all_options.has_all_inclusions(),
        refresh_roots: refresh_roots.is_refreshing(),
        as_id: None,
    });
}

/// Import with an explicit mod id: an update of an existing mod reuses its id
/// even when the new release archive has a different name.
pub(crate) fn import_package_with_options_as(
    request: ImportRequest<'_>,
) -> Result<(), AppError>
{
    return import_package_with_options_as_inner(request, CaptureMode::PreImport);
}

/// Import for a caller that already captured (and durably recorded) the
/// pre-import version. The source swap then cannot happen before the rollback
/// identity is on disk.
pub(crate) fn import_package_with_options_as_preserving_capture(
    request: ImportRequest<'_>,
) -> Result<(), AppError>
{
    return import_package_with_options_as_inner(request, CaptureMode::AlreadyCaptured);
}

/// One import: the package, the command options it runs under, how option
/// groups and install roots are treated, and an optional explicit mod id.
pub(crate) struct ImportRequest<'a>
{
    pub(crate) package: &'a Path,
    pub(crate) options: &'a CommandOptions,
    pub(crate) include_all_options: bool,
    pub(crate) refresh_roots: bool,
    /// An update of an existing mod reuses its id even when the new release
    /// archive has a different name.
    pub(crate) as_id: Option<&'a str>,
}

#[cfg(test)]
mod tests;
