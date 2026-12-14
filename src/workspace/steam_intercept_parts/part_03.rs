
pub(crate) fn current_launch_option(text: &str, app_id: &str) -> Option<String>
{
    let location = locate_launch_option(text, app_id).ok()?;
    let (start, end) = location.value?;
    let raw = text.get(start..end)?;
    let tokens = tokenize_vdf(raw).ok()?;
    return tokens.first().map(|token| token.value.clone());
}

#[derive(Default)]
struct LaunchOptionLocation
{
    value: Option<(usize, usize)>,
    property_start: Option<usize>,
    app_open: Option<usize>,
    apps_close: Option<usize>,
}

/// Return the byte edit that sets one app's LaunchOptions value.
fn launch_option_edit(
    text: &str,
    app_id: &str,
    value: &str,
) -> Result<(usize, usize, String), AppError>
{
    let location = locate_launch_option(text, app_id)?;
    if let Some((start, end)) = location.value
    {
        return Ok((start, end, quote_vdf(value)));
    }
    if let Some(open) = location.app_open
    {
        let indent = line_indent(text, open);
        let insertion = format!("\n{indent}\t\"LaunchOptions\"\t\t{}", quote_vdf(value));
        return Ok((open + 1, open + 1, insertion));
    }
    if let Some(close) = location.apps_close
    {
        let indent = line_indent(text, close);
        let insertion = format!(
            "\n{indent}\t\"{app_id}\"\n{indent}\t{{\n{indent}\t\t\"LaunchOptions\"\t\t{}\n{indent}\t}}",
            quote_vdf(value)
        );
        return Ok((close, close, insertion));
    }
    return Err(AppError::Usage(format!(
        "Steam config has no apps section for app {app_id}; launch the game once so Steam \
         creates it"
    )));
}

/// The VDF path being walked and the location it records into.
struct VdfLocationContext<'a>
{
    path: &'a mut Vec<String>,
    target: &'a [String],
    apps_path: &'a [String],
    location: &'a mut LaunchOptionLocation,
}

fn quote_vdf(value: &str) -> String
{
    let mut quoted = String::from("\"");
    for character in value.chars()
    {
        match character
        {
            '\\' => quoted.push_str("\\\\"),
            '"' => quoted.push_str("\\\""),
            '\n' => quoted.push_str("\\n"),
            '\t' => quoted.push_str("\\t"),
            other => quoted.push(other),
        }
    }
    quoted.push('"');
    return quoted;
}

fn line_indent(text: &str, offset: usize) -> String
{
    let line_start = text[..offset].rfind('\n').map(|index| index + 1).unwrap_or(0);
    return text[line_start..offset]
        .chars()
        .take_while(|character| *character == '\t' || *character == ' ')
        .collect();
}

/// Remove the whole `LaunchOptions` property line when the key did not exist
/// before installation.
fn launch_option_removal_edit(
    text: &str,
    app_id: &str,
) -> Result<Option<(usize, usize, String)>, AppError>
{
    let location = locate_launch_option(text, app_id)?;
    let Some(property_start) = location.property_start else {
        return Ok(None);
    };
    let line_start = text[..property_start]
        .rfind('\n')
        .map(|index| index + 1)
        .unwrap_or(0);
    let line_end = text[property_start..]
        .find('\n')
        .map(|index| property_start + index + 1)
        .unwrap_or(text.len());
    return Ok(Some((line_start, line_end, String::new())));
}

fn apply_edits(text: &str, mut edits: Vec<(usize, usize, String)>) -> String
{
    edits.sort_by_key(|edit| std::cmp::Reverse(edit.0));
    let mut updated = text.to_string();
    for (start, end, replacement) in edits
    {
        updated.replace_range(start..end, &replacement);
    }
    return updated;
}

fn locate_launch_option(
    text: &str,
    app_id: &str,
) -> Result<LaunchOptionLocation, AppError>
{
    let tokens = tokenize_vdf(text)?;
    let mut location = LaunchOptionLocation::default();
    let mut index = 0;
    let mut root_path: Vec<String> = Vec::new();
    if let Some(root) = tokens.first()
        && root.kind == VdfTokenKind::Str
    {
        root_path.push(root.value.clone());
        index = 1;
    }
    let base = [
        "UserLocalConfigStore",
        "Software",
        "Valve",
        "Steam",
        "apps",
    ];
    let target: Vec<String> = base
        .iter()
        .map(|part| part.to_string())
        .chain(std::iter::once(app_id.to_string()))
        .collect();
    let apps_path: Vec<String> = base.iter().map(|part| part.to_string()).collect();
    parse_vdf_object(
        &tokens,
        &mut index,
        VdfLocationContext {
            path: &mut root_path,
            target: &target,
            apps_path: &apps_path,
            location: &mut location,
        },
    )?;
    return Ok(location);
}

