//! The user's own game packages: checking one, installing it and removing it.
//!
//! An installed package is a folder named by its id under the installed package
//! root. It is put there by one rename from a folder beside the root, and taken
//! away by one rename into `package-trash`, so a failure half way leaves what
//! was there before.

use crate::capabilities::package_store::{
    LostPackage, PackageCheck, PackageOutcome, PackagePlace, PackageRoots, PackageSet,
    PackageSourceKind, check_package, lost_packages, package_folder_identity, packages_without,
    platform_package_roots,
};
use crate::parsing::unpack_archive_as_shipped;
use crate::prelude::*;
use crate::workspace::load_instances;

const PACKAGE_MANIFEST: &str = "package.toml";
/// The folders beside the installed package root. A folder inside the root
/// would be read as a package.
const STAGING_FOLDER: &str = "package-staging";
const TRASH_FOLDER: &str = "package-trash";

/// A package folder, or a zip unpacked into a temporary folder that goes away
/// with this value.
struct PackageSource
{
    package: PathBuf,
    unpacked: Option<TemporaryFolder>,
}

struct TemporaryFolder
{
    path: PathBuf,
}

impl Drop for TemporaryFolder
{
    fn drop(&mut self)
    {
        if self.path.exists()
            && let Err(err) = fs::remove_dir_all(&self.path)
        {
            log_warn!("could not remove the temporary folder {}: {err}", self.path.display());
        }
    }
}

impl TemporaryFolder
{
    /// A folder name nobody uses yet. The folder itself is not made.
    fn under(parent: &Path, name: &str) -> Self
    {
        return Self { path: unused_path(parent, &format!("{name}-{}", std::process::id())) };
    }
}

/// `parent/name`, or with a number behind it when that exists.
fn unused_path(parent: &Path, name: &str) -> PathBuf
{
    let first = parent.join(name);
    if !first.exists()
    {
        return first;
    }
    let mut number: u64 = 2;
    loop
    {
        let next = parent.join(format!("{name}-{number}"));
        if !next.exists()
        {
            return next;
        }
        number = number.saturating_add(1);
    }
}

impl PackageSource
{
    fn open(source: &Path) -> Result<Self, AppError>
    {
        if source.is_dir()
        {
            return Ok(Self { package: package_folder_in(source, source)?, unpacked: None });
        }
        if !source.is_file()
        {
            return Err(AppError::Usage(format!("{} does not exist", source.display())));
        }
        if !crate::reporting::has_extension_equal_to(source, "zip")
        {
            return Err(AppError::Usage(format!(
                "{} is not a game package: pass a folder with a {PACKAGE_MANIFEST}, or a .zip of one",
                source.display()
            )));
        }
        let unpacked = TemporaryFolder::under(&env::temp_dir(), "sa-mod-manager-package");
        unpack_archive_as_shipped(source, &unpacked.path)?;
        return Ok(Self { package: package_folder_in(&unpacked.path, source)?, unpacked: Some(unpacked) });
    }

    /// The verdict on the package, in terms of the folder or file the user
    /// named rather than of the folder it was unpacked into.
    fn check(&self, source: &Path, roots: &PackageRoots) -> Result<PackageCheck, AppError>
    {
        let mut check = check_package(&self.package, roots)?;
        if self.unpacked.is_some()
        {
            let unpacked = format!("{}{}", self.package.display(), std::path::MAIN_SEPARATOR);
            let texts = check
                .reasons
                .iter_mut()
                .chain(check.modules.iter_mut().flat_map(|module| return &mut module.problems));
            for text in texts
            {
                *text = text.replace(&unpacked, "");
            }
            check.directory = source.to_path_buf();
        }
        return Ok(check);
    }
}

/// The folder with the manifest: `folder` itself, or the one folder in it that
/// has one. `named` is what the user passed.
fn package_folder_in(folder: &Path, named: &Path) -> Result<PathBuf, AppError>
{
    if folder.join(PACKAGE_MANIFEST).is_file()
    {
        return Ok(folder.to_path_buf());
    }
    let mut packages = Vec::new();
    for entry in fs::read_dir(folder).with_context(|| return format!("list {}", folder.display()))?
    {
        let path = entry.with_context(|| return format!("list {}", folder.display()))?.path();
        if path.join(PACKAGE_MANIFEST).is_file()
        {
            packages.push(path);
        }
    }
    packages.sort();
    return match packages.as_slice()
    {
        [package] => Ok(package.clone()),
        [] => Err(AppError::Usage(format!(
            "{} holds no game package: there is no {PACKAGE_MANIFEST} in it or in a folder directly inside it",
            named.display()
        ))),
        several => Err(AppError::Usage(format!(
            "{} holds {} packages ({}); pass one of them",
            named.display(),
            several.len(),
            several
                .iter()
                .filter_map(|path| return path.file_name())
                .map(|name| return name.to_string_lossy().into_owned())
                .collect::<Vec<_>>()
                .join(", ")
        ))),
    };
}

