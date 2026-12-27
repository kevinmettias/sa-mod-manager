//! Parses HTTPS Nexus and GitHub URLs into unconfirmed update sources.

use super::{ModUpdateSource, CONFIDENCE_NEXUS_URL, CONFIDENCE_GITHUB_URL};

pub(super) fn nexus_source(url: &str) -> Option<ModUpdateSource>
{
    let body = url_body(url)?;
    let lower = body.to_ascii_lowercase();
    let after = lower
        .strip_prefix("www.nexusmods.com/")
        .or_else(|| lower.strip_prefix("nexusmods.com/"))?;
    let mut segments = after.split('/');
    let domain = segments.next().filter(|domain| !domain.is_empty())?;
    if segments.next()? != "mods"
    {
        return None;
    }
    let mod_id: u64 = segments
        .next()?
        .chars()
        .take_while(|character| character.is_ascii_digit())
        .collect::<String>()
        .parse()
        .ok()?;
    return Some(ModUpdateSource {
        kind: crate::model::UpdateSourceKind::Nexus,
        page_url: Some(url.to_string()),
        nexus_game: Some(domain.to_string()),
        nexus_mod_id: Some(mod_id),
        confirmed: false,
        confidence: Some(CONFIDENCE_NEXUS_URL),
        ..Default::default()
    });
}

pub(super) fn github_source(url: &str) -> Option<ModUpdateSource>
{
    let body = url_body(url)?;
    let lower = body.to_ascii_lowercase();
    let after = lower
        .strip_prefix("www.github.com/")
        .or_else(|| lower.strip_prefix("github.com/"))?;
    let mut segments = after.split('/');
    let owner = segments.next().filter(|owner| !owner.is_empty())?;
    if matches!(
        owner,
        "topics"
            | "features"
            | "marketplace"
            | "sponsors"
            | "settings"
            | "orgs"
            | "users"
            | "site"
            | "collections"
            | "trending"
            | "about"
            | "pricing"
            | "login"
            | "join"
            | "new"
            | "explore"
            | "notifications"
            | "apps"
            | "codespaces"
            | "issues"
            | "pulls"
            | "search"
    )
    {
        return None;
    }
    let repo = segments
        .next()
        .filter(|repo| !repo.is_empty())?
        .trim_end_matches(".git");
    if repo.is_empty()
    {
        return None;
    }
    if let Some(tail) = segments.next()
        && !matches!(tail, "releases" | "tags")
    {
        return None;
    }
    return Some(ModUpdateSource {
        kind: crate::model::UpdateSourceKind::Github,
        page_url: Some(format!("https://github.com/{owner}/{repo}")),
        github_owner: Some(owner.to_string()),
        github_repo: Some(repo.to_string()),
        confirmed: false,
        confidence: Some(CONFIDENCE_GITHUB_URL),
        ..Default::default()
    });
}

/// The HTTPS body of a URL, without query or fragment. Non-HTTPS URLs are not
/// candidates: update sources must never be fetched in the clear.
pub(super) fn url_body(url: &str) -> Option<&str>
{
    let lower = url.to_ascii_lowercase();
    if !lower.starts_with("https://")
    {
        return None;
    }
    let body = url.get("https://".len()..)?;
    return Some(body.split(['?', '#']).next().unwrap_or(body));
}
