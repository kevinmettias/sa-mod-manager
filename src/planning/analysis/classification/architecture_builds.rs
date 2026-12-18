//! Installs the build the game's executable runs when builds for each architecture are offered side by side.

use super::{GameAdapterId, EntryClassificationState};

/// Of builds offered side by side for each architecture (`x86/` beside
/// `x64/`), only the one the game's executable runs is no choice: it installs,
/// and the other stays offered. Whatever rule made them choices (variant names,
/// shared file names), installing neither left the mod installing nothing.
pub(in crate::planning::analysis) fn release_own_architecture_build(
    adapter: Option<GameAdapterId>,
    compatibility: Option<&crate::capabilities::package_store::CompatibilitySpec>,
    state: &mut EntryClassificationState,
)
{
    let wanted_64_bit = if let Some(compatibility) = compatibility
    {
        compatibility.content.is_64_bit
    }
    else
    {
        let Some(adapter) = adapter else {
            return;
        };
        adapter.is_64_bit_game()
    };
    let mut released = Vec::new();
    for option in &state.option_roots
    {
        if folder_build_bitness(option) != Some(wanted_64_bit)
        {
            continue;
        }
        let parent = option.rsplit_once('/').map_or("", |(parent, _name)| parent);
        let siblings = state.option_roots.iter().filter(|other| {
            let other_parent = other.rsplit_once('/').map_or("", |(parent, _name)| parent);
            return other_parent == parent && *other != option;
        });
        let mut other_builds = siblings.map(|other| folder_build_bitness(other));
        let paired = other_builds.clone().any(|bitness| bitness == Some(!wanted_64_bit));
        let alone = !other_builds.any(|bitness| bitness == Some(wanted_64_bit));
        if paired && alone
        {
            released.push(option.clone());
        }
    }
    if released.is_empty()
    {
        return;
    }
    for option in &released
    {
        state.option_roots.remove(option);
    }
    let width = if wanted_64_bit { "64" } else { "32" };
    state.context_hints.insert(format!(
        "the {width}-bit build matches the game's executable and installs; the other build stays an option"
    ));
}

/// Whether a folder's name marks a 64-bit build (`x64`, `Win64`, `64 bit`) or
/// a 32-bit one (`x86`, `Win32`, `32-bit`); `None` when it marks neither.
pub(in crate::planning::analysis) fn folder_build_bitness(folder: &str) -> Option<bool>
{
    let name = folder.rsplit('/').next().unwrap_or(folder).to_ascii_lowercase();
    let tokens: Vec<&str> = name
        .split(|character: char| !character.is_ascii_alphanumeric())
        .filter(|token| !token.is_empty())
        .collect();
    let says = |markers: &[&str], width: &str| {
        let marked = tokens.iter().any(|token| markers.contains(token));
        let spelled = tokens.windows(BITNESS_WORDS).any(|pair| pair == [width, "bit"]);
        return marked || spelled;
    };
    let is_64 = says(&["x64", "win64", "amd64"], "64");
    let is_32 = says(&["x86", "x32", "win32"], "32");
    if is_64 == is_32
    {
        return None;
    }
    return Some(is_64);
}

/// `64 bit`: a width followed by the word "bit".
pub(in crate::planning::analysis) const BITNESS_WORDS: usize = 2;
