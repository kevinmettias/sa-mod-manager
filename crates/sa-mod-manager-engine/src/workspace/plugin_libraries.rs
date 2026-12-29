//! The libraries that a plugin needs before Windows loads it. When one of them
//! is missing the plugin is skipped, and neither its loader nor the game says a
//! word: its mod is on, its files are in place, and nothing happens.

use super::engine_inspect::{u16_at, u32_at};
use super::run_plan::RunPlanPlacement;
use crate::prelude::{BTreeSet, MAX_CONTROL_FILE_BYTES, Path, PathBuf, env, fs};

const PE_HEADER_OFFSET_AT: usize = 0x3c;
const SECTION_COUNT_AT: usize = 6;
const OPTIONAL_SIZE_AT: usize = 20;
const OPTIONAL_AT: usize = 24;
const PE32_MAGIC: u16 = 0x10b;
const PE32_PLUS_MAGIC: u16 = 0x20b;
/// Where the import directory is, from the beginning of the optional header.
const PE32_IMPORTS_AT: usize = 104;
const PE32_PLUS_IMPORTS_AT: usize = 120;
const SECTION_BYTES: usize = 40;
const IMPORT_BYTES: usize = 20;
/// The name of the library within its import.
const IMPORT_NAME_AT: usize = 12;
/// More than any plugin has: a damaged file must not be read forever.
const MOST_IMPORTS: usize = 512;
const LONGEST_NAME: usize = 260;

/// The names of Windows' own interfaces, which are no files.
const INTERFACE_PREFIXES: [&str; 2] = ["api-ms-win-", "ext-ms-"];
/// Visual C++ 2005 and 2008: how the names of their libraries end, and what the folders that have them are called.
const SIDE_BY_SIDE: [(&str, &str); 2] = [("80", "_microsoft.vc80."), ("90", "_microsoft.vc90.")];

/// A plugin that a run brings and that does not start.
pub(crate) struct SilentPlugin
{
    pub(crate) name: String,
    /// Where the run puts it, from the game folder on.
    pub(crate) place: String,
    pub(crate) mod_id: String,
    pub(crate) missing: Vec<String>,
}

impl SilentPlugin
{
    /// `bass.dll`, or `bass.dll and ogg.dll`.
    pub(crate) fn missing_in_words(&self) -> String
    {
        return match self.missing.split_last()
        {
            Some((last, others)) if !others.is_empty() => format!("{} and {last}", others.join(", ")),
            Some((last, _)) => last.clone(),
            None => String::new(),
        };
    }
}

/// What a program file asks Windows for before it runs.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Needs
{
    pub(crate) is_64_bit: bool,
    pub(crate) libraries: Vec<String>,
}

/// The plugins of a run that need a library which is neither in the game folder
/// nor brought by the run nor part of Windows.
pub(crate) fn plugins_without_libraries(game_root: &Path, placements: &[RunPlanPlacement]) -> Vec<SilentPlugin>
{
    let Some(windows) = WindowsFolders::of_this_computer() else
    {
        return Vec::new();
    };
    return plugins_missing(game_root, placements, |library, is_64_bit| return windows.has(library, is_64_bit));
}

fn plugins_missing(game_root: &Path, placements: &[RunPlanPlacement], is_in_windows: impl Fn(&str, bool) -> bool) -> Vec<SilentPlugin>
{
    let name_of = |path: &Path| return path.file_name().map(|name| return name.to_string_lossy().to_string()).unwrap_or_default();
    let brought: BTreeSet<String> = placements.iter().map(|placement| return name_of(&placement.destination).to_lowercase()).collect();
    let mut silent = Vec::new();
    for placement in placements
    {
        let name = name_of(&placement.destination);
        if !crate::parsing::component_rule_matches_role(&name.to_lowercase(), "plugin")
        {
            continue;
        }
        let Some(needs) = needs_of(&placement.source) else
        {
            continue;
        };
        let beside = placement.destination.parent().unwrap_or(game_root);
        let is_there = |library: &String| {
            return brought.contains(&library.to_lowercase())
                || game_root.join(library).is_file()
                || beside.join(library).is_file()
                || is_in_windows(library, needs.is_64_bit);
        };
        let missing: Vec<String> = needs.libraries.iter().filter(|library| return !is_there(library)).cloned().collect();
        if missing.is_empty()
        {
            continue;
        }
        let place = placement.destination.strip_prefix(game_root).unwrap_or(&placement.destination);
        silent.push(SilentPlugin { name, place: place.to_string_lossy().replace('\\', "/"), mod_id: placement.mod_id.clone(), missing });
    }
    return silent;
}

/// Where Windows looks for a library besides the folder of the game.
pub(crate) struct WindowsFolders
{
    root: PathBuf,
    /// The folders that programs added to the search.
    searched: Vec<PathBuf>,
}

