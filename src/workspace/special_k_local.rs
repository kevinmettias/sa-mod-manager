//! Host adapter for the extracted Special K local-wrapper crate.
//!
//! With the default `special-k` feature the crate owns the wrapper install,
//! status and launch restore. A generic core build reports the capability
//! unavailable instead of compiling the crate.

use crate::prelude::*;

#[cfg(feature = "special-k")]
mod enabled
{
    use crate::prelude::*;
    use sa_mod_manager_special_k::LocalEnvironmentHost;

    pub(crate) use sa_mod_manager_special_k::{
        LOCAL_CONFIG, LOCAL_OWNER, LOCAL_PROXY, SPECIAL_K_32, SpecialKLocalStatus,
    };
    #[cfg(test)]
    pub(crate) use sa_mod_manager_special_k::UTF16_LE_BOM;
    /// One UTF-16 code unit is two bytes.
    #[cfg(test)]
    pub(crate) const UTF16_CODE_UNIT_BYTES: usize = 2;

    struct CoreHost;

    impl LocalEnvironmentHost for CoreHost
    {
        fn ensure_environment_profile(
            &self,
            game_root: &Path,
            profile_name: &str,
        ) -> Result<(), String>
        {
            let profile = load_profile_for_edit(game_root, profile_name)
                .map_err(|error| error.to_string())?;
            if profile_deployment(&profile) != DeploymentMode::Environment
            {
                return Err(
                    "the local Special K wrapper is installed into an environment; set this profile to environment mode first"
                        .to_string(),
                );
            }
            return Ok(());
        }

        fn environment_root(&self, game_root: &Path, profile_name: &str) -> PathBuf
        {
            return super::super::cow::environment_root(game_root, profile_name);
        }

        fn state_directory(&self, game_root: &Path) -> PathBuf
        {
            return state_directory(game_root);
        }

        fn overlay_entry(
            &self,
            game_root: &Path,
            profile_name: &str,
            relative_path: &str,
        ) -> Option<sa_mod_manager_special_k::OverlayEntryInfo>
        {
            return super::super::cow::environment_overlay_entry(
                game_root,
                profile_name,
                relative_path,
            )
            .map(|entry| sa_mod_manager_special_k::OverlayEntryInfo {
                path: entry.path,
                sha256: entry.sha256,
                mod_id: entry.mod_id,
            });
        }

        fn write_overlay(
            &self,
            game_root: &Path,
            profile_name: &str,
            relative_path: &str,
            bytes: &[u8],
            mod_id: &str,
        ) -> Result<(), String>
        {
            return super::super::cow::write_environment_overlay(
                super::super::cow::EnvironmentOverlay {
                    game_root,
                    profile_name,
                    relative_path,
                    bytes,
                    mod_id,
                },
            )
            .map(|_entry| ())
            .map_err(|error| error.to_string());
        }

        fn remove_overlay(
            &self,
            game_root: &Path,
            profile_name: &str,
            relative_path: &str,
            mod_id: &str,
        ) -> Result<(), String>
        {
            return super::super::cow::remove_environment_overlay(
                game_root,
                profile_name,
                relative_path,
                mod_id,
            )
            .map(|_removed| ())
            .map_err(|error| error.to_string());
        }
    }

    fn map_error(error: sa_mod_manager_special_k::SpecialKError) -> AppError
    {
        return AppError::Usage(error.to_string());
    }

    fn ensure_special_k_local() -> Result<(), AppError>
    {
        if !crate::capabilities::compiled_special_k_declared()
        {
            return Err(AppError::Usage(
                "no loaded package enables the compiled Special K local wrapper".to_string(),
            ));
        }
        return Ok(());
    }

    /// Turn the local wrapper on for a profile: install the proxy and config,
    /// then remember the choice so a rebuild or launch reinstalls it.
    pub(crate) fn install_special_k_local(
        game_root: &Path,
        profile_name: &str,
        special_k_root: Option<&Path>,
    ) -> Result<SpecialKLocalStatus, AppError>
    {
        ensure_special_k_local()?;
        return sa_mod_manager_special_k::install_special_k_local(
            &CoreHost,
            game_root,
            profile_name,
            special_k_root,
        )
        .map_err(map_error);
    }

