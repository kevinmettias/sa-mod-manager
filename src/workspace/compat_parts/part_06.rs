
/// GTA V hazards visible from content alone: replaced executables or the update
/// archive, and mod content whose ScriptHookV/dotnet loaders are missing.
pub(crate) fn collect_gta_v_warnings(
    game_root: &Path,
    profile_name: &str,
) -> Result<Vec<String>, AppError>
{
    let mods = indexed_mods(game_root, profile_name)?;
    let index = build_content_index(&mods);
    let identity = identity_mod_ids(&mods, game_root);
    let copying_providers = |entry: &ContentEntry| -> Vec<String> {
        entry
            .providers
            .iter()
            .filter(|id| !identity.contains(id.as_str()))
            .cloned()
            .collect()
    };
    let mut warnings = Vec::new();
    let mut commandline: Vec<String> = Vec::new();
    let mut asi_files = 0usize;
    let mut net_scripts = 0usize;
    for entry in &index.entries
    {
        let target = entry.target.to_ascii_lowercase();
        if target.ends_with(".asi")
        {
            asi_files += 1;
        }
        if target.ends_with(".net.dll")
        {
            net_scripts += 1;
        }
        let providers = copying_providers(entry);
        if providers.is_empty()
        {
            continue;
        }
        match target.as_str()
        {
            "commandline.txt" => commandline.extend(providers),
            "gta5.exe" => warnings.push(format!(
                "{} replaces GTA5.exe; the run backs it up and cleanup restores it, but a version manager is safer for downgrades",
                providers.join(", ")
            )),
            "gta5_enhanced.exe" => warnings.push(format!(
                "{} replaces GTA5_Enhanced.exe; the run backs it up and cleanup restores it",
                providers.join(", ")
            )),
            "update/update.rpf" => warnings.push(format!(
                "{} replaces update/update.rpf wholesale; loose update/ overlays and other edits inside the archive will not merge",
                providers.join(", ")
            )),
            _ => {}
        }
    }
    let asi_loader = game_root.join("dinput8.dll").is_file() || game_root.join("version.dll").is_file();
    if asi_files > 0 && !asi_loader
    {
        warnings.push(format!(
            "this profile deploys {asi_files} .asi file(s) but no ASI loader (dinput8.dll or version.dll) is in the game root; ScriptHookV and .asi mods will not load"
        ));
    }
    if !commandline.is_empty()
    {
        commandline.sort();
        commandline.dedup();
        warnings.push(format!(
            "{} mod(s) provide commandline.txt ({}); only the last copied one is used and it overrides the launch flags this profile sets",
            commandline.len(),
            commandline.join(", ")
        ));
    }
    let targets: BTreeSet<String> = index
        .entries
        .iter()
        .map(|entry| entry.target.to_ascii_lowercase())
        .collect();
    // condition-shape: allow: the operands state one fact about the deployed mods and the game root; a predicate name would restate the conjunction
    if asi_files > 0
        // condition-operand: allow: the chain is one yes-or-no question about the game-root file this warning names
        && !game_root.join("ScriptHookV.dll").is_file()
        && !is_deployed_by_run(&targets, &[""], "ScriptHookV.dll")
    {
        warnings.push(
            "ScriptHookV.dll is missing; .asi mods and ScriptHookVDotNet scripts will not load"
                .to_string(),
        );
    }
    // condition-shape: allow: the operands state one fact about the deployed scripts and the game root; a predicate name would restate the conjunction
    if net_scripts > 0
        // condition-operand: allow: the chain is one yes-or-no question about the game-root file this warning names
        && !game_root.join("ScriptHookVDotNet.asi").is_file()
        && !is_deployed_by_run(&targets, &[""], "ScriptHookVDotNet.asi")
    {
        warnings.push(format!(
            "this profile deploys {net_scripts} ScriptHookVDotNet script(s) but ScriptHookVDotNet.asi is not in the game root; they will not load"
        ));
    }
    let layered = layered_overlay_conflicts(&targets);
    if !layered.is_empty()
    {
        let sample: Vec<String> = layered.iter().take(ARCHIVE_SAMPLE_LIMIT).cloned().collect();
        warnings.push(format!(
            "{} file(s) exist both in the base tree and under update/; the update/ overlay wins at runtime (examples: {})",
            layered.len(),
            sample.join(", ")
        ));
    }
    warnings.sort();
    warnings.dedup();
    return Ok(warnings);
}

