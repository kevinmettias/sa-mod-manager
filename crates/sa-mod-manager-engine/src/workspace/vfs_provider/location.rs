//! Where the provider DLL is looked for: the environment override, then the per-user config directory.

use super::{PathBuf, env, Path};

/// The optional USVFS-based provider. It is never linked or bundled: the
/// manager only reports whether a user-installed provider is loadable, and a
/// future launch path would use it through the same C ABI.
pub(crate) const VFS_PROVIDER_ENV: &str = "SA_MOD_MANAGER_VFS_PROVIDER";
pub(crate) const VFS_PROVIDER_DLL: &str = "samm-vfs-usvfs.dll";

pub(crate) fn provider_path() -> Option<PathBuf>
{
    let env_value = env::var(VFS_PROVIDER_ENV).ok();
    let config_dir = crate::settings::manager_config_directory();
    return resolve_provider_path(env_value.as_deref(), config_dir.as_deref());
}

/// Explicit provider path resolution: the environment variable wins, then the
/// per-user manager config directory. There is deliberately no search path.
pub(super) fn resolve_provider_path(
    env_value: Option<&str>,
    config_dir: Option<&Path>,
) -> Option<PathBuf>
{
    if let Some(value) = env_value.map(str::trim).filter(|value| !value.is_empty())
    {
        return Some(PathBuf::from(value));
    }
    return config_dir.map(|directory| directory.join("providers").join(VFS_PROVIDER_DLL));
}