    /// Turn the local wrapper off and remove the files the manager installed.
    pub(crate) fn remove_special_k_local(
        game_root: &Path,
        profile_name: &str,
    ) -> Result<SpecialKLocalStatus, AppError>
    {
        ensure_special_k_local()?;
        return sa_mod_manager_special_k::remove_special_k_local(
            &CoreHost,
            game_root,
            profile_name,
        )
        .map_err(map_error);
    }

    /// The status shown by `sk local status`.
    pub(crate) fn special_k_local_status(
        game_root: &Path,
        profile_name: &str,
        special_k_root: Option<&Path>,
    ) -> Result<SpecialKLocalStatus, AppError>
    {
        ensure_special_k_local()?;
        return sa_mod_manager_special_k::special_k_local_status(
            &CoreHost,
            game_root,
            profile_name,
            special_k_root,
        )
        .map_err(map_error);
    }

    /// Called before an environment launch. An enabled profile whose
    /// environment was rebuilt (a new, empty manifest) gets the wrapper
    /// restored before the launch check runs.
    pub(crate) fn ensure_for_launch(
        game_root: &Path,
        profile_name: &str,
    ) -> Result<(), AppError>
    {
        ensure_special_k_local()?;
        return sa_mod_manager_special_k::ensure_for_launch(&CoreHost, game_root, profile_name)
            .map_err(map_error);
    }
}

#[cfg(feature = "special-k")]
pub(crate) use self::enabled::{
    LOCAL_CONFIG, LOCAL_OWNER, LOCAL_PROXY, SPECIAL_K_32, SpecialKLocalStatus,
    ensure_for_launch, install_special_k_local, remove_special_k_local,
    special_k_local_status,
};
#[cfg(all(test, feature = "special-k"))]
pub(crate) use self::enabled::{UTF16_CODE_UNIT_BYTES, UTF16_LE_BOM};

#[cfg(not(feature = "special-k"))]
mod unavailable
{
    use super::{AppError, Path};
    use crate::prelude::Serialize;

    #[derive(Clone, Debug, Serialize)]
    pub(crate) struct SpecialKLocalStatus
    {
        pub(crate) profile: String,
        pub(crate) enabled: bool,
        pub(crate) environment_root: Option<String>,
        pub(crate) source: Option<String>,
        pub(crate) proxy: Option<String>,
        pub(crate) config: Option<String>,
        pub(crate) installed: bool,
    }

    fn unavailable_error() -> AppError
    {
        return AppError::Usage("Special K support is not available in this build".to_string());
    }

    pub(crate) fn install_special_k_local(
        _game_root: &Path,
        _profile_name: &str,
        _special_k_root: Option<&Path>,
    ) -> Result<SpecialKLocalStatus, AppError>
    {
        return Err(unavailable_error());
    }

    pub(crate) fn remove_special_k_local(
        _game_root: &Path,
        _profile_name: &str,
    ) -> Result<SpecialKLocalStatus, AppError>
    {
        return Err(unavailable_error());
    }

    pub(crate) fn special_k_local_status(
        _game_root: &Path,
        _profile_name: &str,
        _special_k_root: Option<&Path>,
    ) -> Result<SpecialKLocalStatus, AppError>
    {
        return Err(unavailable_error());
    }

    pub(crate) fn ensure_for_launch(
        _game_root: &Path,
        _profile_name: &str,
    ) -> Result<(), AppError>
    {
        return Err(unavailable_error());
    }
}

#[cfg(not(feature = "special-k"))]
pub(crate) use self::unavailable::{
    SpecialKLocalStatus, ensure_for_launch, install_special_k_local,
    remove_special_k_local, special_k_local_status,
};

#[cfg(all(test, feature = "special-k"))]
mod tests;