impl WindowsFolders
{
    /// Nothing on another system, where this cannot be told.
    pub(crate) fn of_this_computer() -> Option<Self>
    {
        let root = PathBuf::from(env::var_os("SystemRoot")?);
        let searched = env::var_os("PATH").map(|path| return env::split_paths(&path).collect()).unwrap_or_default();
        return root.join("System32").is_dir().then_some(Self { root, searched });
    }

    /// Whether a file belongs to Windows itself.
    pub(crate) fn is_of_windows(&self, file: &Path) -> bool
    {
        let lower = |path: &Path| return path.to_string_lossy().to_lowercase();
        return Path::new(&lower(file)).starts_with(lower(&self.root));
    }

    /// Whether a side-by-side folder has the library. A program asks for these in a note of its own, and Windows then
    /// takes them from there and from nowhere else.
    fn has_side_by_side(&self, lower: &str, is_64_bit: bool) -> bool
    {
        let stem = lower.strip_suffix(".dll").unwrap_or(lower);
        // The one for texts of all languages has a letter more.
        let stem = stem.strip_suffix('u').unwrap_or(stem);
        let Some((_, folder)) = SIDE_BY_SIDE.iter().find(|(end, _)| return stem.ends_with(end)) else
        {
            return false;
        };
        let begins = format!("{}{folder}", if is_64_bit { "amd64" } else { "x86" });
        let Ok(folders) = fs::read_dir(self.root.join("WinSxS")) else
        {
            return false;
        };
        return folders.filter_map(Result::ok).any(|entry| return entry.file_name().to_string_lossy().to_lowercase().starts_with(&begins) && entry.path().join(lower).is_file());
    }

    pub(crate) fn has(&self, library: &str, is_64_bit: bool) -> bool
    {
        let lower = library.to_lowercase();
        if INTERFACE_PREFIXES.iter().any(|prefix| return lower.starts_with(prefix))
        {
            return true;
        }
        // A 64-bit Windows keeps the libraries of 32-bit programs apart.
        let for_32_bit = self.root.join("SysWOW64");
        let system = if !is_64_bit && for_32_bit.is_dir() { for_32_bit } else { self.root.join("System32") };
        return [&system, &self.root].into_iter().chain(&self.searched).any(|folder| return folder.join(library).is_file())
            || self.has_side_by_side(&lower, is_64_bit);
    }
}

fn needs_of(plugin: &Path) -> Option<Needs>
{
    let is_readable = fs::metadata(plugin).is_ok_and(|file| return file.len() <= MAX_CONTROL_FILE_BYTES);
    return if is_readable { needs_in(&fs::read(plugin).ok()?) } else { None };
}

/// Read the import table of a program file; nothing for any other file.
pub(crate) fn needs_in(bytes: &[u8]) -> Option<Needs>
{
    let header = offset_at(bytes, PE_HEADER_OFFSET_AT)?;
    if bytes.get(header..header.checked_add(4)?)? != b"PE\0\0"
    {
        return None;
    }
    let sections = usize::from(u16_at(bytes, header.checked_add(SECTION_COUNT_AT)?)?);
    let optional = header.checked_add(OPTIONAL_AT)?;
    let table = optional.checked_add(usize::from(u16_at(bytes, header.checked_add(OPTIONAL_SIZE_AT)?)?))?;
    let (is_64_bit, imports_at) = match u16_at(bytes, optional)?
    {
        PE32_MAGIC => (false, PE32_IMPORTS_AT),
        PE32_PLUS_MAGIC => (true, PE32_PLUS_IMPORTS_AT),
        _ => return None,
    };
    let in_file = |address: usize| -> Option<usize> {
        return (0..sections).find_map(|index| {
            let section = table.checked_add(index.checked_mul(SECTION_BYTES)?)?;
            let field = |at: usize| return offset_at(bytes, section.checked_add(at)?);
            let (size, start, raw_size, raw_start) = (field(8)?, field(12)?, field(16)?, field(20)?);
            let within = address.checked_sub(start)?;
            return if within < size.max(raw_size) { raw_start.checked_add(within) } else { None };
        });
    };
    let mut libraries = Vec::new();
    let imports = offset_at(bytes, optional.checked_add(imports_at)?)?;
    let Some(first) = in_file(imports).filter(|_| return imports != 0) else
    {
        return Some(Needs { is_64_bit, libraries });
    };
    for index in 0..MOST_IMPORTS
    {
        let import = first.checked_add(index.checked_mul(IMPORT_BYTES)?)?;
        let name = offset_at(bytes, import.checked_add(IMPORT_NAME_AT)?)?;
        if name == 0
        {
            break;
        }
        let start = in_file(name)?;
        let letters = bytes.get(start..)?.iter().take(LONGEST_NAME).take_while(|letter| return **letter != 0);
        libraries.push(letters.map(|letter| return char::from(*letter)).collect());
    }
    return Some(Needs { is_64_bit, libraries });
}

fn offset_at(bytes: &[u8], at: usize) -> Option<usize>
{
    return usize::try_from(u32_at(bytes, at)?).ok();
}

#[cfg(test)]
pub(crate) mod tests
{
    use super::*;
    use crate::prelude::FixtureValue;

