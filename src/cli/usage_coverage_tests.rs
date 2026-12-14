//! Tests that every dispatched command has a usage line.

#[test]
fn every_dispatched_command_has_a_usage_line()
{
    let labels = usage_labels();
    let missing: Vec<&str> = dispatch_commands()
        .into_iter()
        .filter(|command| !labels.contains(command))
        .collect();
    assert!(missing.is_empty(), "commands without usage lines: {missing:?}");
}

fn usage_labels() -> Vec<&'static str>
{
    let mut labels = Vec::new();
    for line in usage_source().lines()
    {
        let Some(rest) = line.trim_start().strip_prefix("\"  ") else {
            continue;
        };
        let label = rest
            .split(|character: char| character.is_whitespace())
            .next()
            .unwrap_or("");
        if !label.is_empty() && !labels.contains(&label)
        {
            labels.push(label);
        }
    }
    return labels;
}

fn dispatch_commands() -> Vec<&'static str>
{
    let mut commands = Vec::new();
    for line in dispatch_source().lines()
    {
        let trimmed = line.trim_start();
        let Some(rest) = trimmed.strip_prefix('"') else {
            continue;
        };
        let Some(end) = rest.find('"') else {
            continue;
        };
        let command = &rest[..end];
        let arm = &rest[end..];
        let is_flag = command.starts_with('-');
        if is_flag || !arm.contains(" => handle")
        {
            continue;
        }
        if !commands.contains(&command)
        {
            commands.push(command);
        }
    }
    return commands;
}

/// The source the dispatch and usage scans read. Every top-level command the
/// dispatcher accepts must have a help line, so a new verb cannot ship
/// undiscoverable.
const CLI_SOURCE: &str = concat!(include_str!("dispatch.rs"), include_str!("usage_text.rs"));

/// The top-level dispatcher: `dispatch_command`, through its closing brace.
fn dispatch_source() -> &'static str
{
    return source_item("fn dispatch_command(", "}");
}

/// The usage table: `COMMAND_USAGE_LINES`, through its closing bracket.
fn usage_source() -> &'static str
{
    return source_item("const COMMAND_USAGE_LINES", "];");
}

/// One top-level item of the CLI source, from its header through the first
/// line that is exactly its closing token.
fn source_item(header: &str, closing_line: &str) -> &'static str
{
    let start = CLI_SOURCE.find(header).expect("the CLI source declares the item");
    let item = CLI_SOURCE.get(start..).expect("the header starts inside the source");
    let mut length: usize = 0;
    for line in item.split_inclusive('\n')
    {
        length = length.saturating_add(line.len());
        if line.trim_end() == closing_line
        {
            return item.get(..length).expect("the item ends inside the source");
        }
    }
    panic!("`{header}` is not closed by a `{closing_line}` line");
}
