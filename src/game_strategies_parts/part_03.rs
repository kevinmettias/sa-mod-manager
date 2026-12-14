
/// A readme often spaces the separators of a game path ("GTAIV // pc // anim
/// // anim.img"). Each segment is trimmed and empty segments dropped, so the
/// destination is one clean relative path instead of prose with slashes.
pub(crate) fn tighten_path_segments(relative: &str) -> String
{
    return relative
        .split('/')
        .map(str::trim)
        .filter(|segment| !segment.is_empty())
        .collect::<Vec<_>>()
        .join("/");
}

/// Index of `word` in `lower` on whole word boundaries, so `iv` does not match
/// inside `driver` and `mods` does not match inside `modsets`.
fn word_boundary_index(lower: &str, word: &str) -> Option<usize>
{
    let mut from = 0;
    while let Some(offset) = lower[from..].find(word)
    {
        let start = from + offset;
        let end = start + word.len();
        let before_ok = lower[..start]
            .chars()
            .next_back()
            .map(|character| !character.is_ascii_alphanumeric())
            .unwrap_or(true);
        let after_ok = lower[end..]
            .chars()
            .next()
            .map(|character| !character.is_ascii_alphanumeric())
            .unwrap_or(true);
        if before_ok && after_ok
        {
            return Some(start);
        }
        from = start + 1;
    }
    return None;
}

/// Strip prose punctuation a readme puts after a path (`…\dlcpacks).`) and
/// anything after a sentence-ending phrase.
pub(crate) fn trim_path_tail(text: &str) -> &str
{
    let mut end = text.len();
    for (index, character) in text.char_indices()
    {
        if matches!(character, ',' | ';' | ')' | ']' | '"' | '\'')
        {
            end = index;
            break;
        }
    }
    let tail = &text[..end];
    let lower = tail.to_ascii_lowercase();
    // Prose after the path ("…\dlcpacks and copy the files") is not part of it.
    // A spaced dash introduces prose too ("…\common\data – and extract").
    let prose = [
        " and ", " then ", " to ", " into ", " from ", " with ", " so ", " for ", " - ",
        " – ", " — ",
    ]
        .iter()
        .filter_map(|phrase| lower.find(phrase))
        .filter(|index| lower[..*index].contains('/'))
        .min()
        .unwrap_or(tail.len());
    let path = tail[..prose]
        .trim()
        .trim_end_matches(['.', ',', ';', ':', ')', ']', '"', '\'']);
    return without_folder_noun(path);
}

/// A readme names a path as a folder ("…\CLEO folder", "…/data/maps folder
/// please"): the noun, and the prose after it, end the last segment. Earlier
/// segments keep their spaces (`Grand Theft Auto V`, `Main Files`).
fn without_folder_noun(path: &str) -> &str
{
    let last_start = path.rfind(['/', '\\']).map_or(0, |separator| separator.saturating_add(1));
    let Some(last) = path.get(last_start..) else {
        return path;
    };
    let lower = last.to_ascii_lowercase();
    let noun_at = FOLDER_NOUNS.iter().filter_map(|noun| spaced_word_index(&lower, noun)).min();
    let Some(offset) = noun_at else {
        return path;
    };
    return path.get(..last_start.saturating_add(offset)).map_or(path, str::trim_end);
}

/// Where ` word` stands in `lower` as a word of its own after a space: the
/// index of that space. `my_folder` and `folders2` hold no such word.
fn spaced_word_index(lower: &str, word: &str) -> Option<usize>
{
    let needle = format!(" {word}");
    return lower.match_indices(&needle).map(|(start, _)| start).find(|start| {
        let end = start.saturating_add(needle.len());
        let next = lower.get(end..).and_then(|rest| rest.chars().next());
        return next.is_none_or(|character| !character.is_ascii_alphanumeric());
    });
}

/// The words a readme puts after a path it names as a folder.
const FOLDER_NOUNS: [&str; 5] = ["folder", "folders", "directory", "directories", "dir"];

#[cfg(test)]
mod readme_path_tests
{
    use super::*;

    #[test]
    fn a_path_followed_by_an_em_dash_and_prose_still_resolves()
    {
        assert_eq!(
            adapter_relative(
                GameAdapterId::GtaV,
                "2. Using OpenIV, go to: \\Grand Theft Auto V\\update\\update.rpf\\common\\data – and extract the \"dlclist.xml\" in some folder of your choice."
            )
            .as_deref(),
            Some("update/update.rpf/common/data"),
            "the dash and trailing prose are not part of the path"
        );
        assert_eq!(
            adapter_relative(
                GameAdapterId::GtaV,
                "2. Using OpenIV, go to: \\Grand Theft Auto V\\update\\update.rpf\\common\\data — and extract the \"dlclist.xml\" in some folder of your choice.\r"
            )
            .as_deref(),
            Some("update/update.rpf/common/data"),
            "an em dash and a carriage return are not path characters"
        );
    }

