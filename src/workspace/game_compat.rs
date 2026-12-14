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

const NEGATIVE: [&str; 12] = [
    "not compatible",
    "incompatible",
    "doesn't work",
    "does not work",
    "won't work",
    "will not work",
    "not supported",
    "unsupported",
    "not for",
    "don't use",
    "do not use",
    "crashes",
];
const POSITIVE: [&str; 8] = [
    "requires",
    "required",
    "needs",
    "works with",
    "compatible with",
    "supports",
    "support for",
    "only works",
];
const OTHER_SOFTWARE: [&str; 7] = [
    ".net",
    "net framework",
    "directx",
    "visual c",
    "vc++",
    "windows ",
    "java ",
];
const OTHER_GAME: [&str; 5] = [
    "vice city",
    "gta iv",
    "gta 4",
    "gta v",
    "gta 5",
];
/// A compatibility statement from one readme document: explicit version
/// mentions paired with "requires"/"works with" (supported) or "not
/// compatible"/"do not use" (unsupported). Always `origin: "readme"`,
/// unconfirmed, and `warn`-only, so a guess never blocks a run.
pub(crate) fn compat_from_readme_text(
    name: &str,
    text: &str,
) -> Option<ModGameCompatibility>
{
    let document = text.to_ascii_lowercase();
    if !(document.contains("gta") || document.contains("san andreas"))
    {
        return None;
    }
    let mut supported = Vec::new();
    let mut unsupported = Vec::new();
    let mut evidence = Vec::new();
    'lines: for (index, line) in text.lines().enumerate()
    {
        for clause in clause_list(line)
        {
            let lower = clause.to_ascii_lowercase();
            // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
            if OTHER_SOFTWARE.iter().any(|marker| lower.contains(marker))
                // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
                || OTHER_GAME.iter().any(|marker| lower.contains(marker))
            {
                continue;
            }
            let variants = variants_in_line(&lower);
            if variants.is_empty()
            {
                continue;
            }
            let negative = NEGATIVE.iter().any(|marker| lower.contains(marker));
            let positive = POSITIVE.iter().any(|marker| lower.contains(marker));
            if !negative && !positive
            {
                continue;
            }
            let statement = clause.trim().chars().take(MAX_STATEMENT_CHARS).collect::<String>();
            let range = GameVersionRange {
                adapter: Some("gta-sa".to_string()),
                variants: variants.iter().map(|variant| variant.to_string()).collect(),
                label: Some(statement.clone()),
                ..Default::default()
            };
            if negative
            {
                unsupported.push(range);
            }
            else
            {
                supported.push(range);
            }
            evidence.push(format!("{name} line {}: {statement}", index + 1));
            if supported.len() + unsupported.len() >= MIN_SUPPORT_STATEMENTS
            {
                break 'lines;
            }
        }
    }
    if supported.is_empty() && unsupported.is_empty()
    {
        return None;
    }
    return Some(ModGameCompatibility {
        supported,
        unsupported,
        mode: "warn".to_string(),
        origin: "readme".to_string(),
        confidence: CONFIDENCE_UNKNOWN,
        evidence: Some(evidence.join("; ")),
        confirmed: false,
    });
}

/// Split one readme line into clauses so "requires 1.0 US. Not for Steam."
/// yields a supported 1.0-US statement and a separate Steam statement. A period
/// only ends a clause when whitespace or the end follows, so `1.0.7` survives.
fn clause_list(line: &str) -> Vec<&str>
{
    let mut clauses = Vec::new();
    let mut start = 0usize;
    let mut iter = line.char_indices().peekable();
    while let Some((index, character)) = iter.next()
    {
        let boundary = match character
        {
            ';' | ',' | '!' | '?' => true,
            '.' => iter
                .peek()
                .map(|(_, next)| next.is_whitespace())
                .unwrap_or(true),
            _ => false,
        };
        if boundary
        {
            clauses.push(&line[start..index]);
            start = index + character.len_utf8();
        }
    }
    if start < line.len()
    {
        clauses.push(&line[start..]);
    }
    return clauses;
}