fn parse_vdf_object(
    tokens: &[VdfToken],
    index: &mut usize,
    context: VdfLocationContext<'_>,
) -> Result<(), AppError>
{
    let VdfLocationContext {
        path,
        target,
        apps_path,
        location,
    } = context;
    let Some(open) = tokens.get(*index) else {
        return Err(AppError::Usage("truncated Steam config".to_string()));
    };
    if open.kind != VdfTokenKind::Open
    {
        return Err(AppError::Usage(format!(
            "expected `{{` in Steam config near byte {}",
            open.start
        )));
    }
    *index += 1;
    while let Some(token) = tokens.get(*index)
    {
        if token.kind == VdfTokenKind::Close
        {
            if is_same_key_path(path, apps_path)
            {
                location.apps_close = Some(token.start);
            }
            *index += 1;
            return Ok(());
        }
        if token.kind != VdfTokenKind::Str && token.kind != VdfTokenKind::Bare
        {
            return Err(AppError::Usage(format!(
                "unexpected token in Steam config near byte {}",
                token.start
            )));
        }
        let key = token.value.clone();
        *index += 1;
        let Some(next) = tokens.get(*index) else {
            return Err(AppError::Usage("truncated Steam config".to_string()));
        };
        if next.kind == VdfTokenKind::Open
        {
            path.push(key);
            if is_same_key_path(path, target)
            {
                location.app_open = Some(next.start);
            }
            parse_vdf_object(
                tokens,
                index,
                VdfLocationContext {
                    path,
                    target,
                    apps_path,
                    location,
                },
            )?;
            path.pop();
            continue;
        }
        if next.kind == VdfTokenKind::Str || next.kind == VdfTokenKind::Bare
        {
            if is_same_key_path(path, target) && key.eq_ignore_ascii_case("LaunchOptions")
            {
                let key_start = token.start;
                location.value = Some((next.start, next.end));
                location.property_start = Some(key_start);
            }
            *index += 1;
            continue;
        }
        return Err(AppError::Usage(format!(
            "unexpected token in Steam config near byte {}",
            next.start
        )));
    }
    return Err(AppError::Usage("truncated Steam config object".to_string()));
}

/// Whether two VDF key paths name the same object: Steam reads its keys
/// without regard to case (`apps` and `Apps` are one section).
fn is_same_key_path(path: &[String], other: &[String]) -> bool
{
    return path.len() == other.len() && path.iter().zip(other).all(|(left, right)| left.eq_ignore_ascii_case(right));
}

#[cfg(test)]
mod tests
{
    use super::*;

    const FIXTURE: &str = "\"UserLocalConfigStore\"\n{\n\t\"Software\"\n\t{\n\t\t\"Valve\"\n\t\t{\n\t\t\t\"Steam\"\n\t\t\t{\n\t\t\t\t\"apps\"\n\t\t\t\t{\n\t\t\t\t\t\"9480\"\n\t\t\t\t\t{\n\t\t\t\t\t\t\"Playtime\"\t\t\"1\"\n\t\t\t\t\t}\n\t\t\t\t}\n\t\t\t}\n\t\t}\n\t}\n\t\"apps\"\n\t{\n\t\t\"9480\"\n\t\t{\n\t\t\t\"LaunchOptions\"\t\t\"do not touch\"\n\t\t}\n\t}\n}\n";

    #[test]
    fn an_escaped_character_outside_ascii_is_read_whole()
    {
        // The tokenizer stepped one byte past a backslash, which lands inside
        // a character outside ASCII, and the next read of the text panicked:
        // a `localconfig.vdf` holding `\ö` (hand-edited, or written by another
        // tool) crashed every Steam launch-option status read.
        let text = "\"UserLocalConfigStore\"\n{\n\t\"note\"\t\"C:\\\u{f6}rg\"\n}\n";

        let read = std::panic::catch_unwind(|| tokenize_vdf(text));

        let tokens = read
            .fixture("the fixture config is readable")
            .fixture("the fixture config is well formed");
        assert!(tokens.iter().any(|token| token.value == "C:\u{f6}rg"), "{:?}", tokens.iter().map(|token| &token.value).collect::<Vec<_>>());
    }

