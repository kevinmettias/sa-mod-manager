// check-test-coverage: allow-untested The tests in this file exercise these units and are named for the behavior they guarantee, not for each function they touch.
use crate::prelude::{
    ProfileModActivation,
    AppError, Deserialize, GameAdapterId, Serialize, command_word,
    has_extension_equal_to, list_matching, load_profile_for_edit, read_profile_json, state_directory,
    write_profile_json,
};
use crate::game::GameContext;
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
        let context = GameContext::resolve(game_root);
        if !context.has_resolved_game() {
            return OnlineReadiness::Unknown;
        }
        let adapter = context.adapter();
        return if context.has_online_services(adapter)
            // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
            && !context.verified_offline_launch_arguments(adapter).is_empty()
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
    let context = GameContext::resolve(game_root);
    if !context.has_resolved_game()
    {
        return Err(AppError::Usage(format!(
            "profile `{profile_name}` is marked single-player, but no supported game was found under {} to verify an offline launch",
            game_root.display()
        )));
    }
    let adapter = context.adapter();
    let services = if context.has_online_services(adapter)
    {
        OnlineServices::Present
    }
    else
    {
        OnlineServices::Absent
    };
    let arguments = context.verified_offline_launch_arguments(adapter);
    return resolve_offline_arguments_named(
        profile_name,
        &context.game_display_name(adapter),
        services,
        &arguments,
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
    let arguments: Vec<String> = verified_arguments
        .iter()
        .map(|argument| (*argument).to_string())
        .collect();
    return resolve_offline_arguments_named(
        profile_name,
        adapter.display_name(),
        services,
        &arguments,
    );
}

fn resolve_offline_arguments_named(
    profile_name: &str,
    game_name: &str,
    services: OnlineServices,
    verified_arguments: &[String],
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
            "profile `{profile_name}` is marked single-player, but {game_name} has online services and no verified offline launch; refusing the managed launch. Mark the profile online, or launch it outside the manager after installing the runtime layer yourself."
        )));
    }
    return Ok(verified_arguments.to_vec());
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
mod tests;
