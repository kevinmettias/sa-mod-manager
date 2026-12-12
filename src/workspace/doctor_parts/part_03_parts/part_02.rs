/// Render the timestamp embedded in a crash-dump name (`sr2_pc.exe.20261121210612.dmp`
/// or `SRTTR_20261122-130045`) as `YYYY-MM-DD HH:MM:SS`.
fn format_dump_timestamp(name: &str) -> Option<String>
{
    let bytes = name.as_bytes();
    let format = |digits: &str| {
        format!(
            "{}-{}-{} {}:{}:{} UTC",
            &digits[DUMP_YEAR_AT..DUMP_MONTH_AT],
            &digits[DUMP_MONTH_AT..DUMP_DAY_AT],
            &digits[DUMP_DAY_AT..DUMP_HOUR_AT],
            &digits[DUMP_HOUR_AT..DUMP_MINUTE_AT],
            &digits[DUMP_MINUTE_AT..DUMP_SECOND_AT],
            &digits[DUMP_SECOND_AT..DUMP_TIMESTAMP_BYTES]
        )
    };
    for start in 0..bytes.len().saturating_sub(DUMP_TIMESTAMP_BYTES - 1)
    {
        // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
        // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
        if bytes[start..start + DUMP_TIMESTAMP_BYTES].iter().all(u8::is_ascii_digit)
            && name.is_char_boundary(start)
            && name.is_char_boundary(start + DUMP_TIMESTAMP_BYTES)
        {
            return Some(format(&name[start..start + DUMP_TIMESTAMP_BYTES]));
        }
    }
    // `YYYYMMDD-HHMMSS`: combine the date and time halves.
    let (date, time) = name.split_once('-')?;
    let date: String = date.chars().filter(char::is_ascii_digit).collect();
    let time: String = time.chars().filter(char::is_ascii_digit).collect();
    if date.len() >= SPLIT_DATE_DIGITS && time.len() >= SPLIT_TIME_DIGITS
    {
        let date = &date[date.len() - SPLIT_DATE_DIGITS..];
        let time = &time[..SPLIT_TIME_DIGITS];
        return Some(format(&format!("{date}{time}")));
    }
    return None;
}

/// Juiced appends to `Juiced/logs/`; placeholder files there have no extension.
/// Real logs are scanned for error/failure/exception lines so a failing
/// `Mods/<folder>` entry is visible without digging through the files.
fn collect_saints_row_juiced_log_findings(game_root: &Path, findings: &mut Vec<Finding>)
{
    let logs = game_root.join("Juiced").join("logs");
    let files = collect_files_recursive(&logs).unwrap_or_default();
    let mut log_files: Vec<PathBuf> = files
        .into_iter()
        .filter(|path| path.extension().is_some())
        .collect();
    if log_files.is_empty()
    {
        return;
    }
    log_files.sort();
    let mut error_lines = 0usize;
    let mut evidence = Vec::new();
    for file in &log_files
    {
        let Ok(text) = read_capped(file, MAX_LOG_TAIL_BYTES) else {
            continue;
        };
        collect_juiced_errors(file, &text, &mut evidence, &mut error_lines);
    }
    FindingDraft::new(
        "content",
        "saints-row.juiced_logs",
        Severity::Info,
        &format!("{} Juiced log file(s) found", log_files.len()),
    )
    .detail(format!(
        "Newest: {} in {}",
        log_files
            .last()
            .and_then(|path| path.file_name())
            .and_then(OsStr::to_str)
            .unwrap_or("log"),
        logs.display()
    ))
    .push(findings);
    if error_lines > 0
    {
        FindingDraft::new(
            "content",
            "saints-row.juiced_log_errors",
            Severity::Warning,
            &format!("Juiced logs report {error_lines} error line(s)"),
        )
        .detail("A failing Mods/<folder> entry usually appears in these lines.")
        .evidence(evidence)
        .push(findings);
    }
}

/// Count and sample error lines from one Juiced log.
fn collect_juiced_errors(
    file: &Path,
    text: &str,
    evidence: &mut Vec<String>,
    error_lines: &mut usize,
)
{
    for line in text.lines()
    {
        let lower = line.to_ascii_lowercase();
        // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
        if !(lower.contains("error")
            || lower.contains("failed")
            || lower.contains("exception"))
        {
            continue;
        }
        *error_lines += 1;
        if evidence.len() < PROVIDER_SAMPLE_LIMIT
        {
            let name = file.file_name().and_then(OsStr::to_str).unwrap_or("log");
            evidence.push(format!("{name}: {}", line.trim()));
        }
    }
}
