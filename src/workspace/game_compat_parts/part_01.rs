use crate::prelude::*;

/// A `x.y` version fragment is two characters.
const VERSION_FRAGMENT_CHARS: usize = 2;
const MAX_STATEMENT_CHARS: usize = 140;
const MIN_SUPPORT_STATEMENTS: usize = 4;
const CONFIDENCE_UNKNOWN: f32 = 0.5;


/// The canonical installed-version record, persisted so a game update can be
/// detected between sessions and every mod re-evaluated.
#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(default)]
pub(crate) struct GameVersionInfo
{
    pub(crate) version: u32,
    pub(crate) adapter: String,
    pub(crate) variant: String,
    pub(crate) display: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) numeric_version: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) build_id: Option<u64>,
    /// The Steam app manifest's `LastUpdated` timestamp, when the install is
    /// Steam-managed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) steam_last_updated: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) steam_app_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) exe_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) exe_fingerprint: Option<String>,
    pub(crate) detected_unix: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) changed_unix: Option<u64>,
    pub(crate) generation: u64,
    pub(crate) evidence: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct GameVersionRefresh
{
    pub(crate) info: GameVersionInfo,
    pub(crate) changed: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) previous_display: Option<String>,
}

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

pub(crate) fn read_game_version_info(
    game_root: &Path,
) -> Result<Option<GameVersionInfo>, AppError>
{
    let path = version_path(game_root);
    if !path.is_file()
    {
        return Ok(None);
    }
    let text = read_capped(&path, MAX_CONTROL_FILE_BYTES)
        .with_context(|| format!("read game version {}", path.display()))?;
    let info = serde_json::from_str(&text)
        .map_err(|err| AppError::Usage(format!("invalid game version {}: {err}", path.display())))?;
    return Ok(Some(info));
}

fn exe_fingerprint(path: &Path) -> Option<String>
{
    let metadata = fs::metadata(path).ok()?;
    let modified = metadata
        .modified()
        .ok()
        .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|duration| duration.as_secs())
        .unwrap_or(0);
    let name = path.file_name().map(|name| name.to_string_lossy().to_string());
    return Some(format!(
        "{}:{}:{}",
        name.unwrap_or_default(),
        metadata.len(),
        modified
    ));
}

pub(crate) fn detect_game_version_info(
    game_root: &Path,
) -> Result<GameVersionInfo, AppError>
{
    let install = discover_install_at(game_root).ok_or_else(|| {
        AppError::Usage(format!(
            "no supported game install was detected under {}",
            game_root.display()
        ))
    })?;
    let adapter = install.adapter.as_str().to_string();
    let variant = install.variants.first();
    let exe_name = variant
        .and_then(|variant| variant.executables.first())
        .cloned();
    let exe_path = exe_name
        .as_ref()
        .map(|name| game_root.join(name))
        .filter(|path| path.is_file())
        .or_else(|| {
            game_executable_path_for_launch(game_root, None, None)
                .ok()
                .flatten()
        });
    let steam = collect_steam_status(&[(install.id.clone(), game_root.to_path_buf())])
        .into_iter()
        .next();
    let mut info = GameVersionInfo {
        version: 1,
        adapter: adapter.clone(),
        variant: variant
            .map(|variant| variant.id.clone())
            .unwrap_or_else(|| adapter.clone()),
        display: variant
            .map(|variant| variant.display_name.clone())
            .unwrap_or_else(|| install.display_name.clone()),
        numeric_version: None,
        build_id: steam.as_ref().and_then(|status| status.build_id),
        steam_last_updated: steam.as_ref().and_then(|status| status.last_updated),
        steam_app_id: steam.as_ref().and_then(|status| status.app_id.clone()),
        exe_name: exe_name.clone(),
        exe_fingerprint: exe_path.as_deref().and_then(exe_fingerprint),
        detected_unix: unix_now(),
        changed_unix: None,
        generation: 1,
        evidence: install.evidence.clone(),
    };
    if adapter == "gta-sa"
    {
        let version = exe_path
            .as_deref()
            .map(detect_game_version)
            .unwrap_or(GameVersion::Unreadable);
        let variant = sa_variant(version);
        info.variant = variant.id.to_string();
        info.numeric_version = variant.numeric.map(str::to_string);
        info.display = variant.display;
        info.evidence.push(format!("executable version: {version}"));
    }
    return Ok(info);
}

