//! What is said about a crash: whose file it was in, and what follows from that.

use super::hint::Hint;
use super::hints;
use super::moments::{day_named, moment_named};
use super::paths::show_in_folder;
use crate::game_launch::{CallPlace, CallRing, CrashFiles, CrashedIn};
use crate::workspace::KnownCrash;
use std::path::Path;

/// Where a crash happened, as the end of a sentence: `in a file of Sky Extended`. The
/// name of the mod is only asked for where the file is of one.
pub(super) fn crash_place(known: &KnownCrash, name_of: impl FnOnce(&str) -> String) -> String
{
    let module = &known.crash.module;
    if let Some(ring) = ring_of(known)
    {
        return format!("because {} without end", called_each_other(ring));
    }
    return match (&known.crash.within, &known.of_mod)
    {
        (_, Some(id)) => format!("in a file of {}", name_of(id)),
        (CrashedIn::GameProgram, None) => "in the game itself".to_string(),
        (CrashedIn::GameFile(_), None) => format!("in {module}"),
        (CrashedIn::Windows, None) => "in a part of Windows".to_string(),
        (CrashedIn::Driver, None) => "in a driver".to_string(),
        (CrashedIn::OtherProgram(_), None) => format!("in {module}, a file of another program"),
        (CrashedIn::NoFile, None) => "outside every loaded file".to_string(),
    };
}

/// What the place means, and what can be tried.
pub(super) fn crash_meaning(known: &KnownCrash) -> String
{
    let module = &known.crash.module;
    if let Some(ring) = ring_of(known)
    {
        return ring_meaning(known, ring);
    }
    if let Some(place) = &known.known
    {
        let begin = if place.is_assumed { "This place is known, and this is the likely cause:" } else { "This place is known:" };
        return format!("{begin} {} {}", place.means, place.advice);
    }
    return match (&known.crash.within, &known.of_mod)
    {
        (CrashedIn::GameFile(path), Some(_)) => format!("It was in {path}. Look for a newer version of the mod, or play once without it."),
        (CrashedIn::GameFile(path), None) => format!("{path} lies in the game folder, and no mod of this profile brings it."),
        (CrashedIn::GameProgram, _) => {
            "The game could not work with something that it was given, mostly by a mod or a save. The place alone does not say by which.".to_string()
        }
        (CrashedIn::Windows, _) => {
            format!("{module} is only where it came to light. Something else had already damaged the memory of the game.")
        }
        (CrashedIn::Driver, _) => {
            format!("{module} belongs to the graphics card or to another device. A newer driver can help, and so can fewer graphics mods.")
        }
        (CrashedIn::OtherProgram(path), _) => {
            let folder = path.parent().unwrap_or(Path::new("")).display();
            format!("That program had put its file into the game, from {folder}. Play once with it closed.")
        }
        (CrashedIn::NoFile, _) => {
            "The game went on at an address where there is no program, as when something calls a mod that is already gone.".to_string()
        }
    };
}

/// Whether the compatibility mode of Windows had a part in it.
pub(super) fn is_by_compatibility_mode(known: &KnownCrash) -> bool
{
    return ring_of(known).is_some_and(|ring| return ring.places.iter().any(|place| return place.module.eq_ignore_ascii_case(COMPATIBILITY_FILE)));
}

fn ring_of(known: &KnownCrash) -> Option<&CallRing>
{
    return known.way.as_ref()?.ring.as_ref().filter(|ring| return !ring.places.is_empty());
}

/// `one.dll and two.dll called each other`.
fn called_each_other(ring: &CallRing) -> String
{
    let names: Vec<&str> = ring.places.iter().map(|place| return place.module.as_str()).collect();
    return match names.as_slice()
    {
        [only] => format!("{only} called itself"),
        [others @ .., last] => format!("{} and {last} called each other", others.join(", ")),
        [] => String::new(),
    };
}

/// The part of Windows that lets old programs run as they did on an older Windows.
const COMPATIBILITY_FILE: &str = "apphelp.dll";

/// What a round that a program did not get out of means, and which of its files can be done without.
fn ring_meaning(known: &KnownCrash, ring: &CallRing) -> String
{
    let end = if ring.has_used_it_up { ", until there was no room left for another call" } else { "" };
    let mut told = vec![format!("They did so {} times{end}. {} is only where it came to light.", super::page_parts::thousands(ring.times), known.crash.module)];
    for place in &ring.places
    {
        let module = &place.module;
        match (&place.within, &place.of_mod)
        {
            (_, Some(_)) => told.push(format!("{module} is of a mod: look for a newer version of it, or play once without it.")),
            (CrashedIn::OtherProgram(path), None) => {
                let folder = path.parent().unwrap_or(Path::new("")).display();
                told.push(format!("{module} is of another program, from {folder}. Play once with that program or its overlay switched off."));
            }
            (CrashedIn::Windows, None) if module.eq_ignore_ascii_case(COMPATIBILITY_FILE) => {
                told.push(format!("{module} is the compatibility mode of Windows. Windows may have chosen it for {} by itself.", known.crash.program));
            }
            _ => {}
        }
    }
    return told.join(" ");
}

