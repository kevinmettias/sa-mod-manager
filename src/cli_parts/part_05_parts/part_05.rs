
fn handle_games_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut json = false;
    let mut register = false;
    let mut forget: Option<String> = None;
    let mut roots = Vec::new();
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--register" => register = true,
            "--forget" => {
                forget = Some(
                    iter.next()
                        .ok_or_else(|| usage_error("--forget requires an instance id"))?,
                );
            }
            "--roots" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("--roots requires a path-separated list"));
                };
                roots.extend(env::split_paths(&value));
            }
            other => {
                return Err(AppError::Usage(format!("unexpected argument `{other}`")));
            }
        }
    }
    if let Some(id) = forget
    {
        if unregister_instance(&id)?
        {
            println!("forgot registered instance {id}");
        }
        else
        {
            println!("no registered instance {id}");
        }
        return Ok(());
    }
    if roots.is_empty()
    {
        roots = discovery_roots(&default_game_root_path(), &load_instances());
    }
    let installs = discover_installs(&roots);
    if json
    {
        let text = serde_json::to_string_pretty(&installs)
            .map_err(|err| AppError::Tool(format!("serialize game installs: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    if installs.is_empty()
    {
        println!("No supported game installs found. Pass --roots <steam common folder>.");
        return Ok(());
    }
    if register
    {
        match register_installs(&installs)?
        {
            Some(path) => println!("registered {} installs in {}", installs.len(), path.display()),
            None => println!("could not determine a registry location; set a config path"),
        }
    }
    for install in installs
    {
        println!(
            "{} [{}] {}",
            install.display_name,
            install.adapter.as_str(),
            install.root
        );
        println!("  instance id: {}", install.id);
        for variant in &install.variants
        {
            println!(
                "  {} ({}): {}",
                variant.display_name,
                variant.id,
                variant.executables.join(", ")
            );
            if !variant.episodes.is_empty()
            {
                println!("    episodes: {}", variant.episodes.join(", "));
            }
            println!(
                "    strategies: placement={} deployment={} load-order={} conflict={} launch={} saves={} bootstrap={}",
                variant.strategies.placement,
                variant.strategies.deployment,
                variant.strategies.load_order,
                variant.strategies.conflict,
                variant.strategies.launch,
                variant.strategies.saves,
                variant.strategies.bootstrap
            );
        }
    }
    return Ok(());
}

fn handle_bootstrap_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut json = false;
    let mut learn = false;
    let mut game_root = None;
    let mut subcommand = "verify".to_string();
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--learn" => learn = true,
            GAME_FLAG => {
                let Some(value) = iter.next() else {
                    return Err(usage_error(GAME_FLAG_REQUIRES_PATH));
                };
                game_root = Some(PathBuf::from(value));
            }
            other if other.starts_with("--") => {
                return Err(AppError::Usage(format!("unexpected argument `{other}`")));
            }
            other => subcommand = other.to_string(),
        }
    }
    if subcommand != "verify"
    {
        return Err(AppError::Usage(format!(
            "unknown bootstrap subcommand `{subcommand}`; expected verify"
        )));
    }
    let game_root = game_root.unwrap_or_else(default_game_root_path);
    let report = collect_bootstrap_report(&game_root);
    if json
    {
        let text = serde_json::to_string_pretty(&report)
            .map_err(|err| AppError::Tool(format!("serialize bootstrap report: {err}")))?;
        println!("{text}");
    }
    else
    {
        println!("bootstrap: {}", report.game_root);
        for check in &report.checks
        {
            let status = if check.ok { "ok" } else if check.required { "MISSING" } else { "warn" };
            println!("[{status}] {}: {}", check.label, check.detail);
            if !check.ok
            {
                println!("  path: {}", check.path);
            }
        }
        println!(
            "summary: {} required error(s), {} optional warning(s)",
            report.errors, report.warnings
        );
    }
    if learn
    {
        let path = learn_bootstrap_baseline(&game_root)?;
        println!("baseline: {}", path.display());
    }
    if report.errors > 0
    {
        std::process::exit(1);
    }
    return Ok(());
}

