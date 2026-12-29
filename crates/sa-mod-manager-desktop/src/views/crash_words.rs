//! What is said about a crash: whose file it was in, and what follows from that.

use super::hint::Hint;
use super::hints;
use super::moments::{day_named, moment_named};
use super::paths::show_in_folder;
use crate::game_launch::{CrashFiles, CrashedIn};
use crate::workspace::KnownCrash;
use std::path::Path;

/// Where a crash happened, as the end of a sentence: `in a file of Sky Extended`. The
/// name of the mod is only asked for where the file is of one.
pub(super) fn crash_place(known: &KnownCrash, name_of: impl FnOnce(&str) -> String) -> String
{
    let module = &known.crash.module;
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