    /// A 32-bit library with one section, which asks for up to two libraries.
    pub(crate) fn program_that_needs(libraries: &[&str]) -> Vec<u8>
    {
        const HEADER: usize = 0x40;
        const SECTION: usize = HEADER + OPTIONAL_AT + 224;
        /// Where the name is told, where it is in the file, and its address.
        const NAMES: [[usize; 3]; 2] = [[0x20c, 0x300, 0x1100], [0x220, 0x320, 0x1120]];
        let mut bytes = vec![0_u8; 0x600];
        let mut put = |at: usize, value: &[u8]| {
            for (place, byte) in bytes.iter_mut().skip(at).zip(value)
            {
                *place = *byte;
            }
        };
        let word = |value: usize| return u32::try_from(value).fixture("a small number").to_le_bytes();
        put(PE_HEADER_OFFSET_AT, &word(HEADER));
        put(HEADER, b"PE\0\0");
        put(HEADER + SECTION_COUNT_AT, &1_u16.to_le_bytes());
        put(HEADER + OPTIONAL_SIZE_AT, &224_u16.to_le_bytes());
        put(HEADER + OPTIONAL_AT, &PE32_MAGIC.to_le_bytes());
        put(HEADER + OPTIONAL_AT + PE32_IMPORTS_AT, &word(0x1000));
        for (at, value) in [(SECTION + 8, 0x400), (SECTION + 12, 0x1000), (SECTION + 16, 0x400), (SECTION + 20, 0x200)]
        {
            put(at, &word(value));
        }
        for (library, [told, name, address]) in libraries.iter().zip(NAMES)
        {
            put(told, &word(address));
            put(name, library.as_bytes());
        }
        return bytes;
    }

    #[test]
    fn a_program_says_which_libraries_it_needs()
    {
        let needs = needs_in(&program_that_needs(&["bass.dll", "KERNEL32.dll"]));
        assert_eq!(needs, Some(Needs { is_64_bit: false, libraries: vec!["bass.dll".to_string(), "KERNEL32.dll".to_string()] }));
        assert_eq!(needs_in(b"a text that somebody named .asi"), None);
        assert_eq!(needs_in(program_that_needs(&["bass.dll"]).get(..0x210).unwrap_or_default()), None, "a file that is cut off");
    }

    /// Many old plugins need these, and a warning that they will not start would be wrong.
    #[test]
    fn the_libraries_of_visual_c_2005_and_2008_are_found_where_windows_keeps_them()
    {
        let root = crate::test_support::test_fixture_root("side-by-side");
        let folder = root.join("WinSxS").join("x86_microsoft.vc90.crt_1fc8b3b9a1e18e3b_9.0.30729.9635_none_508ff82ebcbafee0");
        fs::create_dir_all(&folder).fixture("create the folder");
        fs::create_dir_all(root.join("System32")).fixture("create the folder of the system");
        fs::write(folder.join("msvcr90.dll"), b"").fixture("write the library");
        let windows = WindowsFolders { root: root.clone(), searched: Vec::new() };
        assert!(windows.has("MSVCR90.dll", false));
        assert!(!windows.has("MSVCR90.dll", true), "it is there for programs of 32 bits only");
        assert!(!windows.has("MSVCP90.dll", false) && !windows.has("MSVCR80.dll", false) && !windows.has("bass.dll", false));
        assert!(windows.is_of_windows(&root.join("system32").join("KERNEL32.DLL")) && !windows.is_of_windows(Path::new("game/bass.dll")));
        fs::remove_dir_all(&root).fixture("remove the folders");
    }

    #[test]
    fn a_plugin_is_silent_only_while_nothing_has_its_library()
    {
        let game = crate::test_support::test_fixture_root("silent-plugin");
        let library = game.join("library");
        fs::create_dir_all(&library).fixture("create the library");
        fs::write(library.join("CLEO.asi"), program_that_needs(&["bass.dll", "KERNEL32.dll"])).fixture("write the plugin");
        fs::write(library.join("bass.dll"), program_that_needs(&[])).fixture("write its library");
        let placed = |file: &str| return RunPlanPlacement {
            mod_id: "essentials".to_string(),
            root: library.join(file),
            source: library.join(file),
            destination: game.join(file),
        };
        let silent = |placements: &[RunPlanPlacement]| {
            let plugins = plugins_missing(&game, placements, |library, _| return library == "KERNEL32.dll");
            return plugins.into_iter().map(|plugin| return (plugin.place.clone(), plugin.missing_in_words())).collect::<Vec<_>>();
        };
        assert_eq!(silent(&[placed("CLEO.asi")]), [("CLEO.asi".to_string(), "bass.dll".to_string())]);
        assert!(silent(&[placed("CLEO.asi"), placed("bass.dll")]).is_empty(), "the run brings it");
        fs::write(game.join("BASS.dll"), b"").fixture("install the library");
        assert!(silent(&[placed("CLEO.asi")]).is_empty(), "it is in the game folder");
        fs::remove_dir_all(&game).fixture("remove the game");
    }
}
