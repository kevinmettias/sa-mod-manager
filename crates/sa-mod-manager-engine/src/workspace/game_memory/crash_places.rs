//! What the packages know about the places where a game crashes. An address says something only in the version of the
//! program that it was found in, so the file of the program is asked for its mark first.

use super::layout_of;
use crate::prelude::{Path, log_debug};
use crate::capabilities::memory_layout::{CrashPlace, KnownProgram};
use crate::workspace::active_environment_root;
use sa_mod_manager_machine_code::image::Image;

/// The known crash places of a program of the game, named as Windows names it: `game.exe`. None when no package knows
/// this version of it.
pub(crate) fn known_crash_places(game_root: &Path, program: &str) -> Vec<CrashPlace>
{
    let layout = match layout_of(game_root)
    {
        Ok(layout) => layout,
        Err(why) =>
        {
            log_debug!("the known crash places cannot be read: {why}");
            return Vec::new();
        }
    };
    if layout.versions.iter().all(|version| return version.crashes.is_empty())
    {
        return Vec::new();
    }
    let homes = [active_environment_root(game_root), game_root.to_path_buf()];
    let Some(file) = homes.iter().find_map(|home| return std::fs::read(home.join(program)).ok()) else
    {
        return Vec::new();
    };
    return layout.versions.into_iter().find(|version| return is_of_version(&file, version)).map(|version| return version.crashes).unwrap_or_default();
}

/// Whether the file of a program has the mark of this version.
fn is_of_version(file: &[u8], version: &KnownProgram) -> bool
{
    let found = version.mark().and_then(|(at, is)| {
        let place = usize::try_from(Image::of(file)?.place_of(at)?).ok()?;
        return Some(file.get(place..place.checked_add(4)?)? == is.to_le_bytes());
    });
    return found.unwrap_or(false);
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::capabilities::memory_layout::parse_memory_layout;
    use crate::workspace::plugin_libraries::tests::program_that_needs;

    #[test]
    fn a_program_is_told_by_the_mark_in_its_file()
    {
        // The address of the name of the library stands at 0x100C of this program.
        let file = [b"MZ", program_that_needs(&["bass.dll"]).get(2..).expect("more than two bytes")].concat();
        let version = |at: &str, is: &str| {
            let layout = parse_memory_layout(&format!("[[version]]\nname = \"1\"\nbase = 0\nknown_by = {{ at = [{at}], is = {is} }}")).expect("a layout");
            return layout.versions.into_iter().next().expect("one version");
        };
        assert!(is_of_version(&file, &version("0x100C", "0x1100")));
        assert!(!is_of_version(&file, &version("0x100C", "0x1101")), "another number stands there");
        assert!(!is_of_version(&file, &version("0x9000", "0")), "the file does not have the place");
        assert!(!is_of_version(&file, &version("0x100C, 0x0", "0x1100")), "only the running game can tell this");
        assert!(!is_of_version(b"no program", &version("0x100C", "0x1100")));
    }
}