fn handle_adopt_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut json = false;
    let mut apply = false;
    let mut activate = false;
    let mut merge = false;
    let mut profile_name: Option<String> = None;
    let mut game_root = None;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--apply" => apply = true,
            "--activate" => activate = true,
            "--merge" => merge = true,
            PROFILE_FLAG => {
                let Some(value) = iter.next() else {
                    return Err(usage_error(PROFILE_FLAG_REQUIRES_NAME));
                };
                profile_name = Some(safe_name(&value));
            }
            GAME_FLAG => {
                let Some(value) = iter.next() else {
                    return Err(usage_error(GAME_FLAG_REQUIRES_PATH));
                };
                game_root = Some(PathBuf::from(value));
            }
            other => {
                return Err(AppError::Usage(format!("unexpected argument `{other}`")));
            }
        }
    }
    let game_root = game_root.unwrap_or_else(default_game_root_path);
    if apply
    {
        let name = profile_name.unwrap_or_else(|| {
            format!("adopted-{}", human_datetime(unix_now()).replace([':', ' '], "-"))
        });
        let _lock = acquire_run_lock(&game_root)?;
        let result = apply_adopt(
            &game_root,
            &name,
            if activate
            {
                Activation::Activate
            }
            else
            {
                Activation::LeaveInactive
            },
            if merge
            {
                ProfileMerge::Merge
            }
            else
            {
                ProfileMerge::RefuseExisting
            },
        )?;
        println!("adopted profile: {}", result.profile);
        println!(
            "matched: {}, local packages: {}, bootstrap skipped: {}, direct changes skipped: {}",
            result.matched,
            result.local,
            result.skipped_bootstrap,
            result.skipped_direct
        );
        if result.skipped_existing > 0
        {
            println!("already in profile: {}", result.skipped_existing);
        }
        if result.identity_roots > 0
        {
            println!(
                "identity roots for matched live folders: {}",
                result.identity_roots
            );
        }
        if activate
        {
            println!("active profile: {}", result.profile);
        }
        return Ok(());
    }
    let report = collect_adopt_report(&game_root)?;
    if json
    {
        let text = serde_json::to_string_pretty(&report)
            .map_err(|err| AppError::Tool(format!("serialize adopt report: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    println!("adopt: {}", report.game_root);
    println!("profile: {}", report.profile);
    println!("candidate folders: {}", report.candidates.len());
    for candidate in &report.candidates
    {
        let matched = candidate
            .matched_mod
            .as_deref()
            .unwrap_or("unmatched");
        println!(
            "  {} -> {matched} ({:.0}%) {} files / {} bytes",
            candidate.folder,
            candidate.confidence * PERCENT,
            candidate.files,
            candidate.bytes
        );
        for evidence in &candidate.evidence
        {
            println!("    {evidence}");
        }
    }
    println!("bootstrap:");
    for item in &report.bootstrap
    {
        println!("  {item}");
    }
    println!("root ASIs (unmanaged): {}", report.root_asis.len());
    for item in &report.root_asis
    {
        println!("  {item}");
    }
    println!("CLEO files: {}", report.cleo_files);
    println!("direct candidates: {}", report.direct_changes.len());
    for change in &report.direct_changes
    {
        println!("  {} ({} bytes, mtime={})", change.path, change.bytes, change.mtime_unix);
    }
    for warning in &report.warnings
    {
        println!("warning: {warning}");
    }
    return Ok(());
}

fn handle_save_inspect_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut path: Option<PathBuf> = None;
    let mut json = false;
    for argument in arguments
    {
        match argument.as_str()
        {
            "--json" => json = true,
            other if other.starts_with('-') =>
            {
                return Err(AppError::Usage(format!(
                    "unexpected argument `{other}`"
                )));
            }
            other =>
            {
                if path.is_some()
                {
                    return Err(usage_error("saves inspect takes one save file"));
                }
                path = Some(PathBuf::from(other));
            }
        }
    }
    let path = path.ok_or_else(|| usage_error("saves inspect needs a save file"))?;
    let info = inspect_save_file(&path)?;
    if json
    {
        print_json_report(&info)?;
        return Ok(());
    }
    println!("save: {}", info.file);
    if let Some(slot) = info.slot
    {
        println!("slot: {slot}");
    }
    if let Some(name) = &info.save_name
    {
        if !name.is_empty()
        {
            println!("name: {name}");
        }
    }
    println!(
        "size: {} byte(s), checksum: {}",
        info.bytes,
        if info.checksum_ok { "ok" } else { "mismatch" }
    );
    println!("version: {:#010x}", info.version);
    if let Some(money) = info.money
    {
        println!("money: ${money}");
    }
    if let Some(missions) = info.mission_count
    {
        println!("missions: {missions}");
    }
    if let Some(address) = info.on_mission_address
    {
        println!("on-mission variable address: {address:#010x}");
    }
    for note in &info.confidence
    {
        println!("  {note}");
    }
    return Ok(());
}

fn handle_save_dump_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut path: Option<PathBuf> = None;
    let mut block: Option<usize> = None;
    let mut json = false;
    let mut hex = false;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--hex" => hex = true,
            "--block" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("saves dump --block requires a block number"));
                };
                let number = value.parse::<usize>().map_err(|err| {
                    usage_error(&format!("saves dump --block requires a number: {err}"))
                })?;
                block = Some(number);
            }
            other if other.starts_with('-') =>
            {
                return Err(AppError::Usage(format!(
                    "unexpected argument `{other}`"
                )));
            }
            other =>
            {
                if path.is_some()
                {
                    return Err(usage_error("saves dump takes one save file"));
                }
                path = Some(PathBuf::from(other));
            }
        }
    }
    let path = path.ok_or_else(|| usage_error("saves dump needs a save file"))?;
    if let Some(number) = block
    {
        let save = read_save(&path)?;
        let Some(entry) = save.blocks.get(number) else {
            return Err(usage_error(&format!(
                "the save has no block {number}; the table has {} blocks",
                save.blocks.len()
            )));
        };
        if json
        {
            print_json_report(entry)?;
            return Ok(());
        }
        println!(
            "block {} {}: payload {:#x}, {} byte(s)",
            entry.number, entry.name, entry.payload_offset, entry.length
        );
        if hex
        {
            let payload = save.payload(number);
            for (row, chunk) in payload.chunks(32).enumerate()
            {
                let offset = row.saturating_mul(32);
                let cells: Vec<String> = chunk.iter().map(|byte| format!("{byte:02x}")).collect();
                println!("  {offset:06x}  {}", cells.join(" "));
            }
        }
        return Ok(());
    }
    let dump = dump_save(&path)?;
    if json
    {
        print_json_report(&dump)?;
        return Ok(());
    }
    println!("save: {}", path.display());
    println!(
        "size: {} byte(s), checksum: {}",
        dump.size,
        if dump.checksum_ok { "ok" } else { "mismatch" }
    );
    if let Some(header) = &dump.header
    {
        println!(
            "version: {:#010x} ({}), name: {}",
            header.version, header.version_bytes, header.save_name
        );
        println!(
            "clock: month {} day {} {:02}:{:02}, weather {}",
            header.month, header.day, header.hour, header.minute, header.weather
        );
    }
    if let Some(info) = &dump.player_info
    {
        println!("money: ${}", info.money);
    }
    if let Some(script) = &dump.script
    {
        println!(
            "script: {} mission(s), {} thread(s), {} global(s)",
            script.mission_count, script.thread_count, script.global_count
        );
    }
    if let Some(stats) = &dump.stats
    {
        println!(
            "stats: {} float, {} int, last mission {}",
            stats.float_stats.len(),
            stats.int_stats.len(),
            stats.last_mission
        );
    }
    if let Some(tags) = &dump.tags
    {
        println!(
            "tags: {} total, {} fully painted, {} unpainted",
            tags.count, tags.fully_painted, tags.unpainted
        );
    }
    if let Some(jumps) = &dump.stunt_jumps
    {
        println!(
            "stunt jumps: {}/{} completed, {} found",
            jumps.completed.len(),
            jumps.count,
            jumps.found.len()
        );
    }
    println!("blocks:");
    for entry in &dump.blocks
    {
        println!(
            "  {:2} {:<24} payload {:#07x} length {:#06x}{}",
            entry.number,
            entry.name,
            entry.payload_offset,
            entry.length,
            if entry.gap_after.is_empty() { String::new() } else { format!(" ({} gap byte(s))", entry.gap_after.len()) }
        );
    }
    for note in &dump.notes
    {
        println!("  note: {note}");
    }
    return Ok(());
}

