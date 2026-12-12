
/// One `saves set link` invocation.
fn save_set_link(options: SaveSetCommandOptions) -> Result<(), AppError>
{
    let capture_provider = options.capture_provider;
    let capture_format = options.capture_format;
    let artifact_path = options.artifact_path;
    let _revision = options.revision;
    let positional = options.positional;
    let game_root = options.game_root;
    let json = options.json;

            if positional.len() != TWO_ARGUMENTS
            {
                return Err(usage_error(
                    "saves set link needs <set> <revision> --provider <kind> --artifact <path>",
                ));
            }
            let provider = capture_provider.as_deref().ok_or_else(|| {
                usage_error("saves set link needs --provider (e.g. input-lab)")
            })?;
            let artifact_path = artifact_path.as_deref().ok_or_else(|| {
                usage_error("saves set link needs --artifact <path>")
            })?;
            let artifact = link_save_artifact(
                &SaveRevisionTarget {
                    game_root: &game_root,
                    set: &positional[0],
                    revision_id: &positional[1],
                },
                &SaveArtifactLink {
                    provider,
                    format: capture_format.as_deref(),
                    path: artifact_path,
                },
            )?;
            if json
            {
                print_json_report(&artifact)?;
                return Ok(());
            }
            println!(
                "linked {} artifact {} ({}) to revision {}",
                artifact.provider,
                artifact.path,
                artifact.sha256,
                positional[1]
            );
            return Ok(());

}

/// One `saves set unlink` invocation.
fn save_set_unlink(options: SaveSetCommandOptions) -> Result<(), AppError>
{
    let capture_provider = options.capture_provider;
    let artifact_path = options.artifact_path;
    let _revision = options.revision;
    let positional = options.positional;
    let game_root = options.game_root;
    let json = options.json;

            if positional.len() != TWO_ARGUMENTS
            {
                return Err(usage_error(
                    "saves set unlink needs <set> <revision> --provider <kind> --artifact <path>",
                ));
            }
            let provider = capture_provider.as_deref().ok_or_else(|| {
                usage_error("saves set unlink needs --provider (e.g. input-lab)")
            })?;
            let artifact_path = artifact_path.as_deref().ok_or_else(|| {
                usage_error("saves set unlink needs --artifact <path>")
            })?;
            unlink_save_artifact(
                &SaveRevisionTarget {
                    game_root: &game_root,
                    set: &positional[0],
                    revision_id: &positional[1],
                },
                &SaveArtifactKey {
                    provider,
                    path: artifact_path,
                },
            )?;
            if json
            {
                print_json_report(&serde_json::json!({
                    "unlinked": true,
                    "revision": positional[1],
                    "provider": provider,
                }))?;
                return Ok(());
            }
            println!(
                "unlinked {provider} artifact {} from revision {}",
                artifact_path.display(),
                positional[1]
            );
            return Ok(());

}

/// One `saves set diff` invocation.
fn save_set_diff(options: SaveSetCommandOptions) -> Result<(), AppError>
{
    let _revision = options.revision;
    let positional = options.positional;
    let game_root = options.game_root;
    let json = options.json;

            if positional.len() < TWO_ARGUMENTS || positional.len() > THREE_ARGUMENTS
            {
                return Err(usage_error(
                    "saves set diff needs <set> <revision> [revision]",
                ));
            }
            let name = &positional[0];
            let from = &positional[1];
            let to = if let Some(to) = positional.get(THIRD_ARGUMENT_INDEX)
            {
                to.clone()
            }
            else
            {
                read_save_set_index(&game_root, name)?
                    .active
                    .ok_or_else(|| usage_error("the set has no active revision to compare with"))?
            };
            let diff = diff_save_revisions(&game_root, name, from, &to)?;
            if json
            {
                print_json_report(&diff)?;
                return Ok(());
            }
            println!("diff {}: {} -> {}", diff.save_set, diff.from, diff.to);
            if let (Some(before), Some(after)) = (&diff.from_save, &diff.to_save)
            {
                let field = |label: &str, left: String, right: String| {
                    if left != right
                    {
                        println!("  {label}: {left} -> {right}");
                    }
                };
                field(
                    "money",
                    before
                        .money
                        .map(|money| format!("${money}"))
                        .unwrap_or_else(|| "?".to_string()),
                    after
                        .money
                        .map(|money| format!("${money}"))
                        .unwrap_or_else(|| "?".to_string()),
                );
                field(
                    "missions",
                    before
                        .missions
                        .map(|missions| missions.to_string())
                        .unwrap_or_else(|| "?".to_string()),
                    after
                        .missions
                        .map(|missions| missions.to_string())
                        .unwrap_or_else(|| "?".to_string()),
                );
            }
            for root in &diff.roots
            {
                println!(
                    "  root {}: +{} -{} ~{} ={}",
                    root.label,
                    root.added.len(),
                    root.removed.len(),
                    root.changed.len(),
                    root.unchanged
                );
                for file in &root.added
                {
                    println!("    + {}", file.path);
                }
                for file in &root.removed
                {
                    println!("    - {}", file.path);
                }
                for change in &root.changed
                {
                    println!(
                        "    ~ {} ({} -> {} bytes)",
                        change.path, change.from_bytes, change.to_bytes
                    );
                }
            }
            return Ok(());

}

