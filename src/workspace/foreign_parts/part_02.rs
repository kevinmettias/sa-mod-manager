/// Parse Fluffy Manager's `installed.ini`: `[Section]` per mod, `ModName`,
/// `installtype` and repeated `file=` lines. Unknown keys are ignored so a
/// newer manager version still reads. A UTF-8 BOM is dropped: it would
/// otherwise attach itself to the first section header.
pub(crate) fn parse_installed_ini(text: &str) -> Vec<ForeignInstalledMod>
{
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut mods: Vec<ForeignInstalledMod> = Vec::new();
    let mut current: Option<ForeignInstalledMod> = None;
    for raw in text.lines()
    {
        let line = raw.trim();
        if is_foreign_comment_or_blank(line)
        {
            continue;
        }
        if let Some(section) = line.strip_prefix('[').and_then(|rest| rest.strip_suffix(']'))
        {
            if let Some(finished) = current.take()
            {
                mods.push(finished);
            }
            current = Some(ForeignInstalledMod {
                section: section.trim().to_string(),
                name: None,
                install_type: None,
                files: Vec::new(),
            });
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let Some(active) = current.as_mut() else {
            continue;
        };
        let value = value.trim();
        match key.trim().to_ascii_lowercase().as_str()
        {
            "modname" => active.name = Some(value.to_string()),
            "installtype" => active.install_type = Some(value.to_string()),
            "file" if !value.is_empty() => active.files.push(value.to_string()),
            _ => {}
        }
    }
    if let Some(finished) = current
    {
        mods.push(finished);
    }
    return mods;
}

/// Read and parse a Fluffy Manager `installed.ini`. It is another program's
/// file, read in whatever encoding it was saved in (UTF-8, UTF-16 with a byte
/// order mark, or the Windows code page), not as one of our UTF-8 control
/// files. A Mod Organizer modlist is refused with the command that does read
/// it: parsing it as an ini would otherwise yield an empty, silently wrong
/// state.
pub(crate) fn read_installed_ini(path: &Path) -> Result<Vec<ForeignInstalledMod>, AppError>
{
    let (text, _encoding) =
        crate::prelude::read_text_any_encoding_capped(path, crate::prelude::MAX_CONTROL_FILE_BYTES)?;
    let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
    if is_mod_organizer_list_shaped(text)
    {
        return Err(AppError::Usage(format!(
            "`{}` is a Mod Organizer 2 modlist, not Fluffy Manager's installed.ini; import it with `load-order <profile> --import-list \"{}\" --mo2 --apply-activation`",
            path.display(),
            path.display()
        )));
    }
    return Ok(parse_installed_ini(text));
}

/// A Mod Organizer 2 `modlist.txt` is recognizable by its first content line:
/// a `#` header comment is followed by `+`, `-` or `*` entries. Fluffy's
/// `installed.ini` always begins with a `[Section]` header instead.
fn is_mod_organizer_list_shaped(text: &str) -> bool
{
    for line in text.lines()
    {
        let line = line.trim();
        if is_foreign_comment_or_blank(line)
        {
            continue;
        }
        return line.starts_with('+') || line.starts_with('-') || line.starts_with('*');
    }
    return false;
}

/// Compare an `installed.ini` with the plan targets of a profile. `None` for
/// the plan (no profile given) reports every installed file as only-installed.
pub(crate) fn diff_foreign_state(
    installed_path: &Path,
    game_root: Option<&Path>,
    profile: Option<&str>,
) -> Result<ForeignStateDiff, AppError>
{
    let installed = read_installed_ini(installed_path)?;
    let installed_files: BTreeMap<String, String> = installed
        .iter()
        .flat_map(|installed| installed.files.iter())
        .map(|file| {
            let normalized = file.replace('\\', "/");
            (normalized.to_ascii_lowercase(), normalized)
        })
        .collect();
    let mut plan_targets: BTreeMap<String, String> = BTreeMap::new();
    if let (Some(game_root), Some(profile)) = (game_root, profile)
    {
        let mods = crate::workspace::compose::profile_mods(game_root, profile)?;
        let index = crate::planning::build_content_index(&mods);
        for entry in &index.entries
        {
            plan_targets.insert(entry.target.to_ascii_lowercase(), entry.target.clone());
        }
    }
    let only_installed = installed_files
        .iter()
        .filter(|(key, _)| !plan_targets.contains_key(*key))
        .map(|(_, display)| display.clone())
        .collect();
    let only_plan = plan_targets
        .iter()
        .filter(|(key, _)| !installed_files.contains_key(*key))
        .map(|(_, display)| display.clone())
        .collect();
    return Ok(ForeignStateDiff {
        profile: profile.unwrap_or_default().to_string(),
        installed_files: installed_files.len(),
        plan_targets: plan_targets.len(),
        only_installed,
        only_plan,
    });
}

/// Differences between a foreign manager's installed file set and what a
/// profile's plan would write: what a switch would drop and what it would add.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct ForeignStateDiff
{
    pub(crate) profile: String,
    pub(crate) installed_files: usize,
    pub(crate) plan_targets: usize,
    /// Installed by the other manager but not written by our plan.
    pub(crate) only_installed: Vec<String>,
    /// Written by our plan but not installed by the other manager.
    pub(crate) only_plan: Vec<String>,
}

fn is_foreign_comment_or_blank(line: &str) -> bool
{
    return line.is_empty() || line.starts_with(';') || line.starts_with('#');
}
