use crate::prelude::*;

/// Detection confidence per source shape, highest first.
const CONFIDENCE_NEXUS_URL: f32 = 0.8;
const CONFIDENCE_GITHUB_URL: f32 = 0.7;
const CONFIDENCE_EMBEDDED_ID: f32 = 0.55;
/// Token-length windows for matching a mod against a repo or readme.
const MIN_STEM_CHARS: usize = 4;
const MIN_MATCH_CHARS: usize = 5;
const MIN_TOKEN_CHARS: usize = 3;
const MAX_TOKEN_CHARS: usize = 6;
/// How much of a matching line an explanation quotes.
const MAX_SNIPPET_CHARS: usize = 160;
/// A plausible Nexus mod id is a year-like number in this window.
const MIN_NEXUS_YEAR: u64 = 1950;
const MAX_NEXUS_YEAR: u64 = 2100;
use crate::planning::external_download_url;

/// A provider source found in a mod's readme or analysis notes. It is written
/// unconfirmed: the owner confirms it before the manager queries it.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct DetectedUpdateSource
{
    pub(crate) mod_id: String,
    pub(crate) source: ModUpdateSource,
    pub(crate) evidence: String,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct UpdateDetectReport
{
    pub(crate) version: u32,
    pub(crate) candidates: Vec<DetectedUpdateSource>,
    pub(crate) skipped: Vec<String>,
    /// Mods whose candidate was stored with `--write`.
    pub(crate) written: Vec<String>,
}

/// Find an update source for each imported mod from its readme/notes links.
/// `write` stores the candidate unconfirmed; nothing is queried here.
pub(crate) fn detect_update_sources(
    game_root: &Path,
    mod_id: Option<&str>,
    write: DryRun,
) -> Result<UpdateDetectReport, AppError>
{
    let write = !write.is_check();
    ensure_state(game_root)?;
    let mods_root = state_directory(game_root).join("mods");
    let mut configs: Vec<(String, PathBuf)> = Vec::new();
    if let Ok(entries) = fs::read_dir(&mods_root)
    {
        for entry in entries.flatten()
        {
            let path = entry.path().join("mod.json");
            if path.is_file()
            {
                configs.push((entry.file_name().to_string_lossy().to_string(), path));
            }
        }
    }
    configs.sort_by(|left, right| left.0.cmp(&right.0));
    let mut report = UpdateDetectReport {
        version: 1,
        candidates: Vec::new(),
        skipped: Vec::new(),
        written: Vec::new(),
    };
    let nexus_domain = super::update_check::default_nexus_domain(game_root);
    let mut found_requested = false;
    for (dir_id, path) in configs
    {
        let config = match read_mod_config_json(&path)
        {
            Ok(config) => config,
            Err(err) =>
            {
                report.skipped.push(format!("{dir_id}: {err}"));
                continue;
            }
        };
        if let Some(only) = mod_id
            && config.id != only
            && dir_id != only
        {
            continue;
        }
        found_requested = true;
        if config.update_source.is_some()
        {
            report
                .skipped
                .push(format!("{}: already has an update source", config.id));
            continue;
        }
        let Some((source, evidence)) = detect_candidate(&config, nexus_domain) else {
            report
                .skipped
                .push(format!("{}: no Nexus or GitHub link found", config.id));
            continue;
        };
        if write
        {
            set_mod_update_source(game_root, &config.id, Some(&source))?;
            report.written.push(config.id.clone());
        }
        report.candidates.push(DetectedUpdateSource {
            mod_id: config.id.clone(),
            source,
            evidence,
        });
    }
    if let Some(only) = mod_id
        && !found_requested
    {
        return Err(AppError::Usage(format!("no imported mod `{only}`")));
    }
    return Ok(report);
}

fn detect_candidate(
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
            kind: "nexus".to_string(),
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

/// Every URL in a mod's readme-like files, with the file name and the line as
/// evidence. Bounded so a package with hundreds of documentation files stays
/// cheap.
fn readme_urls(source_root: &Path) -> Vec<(String, String, String)>
{
    let mut urls = Vec::new();
    let mut seen = BTreeSet::new();
    for (evidence, text) in super::readme_scan::readme_documents(source_root)
    {
        for line in text.lines()
        {
            let Some(url) = external_download_url(line, None) else {
                continue;
            };
            if seen.insert(url.clone())
            {
                let line = line.trim().chars().take(MAX_SNIPPET_CHARS).collect::<String>();
                urls.push((url, evidence.clone(), line));
            }
        }
    }
    return urls;
}

/// Tokens used to decide whether a linked repository could be the mod's own.
/// Generic words are dropped so a shared "pack"/"mod" never creates a match.
/// Words that never identify a mod on their own.
const STOPWORDS: [&str; 14] = [
    "the", "and", "for", "with", "from", "pack", "packs", "mod", "mods", "final",
    "version", "manual", "gta", "gtasa",
];

fn mod_tokens(config: &ModConfigJson) -> BTreeSet<String>
{
    let mut tokens = BTreeSet::new();
    let name = config.name.as_deref().unwrap_or("");
    for text in [config.id.as_str(), name]
    {
        for token in text.split(|character: char| !character.is_ascii_alphanumeric())
        {
            insert_token(&mut tokens, &token.to_ascii_lowercase());
        }
    }
    return tokens;
}

/// Record a distinctive token, plus its stem when it ends in `mod`.
fn insert_token(tokens: &mut BTreeSet<String>, token: &str)
{
    if token.len() < MIN_STEM_CHARS || STOPWORDS.contains(&token)
    {
        return;
    }
    tokens.insert(token.to_string());
    if let Some(stem) = token.strip_suffix("mod")
        && stem.len() >= MIN_STEM_CHARS
    {
        tokens.insert(stem.to_string());
    }
}

const MARKERS: [&str; 18] = [
    "credit", "thanks", "thank ", "based on", "powered by", "uses ", "using ",
    "library", "libraries", "dependency", "dependencies", "requires", "required",
    "require ", "made with", "built with", "tools used", "template",
];
/// A line that credits or declares a bundled/library dependency rather than
/// pointing at the mod's own downloads.
fn is_credit_or_dependency_line(line: &str) -> bool
{
    let lower = line.to_ascii_lowercase();
    return MARKERS.iter().any(|marker| lower.contains(marker));
}

fn nexus_source(url: &str) -> Option<ModUpdateSource>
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
        kind: "nexus".to_string(),
        page_url: Some(url.to_string()),
        nexus_game: Some(domain.to_string()),
        nexus_mod_id: Some(mod_id),
        confirmed: false,
        confidence: Some(CONFIDENCE_NEXUS_URL),
        ..Default::default()
    });
}

