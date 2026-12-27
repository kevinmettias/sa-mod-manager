//! Ranks a mod's readme and note links into one update-source candidate: Nexus link, then a matching GitHub repository, then an archive-embedded Nexus id.

use crate::planning::external_download_url;
use super::{ModConfigJson, ModUpdateSource, readme_urls, MAX_SNIPPET_CHARS, mod_tokens, is_credit_or_dependency_line, nexus_source, has_nexus_id_conflict, github_source, is_github_mod_match, embedded_nexus_id};

/// Detection confidence per source shape, highest first.
pub(super) const CONFIDENCE_NEXUS_URL: f32 = 0.8;

pub(super) const CONFIDENCE_GITHUB_URL: f32 = 0.7;

pub(super) const CONFIDENCE_EMBEDDED_ID: f32 = 0.55;

pub(super) fn detect_candidate(
    config: &ModConfigJson,
    nexus_domain: Option<&str>,
) -> Option<(ModUpdateSource, String)>
{
    let source_root = config
        .source_root
        .clone()
        .filter(|path| path.is_dir())
        .or_else(|| {
            config
                .package
                .is_dir()
                .then(|| config.package.clone())
        });
    let mut urls = source_root
        .map(|root| readme_urls(&root))
        .unwrap_or_default();
    for note in &config.notes
    {
        for line in note.lines()
        {
            if let Some(url) = external_download_url(line, None)
            {
                urls.push((
                    url,
                    "analysis note".to_string(),
                    line.trim().chars().take(MAX_SNIPPET_CHARS).collect::<String>(),
                ));
            }
        }
    }
    let tokens = mod_tokens(config);
    for (url, evidence, line) in &urls
    {
        if is_credit_or_dependency_line(line)
        {
            continue;
        }
        let Some(source) = nexus_source(url) else {
            continue;
        };
        if source
            .nexus_mod_id
            .map(|id| has_nexus_id_conflict(config, id))
            .unwrap_or(false)
        {
            continue;
        }
        return Some((source, format!("{evidence}: {url} ({line})")));
    }
    for (url, evidence, line) in &urls
    {
        if is_credit_or_dependency_line(line)
        {
            continue;
        }
        let Some(source) = github_source(url) else {
            continue;
        };
        let matches = source.github_owner.as_deref().map(|owner| {
            source
                .github_repo
                .as_deref()
                .map(|repo| is_github_mod_match(&tokens, owner, repo))
                .unwrap_or(false)
        });
        if !matches.unwrap_or(false)
        {
            continue;
        }
        return Some((source, format!("{evidence}: {url} ({line})")));
    }
    if let (Some(id), Some(domain)) = (embedded_nexus_id(&config.id), nexus_domain)
    {
        let source = ModUpdateSource {
            kind: crate::model::UpdateSourceKind::Nexus,
            page_url: Some(format!("https://www.nexusmods.com/{domain}/mods/{id}")),
            nexus_game: Some(domain.to_string()),
            nexus_mod_id: Some(id),
            confirmed: false,
            confidence: Some(CONFIDENCE_EMBEDDED_ID),
            ..Default::default()
        };
        return Some((
            source,
            format!("archive id `{}` embeds Nexus mod id {id}", config.id),
        ));
    }
    return None;
}