pub(crate) fn collect_gta_iv_warnings(
    game_root: &Path,
    profile_name: &str,
) -> Result<Vec<String>, AppError>
{
    let mods = indexed_mods(game_root, profile_name)?;
    let index = build_content_index(&mods);
    // Adopted mods point at the live game folders; their files already are the
    // destination, so they never copy and cannot "replace" anything in a run.
    let identity = identity_mod_ids(&mods, game_root);
    let copying_providers = |entry: &ContentEntry| -> Vec<String> {
        entry
            .providers
            .iter()
            .filter(|id| !identity.contains(id.as_str()))
            .cloned()
            .collect()
    };
    let mut warnings = Vec::new();
    let mut commandline: Vec<String> = Vec::new();
    let mut plugin_files = 0usize;
    for entry in &index.entries
    {
        let target = entry.target.to_ascii_lowercase();
        if target.starts_with("plugins/")
        {
            plugin_files += 1;
        }
        let providers = copying_providers(entry);
        if providers.is_empty()
        {
            continue;
        }
        match target.as_str()
        {
            "commandline.txt" => commandline.extend(providers),
            "gtaiv.exe" => warnings.push(format!(
                "{} replaces GTAIV.exe; the run backs it up and cleanup restores it, but a version manager is safer for downgrades",
                providers.join(", ")
            )),
            "update/update.rpf" => warnings.push(format!(
                "{} replaces update/update.rpf wholesale; loose update/ overlays (FusionFix etc.) and other mods' edits inside the archive will not merge",
                providers.join(", ")
            )),
            _ => {}
        }
    }
    let targets: BTreeSet<String> = index
        .entries
        .iter()
        .map(|entry| entry.target.to_ascii_lowercase())
        .collect();
    // ASI plugins load only through a proxy loader at the game root. A loader
    // the profile itself deploys is there while the game runs.
    let loader_present = |names: &[&str]| {
        names.iter().any(|name| {
            game_root.join(name).is_file()
                || game_root
                    .join("plugins")
                    .join(name)
                    .is_file()
                || is_deployed_by_run(&targets, &["", "plugins"], name)
        })
    };
    if plugin_files > 0 && !loader_present(&["dinput8.dll", "dsound.dll"])
    {
        warnings.push(format!(
            "this profile deploys {plugin_files} file(s) under plugins/ but no ASI loader (dinput8.dll or dsound.dll) is in the game root; none will load"
        ));
    }
    // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
    if game_root.join("dinput8.dll").is_file() && game_root.join("dsound.dll").is_file()
    {
        warnings.push(
            "both dinput8.dll and dsound.dll ASI loaders are present; plugins can load twice — keep only one"
                .to_string(),
        );
    }
    // ScriptHookDotNet scripts load only through their loader pair.
    let net_scripts = index
        .entries
        .iter()
        .filter(|entry| entry.target.to_ascii_lowercase().ends_with(".net.dll"))
        .count();
    if net_scripts > 0 && !loader_present(&["ScriptHookDotNet.asi"])
    {
        warnings.push(format!(
            "this profile deploys {net_scripts} ScriptHookDotNet script(s) but ScriptHookDotNet.asi is not in plugins/ or the game root; they will not load"
        ));
    }
    else if net_scripts > 0 && !loader_present(&["ScriptHook.dll"])
    {
        warnings.push(
            "ScriptHook.dll is missing; ScriptHookDotNet scripts will not load".to_string(),
        );
    }
    if !commandline.is_empty()
    {
        commandline.sort();
        commandline.dedup();
        warnings.push(format!(
            "{} mod(s) provide commandline.txt ({}); only the last copied one is used and it overrides the launch flags this profile sets",
            commandline.len(),
            commandline.join(", ")
        ));
    }
    // CE loads update/ over the base tree, so a base copy of an update/ path is
    // dead weight at best and usually a stale duplicate.
    let layered = layered_overlay_conflicts(&targets);
    if !layered.is_empty()
    {
        let sample: Vec<String> = layered.iter().take(ARCHIVE_SAMPLE_LIMIT).cloned().collect();
        warnings.push(format!(
            "{} file(s) exist both in the base tree and under update/; the update/ overlay wins at runtime (examples: {})",
            layered.len(),
            sample.join(", ")
        ));
    }
    warnings.sort();
    warnings.dedup();
    return Ok(warnings);
}