/// Nexus ids embedded in an archive id (e.g. `...-2888-2-1`) identify the
/// mod's own page. A readme link to a different id is usually a dependency or a
/// bundled companion mod, not this mod's page.
fn has_nexus_id_conflict(config: &ModConfigJson, nexus_id: u64) -> bool
{
    let ids: Vec<u64> = config
        .id
        .split(|character: char| !character.is_ascii_digit())
        .filter(|token| (MIN_TOKEN_CHARS..=MAX_TOKEN_CHARS).contains(&token.len()))
        .filter_map(|token| token.parse().ok())
        .collect();
    return !ids.is_empty() && !ids.contains(&nexus_id);
}

fn github_source(url: &str) -> Option<ModUpdateSource>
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
        kind: "github".to_string(),
        page_url: Some(format!("https://github.com/{owner}/{repo}")),
        github_owner: Some(owner.to_string()),
        github_repo: Some(repo.to_string()),
        confirmed: false,
        confidence: Some(CONFIDENCE_GITHUB_URL),
        ..Default::default()
    });
}

fn is_github_mod_match(tokens: &BTreeSet<String>, owner: &str, repo: &str) -> bool
{
    let candidate = format!("{owner}{repo}").to_ascii_lowercase();
    return tokens.iter().any(|token| {
        token.len() >= MIN_MATCH_CHARS && (candidate.contains(token.as_str()) || candidate == *token)
    });
}

/// A Nexus mod id embedded in an archive or folder name (`...-233008-...`,
/// `storyline_improvement-2952-v1`). Years and timestamps are rejected.
fn embedded_nexus_id(mod_id: &str) -> Option<u64>
{
    for token in mod_id.split(|character: char| !character.is_ascii_digit())
    {
        if !(MIN_TOKEN_CHARS..=MAX_TOKEN_CHARS).contains(&token.len()) || token.starts_with('0')
        {
            continue;
        }
        let Ok(id) = token.parse::<u64>() else {
            continue;
        };
        if (MIN_NEXUS_YEAR..=MAX_NEXUS_YEAR).contains(&id)
        {
            continue;
        }
        return Some(id);
    }
    return None;
}

/// The HTTPS body of a URL, without query or fragment. Non-HTTPS URLs are not
/// candidates: update sources must never be fetched in the clear.
fn url_body(url: &str) -> Option<&str>
{
    let lower = url.to_ascii_lowercase();
    if !lower.starts_with("https://")
    {
        return None;
    }
    let body = url.get("https://".len()..)?;
    return Some(body.split(['?', '#']).next().unwrap_or(body));
}

