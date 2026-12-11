
fn handle_review_queue_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut json = false;
    let mut game_root = default_game_root_path();
    let mut profile: Option<String> = None;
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
                return Err(usage_error(&format!("unexpected argument `{other}`")));
            }
            other => {
                if profile.is_some()
                {
                    return Err(usage_error("review-queue takes at most one profile name"));
                }
                profile = Some(safe_name(other));
            }
        }
    }
    let profile = profile.unwrap_or_else(|| read_active_profile(&game_root));
    let report = collect_review_queue(&game_root, &profile)?;
    if json
    {
        let text = serde_json::to_string_pretty(&report)
            .map_err(|err| AppError::Tool(format!("serialize review queue: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    println!("profile: {}", report.profile);
    if report.entries.is_empty()
    {
        println!("no packages awaiting review");
        return Ok(());
    }
    println!("{} package(s) awaiting review", report.entries.len());
    for entry in &report.entries
    {
        println!();
        let shadow_note = match &entry.shadowed_by
        {
            Some(winner) =>
            {
                format!(" [fully shadowed by {winner}: approving installs nothing]")
            }
            None => String::new(),
        };
        println!(
            "{} ({}, {} root(s), {} step(s)){shadow_note}",
            entry.id,
            entry.shape.as_deref().unwrap_or("unknown shape"),
            entry.roots.len(),
            entry.manual_steps
        );
        for root in &entry.roots
        {
            let note = if root.runtime_file
            {
                " [runtime-layer file: a run never copies it]"
            }
            else
            {
                ""
            };
            println!(
                "  {} -> {} ({}){note}",
                root.source, root.target, root.kind
            );
        }
        println!("  approve: sa-mod-manager {}", entry.approve);
    }
    return Ok(());
}
