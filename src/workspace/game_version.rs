//! Compatibility facade for the extracted GTA SA executable version detector.
//!
//! With the `game-support` feature (enabled by default) this re-exports the
//! independent version crate. A generic core build (`--no-default-features`)
//! keeps only a minimal unreadable-version type so callers compile without the
//! game-specific detector.

#[cfg(feature = "game-support")]
pub(crate) use sa_mod_manager_gta_sa_version::{GameVersion, detect_game_version, sa_variant};

#[cfg(not(feature = "game-support"))]
mod generic
{
    use std::fmt;
    use std::path::Path;

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub(crate) enum GameVersion
    {
        Unreadable,
    }

    impl fmt::Display for GameVersion
    {
        fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result
        {
            return formatter.write_str("unreadable");
        }
    }

    impl GameVersion
    {
        pub(crate) fn is_cleo_supported(self) -> bool
        {
            return false;
        }
    }

    pub(crate) struct SaVariant
    {
        pub(crate) id: &'static str,
        pub(crate) numeric: Option<&'static str>,
        pub(crate) display: String,
    }

    pub(crate) fn detect_game_version(_exe_path: &Path) -> GameVersion
    {
        return GameVersion::Unreadable;
    }

    pub(crate) fn sa_variant(_version: GameVersion) -> SaVariant
    {
        return SaVariant {
            id: "unknown",
            numeric: None,
            display: "unreadable".to_string(),
        };
    }
}

#[cfg(not(feature = "game-support"))]
pub(crate) use self::generic::{GameVersion, sa_variant, detect_game_version};