#[cfg(test)]
mod tests
{
    use super::*;

    /// Fixture values: the update source under judgment is what these name.
    const SAMPLE_NEXUS_ID: u64 = 11153;
    const SAMPLE_EMBEDDED_ID: u64 = 233008;
    const SAMPLE_SMALL_ID: u64 = 2952;
    const SAMPLE_STORED_ID: u64 = 2222;

    #[test]
    fn classifies_nexus_and_github_urls()
    {
        let nexus = nexus_source("https://www.nexusmods.com/gtasanandreas/mods/11153?tab=files")
            .fixture("nexus");
        assert_eq!(nexus.kind, "nexus");
        assert_eq!(nexus.nexus_game.as_deref(), Some("gtasanandreas"));
        assert_eq!(nexus.nexus_mod_id, Some(SAMPLE_NEXUS_ID));
        assert!(!nexus.confirmed);

        let github = github_source("https://github.com/BurntSushi/ripgrep/releases/tag/14.1.1")
            .fixture("github");
        assert_eq!(github.kind, "github");
        assert_eq!(github.github_owner.as_deref(), Some("burntsushi"));
        assert_eq!(github.github_repo.as_deref(), Some("ripgrep"));
        assert_eq!(
            github.page_url.as_deref(),
            Some("https://github.com/burntsushi/ripgrep")
        );

        assert!(github_source("https://github.com/topics/rust").is_none());
        assert!(nexus_source("http://www.nexusmods.com/gtasanandreas/mods/1").is_none());
    }

    #[test]
    fn filters_credit_lines_and_unrelated_repositories()
    {
        assert!(is_credit_or_dependency_line(
            "This mod uses TinyMPL: https://github.com/sbabbi/tinympl"
        ));
        assert!(!is_credit_or_dependency_line(
            "Download: https://github.com/owner/mymod"
        ));
        let mut tokens = BTreeSet::new();
        tokens.insert("earshot".to_string());
        assert!(is_github_mod_match(
            &tokens,
            "theartemmaps1",
            "earshotopenal"
        ));
        assert!(!is_github_mod_match(&tokens, "sbabbi", "tinympl"));
        assert_eq!(
            embedded_nexus_id("233008-prop-vehicles-project-gtasa_manual"),
            Some(SAMPLE_EMBEDDED_ID)
        );
        assert_eq!(
            embedded_nexus_id("storyline_improvement-2952-v1-1766614258"),
            Some(SAMPLE_SMALL_ID)
        );
        assert_eq!(embedded_nexus_id("1527714240_sa_directx_2.0-final"), None);
        assert_eq!(embedded_nexus_id("mod-2024-release"), None);
        assert_eq!(embedded_nexus_id("enbseries_gtasa_v0430"), None);
    }

    #[test]
    fn detects_a_readme_link_and_writes_it_unconfirmed()
    {
        // scope: allow: the counter only makes generated names unique within this process and carries no other state
        static NEXT_FIXTURE: std::sync::atomic::AtomicU64 =
            std::sync::atomic::AtomicU64::new(0);
        let unique = NEXT_FIXTURE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-update-detect-{}-{}-{}",
            std::process::id(),
            unix_now(),
            unique
        ));
        let source = root.join("library-source");
        std::fs::create_dir_all(&source).fixture("create source");
        std::fs::write(
            source.join("readme.txt"),
            "Download the latest version from https://www.nexusmods.com/gtasanandreas/mods/2222\n",
        )
        .fixture("write readme");
        let mods = state_directory(&root).join("mods").join("m");
        std::fs::create_dir_all(&mods).fixture("create mod");
        std::fs::write(
            mods.join("mod.json"),
            format!(
                r#"{{"version":1,"id":"m","package":"x","enabled":true,"install_roots":[],"source_root":{}}}"#,
                serde_json::to_string(&source).fixture("path")
            ),
        )
        .fixture("write config");

        let report = detect_update_sources(&root, Some("m"), DryRun::Apply).fixture("detect");
        assert_eq!(report.candidates.len(), 1);
        assert_eq!(report.candidates[0].source.kind, "nexus");
        assert!(!report.candidates[0].source.confirmed);
        assert_eq!(report.written, vec!["m".to_string()]);

        let stored = read_mod_config_json(&mods.join("mod.json")).fixture("read");
        let stored_source = stored.update_source.fixture("stored source");
        assert_eq!(stored_source.kind, "nexus");
        assert!(!stored_source.confirmed);
        assert_eq!(stored_source.nexus_mod_id, Some(SAMPLE_STORED_ID));
        std::fs::remove_dir_all(&root).fixture("remove fixture");
    }
}