/// Whether a rule applies to the enabled `ids`. Each `when` token names a
/// different mod (one mod matching two tokens is one mod, not the pair the
/// rule is about), and `unless` asks about another mod: the mods the rule is
/// about cannot satisfy it themselves, as `proper_fixes_for_rosa_evolved`
/// would satisfy `unless: rosa_evolved`. The rule applies when some
/// assignment of distinct mods to its `when` tokens leaves no other mod
/// matching an `unless` token.
fn is_rule_match(rule: &super::rules::CompatRule, ids: &BTreeSet<String>) -> bool
{
    if rule.when.is_empty()
    {
        return false;
    }
    let ids: Vec<&String> = ids.iter().collect();
    let unless_satisfied_by_another = |assigned: &[usize]| {
        return rule.unless.iter().any(|token| {
            ids.iter()
                .enumerate()
                .any(|(index, id)| !assigned.contains(&index) && is_id_match(id, token))
        });
    };
    return has_distinct_assignment(&rule.when, &ids, &mut Vec::new(), &|assigned| {
        !unless_satisfied_by_another(assigned)
    });
}

/// Rule evidence plus the enabled mod ids the rule matched. A blocker that
/// says "do not enable both" is only actionable when it names which two.
fn rule_evidence(rule: &super::rules::CompatRule, ids: &BTreeSet<String>) -> Vec<String>
{
    let mut evidence = rule.evidence.clone();
    let matched: Vec<&String> = ids
        .iter()
        .filter(|id| {
            rule.when.iter().any(|token| is_id_match(id, token))
                || rule.target.iter().any(|token| is_id_match(id, token))
        })
        .collect();
    if !matched.is_empty()
    {
        let matched: Vec<&str> = matched.iter().map(|id| id.as_str()).collect();
        evidence.push(format!("enabled: {}", matched.join(", ")));
    }
    return evidence;
}

/// The one mod-id token matcher for catalog rules and a mod's own
/// `requires`/`conflicts`. A bare token is a family match (`rosa_evolved`
/// finds `rosa_evolved_june`); `=name` is one exact id, needed when one mod id
/// contains another (`proper_fixes` inside `proper_fixes_for_rosa_evolved`).
pub(crate) fn is_id_match(id: &str, token: &str) -> bool
{
    let token = token.trim();
    if let Some(exact) = token.strip_prefix('=')
    {
        return id.eq_ignore_ascii_case(exact.trim());
    }
    return id.to_ascii_lowercase().contains(&token.to_ascii_lowercase());
}

fn rule_finding(rule: &super::rules::CompatRule, evidence: Vec<String>) -> CompatFinding
{
    return CompatFinding {
        rule: rule.id.clone(),
        kind: rule.kind.clone(),
        severity: rule.severity.clone(),
        message: rule.message.clone(),
        evidence,
        fix: rule.fix.as_ref().map(|fix| CompatFix {
            kind: fix.kind.clone(),
            file: fix.file.clone(),
            above: fix.above.clone(),
            below: fix.below.clone(),
        }),
    };
}

fn has_library_file(game_root: &Path, mod_id: &str, file: &str) -> bool
{
    let source = state_directory(game_root)
        .join("library")
        .join(mod_id)
        .join("source");
    return collect_files_recursive(&source)
        .map(|files| {
            files.iter().any(|path| {
                path.file_name()
                    .and_then(OsStr::to_str)
                    .map(|name| name.eq_ignore_ascii_case(file))
                    .unwrap_or(false)
            })
        })
        .unwrap_or(false);
}

fn has_profile_file_ignore(game_root: &Path, profile_name: &str, file: &str) -> bool
{
    let entries = profile_ignore_entries(game_root, profile_name);
    return crate::planning::should_skip_file(&entries, Path::new(file));
}