fn handle_save_get_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut path: Option<PathBuf> = None;
    let mut address: Option<String> = None;
    let mut json = false;
    for argument in arguments
    {
        match argument.as_str()
        {
            "--json" => json = true,
            other if other.starts_with('-') =>
            {
                return Err(AppError::Usage(format!(
                    "unexpected argument `{other}`"
                )));
            }
            other =>
            {
                if path.is_none()
                {
                    path = Some(PathBuf::from(other));
                }
                else if address.is_none()
                {
                    address = Some(other.to_string());
                }
                else
                {
                    return Err(usage_error("saves get takes one file and one address"));
                }
            }
        }
    }
    let path = path.ok_or_else(|| usage_error("saves get needs a save file"))?;
    let address = address.ok_or_else(|| usage_error("saves get needs an address"))?;
    let save = read_save(&path)?;
    let field = resolve(&save, &address)?;
    let value = field.read(&save.bytes).ok_or_else(|| {
        AppError::Usage(format!("address `{address}` has no readable value"))
    })?;
    if json
    {
        print_json_report(&serde_json::json!({
            "address": address,
            "value": value,
        }))?;
        return Ok(());
    }
    println!("{value}");
    return Ok(());
}

fn handle_save_patch_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut path: Option<PathBuf> = None;
    let mut output: Option<PathBuf> = None;
    let mut backup_dir: Option<PathBuf> = None;
    let mut edits: Vec<(String, String)> = Vec::new();
    let mut json = false;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--output" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("saves patch --output requires a path"));
                };
                output = Some(PathBuf::from(value));
            }
            "--backup-dir" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("saves patch --backup-dir requires a path"));
                };
                backup_dir = Some(PathBuf::from(value));
            }
            "--set" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("saves patch --set requires address=value"));
                };
                let Some((address, new_value)) = value.split_once('=') else {
                    return Err(usage_error(&format!(
                        "saves patch --set needs address=value, got `{value}`"
                    )));
                };
                edits.push((address.to_string(), new_value.to_string()));
            }
            other if other.starts_with('-') =>
            {
                return Err(AppError::Usage(format!(
                    "unexpected argument `{other}`"
                )));
            }
            other =>
            {
                if path.is_some()
                {
                    return Err(usage_error("saves patch takes one save file"));
                }
                path = Some(PathBuf::from(other));
            }
        }
    }
    let path = path.ok_or_else(|| usage_error("saves patch needs a save file"))?;
    let report = edit_save(&path, output.as_deref(), backup_dir.as_deref(), &edits)?;
    if json
    {
        print_json_report(&report)?;
        return Ok(());
    }
    println!("source: {} ({})", report.source, report.source_sha256);
    println!("output: {} ({})", report.output, report.output_sha256);
    if let Some(backup) = &report.backup
    {
        println!("backup: {backup}");
    }
    for change in &report.changes
    {
        println!("  {}: {} -> {}", change.address, change.old, change.new);
    }
    println!("checksum: {}", if report.checksum_ok { "ok" } else { "mismatch" });
    return Ok(());
}

