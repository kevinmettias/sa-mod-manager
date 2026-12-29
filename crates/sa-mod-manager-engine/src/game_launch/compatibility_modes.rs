//! The compatibility modes that Windows runs the programs of a game in. Windows sets one by itself after a program
//! crashed in a way that it knows, and says nothing: a part of it then stands between the game and Windows at every
//! start. Together with an overlay that does the same, the two can call each other until the game crashes.

use super::crash_dumps::game_program_names;
use crate::prelude::*;

/// Where Windows keeps them for one person. Those for everybody stand at the same place of `HKLM`.
const OF_PERSON: &str = r"HKCU\Software\Microsoft\Windows NT\CurrentVersion\AppCompatFlags\Layers";
const OF_EVERYBODY: &str = r"HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\AppCompatFlags\Layers";
/// The sign before a mode that Windows chose by itself.
const BY_WINDOWS: &str = "$";
/// Other signs, which stand alone as well.
const SIGNS: [&str; 4] = ["~", "#", "!", "$"];
/// These say how the picture is scaled or who runs the program. They put nothing between it and Windows.
const HARMLESS: [&str; 8] = ["HIGHDPIAWARE", "DPIUNAWARE", "GDIDPISCALING", "PERPROCESSSYSTEMDPIFORCEOFF", "PERPROCESSSYSTEMDPIFORCEON", "DISABLEDXMAXIMIZEDWINDOWEDMODE", "RUNASADMIN", "RUNASINVOKER"];
/// Those that a person can choose in the properties of a program. They stay, also when Windows added one of its own.
const BY_HAND: [&str; 16] = [
    "WIN95", "WIN98", "WIN2000", "WINXPSP2", "WINXPSP3", "VISTARTM", "VISTASP1", "VISTASP2", "WIN7RTM", "WIN8RTM", "256COLOR", "16BITCOLOR", "640X480", "DISABLETHEMES", "DISABLEDWM", "TRANSFORMLEGACYCOLORMANAGED",
];
/// What was taken away, to put it back.
const TAKEN_FILE: &str = "compatibility-modes.json";

/// The compatibility modes of one program.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompatibilityMode
{
    pub program: PathBuf,
    /// Their names, without those that only say how the picture is scaled.
    pub modes: Vec<String>,
    /// Windows chose them, and nobody in the properties of the program.
    pub is_by_windows: bool,
    /// They hold for everybody who uses the computer. To take them away needs the rights of an administrator.
    pub is_for_everybody: bool,
    /// The whole entry, as it stands there.
    pub entry: String,
}

impl CompatibilityMode
{
    /// Nothing for an entry that has no compatibility mode in it.
    fn of(program: &Path, entry: &str, is_for_everybody: bool) -> Option<Self>
    {
        let words: Vec<&str> = entry.split_whitespace().collect();
        let (by_hand, others): (Vec<&str>, Vec<&str>) = words.iter().copied().filter(|word| return !SIGNS.contains(word) && !is_one_of(&HARMLESS, word)).partition(|word| return is_one_of(&BY_HAND, word));
        // The sign is that of the whole entry, so what nobody can choose tells which part of it is of Windows.
        let is_by_windows = words.contains(&BY_WINDOWS) && !others.is_empty();
        let modes = if is_by_windows { others } else { [by_hand, others].concat() };
        return (!modes.is_empty()).then(|| {
            return Self { program: program.to_path_buf(), modes: modes.into_iter().map(str::to_string).collect(), is_by_windows, is_for_everybody, entry: entry.trim().to_string() };
        });
    }

    /// What is left of the entry without what Windows chose. Nothing when nothing is.
    fn entry_without(&self) -> Option<String>
    {
        let left: Vec<&str> = self.entry.split_whitespace().filter(|word| return is_one_of(&HARMLESS, word) || is_one_of(&BY_HAND, word)).collect();
        return (!left.is_empty()).then(|| return format!("~ {}", left.join(" ")));
    }

    /// Who set them, as the end of a sentence.
    #[must_use]
    pub fn who_set_it(&self) -> &'static str
    {
        if self.is_by_windows
        {
            return "Windows chose it by itself";
        }
        let can_be_chosen = self.modes.iter().any(|mode| return is_one_of(&BY_HAND, mode));
        return if can_be_chosen { "it was chosen in the properties of the program" } else { "it cannot be chosen in the properties of the program, so Windows or another program set it" };
    }

