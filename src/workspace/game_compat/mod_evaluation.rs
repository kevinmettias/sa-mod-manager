//! Evaluates each mod's declared supported and unsupported version ranges against the installed version.

use super::{Serialize, Deserialize, Path, GameVersionInfo, state_directory, fs, PathBuf, read_mod_config_json, ModConfigJson, GameVersionRange};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum GameCompatStatus
{
    Compatible,
    ExplicitIncompatible,
    Unknown,
    NotDeclared,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct GameCompatEvaluation
{
    pub(crate) status: GameCompatStatus,
    pub(crate) policy: String,
    pub(crate) explicit: bool,
    pub(crate) reason: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) evidence: Option<String>,
}

/// Evaluate every imported mod against a detected game version. Used when the
/// version changes, so compatibility state and badges do not have to wait for a
/// manual content scan or `mod compat --all --check`.
pub(crate) fn evaluate_all_game_compat(
    game_root: &Path,
    info: &GameVersionInfo,
) -> Vec<(String, GameCompatEvaluation)>
{
    let mods_root = state_directory(game_root).join("mods");
    let Ok(entries) = fs::read_dir(&mods_root) else {
        return Vec::new();
    };
    let mut paths: Vec<PathBuf> = entries
        .flatten()
        .map(|entry| entry.path().join("mod.json"))
        .filter(|path| path.is_file())
        .collect();
    paths.sort();
    let mut evaluated = Vec::new();
    for path in paths
    {
        let Ok(config) = read_mod_config_json(&path) else {
            continue;
        };
        evaluated.push((config.id.clone(), evaluate_mod_game_compat(&config, info)));
    }
    return evaluated;
}

pub(crate) fn evaluate_mod_game_compat(
    config: &ModConfigJson,
    info: &GameVersionInfo,
) -> GameCompatEvaluation
{
    let Some(compatibility) = config.game_compatibility.as_ref() else {
        return GameCompatEvaluation {
            status: GameCompatStatus::NotDeclared,
            policy: "warn".to_string(),
            explicit: false,
            reason: "no game-version compatibility metadata".to_string(),
            evidence: None,
        };
    };
    let policy = if compatibility.mode.trim().is_empty()
    {
        "warn".to_string()
    }
    else
    {
        compatibility.mode.clone()
    };
    let mut unsupported_match = false;
    for range in &compatibility.unsupported
    {
        if let RangeMatch::Match = range_matches(range, info)
        {
            unsupported_match = true;
            break;
        }
    }
    let mut supported_seen = false;
    let mut supported_match = false;
    let mut supported_unknown = false;
    for range in &compatibility.supported
    {
        supported_seen = true;
        match range_matches(range, info)
        {
            RangeMatch::Match => supported_match = true,
            RangeMatch::Unknown => supported_unknown = true,
            RangeMatch::NoMatch => {}
        }
    }
    let status = if unsupported_match
    {
        GameCompatStatus::ExplicitIncompatible
    }
    else if !supported_seen
    {
        GameCompatStatus::NotDeclared
    }
    else if supported_match
    {
        GameCompatStatus::Compatible
    }
    else if supported_unknown
    {
        GameCompatStatus::Unknown
    }
    else
    {
        GameCompatStatus::ExplicitIncompatible
    };
    return GameCompatEvaluation {
        status,
        policy,
        explicit: compatibility.confirmed,
        reason: format!(
            "installed {} ({}/{})",
            info.display, info.adapter, info.variant
        ),
        evidence: compatibility.evidence.clone(),
    };
}

pub(super) enum RangeMatch
{
    Match,
    NoMatch,
    Unknown,
}

pub(super) fn range_matches(range: &GameVersionRange, info: &GameVersionInfo) -> RangeMatch
{
    use crate::parsing::version_satisfies;
    let mut result = RangeMatch::Match;
    if let Some(adapter) = &range.adapter
        && !adapter.trim().is_empty()
        && !adapter.eq_ignore_ascii_case(&info.adapter)
    {
        return RangeMatch::NoMatch;
    }
    if !range.variants.is_empty()
    {
        let matched = range
            .variants
            .iter()
            .any(|variant| variant.eq_ignore_ascii_case(&info.variant));
        result = combine_summaries(
            result,
            if matched
            {
                RangeMatch::Match
            }
            else
            {
                RangeMatch::NoMatch
            },
        );
    }
    if range.min_build.is_some() || range.max_build.is_some()
    {
        let build = info.build_id;
        let matched = build.map(|build| {
            let above = range.min_build.map(|min| build >= min).unwrap_or(true);
            let below = range.max_build.map(|max| build <= max).unwrap_or(true);
            above && below
        });
        result = combine_summaries(
            result,
            match matched
            {
                Some(true) => RangeMatch::Match,
                Some(false) => RangeMatch::NoMatch,
                None => RangeMatch::Unknown,
            },
        );
    }
    if let Some(predicate) = range.predicate.as_deref().map(str::trim).filter(|part| !part.is_empty())
    {
        let matched = info
            .numeric_version
            .as_deref()
            .and_then(|version| version_satisfies(predicate, version));
        result = combine_summaries(
            result,
            match matched
            {
                Some(true) => RangeMatch::Match,
                Some(false) => RangeMatch::NoMatch,
                None => RangeMatch::Unknown,
            },
        );
    }
    return result;
}

pub(super) fn combine_summaries(current: RangeMatch, next: RangeMatch) -> RangeMatch
{
    return match (current, next)
    {
        (RangeMatch::NoMatch, _) | (_, RangeMatch::NoMatch) => RangeMatch::NoMatch,
        (RangeMatch::Unknown, _) | (_, RangeMatch::Unknown) => RangeMatch::Unknown,
        _ => RangeMatch::Match,
    };
}
