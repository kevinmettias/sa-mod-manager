// check-test-coverage: allow-untested The tests in this file exercise these units and are named for the behavior they guarantee, not for each function they touch.
use crate::prelude::{
    ProfileModActivation,
    AppError, Deserialize, GameAdapterId, Serialize, command_word, discover_install_at,
    has_extension_equal_to, list_matching, load_profile_for_edit, read_profile_json, state_directory,
    write_profile_json,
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

/// Whether the owner explicitly accepted running this profile's mods online.
pub(crate) fn is_profile_online_risk_acknowledged(
    game_root: &Path,
    profile_name: &str,
) -> bool
{
    let path = state_directory(game_root)
        .join("profiles")
        .join(format!("{profile_name}.json"));
    let Ok(profile) = read_profile_json(&path) else {
        return false;
    };
    return profile
        .extra
        .get("online_risk_acknowledged")
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(false);
}

pub(crate) fn set_profile_online_risk_acknowledged(
    game_root: &Path,
    profile_name: &str,
    acknowledged: ProfileModActivation,
) -> Result<(), AppError>
{
    let acknowledged = acknowledged.is_enabled();
    let mut profile = load_profile_for_edit(game_root, profile_name)?;
    if acknowledged
    {
        profile.extra.insert(
            "online_risk_acknowledged".to_string(),
            serde_json::Value::Bool(true),
        );
    }
    else
    {
        profile.extra.remove("online_risk_acknowledged");
    }
    return write_profile_json(game_root, &profile);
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

/// What the manager can actually substantiate about a profile's online state.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum OnlineReadiness
{
    /// No enabled mods, no bootstrap installs, no active session and a matching
    /// vanilla baseline: the environment is demonstrably clean.
    VerifiedClean,
    /// Single-player with an adapter-verified offline launch mechanism.
    AuthorizedOffline,
    /// The owner accepted an explicitly identified risk.
    RiskAcknowledged,
    /// Insufficient evidence to establish either condition.
    Unknown,
}

impl OnlineReadiness
{
    pub(crate) fn label(self) -> &'static str
    {
        return match self
        {
            Self::VerifiedClean => "verified-clean",
            Self::AuthorizedOffline => "authorized-offline",
            Self::RiskAcknowledged => "risk-acknowledged",
            Self::Unknown => "unknown",
        };
    }
}

/// Evidence-based readiness. A zero-mod profile is not automatically clean:
/// bootstrap loaders, retained deployed files or a missing/edited baseline all
/// make the claim unverifiable.
pub(crate) fn profile_online_readiness(
    game_root: &Path,
    profile_name: &str,
    policy: OnlinePolicy,
) -> OnlineReadiness
{
    if policy == OnlinePolicy::SinglePlayer
    {
        let Some(install) = discover_install_at(game_root) else {
            return OnlineReadiness::Unknown;
        };
        return if install.adapter.has_online_services()
            // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
            && !install.adapter.verified_offline_launch_arguments().is_empty()
        {
            OnlineReadiness::AuthorizedOffline
        }
        else
        {
            OnlineReadiness::Unknown
        };
    }
    if policy != OnlinePolicy::Online
    {
        return OnlineReadiness::Unknown;
    }
    let path = state_directory(game_root)
        .join("profiles")
        .join(format!("{profile_name}.json"));
    let Ok(profile) = read_profile_json(&path)
    else
    {
        return OnlineReadiness::Unknown;
    };
    let enabled = profile.mods.iter().filter(|entry| entry.enabled).count();
    let clean = enabled == 0
        && super::bootstrap_install::collect_bootstrap_installs(game_root).is_empty()
        && super::save_session::active_session(game_root).is_none()
        && !has_deployed_content(game_root)
        && super::baseline::diff_baseline(game_root)
            .ok()
            .flatten()
            .is_some_and(|diff| diff.is_clean() && diff.baseline_files > 0);
    if clean
    {
        return OnlineReadiness::VerifiedClean;
    }
    if is_profile_online_risk_acknowledged(game_root, profile_name)
    {
        return OnlineReadiness::RiskAcknowledged;
    }
    return OnlineReadiness::Unknown;
}

/// Whether the manager still has content in the game folder that no profile
/// accounts for. See [`deployed_content`].
fn has_deployed_content(game_root: &Path) -> bool
{
    return !deployed_content(game_root).is_empty();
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
    if policy == OnlinePolicy::Online
    {
        let readiness = profile_online_readiness(game_root, profile_name, policy);
        if readiness == OnlineReadiness::VerifiedClean
        {
            return Ok(Vec::new());
        }
        // Anything short of a verified-clean environment is a risk the owner
        // must accept explicitly; a profile with no enabled mods can still be
        // unclean through bootstrap loaders, deployed debris or a missing
        // baseline, and the manager cannot verify it for online play.
        if readiness != OnlineReadiness::RiskAcknowledged
        {
            let path = state_directory(game_root)
                .join("profiles")
                .join(format!("{profile_name}.json"));
            let profile = read_profile_json(&path)?;
            let enabled = profile.mods.iter().filter(|entry| entry.enabled).count();
            // A baseline cannot vouch for files it does not track: content the
            // manager still has in the game folder is taken out, not recorded.
            let deployed = deployed_content(game_root);
            let remedy = if deployed.is_empty()
            {
                "Record a vanilla baseline with `baseline create`".to_string()
            }
            else
            {
                format!("Take out what is still in the game folder: {}", deployed.join("; "))
            };
            return Err(AppError::Usage(format!(
                "profile `{profile_name}` is marked online but its clean-environment readiness is \
                 `{}` ({enabled} enabled mod(s)); online play with an unverified environment can \
                 violate the game's terms or fail anti-cheat. {remedy}, or acknowledge with \
                 `profile-online {profile_name} online --acknowledge`.",
                readiness.label(),
            )));
        }
        return Ok(Vec::new());
    }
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
        if adapter.has_online_services()
        {
            OnlineServices::Present
        }
        else
        {
            OnlineServices::Absent
        },
        adapter.verified_offline_launch_arguments(),
    );
}

/// Whether the adapter's game connects to online services.
#[derive(Clone, Copy)]
pub(crate) enum OnlineServices
{
    Present,
    Absent,
}

impl OnlineServices
{
    fn is_present(self) -> bool
    {
        return matches!(self, OnlineServices::Present);
    }
}

/// Pure gate decision, so every policy/adapter combination is testable without
/// a game install.
pub(crate) fn resolve_offline_arguments(
    profile_name: &str,
    adapter: GameAdapterId,
    services: OnlineServices,
    verified_arguments: &[&str],
) -> Result<Vec<String>, AppError>
{
    let has_online_services = services.is_present();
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
        .map(ToString::to_string)
        .collect());
}