/// Who was on the way to the crash, as far as a dump of it tells. Nothing when it has nothing to add.
pub(super) fn crash_way(known: &KnownCrash, name_of: &dyn Fn(&str) -> String) -> Option<String>
{
    let way = known.way.as_ref()?;
    let files = way.files();
    let named = |place: &CallPlace| return place.of_mod.as_ref().map_or_else(|| return place.module.clone(), |id| return format!("{}, a file of {}", place.module, name_of(id)));
    let mut told = Vec::new();
    if let Some(first) = files.first()
    {
        if way.ring.is_some()
        {
            told.push(format!("It began with a call from {}.", named(first)));
        }
        else if !first.module.eq_ignore_ascii_case(&known.crash.module)
        {
            told.push(format!("It was called from {}.", named(first)));
        }
    }
    let mut mods: Vec<String> = Vec::new();
    for id in files.iter().filter_map(|place| return place.of_mod.as_ref())
    {
        let name = name_of(id);
        if !mods.contains(&name)
        {
            mods.push(name);
        }
    }
    if !mods.is_empty()
    {
        told.push(format!("Mods on the way there: {}. One of them can be the cause, but need not be.", mods.join(", ")));
    }
    else if known.of_mod.is_none() && !files.is_empty()
    {
        told.push("No mod was on the way there, as far as the memory dump tells.".to_string());
    }
    if !way.unknown.is_empty()
    {
        told.push(format!("These may have been on the way as well, but have changed since: {}.", way.unknown.join(", ")));
    }
    return (!told.is_empty()).then(|| return told.join(" "));
}

/// How often it happened at this place, for the newest of `there` (the newest first).
pub(super) fn how_often(there: &[&KnownCrash]) -> String
{
    let Some(oldest) = there.last().filter(|_| return there.len() > 1) else
    {
        return "It is the first crash at this place.".to_string();
    };
    const TOLD: usize = 3;
    let before: Vec<String> = there.iter().skip(1).take(TOLD).map(|known| return day_named(known.crash.at_unix)).collect();
    let mut days: Vec<String> = Vec::new();
    for day in before
    {
        if !days.contains(&day)
        {
            days.push(day);
        }
    }
    let more = if there.len() > TOLD.saturating_add(1) { " and earlier" } else { "" };
    let since = if more.is_empty() { String::new() } else { format!(", since {}", day_named(oldest.crash.at_unix)) };
    return format!("It crashed {} times at this place{since}. Before: {}{more}.", there.len(), days.join(", "));
}