fn handle_save_diff_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut left: Option<PathBuf> = None;
    let mut right: Option<PathBuf> = None;
    let mut json = false;
    for argument in arguments
    {
        match argument.as_str()
        {
            "--json" => json = true,
            other if other.starts_with('-') =>
            {
                return Err(AppError::Usage(format!(
                    "unexpected argument `{other}`"
                )));
            }
            other =>
            {
                if left.is_none()
                {
                    left = Some(PathBuf::from(other));
                }
                else if right.is_none()
                {
                    right = Some(PathBuf::from(other));
                }
                else
                {
                    return Err(usage_error("saves diff takes two save files"));
                }
            }
        }
    }
    let left = left.ok_or_else(|| usage_error("saves diff needs two save files"))?;
    let right = right.ok_or_else(|| usage_error("saves diff needs two save files"))?;
    let left_save = read_save(&left)?;
    let right_save = read_save(&right)?;
    let mut values: BTreeMap<String, (Option<String>, Option<String>)> = BTreeMap::new();
    for entry in enumerate(&left_save)
    {
        values
            .entry(entry.address)
            .or_insert((None, None))
            .0 = Some(entry.value);
    }
    for entry in enumerate(&right_save)
    {
        values
            .entry(entry.address)
            .or_insert((None, None))
            .1 = Some(entry.value);
    }
    let rows: Vec<serde_json::Value> = values
        .into_iter()
        .filter(|(_, (a, b))| a != b)
        .map(|(address, (a, b))| {
            serde_json::json!({
                "address": address,
                "left": a,
                "right": b,
            })
        })
        .collect();
    if json
    {
        print_json_report(&serde_json::json!({ "differences": rows }))?;
        return Ok(());
    }
    if rows.is_empty()
    {
        println!("the two saves match on every named field");
    }
    for row in &rows
    {
        println!(
            "{}: {} -> {}",
            row["address"].as_str().unwrap_or("?"),
            row["left"].as_str().unwrap_or("(absent)"),
            row["right"].as_str().unwrap_or("(absent)")
        );
    }
    return Ok(());
}