    #[test]
    fn edits_only_the_steam_apps_block()
    {
        let updated = apply_edits(
            FIXTURE,
            vec![launch_option_edit(FIXTURE, "9480", "\"shim\" -- %command%").expect("edit")],
        );
        assert!(updated.contains("\"LaunchOptions\"\t\t\"\\\"shim\\\" -- %command%\""));
        assert!(updated.contains("\"do not touch\""));
        assert_eq!(
            current_launch_option(&updated, "9480").as_deref(),
            Some("\"shim\" -- %command%")
        );
    }

    #[test]
    fn inserts_a_missing_launch_options_value()
    {
        let text = FIXTURE.replace("\"LaunchOptions\"\t\t\"do not touch\"", "\"Other\"\t\t\"1\"");
        let updated =
            apply_edits(&text, vec![launch_option_edit(&text, "9480", "x").expect("edit")]);
        assert_eq!(current_launch_option(&updated, "9480").as_deref(), Some("x"));
    }

    #[test]
    fn composes_a_quoted_forward_slash_option()
    {
        let value = compose_steam_launch_option(
            Path::new(r"C:\Tools\shim.exe"),
            Path::new(r"C:\Tools\manager.exe"),
            Path::new(r"F:\Games\GTAIV"),
            "GTA IV",
        );
        assert!(value.starts_with("\"C:/Tools/shim.exe\""));
        assert!(value.ends_with("-- %command%"));
    }