/// The files that a crash left, each with the hint of its button, which has its words.
pub(super) fn files_left(files: &CrashFiles) -> Vec<(&'static Hint, &Path)>
{
    let each: [(&'static Hint, _); 3] = [
        (&hints::launch::CRASH_REPORT, &files.report),
        (&hints::launch::CRASH_DUMP, &files.dump),
        (&hints::launch::CRASH_HANG_DUMP, &files.hang_dump),
    ];
    return each.into_iter().filter_map(|(hint, path)| return path.as_deref().map(|path| return (hint, path))).collect();
}

/// Open the report, and show anything else in its folder: nothing opens a dump.
pub(super) fn open_left_file(path: &Path)
{
    let is_text = path.extension().is_some_and(|extension| return extension.eq_ignore_ascii_case("txt"));
    let opened = is_text && std::process::Command::new("explorer").arg(path).spawn().is_ok();
    if !opened
    {
        show_in_folder(path);
    }
}

/// One crash in a line, for the one that is pointed at.
pub(super) fn crash_line(known: &KnownCrash) -> String
{
    let lasted = known.crash.ran_for_seconds.map(|seconds| return format!(", after {}", super::moments::lasting(seconds))).unwrap_or_default();
    return format!("{}{lasted}\n{} in {}", moment_named(known.crash.at_unix), known.crash.exception(), known.crash.program);
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::game_launch::CrashWay;
    use crate::window::crash_watch::tests::crash_in;
    use std::path::PathBuf;

    const NOON: u64 = 1_790_000_000;

    #[test]
    fn a_crash_is_told_by_whose_file_it_was_in()
    {
        let place = |within: CrashedIn, of_mod: Option<&str>| {
            let known = KnownCrash { of_mod: of_mod.map(str::to_string), ..crash_in(within, "wings.asi", NOON) };
            return [crash_place(&known, |id| return format!("<{id}>")), crash_meaning(&known)];
        };
        let file = || return CrashedIn::GameFile("scripts/wings.asi".to_string());
        let [of_mod, advice] = place(file(), Some("birds"));
        assert_eq!(of_mod, "in a file of <birds>");
        assert!(advice.starts_with("It was in scripts/wings.asi."), "{advice}");
        let [of_nobody, about] = place(file(), None);
        assert_eq!(of_nobody, "in wings.asi");
        assert!(about.contains("no mod of this profile"), "{about}");
        let [other, about] = place(CrashedIn::OtherProgram(PathBuf::from(r"C:\Overlay\wings.asi")), None);
        assert_eq!(other, "in wings.asi, a file of another program");
        assert!(about.contains(r"C:\Overlay"), "{about}");
    }

    fn call(module: &str, within: CrashedIn, of_mod: Option<&str>) -> CallPlace
    {
        return CallPlace { module: module.to_string(), offset: 0x10, within, of_mod: of_mod.map(str::to_string) };
    }

    #[test]
    fn files_that_call_each_other_without_end_are_the_crash_and_not_where_it_came_to_light()
    {
        let overlay = call("overlay.dll", CrashedIn::OtherProgram(PathBuf::from(r"C:\Overlay\overlay.dll")), None);
        let ring = CallRing { places: vec![overlay, call("apphelp.dll", CrashedIn::Windows, None)], times: 57_668, has_used_it_up: true };
        let way = CrashWay { ring: Some(ring), callers: vec![call("Skylark.exe", CrashedIn::GameProgram, None)], ..CrashWay::default() };
        let known = KnownCrash { way: Some(way), ..crash_in(CrashedIn::Windows, "ntdll.dll", NOON) };
        assert_eq!(crash_place(&known, str::to_string), "because overlay.dll and apphelp.dll called each other without end");
        let meaning = crash_meaning(&known);
        for part in ["57,668 times, until there was no room left", r"from C:\Overlay.", "may have chosen it for Skylark.exe"]
        {
            assert!(meaning.contains(part), "no `{part}` in {meaning}");
        }
        assert!(!meaning.contains("damaged the memory"), "{meaning}");
        let way = crash_way(&known, &str::to_string).expect("there is a way");
        assert!(way.starts_with("It began with a call from Skylark.exe."), "{way}");
    }

    #[test]
    fn the_mods_on_the_way_are_named_and_not_blamed()
    {
        let way = CrashWay {
            callers: vec![call("kernel.dll", CrashedIn::Windows, None), call("wings.asi", CrashedIn::GameFile("wings.asi".to_string()), Some("birds")), call("Skylark.exe", CrashedIn::GameProgram, None), call("tail.asi", CrashedIn::GameFile("tail.asi".to_string()), Some("birds"))],
            ..CrashWay::default()
        };
        let known = KnownCrash { way: Some(way), ..crash_in(CrashedIn::Windows, "ntdll.dll", NOON) };
        let told = crash_way(&known, &|id| return format!("<{id}>")).expect("there is a way");
        assert_eq!(told, "It was called from wings.asi, a file of <birds>. Mods on the way there: <birds>. One of them can be the cause, but need not be.");
        let only_game = CrashWay { callers: vec![call("Skylark.exe", CrashedIn::GameProgram, None)], ..CrashWay::default() };
        let known = KnownCrash { way: Some(only_game), ..crash_in(CrashedIn::GameProgram, "Skylark.exe", NOON) };
        assert_eq!(crash_way(&known, &str::to_string).as_deref(), Some("No mod was on the way there, as far as the memory dump tells."));
        assert_eq!(crash_way(&crash_in(CrashedIn::GameProgram, "Skylark.exe", NOON), &str::to_string), None, "without a dump there is nothing to tell");
    }

    #[test]
    fn a_place_that_the_package_knows_says_what_is_wrong_and_what_to_do()
    {
        let place = crate::workspace::game_memory::CrashPlace { at: vec![0x1B27], means: "A model is damaged.".to_string(), advice: "Take it off.".to_string(), function: None, is_assumed: false, source: "a list".to_string() };
        let mut known = KnownCrash { known: Some(place), ..crash_in(CrashedIn::GameProgram, "Skylark.exe", NOON) };
        assert_eq!(crash_meaning(&known), "This place is known: A model is damaged. Take it off.");
        if let Some(place) = &mut known.known
        {
            place.is_assumed = true;
        }
        assert!(crash_meaning(&known).contains("this is the likely cause: A model"));
    }

    #[test]
    fn a_place_that_is_known_says_since_when()
    {
        const DAY: u64 = 24 * 60 * 60;
        let each: Vec<KnownCrash> = (0..6).map(|day| return crash_in(CrashedIn::GameProgram, "Skylark.exe", NOON - DAY * day)).collect();
        let there: Vec<&KnownCrash> = each.iter().collect();
        let of_the_last = |count: usize| return how_often(there.get(..count).expect("there are six"));
        assert_eq!(of_the_last(1), "It is the first crash at this place.");
        let twice = of_the_last(2);
        assert_eq!(twice, format!("It crashed 2 times at this place. Before: {}.", day_named(NOON - DAY)));
        let often = how_often(&there);
        assert!(often.starts_with("It crashed 6 times at this place, since ") && often.ends_with(" and earlier."), "{often}");
    }
}
