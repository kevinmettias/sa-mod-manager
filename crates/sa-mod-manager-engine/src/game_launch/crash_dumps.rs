//! Windows Error Reporting's dump settings for a game's programs: a full memory dump of each crash, in the manager's own folder, so a crash can be read from the game's state at that moment.
//!
//! Without them Windows writes, at most, a small dump into a folder every
//! program shares: it holds the faulting thread, not the game's data, and the
//! folder keeps ten dumps of any program, so other programs' crashes push a
//! game's out. Windows reads per-program settings only from the machine-wide
//! part of the registry, so turning them on asks for administrator rights once;
//! reading them needs none.

use crate::prelude::{AppError, Path, PathBuf, Serialize, Tool};

const LOCAL_DUMPS_KEY: &str = r"HKLM\SOFTWARE\Microsoft\Windows\Windows Error Reporting\LocalDumps";
const LOCAL_DUMPS_REG_PATH: &str = r"HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\Windows Error Reporting\LocalDumps";
/// `DumpType` 2: the whole memory of the process.
const FULL_MEMORY: u32 = 2;
/// How many dumps Windows keeps in the folder; one of a game can be gigabytes.
const DUMPS_KEPT: u32 = 3;

/// The folder the manager has Windows write its games' crash dumps into.
pub fn crash_dump_folder() -> PathBuf
{
    let base = std::env::var_os("LOCALAPPDATA").map_or_else(std::env::temp_dir, PathBuf::from);
    return base.join("sa-mod-manager").join("crash-dumps");
}

/// The folder Windows writes every program's crash dumps into by default.
pub fn shared_crash_dump_folder() -> Option<PathBuf>
{
    return std::env::var_os("LOCALAPPDATA").map(|base| PathBuf::from(base).join("CrashDumps"));
}

/// What Windows is set to do when one of the game's programs crashes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct CrashDumpSetting
{
    pub program: String,
    /// The folder Windows writes this program's dumps into, when it is set.
    pub folder: Option<String>,
    pub full_memory: bool,
    pub kept: Option<u32>,
}

impl CrashDumpSetting
{
    /// Whether a crash of this program leaves a full dump in the manager's folder.
    pub fn is_ready(&self) -> bool
    {
        let ours = crash_dump_folder();
        return self.full_memory
            && self.folder.as_deref().is_some_and(|folder| Path::new(folder) == ours.as_path());
    }
}

/// The game's programs: what its variants start, the programs that are the
/// game itself, and those that hand over to a store launcher. Lowercase,
/// without repeats.
pub fn game_program_names(game_root: &Path) -> Vec<String>
{
    let context = crate::game::GameContext::resolve(game_root);
    let mut names: Vec<String> = Vec::new();
    if let Some(install) = context.install.as_ref()
    {
        for variant in &install.variants
        {
            names.extend(variant.executables.iter().cloned());
        }
    }
    if let Some(spec) = context.launch_spec()
    {
        names.extend(spec.direct_programs);
        names.extend(spec.platform_launcher_games);
    }
    let mut lowered: Vec<String> = names.into_iter().map(|name| name.to_ascii_lowercase()).collect();
    lowered.sort();
    lowered.dedup();
    return lowered;
}

/// What Windows is set to do for each of the game's programs.
pub fn crash_dump_settings(game_root: &Path) -> Vec<CrashDumpSetting>
{
    return game_program_names(game_root).into_iter().map(|program| read_setting(&program)).collect();
}

/// Have Windows write a full dump of each of the game's programs that crashes
/// into [`crash_dump_folder`], keeping the newest three. Asks for
/// administrator rights (one UAC prompt) unless the setting is already in
/// place.
pub fn enable_crash_dumps(game_root: &Path) -> Result<Vec<CrashDumpSetting>, AppError>
{
    let programs = game_program_names(game_root);
    if programs.is_empty()
    {
        return Err(AppError::Usage(format!("no game package names the programs of {}", game_root.display())));
    }
    let settings = crash_dump_settings(game_root);
    if settings.iter().all(CrashDumpSetting::is_ready)
    {
        return Ok(settings);
    }
    let folder = crash_dump_folder();
    std::fs::create_dir_all(&folder)?;
    let mut text = String::from("Windows Registry Editor Version 5.00\r\n");
    for program in &programs
    {
        text.push_str(&format!(
            "\r\n[{LOCAL_DUMPS_REG_PATH}\\{program}]\r\n\"DumpFolder\"=\"{}\"\r\n\"DumpType\"=dword:{FULL_MEMORY:08x}\r\n\"DumpCount\"=dword:{DUMPS_KEPT:08x}\r\n",
            folder.display().to_string().replace('\\', "\\\\")
        ));
    }
    import_elevated(&text)?;
    let settings = crash_dump_settings(game_root);
    if let Some(missing) = settings.iter().find(|setting| !setting.is_ready())
    {
        return Err(AppError::Usage(format!(
            "Windows did not take the crash dump setting for {}; was the administrator prompt declined?",
            missing.program
        )));
    }
    return Ok(settings);
}