/// Canonical SA variant ids named by one line. A bare 1.0 names both regional
/// builds; 1.01 only has the EU variant in the canonical set.
fn variants_in_line(line: &str) -> Vec<&'static str>
{
    let lower = line.to_ascii_lowercase();
    let steam = lower.contains("steam") || has_version_token(&lower, "3.0");
    let v101 = has_version_token(&lower, "1.01");
    let v10 = has_version_token(&lower, "1.0");
    let mut variants = Vec::new();
    if steam
    {
        variants.push("sa-steam");
    }
    if v101
    {
        variants.push("sa-1.01-eu");
    }
    if v10
    {
        let eu = lower.contains(" eu") || lower.contains("europe");
        let us = lower.contains(" us") || lower.contains("(us") || lower.contains("usa");
        if us && !eu
        {
            variants.push("sa-1.0-us");
        }
        else if eu && !us
        {
            variants.push("sa-1.0-eu");
        }
        else
        {
            variants.push("sa-1.0-us");
            variants.push("sa-1.0-eu");
        }
    }
    return variants;
}

/// Whether `text` contains `token` as a whole version (not part of `1.0.7` or
/// `1.01` when asking for `1.0`).
fn has_version_token(text: &str, token: &str) -> bool
{
    let bytes = text.as_bytes();
    return text.match_indices(token).any(|(index, _)| {
        let after = index + token.len();
        let before_digit = index > 0 && bytes[index - 1].is_ascii_digit();
        let before_dot_digit =
            index > 1
            && bytes[index - 1] == b'.'
            && bytes[index - VERSION_FRAGMENT_CHARS].is_ascii_digit();
        let after_digit = bytes.get(after).map(u8::is_ascii_digit).unwrap_or(false);
        let after_dot_digit = bytes.get(after) == Some(&b'.')
            && bytes.get(after + 1).map(u8::is_ascii_digit).unwrap_or(false);
        !(before_digit || before_dot_digit || after_digit || after_dot_digit)
    });
}

/// Fill `game_compatibility` from readme prose after an import, unless the user
/// (or a catalog) supplied an explicit, confirmed value. A stale unconfirmed
/// readme guess is replaced or cleared on re-import.
pub(crate) fn apply_readme_compat_heuristic(
    game_root: &Path,
    mod_id: &str,
    source_root: &Path,
) -> Result<(), AppError>
{
    let path = state_directory(game_root)
        .join("mods")
        .join(safe_name(mod_id))
        .join("mod.json");
    let config = read_mod_config_json(&path)?;
    let heuristic_existing = config
        .game_compatibility
        .as_ref()
        .map(|compatibility| {
            compatibility.origin.eq_ignore_ascii_case("readme") && !compatibility.confirmed
        })
        .unwrap_or(false);
    if config.game_compatibility.is_some() && !heuristic_existing
    {
        return Ok(());
    }
    let detected = super::readme_scan::readme_documents(source_root)
        .iter()
        .find_map(|(name, text)| compat_from_readme_text(name, text));
    match (detected, heuristic_existing)
    {
        (Some(compatibility), _) =>
        {
            set_mod_game_compatibility(game_root, mod_id, Some(&compatibility))?;
        }
        (None, true) =>
        {
            set_mod_game_compatibility(game_root, mod_id, None)?;
        }
        (None, false) => {}
    }
    return Ok(());
}

#[cfg(test)]
mod tests
{
    use super::*;

    /// Fixture values: the evaluated install under judgment is what these name.
    const SAMPLE_BUILD: u64 = 100;
    const SAMPLE_GENERATION: u64 = 2;
    const SAMPLE_TWO: usize = 2;

