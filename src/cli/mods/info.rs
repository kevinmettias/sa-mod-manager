//! `mod info`: one mod's details, notes and the game files its external steps write.

use super::{AppError, default_game_root_path, GAME_FLAG, usage_error, GAME_FLAG_REQUIRES_PATH, PathBuf, inspect_imported_mod, human_bytes, option_tree_lines, ImportedMod, tool_package_target_label};

pub(in crate::cli) fn handle_mod_info_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut json = false;
    let mut id: Option<String> = None;
    let mut game_root = default_game_root_path();
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            GAME_FLAG => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?;
                game_root = PathBuf::from(value);
            }
            other if other.starts_with('-') => {
                return Err(AppError::CommandLine(format!("unexpected argument `{other}`")));
            }
            other => {
                if id.is_some()
                {
                    return Err(usage_error("mod info takes one mod id"));
                }
                id = Some(other.to_string());
            }
        }
    }
    let id = id.ok_or_else(|| usage_error("mod info needs a mod id"))?;
    let Some(item) = inspect_imported_mod(&game_root, &id)? else {
        return Err(AppError::Usage(format!("no imported mod `{id}`")));
    };
    if json
    {
        let text = serde_json::to_string_pretty(&item)
            .map_err(|err| AppError::Tool(format!("serialize mod: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    println!("name    : {}", item.display.title);
    println!("id      : {}", item.id);
    if let Some(author) = item.display.author.as_deref()
    {
        println!("author  : {author}");
    }
    if let Some(version) = item.display.version.as_deref()
    {
        println!("version : {version}");
    }
    if let Some(page) = item.display.page_url.as_deref()
    {
        println!("page    : {page}");
    }
    if let Some(summary) = item.display.summary.as_deref()
    {
        println!("summary : {summary}");
    }
    println!("package : {}", item.package);
    if let Some(source) = &item.source_root
    {
        println!("library : {source}");
    }
    println!("shape   : {}", item.shape.as_ref().map(|shape| shape.as_str()).unwrap_or("(unknown)"));
    println!("review  : {}", item.review.map(|state| state.id()).unwrap_or("(none)"));
    if let Some(files) = item.import_files
    {
        println!(
            "import  : {files} file(s), {}",
            item.import_bytes
                .map(human_bytes)
                .unwrap_or_else(|| "unknown".to_string())
        );
    }
    println!(
        "profiles: {}",
        if item.profiles.is_empty() {
            "(none)".to_string()
        } else {
            item.profiles.join(", ")
        }
    );
    for metadata in &item.package_metadata
    {
        let screenshot = metadata
            .screenshot
            .as_deref()
            .map(|screenshot| format!(" screenshot={screenshot}"))
            .unwrap_or_default();
        println!(
            "metadata: {} id={} version={}{screenshot} ({} declared dependency/ordering entr(y/ies))",
            metadata.format,
            metadata.id.as_deref().unwrap_or("unknown"),
            metadata.version.as_deref().unwrap_or("unknown"),
            metadata.dependencies.len()
        );
    }
    if !item.available_options.is_empty()
    {
        println!(
            "option groups (choose one with `option {} <option> on`, or `--include` at import):",
            item.id
        );
        for line in option_tree_lines(&item.available_options)
        {
            println!("  {line}");
        }
        if item.included_options.is_empty()
        {
            println!("selected: none");
        }
        else
        {
            println!("selected: {}", item.included_options.join(", "));
        }
    }
    if !item.notes.is_empty()
    {
        println!("notes:");
        for note in item.notes.iter().take(MOD_INFO_NOTE_LIMIT)
        {
            println!("  {note}");
        }
        let hidden = item.notes.len().saturating_sub(MOD_INFO_NOTE_LIMIT);
        if hidden > 0
        {
            println!("  ... and {hidden} more");
        }
    }
    if !item.readme_conflicts.is_empty()
    {
        println!("readme-declared incompatibilities:");
        for conflict in &item.readme_conflicts
        {
            println!("  {} ({})", conflict.text, conflict.evidence);
        }
    }
    if !item.manual_payloads.is_empty()
    {
        println!("manual steps:");
        for payload in &item.manual_payloads
        {
            println!("  {} [{}] — {}", payload.path, payload.tool, payload.reason);
            if let Some(group) = &payload.choice_group
            {
                println!("    choice: {group} (apply one)");
            }
            if let Some(evidence) = &payload.readme_evidence
            {
                println!("    readme: {evidence}");
            }
            print_manual_step_targets(&item, &payload.path);
        }
    }
    if !item.unreadable_manual_steps.is_empty()
    {
        println!("unreadable external-tool manifests:");
        for path in &item.unreadable_manual_steps
        {
            println!("  {path}");
        }
    }
    for root in &item.roots
    {
        println!(
            "  {} -> {} ({}; {}{})",
            root.source,
            root.target,
            root.kind,
            if root.enabled { "enabled" } else { "disabled" },
            if root.optional { ", optional" } else { "" }
        );
    }
    return Ok(());
}

pub(in crate::cli) const MOD_INFO_NOTE_LIMIT: usize = 20;

/// How many declared game files the text mod-info prints per OpenIV step.
pub(in crate::cli) const MOD_INFO_TARGET_LIMIT: usize = 8;

/// Print the game files an external step declares it writes, capped so a large
/// package (they commonly declare a hundred targets) stays readable.
pub(in crate::cli) fn print_manual_step_targets(item: &ImportedMod, payload_path: &str)
{
    let step_targets: Vec<_> = item
        .step_targets
        .iter()
        .filter(|target| target.file == payload_path)
        .collect();
    if step_targets.is_empty()
    {
        return;
    }
    println!("    writes {} game file(s):", step_targets.len());
    for target in step_targets.iter().take(MOD_INFO_TARGET_LIMIT)
    {
        println!(
            "      {}",
            tool_package_target_label(&target.archive, &target.destination)
        );
    }
    let hidden = step_targets.len().saturating_sub(MOD_INFO_TARGET_LIMIT);
    if hidden > 0
    {
        println!("      ... and {hidden} more");
    }
}
