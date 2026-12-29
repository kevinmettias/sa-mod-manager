// check-test-coverage: allow-untested The tests in this file exercise these units and are named for the behavior they guarantee, not for each function they touch.
use crate::prelude::*;

/// How a profile is materialized and launched.
///
/// - `Native` is the journaled run: files are copied into the game root and a
///   journal/backups make the run reversible.
/// - `Environment` is an isolated profile-specific game root: base files are
///   block-cloned where supported and copied otherwise, never hardlinked by
///   default, so an in-place write cannot reach the install. `--hardlink` opts
///   into shared storage. The environment is manifest-verified before launch.
///
/// A virtual-filesystem engine can be added as another variant without changing
/// callers; nothing here links or bundles an external provider.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum DeploymentMode
{
    Native,
    Environment,
    /// Read-only overlay through the optional VFS provider. Writes are not
    /// fully isolated, so this remains experimental.
    Vfs,
}

impl DeploymentMode
{
    /// The value stored in `profile.extra["deployment"]`.
    pub fn as_key(self) -> &'static str
    {
        return match self
        {
            DeploymentMode::Native => "native",
            DeploymentMode::Environment => "environment",
            DeploymentMode::Vfs => "vfs",
        };
    }

    pub fn label(self) -> &'static str
    {
        return match self
        {
            DeploymentMode::Native => "Native (journaled run)",
            DeploymentMode::Environment => "Environment (isolated copy/clone)",
            DeploymentMode::Vfs => "Virtual filesystem (VFS)",
        };
    }

    /// Accept the canonical keys and the historical aliases (`isolated`, `cow`).
    pub fn from_key(value: &str) -> Option<Self>
    {
        // dispatch-table: allow: persisted deployment mode aliases
        return match value.trim().to_ascii_lowercase().as_str()
        {
            "native" => Some(DeploymentMode::Native),
            "environment" | "isolated" | "cow" => Some(DeploymentMode::Environment),
            "vfs" | "usvfs" | "virtual" => Some(DeploymentMode::Vfs),
            _ => None,
        };
    }
}

/// The profile's deployment mode; an absent or unknown value is `Native`, the
/// conservative engine that journals every write.
pub fn profile_deployment(profile: &ProfileJson) -> DeploymentMode
{
    return profile
        .extra
        .get("deployment")
        .and_then(serde_json::Value::as_str)
        .and_then(DeploymentMode::from_key)
        .unwrap_or(DeploymentMode::Native);
}

/// The deployment mode a launch should execute: an explicit profile mode wins;
/// otherwise a package selecting the `overlay` deployment strategy routes
/// through the VFS overlay engine instead of the journaled native run.
pub fn effective_deployment_mode(game_root: &Path, profile: &ProfileJson) -> DeploymentMode
{
    return deployment_mode_by(profile, || return crate::game::GameContext::resolve(game_root).deployment_strategy());
}

/// The same for a game that was resolved already, which takes reading its package.
pub fn deployment_mode_in(game: &crate::game::GameContext, profile: &ProfileJson) -> DeploymentMode
{
    return deployment_mode_by(profile, || return game.deployment_strategy());
}

fn deployment_mode_by(profile: &ProfileJson, strategy: impl FnOnce() -> Option<crate::game::DeploymentStrategy>) -> DeploymentMode
{
    if let Some(mode) = profile
        .extra
        .get("deployment")
        .and_then(serde_json::Value::as_str)
        .and_then(DeploymentMode::from_key)
    {
        return mode;
    }
    if matches!(strategy(), Some(crate::game::DeploymentStrategy::Overlay))
    {
        return DeploymentMode::Vfs;
    }
    return DeploymentMode::Native;
}

/// Persist the profile's deployment mode, preserving every other field.
pub fn set_profile_deployment(
    game_root: &Path,
    profile_name: &str,
    mode: DeploymentMode,
) -> Result<(), AppError>
{
    let mut profile = load_profile_for_edit(game_root, profile_name)?;
    profile.extra.insert(
        "deployment".to_string(),
        serde_json::Value::String(mode.as_key().to_string()),
    );
    return write_profile_json(game_root, &profile);
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn keys_round_trip_and_aliases_are_accepted()
    {
        assert_eq!(
            DeploymentMode::from_key("native"),
            Some(DeploymentMode::Native)
        );
        assert_eq!(
            DeploymentMode::from_key("Environment"),
            Some(DeploymentMode::Environment)
        );
        assert_eq!(
            DeploymentMode::from_key("isolated"),
            Some(DeploymentMode::Environment)
        );
        assert_eq!(
            DeploymentMode::from_key("cow"),
            Some(DeploymentMode::Environment)
        );
        assert_eq!(DeploymentMode::from_key("vfs"), Some(DeploymentMode::Vfs));
        assert_eq!(
            DeploymentMode::from_key("usvfs"),
            Some(DeploymentMode::Vfs)
        );
        assert_eq!(DeploymentMode::from_key("nonsense"), None);
        assert_eq!(DeploymentMode::Native.as_key(), "native");
        assert_eq!(DeploymentMode::Environment.as_key(), "environment");
    }

    #[test]
    fn profile_mode_defaults_and_persists()
    {
        // scope: allow: the counter only makes generated names unique within this process and carries no other state
        static NEXT_FIXTURE: std::sync::atomic::AtomicU64 =
            std::sync::atomic::AtomicU64::new(0);
        let unique = NEXT_FIXTURE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-deployment-{}-{}-{}",
            std::process::id(),
            unix_now(),
            unique
        ));
        let profiles = state_directory(&root).join("profiles");
        fs::create_dir_all(&profiles).fixture("create profiles");
        fs::write(
            profiles.join("p.json"),
            r#"{"version":1,"name":"p","mods":[]}"#,
        )
        .fixture("write profile");

        let profile = read_profile_json(&profiles.join("p.json")).fixture("read");
        assert_eq!(profile_deployment(&profile), DeploymentMode::Native);

        set_profile_deployment(&root, "p", DeploymentMode::Environment).fixture("set");
        let profile = read_profile_json(&profiles.join("p.json")).fixture("read");
        assert_eq!(
            profile_deployment(&profile),
            DeploymentMode::Environment
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
}