    #[test]
    fn evaluates_supported_unsupported_and_unknown()
    {
        let info = info();
        let compatible = evaluate_mod_game_compat(
            &parse_game_config(ModGameCompatibility {
                supported: vec![range_limits(&["sa-1.0-us"], None)],
                ..Default::default()
            }),
            &info,
        );
        assert_eq!(compatible.status, GameCompatStatus::Compatible);
        let unsupported = evaluate_mod_game_compat(
            &parse_game_config(ModGameCompatibility {
                unsupported: vec![range_limits(&["sa-1.0-us"], None)],
                ..Default::default()
            }),
            &info,
        );
        assert_eq!(unsupported.status, GameCompatStatus::ExplicitIncompatible);
        let missing = evaluate_mod_game_compat(
            &parse_game_config(ModGameCompatibility {
                supported: vec![range_limits(&["sa-steam"], None)],
                ..Default::default()
            }),
            &info,
        );
        assert_eq!(missing.status, GameCompatStatus::ExplicitIncompatible);
        let predicate = evaluate_mod_game_compat(
            &parse_game_config(ModGameCompatibility {
                supported: vec![range_limits(&[], Some(">=1.0 <1.01"))],
                ..Default::default()
            }),
            &info,
        );
        assert_eq!(predicate.status, GameCompatStatus::Compatible);
        let unknown = evaluate_mod_game_compat(
            &parse_game_config(ModGameCompatibility {
                supported: vec![GameVersionRange {
                    min_build: Some(SAMPLE_BUILD),
                    ..Default::default()
                }],
                ..Default::default()
            }),
            &info,
        );
        assert_eq!(unknown.status, GameCompatStatus::Unknown);
        let none = evaluate_mod_game_compat(
            &parse_game_config(ModGameCompatibility::default()),
            &info,
        );
        assert_eq!(none.status, GameCompatStatus::NotDeclared);
    }

    fn info() -> GameVersionInfo
    {
        return GameVersionInfo {
            adapter: "gta-sa".to_string(),
            variant: "sa-1.0-us".to_string(),
            numeric_version: Some("1.0".to_string()),
            display: "1.0 US".to_string(),
            ..Default::default()
        };
    }

    fn parse_game_config(compatibility: ModGameCompatibility) -> ModConfigJson
    {
        return ModConfigJson {
            id: "m".to_string(),
            name: None,
            package: PathBuf::from("x"),
            source_root: None,
            enabled: true,
            shape: None,
            review: None,
            requires: Vec::new(),
            conflicts: Vec::new(),
            priority_above: Vec::new(),
            manual_payloads: Vec::new(),
            package_metadata: Vec::new(),
            available_options: Vec::new(),
            included_options: Vec::new(),
            notes: Vec::new(),
            readme_order: Vec::new(),
            readme_conflicts: Vec::new(),
            install_roots: Vec::new(),
            release_version: None,
            version_scheme: None,
            update_source: None,
            update_policy: None,
            game_compatibility: Some(compatibility),
        };
    }

    fn range_limits(variants: &[&str], predicate: Option<&str>) -> GameVersionRange
    {
        return GameVersionRange {
            variants: variants.iter().map(|variant| variant.to_string()).collect(),
            predicate: predicate.map(str::to_string),
            ..Default::default()
        };
    }

    #[test]
    fn readme_heuristic_reads_supported_and_unsupported_versions()
    {
        let compatibility = compat_from_readme_text(
            "readme.txt",
            "This mod requires GTA San Andreas 1.0 US. Do not use with the Steam version.",
        )
        .fixture("compatibility");
        assert_eq!(compatibility.origin, "readme");
        assert!(!compatibility.confirmed);
        assert_eq!(compatibility.mode, "warn");
        assert!(compatibility
            .supported
            .iter()
            .any(|range| range.variants == vec!["sa-1.0-us"]));
        assert!(compatibility
            .unsupported
            .iter()
            .any(|range| range.variants == vec!["sa-steam"]));
        assert!(!compatibility
            .unsupported
            .iter()
            .any(|range| range.variants.contains(&"sa-1.0-us".to_string())));
        assert!(compatibility.evidence.as_deref().unwrap_or("").contains("readme.txt line 1"));
    }

