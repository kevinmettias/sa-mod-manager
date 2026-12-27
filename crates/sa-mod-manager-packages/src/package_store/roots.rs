//! Locating package roots and listing their package directories.

use crate::prelude::*;
use super::PackageRoots;
use std::sync::OnceLock;

// scope: allow: the settings are read once and never change afterwards; this is the one thing the loader needs of them
static CONFIGURED_ROOTS: OnceLock<Vec<PathBuf>> = OnceLock::new();

/// Search the package folders the settings name from now on. Whoever reads the
/// settings says so once; before that only the environment can name some.
pub fn use_configured_package_roots(roots: &[PathBuf])
{
    CONFIGURED_ROOTS.get_or_init(|| return roots.to_vec());
}

/// Whether the settings have said which package folders to search. A snapshot
/// taken before that is not reused after it.
pub(super) fn are_configured_roots_known() -> bool
{
    return CONFIGURED_ROOTS.get().is_some();
}

/// The package folders the environment names.
pub fn environment_package_roots() -> Option<Vec<PathBuf>>
{
    let value = env::var_os("SA_MOD_MANAGER_PACKAGE_ROOTS")?;
    let roots: Vec<PathBuf> = env::split_paths(&value)
        .filter(|path| return !path.as_os_str().is_empty())
        .collect();
    return Some(roots).filter(|roots| return !roots.is_empty());
}

/// The path, size and time of every file under every package root. It changes
/// when a file inside a package is edited, added or removed.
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

/// The configured package roots, the installed overrides root under the user's
/// application data and the bundled root: beside the executable, or the
/// repository's for a build that runs from its `target` folder.
pub fn platform_package_roots() -> Result<PackageRoots, AppError>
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
    // Reading the settings asks for game executables (startup warnings), which
    // looks at packages before the settings can name any folder.
    let configured = CONFIGURED_ROOTS
        .get()
        .cloned()
        .unwrap_or_else(|| return environment_package_roots().unwrap_or_default());
    #[cfg(any(test, feature = "test-support"))]
    let configured: Vec<PathBuf> =
        crate::test_support::added_package_root().into_iter().chain(configured).collect();
    let bundled = bundled_packages_root(folder, configured.is_empty());
    return Ok(PackageRoots {
        configured,
        installed,
        bundled,
    });
}

/// The packages beside the executable. A build started from
/// `<repository>/target/<profile>/` has none there; unless a package root is
/// configured it uses the repository's, so a rebuilt launcher needs no setting.
fn bundled_packages_root(folder: &Path, may_use_repository: bool) -> PathBuf
{
    let beside = folder.join("packages");
    if !may_use_repository || beside.is_dir()
    {
        return beside;
    }
    return folder
        .parent()
        .filter(|target| return target.file_name().is_some_and(|name| return name == "target"))
        .and_then(Path::parent)
        .filter(|repository| return repository.join("Cargo.toml").is_file())
        .map(|repository| return repository.join("packages"))
        .filter(|packages| return packages.is_dir())
        .unwrap_or(beside);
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

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn a_build_in_the_target_folder_uses_the_repositorys_packages_unless_told_otherwise()
    {
        let repository = crate::test_support::test_fixture_root("bundled-packages");
        let profile = repository.join("target").join("release");
        fs::create_dir_all(&profile).expect("profile folder");
        fs::create_dir_all(repository.join("packages")).expect("packages folder");
        let beside = profile.join("packages");
        // Without a manifest above `target` it is not a Cargo build.
        assert_eq!(bundled_packages_root(&profile, true), beside);
        fs::write(repository.join("Cargo.toml"), "").expect("manifest");
        assert_eq!(bundled_packages_root(&profile, true), repository.join("packages"));
        // A configured root says exactly which packages to use.
        assert_eq!(bundled_packages_root(&profile, false), beside);
        // Shipped packages come first.
        fs::create_dir_all(&beside).expect("shipped packages");
        assert_eq!(bundled_packages_root(&profile, true), beside);
        fs::remove_dir_all(&repository).expect("clean up");
    }
}