/// Judge the package in a folder or zip together with the loaded packages.
pub(crate) fn validate_package(source: &Path) -> Result<PackageCheck, AppError>
{
    let roots = platform_package_roots()?;
    return PackageSource::open(source)?.check(source, &roots);
}

/// What became of a package that was to be installed or removed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum PackageChange
{
    /// It would not load, so nothing was changed.
    Refused,
    /// A dry run: nothing was changed.
    Previewed,
    Done,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct PackageInstallReport
{
    pub(crate) change: PackageChange,
    /// Where the installed package lies.
    pub(crate) destination: Option<PathBuf>,
    /// Where the package it replaces was moved.
    pub(crate) replaced_moved_to: Option<PathBuf>,
    pub(crate) replaces_installed: bool,
    pub(crate) check: PackageCheck,
}

/// Put a package among the installed ones. One that would not load is refused,
/// and so is an id that is installed already unless it is to be replaced.
pub(crate) fn install_package(
    source: &Path,
    may_replace: bool,
    dry_run: DryRun,
) -> Result<PackageInstallReport, AppError>
{
    let roots = platform_package_roots()?;
    let opened = PackageSource::open(source)?;
    let check = opened.check(source, &roots)?;
    let mut report = PackageInstallReport {
        change: PackageChange::Refused,
        destination: None,
        replaced_moved_to: None,
        replaces_installed: false,
        check,
    };
    let (Some(id), Some(identity)) = (report.check.id.clone(), report.check.content_identity.clone()) else
    {
        return Ok(report);
    };
    if !report.check.is_accepted()
    {
        return Ok(report);
    }
    let destination = roots.installed.join(&id);
    report.replaces_installed = destination.exists();
    if report.replaces_installed && !may_replace
    {
        return Err(AppError::Usage(format!(
            "package `{id}` is already installed in {}; pass --replace to put this one in its place",
            destination.display()
        )));
    }
    if is_same_folder(&opened.package, &destination)
    {
        return Err(AppError::Usage(format!("{} is the installed package itself", destination.display())));
    }
    report.destination = Some(destination.clone());
    if dry_run.is_check()
    {
        report.change = PackageChange::Previewed;
        return Ok(report);
    }
    let staged = TemporaryFolder::under(&beside_installed(&roots, STAGING_FOLDER), &id);
    copy_tree_contents(&opened.package, &staged.path)
        .with_context(|| return format!("copy the package to {}", staged.path.display()))?;
    if package_folder_identity(&staged.path)? != identity
    {
        return Err(AppError::Tool(format!(
            "the files of {} changed while they were copied; nothing was installed",
            source.display()
        )));
    }
    report.replaced_moved_to = put_in_place(&staged.path, &destination, &id, &roots)?;
    report.change = PackageChange::Done;
    return Ok(report);
}

fn is_same_folder(left: &Path, right: &Path) -> bool
{
    return match (left.canonicalize(), right.canonicalize())
    {
        (Ok(left), Ok(right)) => left == right,
        _ => false,
    };
}

fn beside_installed(roots: &PackageRoots, folder: &str) -> PathBuf
{
    return roots.installed.with_file_name(folder);
}

/// Rename the staged package to its destination, after the package that is
/// there went to the trash folder. Returns where that one went. When the new
/// package cannot take its place, the old one is put back.
fn put_in_place(
    staged: &Path,
    destination: &Path,
    id: &str,
    roots: &PackageRoots,
) -> Result<Option<PathBuf>, AppError>
{
    fs::create_dir_all(&roots.installed)
        .with_context(|| return format!("create {}", roots.installed.display()))?;
    let replaced = if destination.exists() { Some(move_to_trash(destination, id, roots)?) } else { None };
    let Err(failure) = fs::rename(staged, destination) else
    {
        return Ok(replaced);
    };
    let mut aftermath = "nothing was changed".to_string();
    if let Some(kept) = &replaced
        && let Err(err) = fs::rename(kept, destination)
    {
        aftermath = format!("the package it was to replace is in {} and could not be moved back: {err}", kept.display());
    }
    return Err(AppError::Tool(format!(
        "could not move the package to {}: {failure}; {aftermath}",
        destination.display()
    )));
}

/// Move an installed package out of the package root, and say where to.
fn move_to_trash(package: &Path, id: &str, roots: &PackageRoots) -> Result<PathBuf, AppError>
{
    let trash = beside_installed(roots, TRASH_FOLDER);
    fs::create_dir_all(&trash).with_context(|| return format!("create {}", trash.display()))?;
    let target = unused_path(&trash, &format!("{id}-{}", unix_now()));
    fs::rename(package, &target).with_context(|| {
        return format!(
            "could not move {} to {}; close the programs that use the folder (the manager's window reads it too) and try again",
            package.display(),
            target.display()
        );
    })?;
    return Ok(target);
}

/// A registered game install that no loaded package supports any more.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct UnsupportedInstall
{
    pub(crate) id: String,
    pub(crate) display_name: String,
    pub(crate) root: String,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct PackageRemovalReport
{
    pub(crate) change: PackageChange,
    pub(crate) id: String,
    pub(crate) directory: PathBuf,
    pub(crate) moved_to: Option<PathBuf>,
    /// The package with this id once the installed one is gone.
    pub(crate) successor: Option<PackagePlace>,
    /// Packages that need the removed one and will not load without it.
    pub(crate) stops_loading: Vec<LostPackage>,
    pub(crate) installs_without_support: Vec<UnsupportedInstall>,
}

/// Take an installed package out of the package root and keep it in the trash
/// folder. Profiles, mods and saves of its game are not touched.
pub(crate) fn remove_package(id: &str, dry_run: DryRun) -> Result<PackageRemovalReport, AppError>
{
    PackageId::parse(id).map_err(|reason| return AppError::Usage(format!("`{id}` is no package id: {reason}")))?;
    let roots = platform_package_roots()?;
    let directory = roots.installed.join(id);
    let (before, after) = packages_without(id, &roots)?;
    if !directory.is_dir()
    {
        return Err(not_installed_error(id, &before, &roots));
    }
    let mut report = PackageRemovalReport {
        change: PackageChange::Previewed,
        id: id.to_string(),
        directory: directory.clone(),
        moved_to: None,
        successor: after.records().iter().find(|record| return record.id == id).map(PackagePlace::of),
        stops_loading: lost_packages(&before, &after).into_iter().filter(|lost| return lost.id != id).collect(),
        installs_without_support: installs_losing_support(&before, &after),
    };
    if !dry_run.is_check()
    {
        report.moved_to = Some(move_to_trash(&directory, id, &roots)?);
        report.change = PackageChange::Done;
    }
    return Ok(report);
}

/// Why `id` cannot be removed, from where the package comes from.
fn not_installed_error(id: &str, packages: &PackageSet, roots: &PackageRoots) -> AppError
{
    let Some(record) = packages.records().iter().find(|record| return record.id == id) else
    {
        return AppError::Usage(format!(
            "no package `{id}` is installed in {}; `packages` lists the packages there are",
            roots.installed.display()
        ));
    };
    let reason = match record.source
    {
        PackageSourceKind::Bundled => "it came with the manager".to_string(),
        PackageSourceKind::Configured => format!(
            "it comes from {}, which the setting `package_roots` or SA_MOD_MANAGER_PACKAGE_ROOTS names; take that folder out of the setting, or the package out of that folder",
            record.source_root.display()
        ),
        PackageSourceKind::Installed => format!("{} is not a folder", record.directory.display()),
    };
    return AppError::Usage(format!(
        "package `{id}` cannot be removed: {reason}. Only packages in {} can be removed",
        roots.installed.display()
    ));
}

fn installs_losing_support(before: &PackageSet, after: &PackageSet) -> Vec<UnsupportedInstall>
{
    return load_instances()
        .into_iter()
        .filter(|install| return supports(before, &install.adapter) && !supports(after, &install.adapter))
        .map(|install| {
            return UnsupportedInstall {
                id: install.id,
                display_name: install.display_name,
                root: install.root,
            };
        })
        .collect();
}

fn supports(packages: &PackageSet, game: &str) -> bool
{
    return packages.records().iter().any(|record| {
        return matches!(&record.outcome, PackageOutcome::Loaded(package) if package.is_game_package() && package.game.as_str() == game);
    });
}