    #[test]
    fn readme_heuristic_ignores_other_software_and_games()
    {
        assert!(compat_from_readme_text(
            "readme.txt",
            "Requires .NET 1.0 and GTA San Andreas.",
        )
        .is_none());
        assert!(compat_from_readme_text(
            "readme.txt",
            "Requires GTA IV 1.0.",
        )
        .is_none());
        assert!(compat_from_readme_text(
            "readme.txt",
            "Place the files in the game folder.",
        )
        .is_none());
    }

    #[test]
    fn refresh_persists_and_detects_a_change()
    {
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-game-compat-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).fixture("create root");
        fs::write(root.join("gta_sa.exe"), b"exe").fixture("write exe");
        let first = refresh_game_version(&root).fixture("first");
        assert_eq!(first.info.adapter, "gta-sa");
        assert_eq!(first.info.variant, "sa-unknown");
        assert!(!first.changed);
        fs::write(root.join("gta_sa.exe"), b"exe-updated-longer").fixture("update exe");
        let second = refresh_game_version(&root).fixture("second");
        assert!(second.changed);
        assert_eq!(second.info.generation, SAMPLE_GENERATION);
        assert_eq!(second.previous_display.as_deref(), Some("unreadable"));
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn a_field_added_to_the_record_is_not_a_game_update()
    {
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-game-compat-legacy-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).fixture("create root");
        fs::write(root.join("gta_sa.exe"), b"exe").fixture("write exe");
        let first = refresh_game_version(&root).fixture("first");
        assert!(!first.changed);
        // Simulate a record written before steam_last_updated/exe_fingerprint
        // were recorded.
        let path = state_directory(&root).join("game").join("version.json");
        let mut value: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(&path).fixture("record")).fixture("json");
        value.as_object_mut().fixture("object").remove("steam_last_updated");
        value.as_object_mut().fixture("object").remove("exe_fingerprint");
        fs::write(&path, serde_json::to_string(&value).fixture("json")).fixture("write legacy");
        let second = refresh_game_version(&root).fixture("second");
        assert!(
            !second.changed,
            "recording a previously absent field must not look like a game update"
        );
        assert_eq!(second.info.generation, first.info.generation);
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    /// Imported mods and the compatibility fragment each config carries.
    const SAMPLE_COMPAT_PAYLOADS: [(&str, &str); 2] = [
        (
            "m1",
            r#","game_compatibility":{"unsupported":[{"variants":["sa-1.0-eu"]}],"mode":"block","origin":"manual","confidence":1.0,"confirmed":true}"#,
        ),
        ("m2", ""),
    ];

    #[test]
    fn evaluates_every_imported_mod_against_a_version()
    {
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-game-compat-all-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let mods = state_directory(&root).join("mods");
        for (id, compatibility) in SAMPLE_COMPAT_PAYLOADS
        {
            let directory = mods.join(id);
            fs::create_dir_all(&directory).fixture("mod dir");
            fs::write(
                directory.join("mod.json"),
                format!(
                    r#"{{"version":1,"id":"{id}","package":"x","enabled":true{compatibility}}}"#
                ),
            )
            .fixture("mod config");
        }
        let info = GameVersionInfo {
            version: 1,
            adapter: "gta-sa".to_string(),
            variant: "sa-1.0-eu".to_string(),
            display: "1.0 EU".to_string(),
            detected_unix: 1,
            generation: 1,
            ..Default::default()
        };
        let evaluated = evaluate_all_game_compat(&root, &info);
        assert_eq!(evaluated.len(), SAMPLE_TWO);
        let incompatible = evaluated
            .iter()
            .find(|(id, _)| id == "m1")
            .fixture("m1");
        assert_eq!(
            incompatible.1.status,
            GameCompatStatus::ExplicitIncompatible
        );
        let undeclared = evaluated
            .iter()
            .find(|(id, _)| id == "m2")
            .fixture("m2");
        assert_eq!(undeclared.1.status, GameCompatStatus::NotDeclared);
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
}
