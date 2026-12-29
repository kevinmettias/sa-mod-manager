//! `hex open` and `tools`: the hex editors of other makers that are on this computer.

use crate::byte_editing::values::parse_place;
use crate::prelude::{AppError, Path};
use crate::workspace::byte_tools::{StartedTool, ToolRequest, choose_program, found_tools, open_in_tool};
use super::{Given, file, print_json_report, told};

pub(in crate::cli) fn print_started(started: &StartedTool)
{
    println!("{}: {} {}", started.name, started.program.display(), started.arguments.join(" "));
    if let Some(left) = &started.left_to_do
    {
        println!("{left}");
    }
}

pub(super) fn open(mut given: Given) -> Result<(), AppError>
{
    let file = file(&mut given)?;
    given.nothing_more()?;
    let fields = if given.has("--fields")
    {
        let named = file.save_fields();
        Some(named.ok_or_else(|| return told(format!("no package has names for the places of {}", file.path().display())))?)
    }
    else
    {
        None
    };
    let started = open_in_tool(&ToolRequest {
        tool: given.value("--in"),
        file: Some(file.path()),
        place: given.parsed("--at", parse_place)?,
        length: given.parsed("--length", parse_place)?,
        fields: fields.as_ref(),
        table: None,
    })?;
    print_started(&started);
    return Ok(());
}

pub(super) fn tools(mut given: Given) -> Result<(), AppError>
{
    if let Some(tool) = given.value("--set").map(str::to_string)
    {
        let program = given.word("the program of the tool")?;
        given.nothing_more()?;
        choose_program(&tool, Path::new(&program))?;
        println!("{tool}: {program}");
        return Ok(());
    }
    given.nothing_more()?;
    let found = found_tools()?;
    if given.is_json()
    {
        let found: Vec<_> = found.iter().map(|found| {
            let tool = &found.tool;
            return serde_json::json!({
                "id": tool.id, "name": tool.name, "program": found.program, "website": tool.website, "opens_files": !tool.file.is_empty(),
                "goes_to_places": tool.goes_to_places(), "template_format": tool.template_format, "opens_tables": !tool.table.is_empty(),
            });
        }).collect();
        return print_json_report(&found);
    }
    for found in found
    {
        let place = found.program.map_or_else(
            || return format!("not found{}", found.tool.website.as_ref().map(|site| return format!("; {site}")).unwrap_or_default()),
            |program| return program.display().to_string(),
        );
        println!("{:<14} {:<16} {place}", found.tool.id, found.tool.name);
    }
    return Ok(());
}
