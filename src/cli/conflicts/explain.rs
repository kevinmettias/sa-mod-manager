//! `explain`: providers, winner, `ModLoader` priority and line evidence for one target.

use super::{AppError, parse_line_limit, GAME_FLAG, usage_error, GAME_FLAG_REQUIRES_PATH, PathBuf, PROFILE_FLAG, PROFILE_FLAG_REQUIRES_NAME, safe_name, default_game_root_path, read_active_profile, explain_target_with_diff, DifferenceDetail, patch_template_for_target, apply_suffix, print_line_differences};

pub(in crate::cli) fn handle_explain_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut json = false;
    let mut diff = false;
    let mut patch_template = false;
    let mut lines: Option<usize> = None;
    let mut game_root = None;
    let mut profile = None;
    let mut query = None;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--diff" => diff = true,
            "--lines" => lines = Some(parse_line_limit(&mut iter)?),
            "--patch-template" =>
            {
                patch_template = true;
                diff = true;
            }
            GAME_FLAG => {
                let Some(value) = iter.next() else {
                    return Err(usage_error(GAME_FLAG_REQUIRES_PATH));
                };
                game_root = Some(PathBuf::from(value));
            }
            PROFILE_FLAG => {
                let Some(value) = iter.next() else {
                    return Err(usage_error(PROFILE_FLAG_REQUIRES_NAME));
                };
                profile = Some(safe_name(&value));
            }
            other if other.starts_with("--") => {
                return Err(AppError::CommandLine(format!("unexpected argument `{other}`")));
            }
            other => query = Some(other.to_string()),
        }
    }
    let Some(query) = query else {
        return Err(usage_error("explain requires a target or file name"));
    };
    if lines.is_some() && !diff
    {
        return Err(usage_error("--lines only applies with --diff"));
    }
    let game_root = game_root.unwrap_or_else(default_game_root_path);
    let profile = profile.unwrap_or_else(|| read_active_profile(&game_root));
    let explanation = explain_target_with_diff(
        &game_root,
        &profile,
        &query,
        if diff
        {
            DifferenceDetail::Include
        }
        else
        {
            DifferenceDetail::Omit
        },
    )?;
    if patch_template
    {
        // A portable patch document that keeps each losing provider's values;
        // `profile-import-patches` reads this exact shape.
        let mut patches = serde_json::Map::new();
        for target in &explanation.matches
        {
            let document = patch_template_for_target(&target.target, &target.differences);
            if let Some(operations) = document
                .get("patches")
                .and_then(|patches| patches.get(&target.target))
                .filter(|operations| {
                    operations
                        .as_array()
                        .map(|operations| !operations.is_empty())
                        .unwrap_or(false)
                })
            {
                patches.insert(target.target.clone(), operations.clone());
            }
        }
        let document = serde_json::json!({
            "version": 1,
            "patches": patches,
        });
        let text = serde_json::to_string_pretty(&document)
            .map_err(|err| AppError::Tool(format!("serialize patch template: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    if json
    {
        let text = serde_json::to_value(&explanation)
            .map(crate::capabilities::published_names::with_first_report_names)
            .and_then(|document| return serde_json::to_string_pretty(&document))
            .map_err(|err| AppError::Tool(format!("serialize explanation: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    let loader_label = crate::workspace::loader_label(&game_root);
    let not_loader_label = format!("(not a {loader_label} folder)");
    println!("query: {}", explanation.query);
    println!("profile: {}", explanation.profile);
    // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
    if explanation.matches.is_empty()
        && explanation.external_matches.is_empty()
        && explanation.cross_kind.is_empty()
        && explanation.bootstrap_matches.is_empty()
    {
        println!("no content target matched");
    }
    if !explanation.cross_kind.is_empty()
    {
        println!("copied and also written by an external-tool step:");
        for collision in &explanation.cross_kind
        {
            let chosen = apply_suffix(collision.chosen.as_deref());
            println!(
                "  {} (copied: {}; step: {}){chosen}",
                collision.target,
                collision.copies.join(", "),
                collision.steps.join(", ")
            );
        }
    }
    if !explanation.bootstrap_matches.is_empty()
    {
        println!("duplicated runtime/bootstrap files:");
        for collision in &explanation.bootstrap_matches
        {
            let chosen = apply_suffix(collision.chosen.as_deref());
            println!(
                "  {} (providers: {}){chosen}",
                collision.target,
                collision.providers.join(", ")
            );
        }
    }
    if !explanation.external_matches.is_empty()
    {
        println!("external-tool targets:");
        for target in &explanation.external_matches
        {
            let chosen = target
                .chosen
                .as_deref()
                .map(|chosen| format!(" [apply: {chosen}]"))
                .unwrap_or_default();
            println!(
                "  {} (providers: {}){chosen}",
                target.target,
                target.providers.join(", ")
            );
        }
    }
    for target in explanation.matches
    {
        let winner = if target.winner.is_empty() {
            "none (winner override)".to_string()
        } else {
            target.winner.clone()
        };
        let override_note = target
            .winner_override
            .as_ref()
            .map(|over| format!(" [override: {over}]"))
            .unwrap_or_default();
        let protected_note = target
            .protected
            .as_deref()
            .map(|kind| format!(" protected={kind} (a run never copies it)"))
            .unwrap_or_default();
        let documentation_note = if target.documentation {
            " documentation-only"
        } else {
            ""
        };
        println!(
            "{} [{}] winner={winner}{override_note} mergeable={}{protected_note}{documentation_note}",
            target.target, target.category, target.mergeable
        );
        for provider in target.providers
        {
            let folder = provider
                .loader_mod_folder
                .as_deref()
                .unwrap_or(not_loader_label.as_str());
            let priority = provider
                .loader_priority
                .map(|priority| priority.to_string())
                .unwrap_or_else(|| "-".to_string());
            println!(
                "  {} load={} folder={} priority={}",
                provider.mod_id, provider.load_order, folder, priority
            );
        }
        for difference in target.differences
        {
            let source = difference.source.as_deref().unwrap_or("(source not found)");
            println!(
                "  [{}] {} ({}) {source}",
                difference.role, difference.mod_id, difference.comparison
            );
            print_line_differences(&difference.winner_lines, &difference.loser_lines, lines);
            // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
            if difference.comparison == "text"
                && difference.winner_lines.is_empty()
                && difference.loser_lines.is_empty()
            {
                println!("    (no setting lines differ; comments, blank lines or ordering only)");
            }
        }
    }
    for conflict in &explanation.loader_conflicts
    {
        let contenders: Vec<String> = conflict
            .contenders
            .iter()
            .map(|contender| format!("{} ({})", contender.folder, contender.priority))
            .collect();
        println!(
            "{loader_label} loads {} from {} (by priority: {})",
            conflict.asset,
            conflict.winner(),
            contenders.join(", ")
        );
    }
    for asset in &explanation.loader_ignored
    {
        println!("{loader_label} loads {asset} from no mod folder: the profile ignores it (IgnoreFiles)");
    }
    return Ok(());
}
