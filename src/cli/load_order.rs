//! `load-order`: show, rule and apply a profile's load order.

use crate::prelude::{AppError, apply_load_order, ConstraintReport, DryRun, export_loot_userlist, export_profile_order, ExternalOrderFormat, import_loot_order, import_profile_order, ImportOrderOptions, OrderedMod, PathBuf, plan_load_order, read_active_profile, RuleClear, safe_name, update_profile_order_rules};
use super::{default_game_root_path, usage_error, GAME_FLAG, GAME_FLAG_REQUIRES_PATH, PROFILE_FLAG, PROFILE_FLAG_REQUIRES_NAME};

pub(super) fn handle_load_order_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut json = false;
    let mut apply = false;
    let mut mo2 = false;
    let mut bethesda = false;
    let mut apply_activation = false;
    let mut dry_run = false;
    let mut import_list: Option<PathBuf> = None;
    let mut import_loot: Vec<PathBuf> = Vec::new();
    let mut export_list: Option<PathBuf> = None;
    let mut export_loot: Option<PathBuf> = None;
    let mut game_root = default_game_root_path();
    let mut profile: Option<String> = None;
    let mut rules: Vec<(String, String)> = Vec::new();
    let mut clear_rules = false;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--apply" => apply = true,
            "--mo2" => mo2 = true,
            "--bethesda" => bethesda = true,
            "--apply-activation" => apply_activation = true,
            "--dry-run" => dry_run = true,
            "--rule" => {
                let before = iter.next().ok_or_else(|| {
                    usage_error("--rule needs a before mod and an after mod")
                })?;
                let after = iter.next().ok_or_else(|| {
                    usage_error("--rule needs a before mod and an after mod")
                })?;
                rules.push((before, after));
            }
            "--clear-rules" => clear_rules = true,
            "--import-list" => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error("--import-list needs a path"))?;
                import_list = Some(PathBuf::from(value));
            }
            "--import-loot" => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error("--import-loot needs a path"))?;
                import_loot.push(PathBuf::from(value));
            }
            "--export-list" => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error("--export-list needs a path"))?;
                export_list = Some(PathBuf::from(value));
            }
            "--export-loot" => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error("--export-loot needs a path"))?;
                export_loot = Some(PathBuf::from(value));
            }
            GAME_FLAG => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?;
                game_root = PathBuf::from(value);
            }
            PROFILE_FLAG => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(PROFILE_FLAG_REQUIRES_NAME))?;
                profile = Some(safe_name(&value));
            }
            other if other.starts_with('-') => {
                return Err(AppError::CommandLine(format!("unexpected argument `{other}`")));
            }
            other => {
                if profile.is_some()
                {
                    return Err(usage_error("load-order takes at most one profile name"));
                }
                profile = Some(safe_name(other));
            }
        }
    }
    let profile = profile.unwrap_or_else(|| read_active_profile(&game_root));
    if mo2 && bethesda
    {
        return Err(usage_error(
            "--mo2 and --bethesda describe different list formats; pass one",
        ));
    }
    let list_operations = [
        import_list.is_some(),
        !import_loot.is_empty(),
        export_list.is_some(),
        export_loot.is_some(),
    ]
    .into_iter()
    .filter(|requested| *requested)
    .count();
    if list_operations > 1
    {
        return Err(usage_error(
            "pass at most one of --import-list, --import-loot, --export-list or --export-loot",
        ));
    }
    // Only an --import-list has a dry run. Accepted elsewhere it was
    // ignored, and --rule or --apply wrote the profile during a "dry run".
    if dry_run && import_list.is_none()
    {
        return Err(usage_error(
            "--dry-run previews an --import-list; without --apply the order is only shown, and --rule and --clear-rules always write",
        ));
    }
    let edits_rules = clear_rules || !rules.is_empty();
    if edits_rules && list_operations > 0
    {
        return Err(usage_error(
            "--rule and --clear-rules edit the profile; pass them without an import or export option",
        ));
    }
    if edits_rules
    {
        update_profile_order_rules(
            &game_root,
            &profile,
            if clear_rules
            {
                RuleClear::Clear
            }
            else
            {
                RuleClear::Keep
            },
            &rules,
        )?;
    }
    let exports_only = export_list.is_some() || export_loot.is_some();
    if exports_only && apply
    {
        return Err(usage_error(
            "--apply writes an imported order; export options only read the current one",
        ));
    }
    if let Some(path) = export_loot
    {
        let report = export_loot_userlist(&game_root, &profile, &path)?;
        if json
        {
            let text = serde_json::to_string_pretty(&report)
                .map_err(|err| AppError::Tool(format!("serialize LOOT export: {err}")))?;
            println!("{text}");
        }
        else
        {
            println!(
                "profile `{profile}`: exported {} ordering rule(s) for {} plugin(s) to {}",
                report.rules, report.plugins, report.path
            );
        }
        return Ok(());
    }
    if let Some(path) = export_list
    {
        let report = export_profile_order(
            &game_root,
            &profile,
            &path,
            if mo2
            {
                ExternalOrderFormat::Mo2
            }
            else
            {
                ExternalOrderFormat::Plain
            },
        )?;
        if json
        {
            let text = serde_json::to_string_pretty(&report)
                .map_err(|err| AppError::Tool(format!("serialize export: {err}")))?;
            println!("{text}");
        }
        else
        {
            println!(
                "profile `{profile}`: exported {} mod(s) ({} enabled, {} disabled) as {} to {}",
                report.mods, report.enabled, report.disabled, report.format, report.path
            );
        }
        return Ok(());
    }
    if !import_loot.is_empty()
    {
        let report = import_loot_order(
            &game_root,
            &profile,
            &import_loot,
            if apply
            {
                DryRun::Apply
            }
            else
            {
                DryRun::Check
            },
        )?;
        if json
        {
            let text = serde_json::to_string_pretty(&report)
                .map_err(|err| AppError::Tool(format!("serialize LOOT import: {err}")))?;
            println!("{text}");
        }
        else
        {
            println!(
                "profile `{profile}`: {} LOOT rule entries read, {} constraint(s), {} name(s) unmatched{}",
                report.rules,
                report.constraints.len(),
                report.unmatched.len(),
                if report.applied {
                    "; order applied"
                } else {
                    " (preview; pass --apply to write the order)"
                }
            );
            for name in &report.unmatched
            {
                println!("  unmatched: {name}");
            }
            for group in &report.unmatched_groups
            {
                println!("  unmatched group: {group}");
            }
            if report.persisted_rules > 0
            {
                println!(
                    "  stored {} rule(s) on the profile; a later solve keeps them",
                    report.persisted_rules
                );
            }
            print_load_order_body(&report.order, &report.constraints, &report.cycle);
        }
        if !report.cycle.is_empty()
        {
            return Err(AppError::Usage(format!(
                "LOOT import leaves an unsatisfiable cycle involving {}",
                report.cycle.join(", ")
            )));
        }
        return Ok(());
    }
    if let Some(path) = import_list
    {
        let import_format = if mo2
        {
            ExternalOrderFormat::Mo2
        }
        else if bethesda
        {
            ExternalOrderFormat::Bethesda
        }
        else
        {
            ExternalOrderFormat::Plain
        };
        let imported = import_profile_order(
            &game_root,
            &profile,
            &path,
            ImportOrderOptions {
                format: import_format,
                apply_activation,
                dry_run,
            },
        )?;
        if json
        {
            let text = serde_json::to_string_pretty(&serde_json::json!({
                "profile": profile,
                "matched": imported.matched,
                "unmatched": imported.unmatched,
                "activated": imported.activated,
                "deactivated": imported.deactivated,
            }))
            .map_err(|err| AppError::Tool(format!("serialize import: {err}")))?;
            println!("{text}");
            return Ok(());
        }
        let applied = if dry_run { "would apply" } else { "applied" };
        println!(
            "profile `{profile}`: {} listed mod(s) {applied}, {} name(s) unmatched{}",
            imported.matched.len(),
            imported.unmatched.len(),
            if dry_run { " (dry run; nothing written)" } else { "" }
        );
        if imported.activated > 0 || imported.deactivated > 0
        {
            let activation = if dry_run { "would enable" } else { "enabled" };
            println!(
                "activation: {activation} {}, {} disabled",
                imported.activated, imported.deactivated
            );
        }
        for name in imported.unmatched
        {
            println!("  unmatched: {name}");
        }
        return Ok(());
    }
    let report = if apply
    {
        apply_load_order(&game_root, &profile)?
    }
    else
    {
        plan_load_order(&game_root, &profile)?
    };
    if json
    {
        let text = serde_json::to_string_pretty(&report)
            .map_err(|err| AppError::Tool(format!("serialize load order: {err}")))?;
        println!("{text}");
    }
    else
    {
        println!("profile: {}", report.profile);
        print_load_order_body(&report.order, &report.constraints, &report.cycle);
        // A rule shown as applied shapes this suggestion; a run deploys the
        // profile's own order until the suggestion is written.
        let is_unwritten = !apply && report.order.iter().any(|entry| entry.current_order != entry.suggested_order);
        if is_unwritten
        {
            println!("suggested order only; `load-order {profile} --apply` writes it to the profile");
        }
    }
    if !report.cycle.is_empty()
    {
        return Err(AppError::Usage(format!(
            "load order has an unsatisfiable cycle involving {}",
            report.cycle.join(", ")
        )));
    }
    return Ok(());
}

pub(super) fn print_load_order_body(
    order: &[OrderedMod],
    constraints: &[ConstraintReport],
    cycle: &[String],
)
{
    if order.is_empty()
    {
        println!("no enabled mods");
    }
    else
    {
        println!("order ({} mod(s)):", order.len());
        for entry in order
        {
            let moved = if entry.current_order == entry.suggested_order {
                String::new()
            } else {
                format!(" (was {})", entry.current_order)
            };
            println!("  {:>3}  {}{moved}", entry.suggested_order, entry.id);
        }
    }
    if !constraints.is_empty()
    {
        println!("constraints:");
        for constraint in constraints
        {
            println!(
                "  [{}] {} before {} — {} ({}; {})",
                constraint.status,
                constraint.before,
                constraint.after,
                constraint.reason,
                constraint.source,
                constraint.evidence
            );
        }
    }
    if !cycle.is_empty()
    {
        println!("cycle: {}", cycle.join(", "));
    }
}