/// One `saves set import` invocation.
fn save_set_import(options: SaveSetCommandOptions) -> Result<(), AppError>
{
    let label_text = options.label_text;
    let tags = options.tags;
    let capture_provider = options.capture_provider;
    let capture_format = options.capture_format;
    let positional = options.positional;
    let game_root = options.game_root;
    let json = options.json;
    let reason = options.reason;
    let clear = options.clear;

            if positional.len() != TWO_ARGUMENTS
            {
                return Err(usage_error(
                    "saves set import needs <set> <snapshot-directory>",
                ));
            }
            let source = std::path::PathBuf::from(&positional[1]);
            let imported = import_save_revision(ImportSaveRevision {
                game_root: &game_root,
                save_set: &positional[0],
                source_root: &source,
                reason: &reason,
                source_label: "import",
                label: label_text.as_deref(),
                tags: &tags,
                provider: capture_provider.as_deref(),
                format: capture_format.as_deref(),
                make_active: !clear,
            })?;
            if json
            {
                print_json_report(&imported)?;
                return Ok(());
            }
            println!(
                "imported {} into {} ({} file(s)){}{}",
                imported.id,
                positional[0],
                imported.file_count,
                imported
                    .label
                    .as_deref()
                    .map(|label| format!(" — {label}"))
                    .unwrap_or_default(),
                if imported.tags.is_empty()
                {
                    String::new()
                }
                else
                {
                    format!(" [{}]", imported.tags.join(", "))
                }
            );
            return Ok(());

}

/// One `saves set gc` invocation.
fn save_set_gc(options: SaveSetCommandOptions) -> Result<(), AppError>
{
    let _revision = options.revision;
    let positional = options.positional;
    let game_root = options.game_root;
    let json = options.json;
    let dry_run = options.dry_run;

            if !positional.is_empty()
            {
                return Err(usage_error("saves set gc takes no arguments"));
            }
            let report = prune_save_objects(&game_root, DryRun::from_dry_run(dry_run))?;
            if json
            {
                print_json_report(&report)?;
                return Ok(());
            }
            println!(
                "save objects: {} total, {} byte(s) unreferenced, {} removed; orphan revision \
                 directories removed: {}{}",
                report.objects,
                report.bytes,
                report.removed,
                report.orphan_revisions,
                if report.dry_run { " (dry run)" } else { "" }
            );
            return Ok(());

}

/// One `saves set label` invocation.
fn save_set_label(options: SaveSetCommandOptions) -> Result<(), AppError>
{
    let label_text = options.label_text;
    let tags = options.tags;
    let _revision = options.revision;
    let positional = options.positional;
    let game_root = options.game_root;
    let json = options.json;
    let clear = options.clear;

            if positional.len() != TWO_ARGUMENTS
            {
                return Err(usage_error(
                    "saves set label needs <set> <revision>",
                ));
            }
            let updated = label_save_revision(
                &SaveRevisionTarget {
                    game_root: &game_root,
                    set: &positional[0],
                    revision_id: &positional[1],
                },
                &RevisionLabel {
                    label: label_text.as_deref(),
                    tags: &tags,
                    clear,
                },
            )?;
            if json
            {
                print_json_report(&updated)?;
                return Ok(());
            }
            println!(
                "{}: label {}{}",
                updated.id,
                updated.label.as_deref().unwrap_or("(none)"),
                if updated.tags.is_empty()
                {
                    String::new()
                }
                else
                {
                    format!(" [{}]", updated.tags.join(", "))
                }
            );
            return Ok(());

}

/// One `saves set capture` invocation.
fn save_set_capture(options: SaveSetCommandOptions) -> Result<(), AppError>
{
    let profile = options.profile;
    let save_roots = options.save_roots;
    let positional = options.positional;
    let game_root = options.game_root;
    let json = options.json;
    let reason = options.reason;

            let name = positional
                .first()
                .ok_or_else(|| usage_error("saves set capture needs a name"))?;
            let (roots, _adapter, _profile_name) =
                save_roots_for_command(&game_root, profile.as_deref(), &save_roots)?;
            let sources = save_root_sources(&roots);
            let captured = capture_save_set(CaptureRequest {
                game_root: &game_root,
                name,
                roots: &sources,
                reason: &reason,
                source: "live",
                make_active: true,
                options: CaptureOptions::default(),
            })?;
            if json
            {
                print_json_report(&captured)?;
                return Ok(());
            }
            println!(
                "captured {} ({} file(s))",
                captured.id, captured.file_count
            );
            return Ok(());

}

/// One `saves set branch` invocation.
fn save_set_branch(options: SaveSetCommandOptions) -> Result<(), AppError>
{
    let description = options.description;
    let _revision = options.revision;
    let positional = options.positional;
    let game_root = options.game_root;
    let json = options.json;

            if positional.len() != THREE_ARGUMENTS
            {
                return Err(usage_error(
                    "saves set branch needs <set> <revision> <new-name>",
                ));
            }
            let branched = branch_save_set(BranchSaveSet {
                game_root: &game_root,
                from: &positional[0],
                revision: &positional[1],
                new_name: &positional[THIRD_ARGUMENT_INDEX],
                description: description.as_deref(),
            })?;
            if json
            {
                print_json_report(&branched)?;
                return Ok(());
            }
            println!("branched into save set {}", branched.name);
            return Ok(());

}

/// One `saves set bind` invocation.
fn save_set_bind(options: SaveSetCommandOptions) -> Result<(), AppError>
{
    let _profile = options.profile;
    let positional = options.positional;
    let game_root = options.game_root;

            if positional.len() != TWO_ARGUMENTS
            {
                return Err(usage_error("saves set bind needs <profile> <set>"));
            }
            if !is_save_set_present(&game_root, &positional[1])
            {
                return Err(usage_error(&format!(
                    "save set `{}` does not exist",
                    positional[1]
                )));
            }
            set_profile_save_set(
                &game_root,
                &safe_name(&positional[0]),
                Some(&positional[1]),
            )?;
            println!(
                "{} now uses save set {}",
                positional[0], positional[1]
            );
            return Ok(());

}
