//! What is wrong with the game packages, collected once for every place that
//! has to say it: `doctor`, `preflight`, `games` and the window.

use crate::capabilities::package_store::{
    PACKAGE_CONTRACT, PackageOutcome, PackageRecord, PackageSet, PackageSourceKind, platform_packages,
};
use crate::game::{GameResolution, resolve_game_at};
use crate::prelude::*;
use crate::reporting::command_word;

const INSTALL_ADVICE: &str = "install the game's package with `packages install <folder or zip>`; `packages` lists the loaded packages and the folders they come from";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum PackageProblemKind
{
    /// A package on disk did not load.
    Refused,
    /// A package on disk is made for a later manager, and this one cannot read it.
    TooNew,
    /// A loaded package is made for a later manager: what that one added is left out.
    LaterPackage,
    /// Not one game package loaded.
    NoGamePackage,
    /// No loaded package claims a game folder.
    UnrecognizedFolder,
}

impl PackageProblemKind
{
    pub fn as_str(self) -> &'static str
    {
        return match self
        {
            Self::Refused => "refused",
            Self::TooNew => "too-new",
            Self::LaterPackage => "later-package",
            Self::NoGamePackage => "no-game-package",
            Self::UnrecognizedFolder => "unrecognized-folder",
        };
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct PackageProblem
{
    #[serde(rename = "problem")]
    pub kind: PackageProblemKind,
    pub package: Option<String>,
    /// The folder of the package or of the game.
    pub folder: Option<PathBuf>,
    pub title: String,
    pub detail: String,
    pub(crate) remedy: String,
}

impl PackageProblem
{
    /// The whole problem on one line.
    pub fn line(&self) -> String
    {
        return format!("{}: {}. To fix it, {}", self.title, self.detail, self.remedy);
    }
}

/// Every package that did not load or only in part, and every one of `game_folders` that no
/// loaded package recognizes.
pub fn collect_package_problems(game_folders: &[PathBuf]) -> Vec<PackageProblem>
{
    let packages = platform_packages().unwrap_or_default();
    let mut problems: Vec<PackageProblem> = packages.records().iter().filter_map(problem_of).collect();
    let has_game = has_game_package(&packages);
    let unrecognized = game_folders.iter().filter_map(|folder| {
        return unrecognized_folder(folder, &packages, has_game);
    });
    problems.extend(unrecognized);
    let is_said = problems.iter().any(|problem| return problem.kind == PackageProblemKind::UnrecognizedFolder);
    if !has_game && !is_said
    {
        problems.push(PackageProblem {
            kind: PackageProblemKind::NoGamePackage,
            package: None,
            folder: None,
            title: "no game package is loaded".to_string(),
            detail: "the manager knows a game only through its package".to_string(),
            remedy: INSTALL_ADVICE.to_string(),
        });
    }
    return problems;
}

/// Why the program knows nothing about the game in `game_root`, or `None` when
/// a loaded package describes it.
pub fn missing_support_for(game_root: &Path) -> Option<String>
{
    return collect_package_problems(&[game_root.to_path_buf()])
        .iter()
        .find(|problem| {
            return matches!(problem.kind, PackageProblemKind::NoGamePackage | PackageProblemKind::UnrecognizedFolder);
        })
        .map(PackageProblem::line);
}

fn has_game_package(packages: &PackageSet) -> bool
{
    return packages.records().iter().any(|record| {
        return matches!(&record.outcome, PackageOutcome::Loaded(package) if package.is_game_package());
    });
}

fn problem_of(record: &PackageRecord) -> Option<PackageProblem>
{
    if let PackageOutcome::Loaded(package) = &record.outcome
    {
        return package.is_for_later_manager().then(|| return later_package(record, &package.contract));
    }
    let reason = record.outcome.refusal()?;
    let is_too_new = matches!(record.outcome, PackageOutcome::Skew { .. });
    let mut detail = reason;
    if !record.shadows.is_empty()
    {
        detail.push_str("; it also hides another package with this id, which is not used either");
    }
    let validate = format!(
        "`packages validate {}` lists everything that is wrong with it",
        command_word(&record.directory.display().to_string())
    );
    let remedy = match (record.source, is_too_new)
    {
        (PackageSourceKind::Installed, true) => format!(
            "update the manager, or put an older version in its place with `packages install <folder or zip> --replace`, or take it away with `packages remove {}`",
            record.id
        ),
        (_, true) => "update the manager, or get an older version of the package".to_string(),
        (PackageSourceKind::Installed, false) => format!(
            "put a working version in its place with `packages install <folder or zip> --replace`, or take it away with `packages remove {}`; {validate}",
            record.id
        ),
        (_, false) => format!("correct the package; {validate}"),
    };
    return Some(PackageProblem {
        kind: if is_too_new { PackageProblemKind::TooNew } else { PackageProblemKind::Refused },
        package: Some(record.id.clone()),
        folder: Some(record.directory.clone()),
        title: format!("package `{}` is not loaded", record.id),
        detail,
        remedy,
    });
}

fn later_package(record: &PackageRecord, contract: &str) -> PackageProblem
{
    return PackageProblem {
        kind: PackageProblemKind::LaterPackage,
        package: Some(record.id.clone()),
        folder: Some(record.directory.clone()),
        title: format!("package `{}` is made for a later manager", record.id),
        detail: format!(
            "it works, without what package contract {contract} added; this manager supports {PACKAGE_CONTRACT}"
        ),
        remedy: "update the manager".to_string(),
    };
}

fn unrecognized_folder(folder: &Path, packages: &PackageSet, has_game: bool) -> Option<PackageProblem>
{
    let is_claimed = matches!(
        resolve_game_at(folder, packages),
        GameResolution::Resolved(_) | GameResolution::Ambiguous(_)
    );
    if is_claimed
    {
        return None;
    }
    let detail = if !folder.is_dir()
    {
        format!("{} does not exist", folder.display())
    }
    else if has_game
    {
        let unloaded: Vec<String> = packages
            .records()
            .iter()
            .filter(|record| return record.outcome.refusal().is_some())
            .map(|record| return format!("`{}`", record.id))
            .collect();
        let looked = format!("{} has none of the files the loaded packages look for", folder.display());
        if unloaded.is_empty() { looked } else { format!("{looked}; not loaded: {}", unloaded.join(", ")) }
    }
    else
    {
        format!("no game package is loaded at all, so no game can be recognized in {}", folder.display())
    };
    return Some(PackageProblem {
        kind: PackageProblemKind::UnrecognizedFolder,
        package: None,
        folder: Some(folder.to_path_buf()),
        title: "no loaded game package recognizes this folder".to_string(),
        detail,
        remedy: format!("check that this is the folder with the game's program, or {INSTALL_ADVICE}"),
    });
}