fn handle_save_edit_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut path: Option<PathBuf> = None;
    let mut output: Option<PathBuf> = None;
    let mut name: Option<String> = None;
    let mut money: Option<i64> = None;
    let mut json = false;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--output" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("saves edit --output requires a path"));
                };
                output = Some(PathBuf::from(value));
            }
            "--name" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("saves edit --name requires a value"));
                };
                name = Some(value);
            }
            "--money" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("saves edit --money requires a value"));
                };
                money = Some(value.parse::<i64>().map_err(|err| {
                    usage_error(&format!("saves edit --money requires an integer: {err}"))
                })?);
            }
            other if other.starts_with('-') =>
            {
                return Err(AppError::Usage(format!(
                    "unexpected argument `{other}`"
                )));
            }
            other =>
            {
                if path.is_some()
                {
                    return Err(usage_error("saves edit takes one save file"));
                }
                path = Some(PathBuf::from(other));
            }
        }
    }
    let path = path.ok_or_else(|| usage_error("saves edit needs a save file"))?;
    let output = output.ok_or_else(|| {
        usage_error(
            "saves edit needs --output <new-file>; the original save is never modified",
        )
    })?;
    if name.is_none() && money.is_none()
    {
        return Err(usage_error("saves edit needs --name and/or --money"));
    }
    let mut document = open_save_document(&path)?;
    if let Some(name) = name.as_deref()
    {
        document.set_name(name)?;
    }
    if let Some(money) = money
    {
        document.set_money(money)?;
    }
    let report = document.write_derived(&output)?;
    if json
    {
        print_json_report(&report)?;
        return Ok(());
    }
    println!("source: {} ({})", report.source, report.source_sha256);
    println!("derived: {} ({})", report.output, report.output_sha256);
    for change in &report.changes
    {
        println!("  {change}");
    }
    return Ok(());
}