    fn key(&self) -> &'static str
    {
        return if self.is_for_everybody { OF_EVERYBODY } else { OF_PERSON };
    }
}

fn is_one_of(known: &[&str], word: &str) -> bool
{
    return known.iter().any(|known| return known.eq_ignore_ascii_case(word));
}

/// The compatibility modes of the programs of a game, in its folder and in the folder that it runs from.
pub fn compatibility_modes(game_root: &Path, runtime_root: &Path) -> Vec<CompatibilityMode>
{
    let homes: BTreeSet<&Path> = [game_root, runtime_root].into();
    let programs: Vec<PathBuf> = homes.iter().flat_map(|home| return game_program_names(game_root).into_iter().map(move |name| return home.join(name))).filter(|program| return program.is_file()).collect();
    if programs.is_empty()
    {
        return Vec::new();
    }
    let found = |key: &str, is_for_everybody: bool| {
        let entries = entries_in(&read_key(key));
        return programs.iter().filter_map(|program| {
            let (_, entry) = entries.iter().find(|(path, _)| return is_same_file(Path::new(path), program))?;
            return CompatibilityMode::of(program, entry, is_for_everybody);
        }).collect::<Vec<_>>();
    };
    return [found(OF_PERSON, false), found(OF_EVERYBODY, true)].concat();
}

/// Take away what Windows chose for a program. How its picture is scaled stays, and so does a mode that a person chose.
/// What stood there is kept, and [`put_back`] writes it again.
///
/// # Errors
/// When a person chose them, when they hold for everybody, which only an administrator can change, or Windows refuses.
pub fn take_away(game_root: &Path, mode: &CompatibilityMode) -> Result<(), AppError>
{
    if !mode.is_by_windows
    {
        return Err(AppError::Usage(format!("the compatibility mode of {} stays: {}", mode.program.display(), mode.who_set_it())));
    }
    if mode.is_for_everybody
    {
        return Err(AppError::Usage(format!("the compatibility mode of {} holds for everybody who uses this computer, so only an administrator can take it away", mode.program.display())));
    }
    // It is kept before it is changed, so that nothing is lost when the change ends half way.
    let mut taken = taken_away(game_root);
    taken.retain(|other| return !is_same_file(&other.program, &mode.program));
    taken.push(mode.clone());
    write_taken(game_root, &taken)?;
    return write_entry(mode.key(), &mode.program, mode.entry_without().as_deref());
}

/// What was taken away from the programs of this game.
pub fn taken_away(game_root: &Path) -> Vec<CompatibilityMode>
{
    return std::fs::read_to_string(state_directory(game_root).join(TAKEN_FILE)).ok().and_then(|text| return serde_json::from_str(&text).ok()).unwrap_or_default();
}

/// Write every entry again that was taken away. Returns the programs.
pub fn put_back(game_root: &Path) -> Result<Vec<PathBuf>, AppError>
{
    let taken = taken_away(game_root);
    for mode in &taken
    {
        write_entry(mode.key(), &mode.program, Some(&mode.entry))?;
    }
    write_taken(game_root, &[])?;
    return Ok(taken.into_iter().map(|mode| return mode.program).collect());
}

fn write_taken(game_root: &Path, taken: &[CompatibilityMode]) -> Result<(), AppError>
{
    let text = serde_json::to_string_pretty(taken).map_err(|why| return AppError::Usage(why.to_string()))?;
    return write_text_atomic(&state_directory(game_root).join(TAKEN_FILE), &text);
}

/// Windows writes a path as it was typed, so the letters can be large or small.
fn is_same_file(one: &Path, other: &Path) -> bool
{
    let plain = |path: &Path| return path.to_string_lossy().replace('/', "\\").to_lowercase();
    return plain(one) == plain(other);
}

/// Everything that stands at a key, as `reg` tells it. Nothing when there is no such key.
fn read_key(key: &str) -> String
{
    return Tool::new("reg").arg("query").arg(key).output().map(|output| return String::from_utf8_lossy(&output.stdout).to_string()).unwrap_or_default();
}

/// The names and texts of a key. A name is a path here, which can have spaces, so the kind between them divides.
fn entries_in(told: &str) -> Vec<(String, String)>
{
    return told.lines().filter_map(|line| {
        let (name, text) = line.split_once("    REG_SZ")?;
        return Some((name.trim().to_string(), text.trim().to_string()));
    }).collect();
}