/// Content the manager still has in the game folder, each with the command
/// that takes it out: a permanent install, a run not yet cleaned up, or an
/// install that was interrupted. Each can add files (a script loader's
/// `.asi`, a `ModLoader` folder) the baseline does not track, so a clean
/// baseline does not make such a game clean. A lock that cannot be read
/// counts as an interrupted install.
fn deployed_content(game_root: &Path) -> Vec<String>
{
    let state = state_directory(game_root);
    let journal = |txid: &str| command_word(&state.join("journals").join(format!("{txid}.journal")).display().to_string());
    let mut content: Vec<String> = super::gc::permanent_installs_still_applied(game_root, &state)
        .iter()
        .map(|txid| format!("permanent install `{txid}` (`rollback {}`)", journal(txid)))
        .collect();
    content.extend(
        super::gc::applied_runs(game_root)
            .iter()
            .map(|txid| format!("run `{txid}` (`cleanup-run {}`)", journal(txid))),
    );
    if crate::planning::interrupted_install(game_root).map_or(true, |found| found.is_some())
    {
        content.push("an interrupted install (`recover`)".to_string());
    }
    content.extend(
        code_loading_files(game_root)
            .iter()
            .map(|file| format!("`{file}`, which loads code into the game (move it out of the game folder)")),
    );
    return content;
}

/// The script hook a GTA V game loads its script mods through.
const SCRIPT_HOOK_V: &str = "ScriptHookV.dll";
/// The folders an ASI loader loads `.asi` plugins from, beside the game
/// folder itself (the Ultimate ASI Loader searches `scripts` and `plugins`).
const ASI_SEARCH_FOLDERS: [&str; 3] = ["", "scripts", "plugins"];

/// Files in the game folder that load code into the game, wherever they came
/// from: an ASI loader, the script hook and every `.asi` where a loader looks
/// for one. Most modded games had them copied in by hand before any manager;
/// the baseline tracks none of them. A loader can take names (`dxgi.dll`) a
/// list of loaders does not hold, so the plugins it loads count on their own.
fn code_loading_files(game_root: &Path) -> Vec<String>
{
    let mut files: Vec<String> = super::infrastructure::installed_asi_loader(game_root)
        .into_iter()
        .map(str::to_string)
        .collect();
    if game_root.join(SCRIPT_HOOK_V).is_file()
    {
        files.push(SCRIPT_HOOK_V.to_string());
    }
    for folder in ASI_SEARCH_FOLDERS
    {
        let scripts = list_matching(&game_root.join(folder), |path| has_extension_equal_to(path, "asi")).unwrap_or_default();
        files.extend(scripts.iter().filter_map(|path| path.strip_prefix(game_root).ok()).map(|relative| relative.to_string_lossy().replace('\\', "/")));
    }
    return files;
}
#[cfg(test)]
mod tests
{
    use crate::prelude::FixtureValue;
    use super::*;
    use crate::prelude::{ProfileJson, create_baseline, unix_now};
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
        fs::create_dir_all(state.join("profiles")).fixture("create fixture");
        let mut profile = ProfileJson {
            name: "p".to_string(),
            ..Default::default()
        };
        profile.extra.insert(
            "skip_files".to_string(),
            serde_json::json!(["keep.me"]),
        );
        write_profile_json(&root, &profile).fixture("write fixture");