    #[test]
    fn the_folder_noun_after_a_readme_path_is_not_part_of_it()
    {
        // "Copy to your GTA San Andreas\CLEO folder" planned the copy into a
        // folder named `CLEO folder`: the noun after the path, and any prose
        // after it, stayed in the last segment. Earlier segments keep their
        // spaces.
        let cases = [
            (GameAdapterId::GtaSa, r"Copy IVTrainer.asi to your GTA San Andreas\CLEO folder.", "CLEO"),
            (GameAdapterId::GtaSa, "Copy it into GTA San Andreas/data/maps folder please.", "data/maps"),
            (GameAdapterId::GtaSa, r"Copy it to modloader\MyMod directory.", "modloader/MyMod"),
            (GameAdapterId::GtaSa, "Copy it to the CLEO/cleo_plugins folder.", "CLEO/cleo_plugins"),
            (GameAdapterId::GtaV, r"Copy it to x:\Grand Theft Auto V\mods\update folders", "mods/update"),
            (GameAdapterId::GtaV, r"Copy it to x:\Grand Theft Auto V\Main Files", "Main Files"),
        ];
        for (adapter, line, expected) in cases
        {
            assert_eq!(adapter_relative(adapter, line).as_deref(), Some(expected), "{line}");
        }
    }

    #[test]
    fn absolute_readme_paths_map_to_game_relative_targets()
    {
        assert_eq!(
            adapter_relative(GameAdapterId::GtaV, r"copy to x:\Grand Theft Auto V\update\x64\dlcpacks").as_deref(),
            Some("update/x64/dlcpacks")
        );
        assert_eq!(
            adapter_relative(GameAdapterId::GtaV, r"x:\Grand Theft Auto V\update\x64\dlcpacks).").as_deref(),
            Some("update/x64/dlcpacks"),
            "closing punctuation is not part of the path"
        );
        assert_eq!(
            adapter_relative(GameAdapterId::GtaV, r"x:\Grand Theft Auto V\update\x64\dlcpacks and copy the files").as_deref(),
            Some("update/x64/dlcpacks"),
            "prose after the path is not part of it"
        );
        assert_eq!(
            adapter_relative(GameAdapterId::GtaV, "mods/update/x64/dlcpacks/mycar").as_deref(),
            Some("mods/update/x64/dlcpacks/mycar")
        );
        assert_eq!(
            adapter_relative(GameAdapterId::GtaV, r"X:\Grand Theft Auto V\").as_deref(),
            Some("."),
            "a path naming only the game root is the root, not unknown"
        );
        assert_eq!(
            adapter_relative(GameAdapterId::GtaV, r"1:Copy update folder to X:\Grand Theft Auto V\").as_deref(),
            Some("."),
            "an overlay word before the game root names the source, not the destination"
        );
        assert_eq!(
            adapter_relative(GameAdapterId::GtaV, "This mod is for Grand Theft Auto V.").as_deref(),
            None,
            "a prose mention of the game name is not a destination"
        );
        assert_eq!(
            adapter_relative(GameAdapterId::GtaIv, "GTAIV/pc/data").as_deref(),
            Some("pc/data")
        );
        assert_eq!(
            adapter_relative(GameAdapterId::GtaSa, r"x:\Games\GTA San Andreas\data\maps").as_deref(),
            Some("data/maps")
        );
        assert_eq!(
            adapter_relative(GameAdapterId::SaintsRow3, "mods/MyMod/file.vpp_pc").as_deref(),
            Some("mods/MyMod/file.vpp_pc")
        );
    }

    #[test]
    fn ordinary_prose_does_not_invent_a_path_target()
    {
        assert_eq!(adapter_relative(GameAdapterId::GtaSa, "copy the data folder"), None);
        assert_eq!(
            adapter_relative(GameAdapterId::GtaV, "install the scripts folder manually"),
            None
        );
    }

    fn adapter_relative(adapter: GameAdapterId, line: &str) -> Option<String>
    {
        let root = Path::new("C:/GameRoot");
        return adapter
            .readme_path_target(root, line)
            .and_then(|path| {
                path.strip_prefix(root)
                    .ok()
                    .map(|relative| relative.to_path_buf())
            })
            .map(|path| {
                let relative = path
                    .to_string_lossy()
                    .replace(std::path::MAIN_SEPARATOR, "/");
                if relative.is_empty()
                {
                    ".".to_string()
                }
                else
                {
                    relative
                }
            });
    }
}