fn write_entry(key: &str, program: &Path, entry: Option<&str>) -> Result<(), AppError>
{
    let name = program.to_string_lossy().replace('/', "\\");
    let tool = Tool::new("reg");
    let tool = match entry
    {
        Some(entry) => tool.arg("add").arg(key).arg("/v").arg(&name).arg("/t").arg("REG_SZ").arg("/d").arg(entry).arg("/f"),
        None => tool.arg("delete").arg(key).arg("/v").arg(&name).arg("/f"),
    };
    let output = tool.output()?;
    if !output.status.success()
    {
        let why = String::from_utf8_lossy(&output.stderr);
        return Err(AppError::Usage(format!("Windows did not change the compatibility mode of {name}: {}", why.trim())));
    }
    return Ok(());
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn a_mode_that_windows_chose_is_told_and_the_scaling_of_the_picture_is_none()
    {
        let of = |entry: &str| return CompatibilityMode::of(Path::new(r"F:\Games\Skylark.exe"), entry, false);
        let chosen = of("$ IgnoreFreeLibrary<CLEO+> HIGHDPIAWARE                       ").expect("it is one");
        assert_eq!((chosen.modes.clone(), chosen.is_by_windows), (vec!["IgnoreFreeLibrary<CLEO+>".to_string()], true));
        assert_eq!(chosen.entry_without().as_deref(), Some("~ HIGHDPIAWARE"), "the scaling stays");
        let by_hand = of("~ WINXPSP3 RUNASADMIN").expect("it is one");
        assert_eq!((by_hand.modes.clone(), by_hand.is_by_windows), (vec!["WINXPSP3".to_string()], false));
        let both = of("$ WINXPSP3 IgnoreFreeLibrary<CLEO+> HIGHDPIAWARE").expect("it is one");
        assert_eq!((both.modes.clone(), both.is_by_windows), (vec!["IgnoreFreeLibrary<CLEO+>".to_string()], true), "only what nobody can choose is of Windows");
        assert_eq!(both.entry_without().as_deref(), Some("~ WINXPSP3 HIGHDPIAWARE"), "what was chosen by hand stays");
        assert_eq!(of("$ WINXPSP3").map(|mode| return mode.is_by_windows), Some(false));
        let told = |entry: &str| return of(entry).map(|mode| return mode.who_set_it());
        assert!(told("~ WINXPSP3").is_some_and(|told| return told.contains("was chosen in the properties")));
        assert!(told("DWM8And16BitMitigation HIGHDPIAWARE").is_some_and(|told| return told.contains("another program set it")), "nobody can choose this one, and the sign of Windows is not there");
        assert_eq!(of("$ DWM8And16BitMitigation").and_then(|mode| return mode.entry_without()), None, "nothing is left");
        assert!(of("HIGHDPIAWARE").is_none() && of("~ HIGHDPIAWARE RUNASADMIN").is_none() && of("").is_none());
    }

    #[test]
    fn what_windows_tells_is_read_with_the_spaces_of_the_paths()
    {
        let told = "\r\nHKEY_CURRENT_USER\\Software\\Layers\r\n    F:\\My Games\\Sky lark.exe    REG_SZ    $ IgnoreFreeLibrary<CLEO+> HIGHDPIAWARE\r\n    C:\\other.exe    REG_SZ    \r\n    Number    REG_DWORD    0x1\r\n";
        assert_eq!(entries_in(told), [(r"F:\My Games\Sky lark.exe".to_string(), "$ IgnoreFreeLibrary<CLEO+> HIGHDPIAWARE".to_string()), (r"C:\other.exe".to_string(), String::new())]);
        assert!(is_same_file(Path::new(r"F:\My Games\SKY LARK.exe"), Path::new("f:/my games/sky lark.exe")));
    }

    #[test]
    fn what_was_taken_away_is_remembered_and_what_holds_for_everybody_is_left_alone()
    {
        let root = crate::test_support::test_fixture_root("compatibility-modes");
        std::fs::create_dir_all(state_directory(&root)).expect("a folder");
        let mode = CompatibilityMode::of(Path::new(r"F:\Games\Skylark.exe"), "$ One", true).expect("a mode");
        assert!(take_away(&root, &mode).expect_err("only an administrator may").to_string().contains("everybody"));
        assert!(taken_away(&root).is_empty(), "nothing was changed, so nothing is remembered");
        write_taken(&root, std::slice::from_ref(&mode)).expect("written");
        assert_eq!(taken_away(&root), [mode]);
        std::fs::remove_dir_all(&root).expect("the folder goes away");
    }
}
