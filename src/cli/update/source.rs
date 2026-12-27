//! `update source`: show or set a mod's update source.

use crate::prelude::{UpdatePolicyMode, UpdateSourceKind};
use super::{AppError, default_game_root_path, usage_error, GAME_FLAG, GAME_FLAG_REQUIRES_PATH, PathBuf, set_mod_update_source, ModUpdateSource, ModUpdatePolicy, set_mod_update_policy};

pub(in crate::cli) fn handle_update_source_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut id: Option<String> = None;
    let mut kind: Option<String> = None;
    let mut page_url: Option<String> = None;
    let mut latest: Option<String> = None;
    let mut nexus_game: Option<String> = None;
    let mut nexus_id: Option<u64> = None;
    let mut github: Option<String> = None;
    let mut tag_pattern: Option<String> = None;
    let mut asset_pattern: Option<String> = None;
    let mut version_pattern: Option<String> = None;
    let mut policy: Option<String> = None;
    let mut clear = false;
    let mut json = false;
    let mut game_root = default_game_root_path();
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--kind" => kind = iter.next(),
            "--url" => page_url = iter.next(),
            "--latest" => latest = iter.next(),
            "--nexus-game" => nexus_game = iter.next(),
            "--nexus-id" => {
                nexus_id = Some(
                    iter.next()
                        .ok_or_else(|| usage_error("--nexus-id needs a number"))?
                        .parse()
                        .map_err(|err| usage_error(&format!("--nexus-id needs a number: {err}")))?,
                );
            }
            "--github" => github = iter.next(),
            "--tag" => tag_pattern = iter.next(),
            "--asset" => asset_pattern = iter.next(),
            "--pattern" => version_pattern = iter.next(),
            "--policy" => policy = iter.next(),
            "--clear" => clear = true,
            "--json" => json = true,
            GAME_FLAG => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?;
                game_root = PathBuf::from(value);
            }
            other if other.starts_with('-') => {
                return Err(AppError::CommandLine(format!(
                    "unexpected argument `{other}`"
                )));
            }
            other => {
                if id.is_some()
                {
                    return Err(usage_error("update source takes exactly one mod id"));
                }
                id = Some(other.to_string());
            }
        }
    }
    let id = id.ok_or_else(|| usage_error("update source needs a mod id"))?;
    if clear
    {
        let path = set_mod_update_source(&game_root, &id, None)?;
        println!("cleared update source: {}", path.display());
        return Ok(());
    }
    let kind_text = kind.unwrap_or_else(|| "manual".to_string());
    let Some(kind) = UpdateSourceKind::from_id(&kind_text) else
    {
        return Err(usage_error(
            "update source --kind must be manual, nexus, github or page",
        ));
    };
    if kind == UpdateSourceKind::Manual && latest.is_none()
    {
        return Err(usage_error(
            "a manual source needs --latest VERSION (use `mod version --set` for the installed version)",
        ));
    }
    if kind == UpdateSourceKind::Nexus && nexus_id.is_none()
    {
        return Err(usage_error("a Nexus source needs --nexus-id"));
    }
    if kind == UpdateSourceKind::Github && github.is_none()
    {
        return Err(usage_error("a GitHub source needs --github owner/repo"));
    }
    if kind == UpdateSourceKind::Page && page_url.is_none()
    {
        return Err(usage_error("a page source needs --url"));
    }
    let mut source = ModUpdateSource {
        kind,
        page_url,
        manual_latest_version: latest,
        nexus_game,
        nexus_mod_id: nexus_id,
        tag_pattern,
        asset_pattern,
        version_pattern,
        confirmed: true,
        ..Default::default()
    };
    if let Some(github) = github
    {
        let (owner, repo) = github
            .split_once('/')
            .ok_or_else(|| usage_error("--github needs owner/repo"))?;
        source.github_owner = Some(owner.to_string());
        source.github_repo = Some(repo.to_string());
    }
    let path = set_mod_update_source(&game_root, &id, Some(&source))?;
    if let Some(mode) = policy
    {
        let mode_text = mode.to_ascii_lowercase();
        let Some(mode) = UpdatePolicyMode::from_id(&mode_text) else
        {
            return Err(usage_error(
                "update source --policy must be auto, notify, pinned or manual",
            ));
        };
        let policy = ModUpdatePolicy {
            mode,
            include_dependencies: true,
            allow_prerelease: false,
        };
        set_mod_update_policy(&game_root, &id, Some(&policy))?;
    }
    if json
    {
        let value = serde_json::json!({
            "id": id,
            "update_source": source,
        });
        let text = serde_json::to_string_pretty(&value)
            .map_err(|err| AppError::Tool(format!("serialize update source: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    println!("update source: {}", path.display());
    println!("kind: {}", kind);
    return Ok(());
}
