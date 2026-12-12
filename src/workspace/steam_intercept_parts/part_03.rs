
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
    let quoted = quote_vdf(value);
    if let Some((start, end)) = location.value
    {
        return Ok((start, end, quoted));
    }
    if let Some(open) = location.app_open
    {
        let indent = line_indent(text, open);
        let insertion = format!("\n{indent}\t\"LaunchOptions\"\t\t{quoted}");
        return Ok((open + 1, open + 1, insertion));
    }
    if let Some(close) = location.apps_close
    {
        let indent = line_indent(text, close);
        let insertion = format!(
            "\n{indent}\t\"{app_id}\"\n{indent}\t{{\n{indent}\t\t\"LaunchOptions\"\t\t{quoted}\n{indent}\t}}"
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
            if path.as_slice() == apps_path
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
        let key_start = token.start;
        *index += 1;
        let Some(next) = tokens.get(*index) else {
            return Err(AppError::Usage("truncated Steam config".to_string()));
        };
        if next.kind == VdfTokenKind::Open
        {
            path.push(key);
            if path.as_slice() == target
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
            if path.as_slice() == target && key == "LaunchOptions"
            {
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

#[cfg(test)]
mod tests
{
    use super::*;

    const FIXTURE: &str = "\"UserLocalConfigStore\"\n{\n\t\"Software\"\n\t{\n\t\t\"Valve\"\n\t\t{\n\t\t\t\"Steam\"\n\t\t\t{\n\t\t\t\t\"apps\"\n\t\t\t\t{\n\t\t\t\t\t\"9480\"\n\t\t\t\t\t{\n\t\t\t\t\t\t\"Playtime\"\t\t\"1\"\n\t\t\t\t\t}\n\t\t\t\t}\n\t\t\t}\n\t\t}\n\t}\n\t\"apps\"\n\t{\n\t\t\"9480\"\n\t\t{\n\t\t\t\"LaunchOptions\"\t\t\"do not touch\"\n\t\t}\n\t}\n}\n";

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
    fn account_conversion_uses_the_steam_id_base()
    {
        let text = "\"users\"\n{\n\t\"76561198127147130\"\n\t{\n\t\t\"MostRecent\"\t\t\"1\"\n\t}\n}\n";
        assert_eq!(
            most_recent_account_from_loginusers(text).as_deref(),
            Some("166881402")
        );
    }
}
