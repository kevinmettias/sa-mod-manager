use crate::prelude::{
    AppError, Deserialize, GameAdapterId, Serialize, discover_install_at,
    load_profile_for_edit, read_profile_json, state_directory, write_profile_json,
};
use std::path::Path;

/// Whether a profile is meant for online play, for single-player only, or has
/// made no claim. A single-player profile must not reach the game's online
/// services through a managed launch unless the game's adapter supplies a
/// verified offline launch.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum OnlinePolicy
{
    Unspecified,
    SinglePlayer,
    Online,
}

impl OnlinePolicy
{
    pub(crate) fn from_name(name: &str) -> Option<Self>
    {
        return match name.trim().to_ascii_lowercase().as_str()
        {
            "unspecified" | "none" => Some(Self::Unspecified),
            "single-player" | "single_player" | "singleplayer" | "offline" => {
                Some(Self::SinglePlayer)
            }
            "online" => Some(Self::Online),
            _ => None,
        };
    }

    pub(crate) fn policy_name(self) -> &'static str
    {
        return match self
        {
            Self::Unspecified => "unspecified",
            Self::SinglePlayer => "single-player",
            Self::Online => "online",
        };
    }
}

/// The profile's declared online policy; an absent field means unspecified.
pub(crate) fn profile_online_policy(
    game_root: &Path,
    profile_name: &str,
) -> Result<OnlinePolicy, AppError>
{
    let path = state_directory(game_root)
        .join("profiles")
        .join(format!("{profile_name}.json"));
    let profile = read_profile_json(&path)?;
    let Some(value) = profile.extra.get("online_policy") else
    {
        return Ok(OnlinePolicy::Unspecified);
    };
    let Some(name) = value.as_str() else
    {
        return Err(AppError::Usage(
            "profile online_policy field is not a string".to_string(),
        ));
    };
    return OnlinePolicy::from_name(name).ok_or_else(|| {
        AppError::Usage(format!(
            "profile online_policy `{name}` is not single-player, online or unspecified"
        ))
    });
}

/// Declare the profile's online policy. `Unspecified` removes the field.
pub(crate) fn set_profile_online_policy(
    game_root: &Path,
    profile_name: &str,
    policy: OnlinePolicy,
) -> Result<(), AppError>
{
    let mut profile = load_profile_for_edit(game_root, profile_name)?;
    if policy == OnlinePolicy::Unspecified
    {
        profile.extra.remove("online_policy");
    }
    else
    {
        profile.extra.insert(
            "online_policy".to_string(),
            serde_json::Value::String(policy.policy_name().to_string()),
        );
    }
    return write_profile_json(game_root, &profile);
}

/// The launch arguments a managed launch must add for this profile. A
/// single-player profile on a game with online services either gets the
/// adapter's verified offline arguments or a refusal: the manager never
/// claims an offline session it cannot substantiate, and it never attempts a
/// network block or anti-cheat bypass.
pub(crate) fn online_launch_gate(
    game_root: &Path,
    profile_name: &str,
    policy: OnlinePolicy,
) -> Result<Vec<String>, AppError>
{
    if policy != OnlinePolicy::SinglePlayer
    {
        return Ok(Vec::new());
    }
    let Some(install) = discover_install_at(game_root) else
    {
        return Err(AppError::Usage(format!(
            "profile `{profile_name}` is marked single-player, but no supported game was found under {} to verify an offline launch",
            game_root.display()
        )));
    };
    let adapter = install.adapter;
    return resolve_offline_arguments(
        profile_name,
        adapter,
        adapter.has_online_services(),
        adapter.verified_offline_launch_arguments(),
    );
}

/// Pure gate decision, so every policy/adapter combination is testable without
/// a game install.
pub(crate) fn resolve_offline_arguments(
    profile_name: &str,
    adapter: GameAdapterId,
    has_online_services: bool,
    verified_arguments: &[&str],
) -> Result<Vec<String>, AppError>
{
    if !has_online_services
    {
        return Ok(Vec::new());
    }
    if verified_arguments.is_empty()
    {
        return Err(AppError::Usage(format!(
            "profile `{profile_name}` is marked single-player, but {} has online services and no verified offline launch; refusing the managed launch. Mark the profile online, or launch it outside the manager after installing the runtime layer yourself.",
            adapter.display_name()
        )));
    }
    return Ok(verified_arguments
        .iter()
        .map(|argument| argument.to_string())
        .collect());
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::prelude::{ProfileJson, unix_now};
    use std::env;
    use std::fs;

    #[test]
    fn online_policy_round_trips_and_clears()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-online-policy-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        fs::create_dir_all(state.join("profiles")).expect("create fixture");
        let mut profile = ProfileJson {
            name: "p".to_string(),
            ..Default::default()
        };
        profile.extra.insert(
            "skip_files".to_string(),
            serde_json::json!(["keep.me"]),
        );
        write_profile_json(&root, &profile).expect("write fixture");

        assert_eq!(
            profile_online_policy(&root, "p").expect("read"),
            OnlinePolicy::Unspecified
        );
        set_profile_online_policy(&root, "p", OnlinePolicy::SinglePlayer)
            .expect("set single-player");
        assert_eq!(
            profile_online_policy(&root, "p").expect("read"),
            OnlinePolicy::SinglePlayer
        );
        set_profile_online_policy(&root, "p", OnlinePolicy::Unspecified).expect("clear");
        assert_eq!(
            profile_online_policy(&root, "p").expect("read"),
            OnlinePolicy::Unspecified
        );
        let reloaded =
            read_profile_json(&state.join("profiles").join("p.json")).expect("read profile");
        assert!(
            reloaded.extra.contains_key("skip_files"),
            "setting the policy must not disturb other profile extras"
        );
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn single_player_refuses_when_no_offline_launch_is_verified()
    {
        let error =
            resolve_offline_arguments("p", GameAdapterId::GtaIv, true, &[])
                .expect_err("an unverified offline launch is refused");
        let message = error.to_string();
        assert!(message.contains("single-player"), "{message}");
        assert!(message.contains("refusing"), "{message}");
    }

    #[test]
    fn single_player_uses_the_verified_arguments()
    {
        let arguments =
            resolve_offline_arguments("p", GameAdapterId::GtaV, true, &["-scofflineonly"])
                .expect("verified offline arguments");
        assert_eq!(arguments, vec!["-scofflineonly".to_string()]);
    }

    #[test]
    fn games_without_online_services_need_no_arguments()
    {
        let arguments =
            resolve_offline_arguments("p", GameAdapterId::GtaSa, false, &[]).expect("allowed");
        assert!(arguments.is_empty());
    }
}
