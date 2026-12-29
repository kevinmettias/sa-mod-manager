//! `profile-patch|patches|export-patches|import-patches|unpatch`: a profile's recorded file patches.

use super::{AppError, default_game_root_path, GAME_FLAG, usage_error, GAME_FLAG_REQUIRES_PATH, PathBuf, safe_name, add_profile_patch, add_profile_patch_operations, AddProfilePatch, export_profile_patches, import_profile_patches, PatchMerge, read_active_profile, preview_profile_patch, list_profile_patches, PatchPreview, LineAt, clear_profile_patches};

pub(in crate::cli) fn handle_profile_patch_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut game_root = default_game_root_path();
    let mut profile: Option<String> = None;
    let mut target: Option<String> = None;
    let mut operation: Option<String> = None;
    let mut match_text: Option<String> = None;
    let mut line: Option<String> = None;
    let mut key: Option<String> = None;
    let mut value_text: Option<String> = None;
    let mut section: Option<String> = None;
    let mut with: Option<String> = None;
    let mut place: Option<String> = None;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            GAME_FLAG => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?;
                game_root = PathBuf::from(value);
            }
            "--op" => operation = iter.next(),
            "--match" => match_text = iter.next(),
            "--line" => line = iter.next(),
            "--key" => key = iter.next(),
            "--value" => value_text = iter.next(),
            "--section" => section = iter.next(),
            "--with" => with = iter.next(),
            "--at" => place = iter.next(),
            other if other.starts_with('-') => {
                return Err(AppError::CommandLine(format!("unexpected argument `{other}`")));
            }
            other => {
                if profile.is_none()
                {
                    profile = Some(safe_name(other));
                }
                else if target.is_none()
                {
                    target = Some(other.to_string());
                }
                else
                {
                    return Err(usage_error(
                        "profile-patch takes a profile and one target path",
                    ));
                }
            }
        }
    }
    let profile = profile.ok_or_else(|| usage_error("profile-patch needs a profile name"))?;
    let target = target.ok_or_else(|| usage_error("profile-patch needs a target path"))?;
    let operation = operation.ok_or_else(|| {
        usage_error(
            "profile-patch needs --op replace-line|remove-line|insert-after|append-line|set-key|remove-key|replace-bytes",
        )
    })?;
    if operation == "replace-bytes"
    {
        let mut edit = serde_json::json!({ "op": operation, "match": match_text, "with": with });
        if let (Some(place), Some(fields)) = (place, edit.as_object_mut())
        {
            fields.insert("at".to_string(), place.into());
        }
        let target = add_profile_patch_operations(&game_root, &profile, &target, vec![edit])?;
        println!("patched `{target}` in profile `{profile}`");
        return Ok(());
    }
    if with.is_some() || place.is_some()
    {
        return Err(usage_error("--with and --at go with --op replace-bytes"));
    }
    return add_profile_patch(AddProfilePatch {
        game_root: &game_root,
        profile_name: &profile,
        target: &target,
        operation: &operation,
        match_text: match_text.as_deref(),
        line: line.as_deref(),
        key: key.as_deref(),
        value: value_text.as_deref(),
        section: section.as_deref(),
    });
}

pub(in crate::cli) fn handle_profile_export_patches_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut game_root = default_game_root_path();
    let mut profile: Option<String> = None;
    let mut output: Option<PathBuf> = None;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--output" => {
                output = Some(PathBuf::from(
                    iter.next()
                        .ok_or_else(|| usage_error("--output needs a path"))?,
                ));
            }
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
                if profile.is_some()
                {
                    return Err(usage_error(
                        "profile-export-patches takes one profile name",
                    ));
                }
                profile = Some(safe_name(other));
            }
        }
    }
    let profile =
        profile.ok_or_else(|| usage_error("profile-export-patches needs a profile name"))?;
    let output =
        output.ok_or_else(|| usage_error("profile-export-patches needs --output <path>"))?;
    let count = export_profile_patches(&game_root, &profile, &output)?;
    println!(
        "wrote {count} patch target(s) from profile `{profile}` to {}",
        output.display()
    );
    return Ok(());
}

pub(in crate::cli) fn handle_profile_import_patches_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut replace = false;
    let mut game_root = default_game_root_path();
    let mut profile: Option<String> = None;
    let mut path: Option<PathBuf> = None;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--replace" => replace = true,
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
                if profile.is_none()
                {
                    profile = Some(safe_name(other));
                }
                else if path.is_none()
                {
                    path = Some(PathBuf::from(other));
                }
                else
                {
                    return Err(usage_error(
                        "profile-import-patches takes a profile and one file",
                    ));
                }
            }
        }
    }
    let profile = profile
        .ok_or_else(|| usage_error("profile-import-patches needs a profile name"))?;
    let path =
        path.ok_or_else(|| usage_error("profile-import-patches needs a patch file"))?;
    let count = import_profile_patches(
        &game_root,
        &profile,
        &path,
        if replace
        {
            PatchMerge::Replace
        }
        else
        {
            PatchMerge::Merge
        },
    )?;
    println!(
        "imported {count} patch target(s) into profile `{profile}`{}",
        if replace { " (replaced)" } else { "" }
    );
    return Ok(());
}