/// Remove the game's programs' dump settings, so their crashes go back to
/// Windows' default. Asks for administrator rights once when any is set.
pub fn disable_crash_dumps(game_root: &Path) -> Result<Vec<CrashDumpSetting>, AppError>
{
    let set: Vec<String> = crash_dump_settings(game_root)
        .into_iter()
        .filter(|setting| setting.folder.is_some() || setting.kept.is_some() || setting.full_memory)
        .map(|setting| setting.program)
        .collect();
    if !set.is_empty()
    {
        let mut text = String::from("Windows Registry Editor Version 5.00\r\n");
        for program in &set
        {
            text.push_str(&format!("\r\n[-{LOCAL_DUMPS_REG_PATH}\\{program}]\r\n"));
        }
        import_elevated(&text)?;
    }
    return Ok(crash_dump_settings(game_root));
}

/// Read one program's setting; an unreadable key reads as unset.
fn read_setting(program: &str) -> CrashDumpSetting
{
    let output = Tool::new("reg").arg("query").arg(format!("{LOCAL_DUMPS_KEY}\\{program}")).output();
    let text = output.map(|output| String::from_utf8_lossy(&output.stdout).to_string()).unwrap_or_default();
    return parse_setting(program, &text);
}

/// A program's setting from `reg query` output.
fn parse_setting(program: &str, text: &str) -> CrashDumpSetting
{
    let mut setting = CrashDumpSetting { program: program.to_string(), folder: None, full_memory: false, kept: None };
    for line in text.lines()
    {
        let mut parts = line.split_whitespace();
        let (Some(name), Some(kind)) = (parts.next(), parts.next()) else
        {
            continue;
        };
        let Some((_, value)) = line.split_once(kind) else
        {
            continue;
        };
        let value = value.trim();
        if value.is_empty()
        {
            continue;
        }
        match name
        {
            "DumpFolder" => setting.folder = Some(expand_environment(value)),
            "DumpType" => setting.full_memory = parse_dword(value) == Some(FULL_MEMORY),
            "DumpCount" => setting.kept = parse_dword(value),
            _ => {}
        }
    }
    return setting;
}

fn parse_dword(text: &str) -> Option<u32>
{
    return u32::from_str_radix(text.trim().trim_start_matches("0x"), 16).ok();
}

/// `%NAME%` replaced by the environment variable's value, as Windows does for
/// an expandable registry string.
pub(crate) fn expand_environment(text: &str) -> String
{
    let mut expanded = String::new();
    let mut rest = text;
    while let Some((before, after)) = rest.split_once('%')
    {
        let Some((name, remainder)) = after.split_once('%') else
        {
            break;
        };
        expanded.push_str(before);
        match std::env::var(name)
        {
            Ok(value) => expanded.push_str(&value),
            Err(_) => expanded.push_str(&format!("%{name}%")),
        }
        rest = remainder;
    }
    expanded.push_str(rest);
    return expanded;
}

/// Import a registry file with administrator rights: one UAC prompt. The file
/// is written as Windows' registry editor writes it, UTF-16 with a byte-order
/// mark, and removed afterwards.
fn import_elevated(text: &str) -> Result<(), AppError>
{
    let path = std::env::temp_dir().join(format!("sa-mod-manager-crash-dumps-{}.reg", std::process::id()));
    let mut bytes = vec![0xFF, 0xFE];
    for unit in text.encode_utf16()
    {
        bytes.extend_from_slice(&unit.to_le_bytes());
    }
    std::fs::write(&path, bytes)?;
    let quoted = path.display().to_string().replace('\'', "''");
    let script = format!(
        "$p = Start-Process -FilePath reg.exe -ArgumentList 'import','\"{quoted}\"' -Verb RunAs -Wait -PassThru -WindowStyle Hidden; exit $p.ExitCode"
    );
    let result = Tool::new("powershell").arg("-NoProfile").arg("-NonInteractive").arg("-Command").arg(script).output();
    // The file held only the settings just applied.
    let _ = std::fs::remove_file(&path);
    let output = result?;
    if !output.status.success()
    {
        let detail = String::from_utf8_lossy(&output.stderr);
        return Err(AppError::Usage(format!(
            "the registry change needs administrator rights and was not made: {}",
            detail.lines().find(|line| !line.trim().is_empty()).unwrap_or("the prompt was declined").trim()
        )));
    }
    return Ok(());
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn a_full_dump_into_the_managers_folder_is_ready_and_windows_default_is_not()
    {
        let folder = crash_dump_folder().display().to_string();
        let set = format!(
            "\r\nHKEY_LOCAL_MACHINE\\SOFTWARE\\Microsoft\\Windows\\Windows Error Reporting\\LocalDumps\\skylark.exe\r\n    DumpFolder    REG_EXPAND_SZ    {folder}\r\n    DumpType    REG_DWORD    0x2\r\n    DumpCount    REG_DWORD    0x3\r\n"
        );
        let setting = parse_setting("skylark.exe", &set);
        assert_eq!(setting.folder.as_deref(), Some(folder.as_str()));
        assert_eq!(setting.kept, Some(3));
        assert!(setting.is_ready());

        let unset = parse_setting("skylark.exe", "ERROR: The system was unable to find the specified registry key or value.");
        assert!(!unset.is_ready());
        assert_eq!(unset.folder, None);
    }

    #[test]
    fn a_folder_written_with_variables_reads_as_the_folder_they_name()
    {
        let expanded = expand_environment("%SA_MOD_MANAGER_TEST_UNSET_VARIABLE%\\dumps");
        assert_eq!(expanded, "%SA_MOD_MANAGER_TEST_UNSET_VARIABLE%\\dumps");
        let home = std::env::var("PATH").unwrap_or_default();
        assert_eq!(expand_environment("%PATH%"), home);
    }
}
