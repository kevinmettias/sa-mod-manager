use crate::prelude::*;

mod preparation;
mod operation_plan;
mod mod_id;
mod execution;
mod library_source;
mod manifest;
mod outline;
mod package_options;
pub mod target_template;

pub(crate) use self::preparation::PreparedImport;
use self::preparation::prepare_import_with_id;
#[cfg(test)]
use self::preparation::{is_installer_payload, prepare_import, refused_package_file};
pub use self::operation_plan::{authorized_operation_plan, preview_import_operation};
pub(crate) use self::operation_plan::ImportOperationPreview;
pub use self::mod_id::import_mod_id;
use self::mod_id::{earlier_reading_id, refuse_foreign_id_takeover};
#[cfg(test)]
use self::mod_id::package_identity_name;
use self::execution::{CaptureMode, StoredChoice, import_package_with_options_as_inner};
pub use self::outline::{PackageOutline, outline_package};
pub use self::package_options::PackageOption;
use self::package_options::options_of;
pub(crate) use self::library_source::PendingSourceSwap;
use self::library_source::stage_import_source;
#[cfg(test)]
pub(crate) use self::library_source::replace_import_source;
#[cfg(test)]
use self::library_source::remove_directory_if_exists;
pub use self::manifest::read_import_manifest;
use self::manifest::{ImportManifestRequest, write_import_manifest};
pub(crate) use self::target_template::target_template;

/// Which option groups an import takes: every one that is found, those that are
/// named or else stored on the mod, or exactly the named ones.
#[derive(Clone, Copy)]
pub enum OptionSelection
{
    IncludeAll,
    DeclaredOnly,
    Exactly,
}

impl OptionSelection
{
    pub fn has_all_inclusions(self) -> bool
    {
        return matches!(self, OptionSelection::IncludeAll);
    }
}

/// Whether an import refreshes the profile's install roots from the package.
#[derive(Clone, Copy)]
pub enum RootRefresh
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
pub fn preview_import(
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
pub fn import_package_with_options(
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

/// Import a package with exactly the options that `options` includes. A choice that
/// an earlier import stored on the mod is replaced, and its install roots with it.
pub fn import_chosen_options(package: &Path, options: &CommandOptions) -> Result<(), AppError>
{
    let request = ImportRequest { package, options, include_all_options: false, refresh_roots: true, as_id: None };
    return import_package_with_options_as_inner(request, CaptureMode::PreImport, StoredChoice::Replaced);
}

/// Import with an explicit mod id: an update of an existing mod reuses its id
/// even when the new release archive has a different name.
pub fn import_package_with_options_as(
    request: ImportRequest<'_>,
) -> Result<(), AppError>
{
    return import_package_with_options_as_inner(request, CaptureMode::PreImport, StoredChoice::Used);
}

/// Import for a caller that already captured (and durably recorded) the
/// pre-import version. The source swap then cannot happen before the rollback
/// identity is on disk.
pub fn import_package_with_options_as_preserving_capture(
    request: ImportRequest<'_>,
) -> Result<(), AppError>
{
    return import_package_with_options_as_inner(request, CaptureMode::AlreadyCaptured, StoredChoice::Used);
}

/// One import: the package, the command options it runs under, how option
/// groups and install roots are treated, and an optional explicit mod id.
pub struct ImportRequest<'a>
{
    pub package: &'a Path,
    pub options: &'a CommandOptions,
    pub include_all_options: bool,
    pub refresh_roots: bool,
    /// An update of an existing mod reuses its id even when the new release
    /// archive has a different name.
    pub as_id: Option<&'a str>,
}

#[cfg(test)]
mod tests;