pub(in crate::cli) const PATCH_PREVIEW_LINE_LIMIT: usize = 200;

pub(in crate::cli) fn handle_profile_patches_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut json = false;
    let mut preview: Option<String> = None;
    let mut game_root = default_game_root_path();
    let mut profile: Option<String> = None;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--preview" => {
                preview = Some(
                    iter.next()
                        .ok_or_else(|| usage_error("--preview needs a target path"))?,
                );
            }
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
                if profile.is_some()
                {
                    return Err(usage_error("profile-patches takes at most one profile name"));
                }
                profile = Some(safe_name(other));
            }
        }
    }
    let profile = profile.unwrap_or_else(|| read_active_profile(&game_root));
    if let Some(target) = preview
    {
        let report = preview_profile_patch(&game_root, &profile, &target)?;
        if json
        {
            let text = serde_json::to_string_pretty(&report)
                .map_err(|err| AppError::Tool(format!("serialize patch preview: {err}")))?;
            println!("{text}");
            return Ok(());
        }
        print_patch_preview(&report);
        return Ok(());
    }
    let patches = list_profile_patches(&game_root, &profile)?;
    if json
    {
        let text = serde_json::to_string_pretty(&patches)
            .map_err(|err| AppError::Tool(format!("serialize patches: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    println!("profile: {profile}");
    if patches.is_empty()
    {
        println!("no line patches");
        return Ok(());
    }
    for (target, operations) in patches
    {
        println!("{target}:");
        for operation in operations.as_array().into_iter().flatten()
        {
            print_patch_operation(operation);
        }
    }
    return Ok(());
}

pub(in crate::cli) fn print_patch_preview(report: &PatchPreview)
{
    println!("profile: {}", report.profile);
    println!("target : {}", report.target);
    println!("file   : {}", report.file);
    if !report.exists
    {
        println!(
            "the file does not exist yet; a run would journal patch_missing and skip it"
        );
        return;
    }
    println!(
        "operations: {}; applied: {}; unmatched: {}",
        report.operations,
        report.applied,
        report.unmatched.len()
    );
    for unmatched in &report.unmatched
    {
        println!("  unmatched: {unmatched}");
    }
    for edit in &report.bytes
    {
        println!("  {:08X}  {} -> {}", edit.at, edit.before, edit.after);
    }
    print_preview_lines("would add or change", &report.added, '+');
    print_preview_lines("would remove", &report.removed, '-');
    if report.added.is_empty() && report.removed.is_empty() && report.bytes.is_empty()
    {
        println!("the patches would not change the file");
    }
}

pub(in crate::cli) fn print_preview_lines(label: &str, lines: &[LineAt], sign: char)
{
    if lines.is_empty()
    {
        return;
    }
    println!("{label} ({} line(s)):", lines.len());
    for line in lines.iter().take(PATCH_PREVIEW_LINE_LIMIT)
    {
        println!("  {sign} L{}: {}", line.line, line.text);
    }
    let more = lines.len().saturating_sub(PATCH_PREVIEW_LINE_LIMIT);
    if more > 0
    {
        println!("  ... and {more} more");
    }
}

/// One line of the `profile-patches` listing: key operations show their key,
/// value and section; text operations show their match and replacement.
pub(in crate::cli) fn print_patch_operation(operation: &serde_json::Value)
{
    let op = operation
        .get("op")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("?");
    let key = operation
        .get("key")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("");
    if !key.is_empty()
    {
        let value = operation
            .get("value")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("");
        let section = operation
            .get("section")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("");
        let scope = if section.is_empty() {
            String::new()
        } else {
            format!(" [{section}]")
        };
        if value.is_empty()
        {
            println!("  {op}{scope} `{key}`");
        }
        else
        {
            println!("  {op}{scope} `{key}` = `{value}`");
        }
        return;
    }
    let match_text = operation
        .get("match")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("");
    let line = operation
        .get("line")
        .or_else(|| return operation.get("with"))
        .and_then(serde_json::Value::as_str)
        .unwrap_or("");
    if line.is_empty()
    {
        println!("  {op} `{match_text}`");
    }
    else if match_text.is_empty()
    {
        println!("  {op} `{line}`");
    }
    else
    {
        println!("  {op} `{match_text}` -> `{line}`");
    }
}

pub(in crate::cli) fn handle_profile_unpatch_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut game_root = default_game_root_path();
    let mut profile: Option<String> = None;
    let mut target: Option<String> = None;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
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
                if profile.is_none()
                {
                    profile = Some(safe_name(other));
                }
                else if target.is_none()
                {
                    target = Some(other.to_string());
                }
                else
                {
                    return Err(usage_error(
                        "profile-unpatch takes a profile and at most one target",
                    ));
                }
            }
        }
    }
    let profile = profile.ok_or_else(|| usage_error("profile-unpatch needs a profile name"))?;
    let removed = clear_profile_patches(&game_root, &profile, target.as_deref())?;
    println!("removed {removed} patch operation(s) from profile `{profile}`");
    return Ok(());
}