/// Every `IgnoreFiles` entry ModLoader applies to the profile, matched the way
/// ModLoader matches them (globs against the name or mod-relative path): the
/// profile's own list, which a run writes into the ini, and the ini's entries.
fn profile_ignore_entries(game_root: &Path, profile_name: &str) -> Vec<String>
{
    let profile_path = state_directory(game_root)
        .join("profiles")
        .join(format!("{profile_name}.json"));
    let mut entries: Vec<String> = read_profile_json(&profile_path)
        .ok()
        .and_then(|profile| profile.extra.get("ignore_files").cloned())
        .and_then(|value| value.as_array().cloned())
        .unwrap_or_default()
        .iter()
        .filter_map(serde_json::Value::as_str)
        .map(str::to_string)
        .collect();
    let ini = read_capped(
        &game_root.join("modloader").join("modloader.ini"),
        MAX_CONTROL_FILE_BYTES,
    )
    .unwrap_or_default();
    let ini_entries = modloader_ini_ignore_entries(&ini, profile_name);
    entries.extend(ini_entries);
    return entries;
}

/// The entries ModLoader itself ignores for this profile: the `IgnoreFiles`
/// of the manager's profile and of the user's active profile it inherits. A
/// mention anywhere else in the ini ignores nothing.
fn modloader_ini_ignore_entries(ini: &str, profile_name: &str) -> Vec<String>
{
    let headers = [
        crate::planning::modloader_managed_profile_name(profile_name),
        crate::planning::modloader_active_profile(ini),
    ]
    .map(|profile| format!("[Profiles.{profile}.IgnoreFiles]"));
    let mut entries: Vec<String> = Vec::new();
    let mut in_section = false;
    for raw in ini.lines()
    {
        let line = raw.split(';').next().unwrap_or("").trim();
        if line.starts_with('[') && line.ends_with(']')
        {
            in_section = headers.iter().any(|header| header.eq_ignore_ascii_case(line));
            continue;
        }
        if in_section && !line.is_empty()
        {
            entries.push(line.to_string());
        }
    }
    return entries;
}

/// GTA IV hazards visible from content alone: a mod-provided `commandline.txt`
/// (replaces the player's launch flags), a replaced `GTAIV.exe` (version swap),
/// and whole-file `update.rpf` replacements (no merge with loose overlays).
/// Whether a run of the profile puts `name` in one of `folders` (relative to
/// the game root, `""` for the root itself). A loader imported as a mod is
/// there while the game runs, though cleanup removes it between runs. A
/// loader proxy is never copied by a run, so it counts only on disk.
pub(crate) fn is_deployed_by_run(targets: &BTreeSet<String>, folders: &[&str], name: &str) -> bool
{
    if is_runtime_layer_file(Path::new(name))
    {
        return false;
    }
    let name = name.to_ascii_lowercase();
    return folders.iter().any(|folder| {
        let target = if folder.is_empty()
        {
            name.clone()
        }
        else
        {
            format!("{folder}/{name}")
        };
        return targets.contains(&target);
    });
}

/// Paths provided both in the base tree and under `update/`, where GTA IV's
/// overlay makes the `update/` copy win at runtime. Returns the winning paths.
fn layered_overlay_conflicts(targets: &BTreeSet<String>) -> Vec<String>
{
    let mut conflicts = Vec::new();
    for target in targets
    {
        if let Some(rest) = target.strip_prefix("update/")
            && targets.contains(rest)
        {
            conflicts.push(format!("update/{rest}"));
        }
    }
    conflicts.sort();
    conflicts.dedup();
    return conflicts;
}

/// Whether distinct entries of `ids` can be assigned to every token (in
/// order) such that `accept` holds for the assignment. Rules have a couple of
/// tokens, so a small backtracking search suffices.
fn has_distinct_assignment(
    tokens: &[String],
    ids: &[&String],
    assigned: &mut Vec<usize>,
    // callers pass different closures, so the callback is type-erased on purpose to keep one call signature
    accept: &dyn Fn(&[usize]) -> bool,
) -> bool
{
    let Some((token, rest)) = tokens.split_first() else {
        return accept(assigned);
    };
    for (index, id) in ids.iter().enumerate()
    {
        if assigned.contains(&index) || !is_id_match(id, token)
        {
            continue;
        }
        assigned.push(index);
        let found = has_distinct_assignment(rest, ids, assigned, accept);
        assigned.pop();
        if found
        {
            return true;
        }
    }
    return false;
}