        assert_eq!(
            profile_online_policy(&root, "p").fixture("read"),
            OnlinePolicy::Unspecified
        );
        set_profile_online_policy(&root, "p", OnlinePolicy::SinglePlayer)
            .fixture("set single-player");
        assert_eq!(
            profile_online_policy(&root, "p").fixture("read"),
            OnlinePolicy::SinglePlayer
        );
        set_profile_online_policy(&root, "p", OnlinePolicy::Unspecified).fixture("clear");
        assert_eq!(
            profile_online_policy(&root, "p").fixture("read"),
            OnlinePolicy::Unspecified
        );
        let reloaded =
            read_profile_json(&state.join("profiles").join("p.json")).fixture("read profile");
        assert!(
            reloaded.extra.contains_key("skip_files"),
            "setting the policy must not disturb other profile extras"
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn online_launch_with_mods_requires_acknowledgement()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-online-ack-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        fs::create_dir_all(state.join("profiles")).fixture("create fixture");
        fs::write(
            state.join("profiles").join("p.json"),
            r#"{"version":1,"name":"p","mods":[{"id":"m","enabled":true,"load_order":0,"config":"x"}]}"#,
        )
        .fixture("write profile");
        let error = online_launch_gate(&root, "p", OnlinePolicy::Online)
            .expect_err("mods online require acknowledgement");
        assert!(format!("{error}").contains("acknowledge"));
        set_profile_online_risk_acknowledged(&root, "p", ProfileModActivation::Enabled).fixture("acknowledge");
        assert!(
            online_launch_gate(&root, "p", OnlinePolicy::Online)
                .fixture("acknowledged")
                .is_empty(),
            "an acknowledged risk adds no arguments"
        );
        // A profile with no enabled mods is still not verified-clean until a
        // baseline exists: the environment could carry bootstrap loaders or
        // deployed files the profile does not account for.
        fs::write(
            state.join("profiles").join("q.json"),
            r#"{"version":1,"name":"q","mods":[]}"#,
        )
        .fixture("write clean profile");
        let error = online_launch_gate(&root, "q", OnlinePolicy::Online)
            .expect_err("no baseline means no verified-clean claim");
        assert!(format!("{error}").contains("unknown"));
        fs::create_dir_all(root.join("data")).fixture("create game data");
        fs::write(root.join("gta_sa.exe"), b"exe").fixture("write exe");
        fs::write(root.join("data").join("handling.cfg"), b"vanilla").fixture("write data");
        create_baseline(&root).fixture("create baseline");
        assert_eq!(
            profile_online_readiness(&root, "q", OnlinePolicy::Online),
            OnlineReadiness::VerifiedClean
        );
        assert!(online_launch_gate(&root, "q", OnlinePolicy::Online)
            .fixture("verified-clean online")
            .is_empty(), "a verified-clean game adds no arguments");
        // Any drift invalidates the verified-clean claim.
        fs::write(root.join("data").join("handling.cfg"), b"modded").fixture("modify data");
        let error = online_launch_gate(&root, "q", OnlinePolicy::Online)
            .expect_err("drift invalidates verified-clean");
        assert!(format!("{error}").contains("unknown"));
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn single_player_refuses_when_no_offline_launch_is_verified()
    {
        let error =
            resolve_offline_arguments("p", GameAdapterId::GtaIv, OnlineServices::Present, &[])
                .expect_err("an unverified offline launch is refused");
        let message = error.to_string();
        assert!(message.contains("single-player"), "{message}");
        assert!(message.contains("refusing"), "{message}");
    }

    #[test]
    fn single_player_uses_the_verified_arguments()
    {
        let arguments =
            resolve_offline_arguments("p", GameAdapterId::GtaV, OnlineServices::Present, &["-scofflineonly"])
                .fixture("verified offline arguments");
        assert_eq!(arguments, vec!["-scofflineonly".to_string()]);
    }

    #[test]
    fn games_without_online_services_need_no_arguments()
    {
        let arguments =
            resolve_offline_arguments("p", GameAdapterId::GtaSa, OnlineServices::Absent, &[]).fixture("allowed");
        assert!(arguments.is_empty(), "{arguments:?}");
    }

    #[test]
    fn a_permanent_install_still_in_place_is_not_a_clean_online_game()
    {
        // The baseline tracks the executable and data files, not what a mod
        // adds beside them. A permanent install that put a script loader's
        // `.asi` in the game folder left the baseline clean, so an online
        // profile with no mods was declared verified-clean and launched
        // online without asking.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-online-permanent-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let game = root.join("game");
        fs::create_dir_all(game.join("data")).fixture("create game");
        fs::write(game.join("gta_sa.exe"), b"exe").fixture("write exe");
        fs::write(game.join("data").join("handling.cfg"), b"vanilla").fixture("write data");
        let package = root.join("Trainer");
        fs::create_dir_all(&package).fixture("create package");
        fs::write(package.join("trainer.asi"), b"asi").fixture("write asi");
        let options = crate::prelude::CommandOptions {
            game_root: game.clone(),
            profile: "default".to_string(),
            includes: std::collections::BTreeSet::new(),
            excludes: std::collections::BTreeSet::new(),
            write_manifest: false,
        };
        let report = crate::planning::analyze_package(&package, &game).fixture("analyze");
        let plan = crate::planning::build_install_plan(&report, &options);
        crate::planning::apply_install_plan_with_overrides(&package, &plan, &[]).fixture("permanent install");
        create_baseline(&game).fixture("baseline after the install");
        fs::write(
            state_directory(&game).join("profiles").join("q.json"),
            r#"{"version":1,"name":"q","mods":[]}"#,
        )
        .fixture("write the online profile");

        assert_ne!(
            profile_online_readiness(&game, "q", OnlinePolicy::Online),
            OnlineReadiness::VerifiedClean,
            "the installed mod is still in the game folder"
        );
        let refusal = online_launch_gate(&game, "q", OnlinePolicy::Online)
            .err()
            .map_or_else(String::new, |err| err.to_string());
        assert!(refusal.contains("rollback"), "an online launch asks first and names the install: {refusal}");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn a_script_loader_copied_in_by_hand_is_not_a_clean_online_game()
    {
        // The most common modded setup was put in place before the manager:
        // an ASI loader and a menu `.asi` copied into the game folder by hand.
        // Neither is a file the baseline tracks and neither was installed by
        // the manager, so an online profile with no mods was declared
        // verified-clean and launched online with them loaded.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-online-hand-loader-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(root.join("data")).fixture("create game");
        fs::write(root.join("gta_sa.exe"), b"exe").fixture("write exe");
        fs::write(root.join("data").join("handling.cfg"), b"vanilla").fixture("write data");
        for file in ["dinput8.dll", "menu.asi"]
        {
            fs::write(root.join(file), b"hand-installed").fixture("copy in a mod by hand");
        }
        create_baseline(&root).fixture("baseline");
        fs::write(
            state_directory(&root).join("profiles").join("q.json"),
            r#"{"version":1,"name":"q","mods":[]}"#,
        )
        .fixture("write the online profile");

        assert_ne!(
            profile_online_readiness(&root, "q", OnlinePolicy::Online),
            OnlineReadiness::VerifiedClean,
            "a script loader is in the game folder"
        );
        let refusal = online_launch_gate(&root, "q", OnlinePolicy::Online)
            .err()
            .map_or_else(String::new, |err| err.to_string());
        assert!(refusal.contains("menu.asi"), "the refusal names what loads: {refusal}");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn a_script_in_the_loader_search_folders_is_not_a_clean_online_game()
    {
        // The Ultimate ASI Loader loads plugins from scripts/ and plugins/ as
        // well as the game folder, and can be named dxgi.dll, which the loader
        // list does not hold. A menu there, with such a loader, left an online
        // profile verified-clean.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-online-plugins-folder-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(root.join("data")).fixture("create game");
        fs::create_dir_all(root.join("plugins")).fixture("create plugins");
        fs::write(root.join("gta_sa.exe"), b"exe").fixture("write exe");
        fs::write(root.join("data").join("handling.cfg"), b"vanilla").fixture("write data");
        fs::write(root.join("dxgi.dll"), b"loader").fixture("copy in a loader");
        fs::write(root.join("plugins").join("menu.asi"), b"menu").fixture("copy in a menu");
        create_baseline(&root).fixture("baseline");
        fs::write(
            state_directory(&root).join("profiles").join("q.json"),
            r#"{"version":1,"name":"q","mods":[]}"#,
        )
        .fixture("write the online profile");

        let refusal = online_launch_gate(&root, "q", OnlinePolicy::Online)
            .err()
            .map_or_else(String::new, |err| err.to_string());
        assert!(refusal.contains("plugins/menu.asi"), "the refusal names the plugin: {refusal}");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
}