    #[test]
    fn removing_the_launch_prompt_never_erases_launch_options_it_did_not_set()
    {
        // Removal restored each app's recorded previous options, or blanked
        // them when nothing was recorded, without checking that the current
        // options were the manager's. Run with no record (never installed,
        // or the record lost), it erased the owner's own launch options; run
        // after the owner had replaced the wrapper, it overwrote their newer
        // choice with the old one.
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-steam-remove-{}-{}",
            std::process::id(),
            crate::prelude::unix_now()
        ));
        let game = root.join("steamapps").join("common").join("GTA San Andreas");
        std::fs::create_dir_all(&game).expect("create fixture");
        std::fs::write(game.join("gta_sa.exe"), b"exe").expect("write fixture");
        std::fs::write(
            root.join("steamapps").join("appmanifest_12120.acf"),
            "\"AppState\"\n{\n\t\"appid\"\t\t\"12120\"\n\t\"installdir\"\t\t\"GTA San Andreas\"\n}\n",
        )
        .expect("write manifest");
        let config = root.join("config");
        std::fs::create_dir_all(&config).expect("create fixture");
        let localconfig = config.join("localconfig.vdf");
        // Steam keeps per-app launch options under Software/Valve/Steam/apps.
        let with_options = |options: &str| {
            return format!(
                "\"UserLocalConfigStore\"\n{{\n\t\"Software\"\n\t{{\n\t\t\"Valve\"\n\t\t{{\n\t\t\t\"Steam\"\n\t\t\t{{\n\t\t\t\t\"apps\"\n\t\t\t\t{{\n\t\t\t\t\t\"12120\"\n\t\t\t\t\t{{\n\t\t\t\t\t\t\"LaunchOptions\"\t\t\"{options}\"\n\t\t\t\t\t}}\n\t\t\t\t}}\n\t\t\t}}\n\t\t}}\n\t}}\n}}\n"
            );
        };
        let shim = root.join("shim.exe");
        std::fs::write(&shim, b"shim").expect("write fixture");
        let roots = vec![game.clone()];
        let request = |replace: bool| SteamInterceptRequest {
            game_roots: &roots,
            shim: &shim,
            manager: Path::new("manager.exe"),
            account: None,
            steam_root: None,
            localconfig: Some(&localconfig),
            replace,
            dry_run: false,
        };
        let options_now = || {
            let text = std::fs::read_to_string(&localconfig).expect("read localconfig");
            return current_launch_option(&text, "12120").unwrap_or_default();
        };

        // Never installed: the owner's own options stay.
        std::fs::write(&localconfig, with_options("-novid")).expect("write localconfig");
        let _ = remove_steam_intercept(&request(false));
        assert_eq!(options_now(), "-novid", "options the manager never set are kept");

        // Installed, then replaced by the owner: their newer choice stays.
        install_steam_intercept(&request(true))
            .fixture("the fixture install request succeeds");
        assert!(options_now().contains("%command%"), "the wrapper is installed");
        std::fs::write(&localconfig, with_options("-windowed")).expect("owner edits options");
        let _ = remove_steam_intercept(&request(false));
        assert_eq!(options_now(), "-windowed", "the owner's newer options are kept");

        // Installed again over options set since: removal gives those back.
        std::fs::write(&localconfig, with_options("-fresh")).expect("owner sets options");
        install_steam_intercept(&request(true)).expect("install again");
        remove_steam_intercept(&request(false))
            .fixture("the fixture removal request succeeds");
        assert_eq!(options_now(), "-fresh", "removal restores the options the install replaced");
        std::fs::remove_dir_all(&root).expect("remove fixture");
    }


    #[test]
    fn the_launch_prompt_is_not_removed_while_steam_runs()
    {
        // Steam keeps localconfig.vdf in memory and rewrites it on exit. An
        // install was refused while Steam ran, a removal was not: it dropped
        // the record of the owner's own launch options and wrote the file,
        // Steam put the wrapper back on exit, and the next removal, finding
        // no record, cleared the options the owner had before.
        let roots: Vec<PathBuf> = Vec::new();
        let request = |localconfig: Option<&'static Path>, dry_run: bool| SteamInterceptRequest {
            game_roots: &roots,
            shim: Path::new("shim.exe"),
            manager: Path::new("sa-mod-manager.exe"),
            account: None,
            steam_root: None,
            localconfig,
            replace: false,
            dry_run,
        };
        for action in the_launch_prompt_is_not_removed_while_steam_runs_cases()
        {
            assert!(
                steam_config_write_refusal(action, SteamRunState::Running, &request(None, false))
                .is_some(),
                "no write while Steam runs"
            );
            assert!(steam_config_write_refusal(action, SteamRunState::Stopped, &request(None, false))
                .is_none());
            assert!(
                steam_config_write_refusal(
                    action,
                    SteamRunState::Running,
                    &request(Some(Path::new("localconfig.vdf")), false),
                )
                    .is_none(),
                "a file named outright is not Steam's live one"
            );
            assert!(
                steam_config_write_refusal(action, SteamRunState::Running, &request(None, true))
                    .is_none(),
                "a dry run writes nothing"
            );
        }
    }


    /// Cases for `the_launch_prompt_is_not_removed_while_steam_runs`, declared apart from the logic that reads them.
    fn the_launch_prompt_is_not_removed_while_steam_runs_cases() -> Vec<InterceptAction>
    {
        return vec![InterceptAction::Remove, InterceptAction::Install];
    }
    #[test]
    fn each_steam_account_keeps_its_own_record_and_backups()
    {
        // Every account has its own localconfig.vdf, but the launch-option
        // record and the localconfig backups were one shared file and folder.
        // On a machine with two Steam accounts, restoring for one copied the
        // other's newer localconfig over it, and removal could hand back
        // options recorded for the other account.
        let steam_root = PathBuf::from("C:/Steam");
        let base = std::env::temp_dir().join(format!(
            "sa-mod-manager-steam-accounts-{}-{}",
            std::process::id(),
            crate::prelude::unix_now()
        ));
        std::fs::create_dir_all(&base).expect("create fixture");
        let localconfig = |account: &str| {
            return steam_root.join("userdata").join(account).join("config").join("localconfig.vdf");
        };
        // The shared record from before records were per account names 111.
        std::fs::write(
            base.join("steam-launch-options.json"),
            serde_json::json!({"version": 1, "localconfig": localconfig("111").display().to_string(), "apps": {}}).to_string(),
        )
        .expect("write legacy record");
        let first = account_steam_paths(steam_root.clone(), "111".to_string(), localconfig("111"), &base);
        let second = account_steam_paths(steam_root.clone(), "222".to_string(), localconfig("222"), &base);

        assert_ne!(first.record_path, second.record_path, "each account has its own record");
        assert_ne!(first.backup_dir, second.backup_dir, "each account has its own backups");
        assert!(first.legacy.is_some(), "the account the shared record names keeps its old backups");
        assert!(second.legacy.is_none(), "another account never reads them");
        // Global state snapshots cover the per-account records by this name.
        assert!(
            first.record_path.file_name().and_then(|name| name.to_str()).is_some_and(|name| name.starts_with(STEAM_RECORD_PREFIX)),
            "{}",
            first.record_path.display()
        );
        std::fs::remove_dir_all(&base).expect("remove fixture");
    }

    #[test]
    fn account_conversion_uses_the_steam_id_base()
    {
        let text = "\"users\"\n{\n\t\"76561198127147130\"\n\t{\n\t\t\"MostRecent\"\t\t\"1\"\n\t}\n}\n";
        assert_eq!(
            most_recent_account_from_loginusers(text).as_deref(),
            Some("166881402")
        );
    }
}