struct SaVariant
{
    id: &'static str,
    numeric: Option<&'static str>,
    display: String,
}

fn sa_variant(version: GameVersion) -> SaVariant
{
    return match version
    {
        GameVersion::Us10 => SaVariant {
            id: "sa-1.0-us",
            numeric: Some("1.0"),
            display: "1.0 US".to_string(),
        },
        GameVersion::Eu10 => SaVariant {
            id: "sa-1.0-eu",
            numeric: Some("1.0"),
            display: "1.0 EU".to_string(),
        },
        GameVersion::Eu11 => SaVariant {
            id: "sa-1.01-eu",
            numeric: Some("1.01"),
            display: "1.01 EU".to_string(),
        },
        GameVersion::Steam => SaVariant {
            id: "sa-steam",
            numeric: Some("3.0"),
            display: "steam (older, CLEO-compatible)".to_string(),
        },
        GameVersion::Unrecognized => SaVariant {
            id: "sa-unknown",
            numeric: None,
            display: "unrecognized".to_string(),
        },
        GameVersion::Unreadable => SaVariant {
            id: "sa-unknown",
            numeric: None,
            display: "unreadable".to_string(),
        },
    };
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

/// Detect and persist the installed version. A changed adapter, variant, build
/// id or executable fingerprint increments the generation and records when.
pub(crate) fn refresh_game_version(
    game_root: &Path,
) -> Result<GameVersionRefresh, AppError>
{
    ensure_state(game_root)?;
    let mut info = detect_game_version_info(game_root)?;
    let previous = read_game_version_info(game_root)?;
    // A field this manager only recently started recording (or that a game
    // dropped) is not evidence of an update: compare only when both sides are
    // present, so an upgraded record does not trigger a false "game updated".
    fn has_option_changed<Compared: PartialEq>(old: Option<Compared>, current: Option<Compared>) -> bool
    {
        return matches!((old, current), (Some(old), Some(current)) if old != current);
    }
    let changed = previous
        .as_ref()
        .map(|old| {
            old.adapter != info.adapter
                || old.variant != info.variant
                || has_option_changed(old.build_id, info.build_id)
                || has_option_changed(old.steam_last_updated, info.steam_last_updated)
                || has_option_changed(old.exe_fingerprint.clone(), info.exe_fingerprint.clone())
        })
        .unwrap_or(false);
    if let Some(old) = &previous
    {
        info.generation = old.generation + u64::from(changed);
        if !changed
        {
            info.changed_unix = old.changed_unix;
        }
    }
    if changed
    {
        info.changed_unix = Some(unix_now());
    }
    info.detected_unix = unix_now();
    write_game_version_info(game_root, &info)?;
    return Ok(GameVersionRefresh {
        info,
        changed,
        previous_display: previous.map(|old| old.display),
    });
}

fn write_game_version_info(game_root: &Path, info: &GameVersionInfo) -> Result<(), AppError>
{
    let path = version_path(game_root);
    if let Some(parent) = path.parent()
    {
        fs::create_dir_all(parent)?;
    }
    let text = serde_json::to_string_pretty(info)
        .map_err(|err| AppError::Tool(format!("serialize game version: {err}")))?;
    write_text_atomic(&path, &format!("{text}\n"))?;
    return Ok(());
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

enum RangeMatch
{
    Match,
    NoMatch,
    Unknown,
}

fn range_matches(range: &GameVersionRange, info: &GameVersionInfo) -> RangeMatch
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

fn combine_summaries(current: RangeMatch, next: RangeMatch) -> RangeMatch
{
    return match (current, next)
    {
        (RangeMatch::NoMatch, _) | (_, RangeMatch::NoMatch) => RangeMatch::NoMatch,
        (RangeMatch::Unknown, _) | (_, RangeMatch::Unknown) => RangeMatch::Unknown,
        _ => RangeMatch::Match,
    };
}

fn version_path(game_root: &Path) -> PathBuf
{
    return state_directory(game_root).join("game").join("version.json");
}
