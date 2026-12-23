//! Locating package roots and listing their package directories.

use crate::prelude::*;
use super::PackageRoots;

/// The installed overrides root under the user's application data and the
/// bundled root beside the executable.
/// A cache signature over every package root and every file under it, so an
/// edit inside a package invalidates the repository catalogues too.
pub(crate) type PackageRootsSignature = Vec<(
    PathBuf,
    Option<std::time::SystemTime>,
    Vec<(PathBuf, u64, Option<std::time::SystemTime>)>,
)>;

pub(crate) fn package_roots_signature(roots: &PackageRoots) -> PackageRootsSignature
{
    let mut signature = Vec::new();
    for root in roots
        .configured
        .iter()
        .chain(std::iter::once(&roots.installed))
        .chain(std::iter::once(&roots.bundled))
    {
        let mut files = Vec::new();
        collect_signature_files(root, &mut files);
        files.sort_by(|left, right| return left.0.cmp(&right.0));
        let modified = std::fs::metadata(root)
            .and_then(|metadata| metadata.modified())
            .ok();
        signature.push((root.clone(), modified, files));
    }
    return signature;
}

fn collect_signature_files(directory: &Path, files: &mut Vec<(PathBuf, u64, Option<std::time::SystemTime>)>)
{
    let Ok(entries) = std::fs::read_dir(directory) else
    {
        return;
    };
    for entry in entries.flatten()
    {
        let path = entry.path();
        let Ok(metadata) = entry.metadata() else
        {
            continue;
        };
        if metadata.is_dir()
        {
            collect_signature_files(&path, files);
            continue;
        }
        if metadata.is_file()
        {
            files.push((path, metadata.len(), metadata.modified().ok()));
        }
    }
}

pub(crate) fn platform_package_roots() -> Result<PackageRoots, AppError>
{
    let installed = installed_packages_root().ok_or_else(|| {
        AppError::Usage("no package root is available: APPDATA is not set".to_string())
    })?;
    let executable = env::current_exe().with_context(|| "locate the current executable".to_string())?;
    let Some(folder) = executable.parent() else
    {
        return Err(AppError::Tool(format!(
            "executable {} has no containing folder",
            executable.display()
        )));
    };
    // Settings initialization itself asks for game executables (startup
    // warnings), which may consult package discovery: reading configured
    // roots through `settings()` there would re-enter the OnceLock. Until
    // settings exist, only installed and bundled roots are scanned.
    let configured = if crate::settings::settings_initialized()
    {
        crate::settings::configured_package_roots()
    }
    else
    {
        // Settings startup warnings can probe game executables before settings
        // exist. Environment-configured package roots are safe to read then.
        crate::settings::environment_package_roots().unwrap_or_default()
    };
    return Ok(PackageRoots {
        configured,
        installed,
        bundled: folder.join("packages"),
    });
}

fn installed_packages_root() -> Option<PathBuf>
{
    let base = non_empty_env_path("APPDATA")
        .or_else(|| non_empty_env_path("XDG_CONFIG_HOME"))
        .or_else(|| non_empty_env_path("HOME").map(|home| home.join(".config")))
        .or_else(|| non_empty_env_path("USERPROFILE").map(|home| home.join(".config")))?;
    return Some(base.join("sa-mod-manager").join("packages"));
}

fn non_empty_env_path(name: &str) -> Option<PathBuf>
{
    return env::var_os(name)
        .filter(|value| !value.is_empty())
        .map(PathBuf::from);
}


pub(super) fn list_package_directories(root: &Path) -> Result<Vec<(String, PathBuf)>, AppError>
{
    if !root.exists()
    {
        return Ok(Vec::new());
    }
    let listing = fs::read_dir(root).with_context(|| format!("list package root {}", root.display()))?;
    let mut directories = Vec::new();
    for entry in listing
    {
        let entry = entry.with_context(|| format!("list package root {}", root.display()))?;
        let file_type = entry
            .file_type()
            .with_context(|| format!("inspect package entry in {}", root.display()))?;
        if !file_type.is_dir()
        {
            continue;
        }
        let id = entry.file_name().to_string_lossy().into_owned();
        directories.push((id, entry.path()));
    }
    directories.sort_by(|left, right| left.0.cmp(&right.0));
    return Ok(directories);
}

