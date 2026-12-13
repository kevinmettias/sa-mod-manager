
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
    return tail[..prose]
        .trim()
        .trim_end_matches(['.', ',', ';', ':', ')', ']', '"', '\'']);
}

pub(crate) struct SaveLocations
{
    pub(crate) documents_folders: &'static [&'static [&'static str]],
    pub(crate) steam_app_id: Option<&'static str>,
    pub(crate) local_app_data_folder: Option<&'static [&'static str]>,
}

/// How a save folder is scanned for this adapter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SaveScanKind
{
    /// Rockstar save files with this prefix (`sgta4`, `sgta5`).
    Star(&'static str),
    SaintsRow2,
    SaintsRow3,
    Generic,
}

/// Which files a save snapshot keeps for this adapter: the saves themselves
/// plus the profile/settings files written beside them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SaveSnapshotKind
{
    /// `.bbsave` saves with `profile.dat`/`settings.dat`.
    SaintsRow2,
    /// `.sr3s_pc`/`.sr3s` saves.
    SaintsRow3,
    /// Rockstar `Profiles/<id>` trees with `controlmap.dat`.
    RockstarProfile,
    /// Everything the generic snapshot rule keeps.
    Generic,
}

impl GameAdapterId
{
    pub(crate) fn save_locations(self) -> SaveLocations
    {
        return match self
        {
            GameAdapterId::GtaIv => SaveLocations {
                documents_folders: &[
                    &["Rockstar Games", "GTA IV"],
                    // Episodes from Liberty City keeps its own profile folder.
                    &["Rockstar Games", "EFLC"],
                ],
                steam_app_id: None,
                local_app_data_folder: None,
            },
            GameAdapterId::GtaV => SaveLocations {
                documents_folders: &[&["Rockstar Games", "GTA V"]],
                steam_app_id: None,
                local_app_data_folder: None,
            },
            GameAdapterId::SaintsRow2 => SaveLocations {
                documents_folders: &[&["My Games", "Saints Row 2"]],
                steam_app_id: None,
                // SR2 keeps saves and settings beside its local game data.
                local_app_data_folder: Some(&["THQ", "Saints Row 2"]),
            },
            GameAdapterId::SaintsRow3 => SaveLocations {
                documents_folders: &[&["My Games", "Saints Row The Third"]],
                // SR3 stores saves in Steam cloud; keep a Documents fallback.
                steam_app_id: Some("55230"),
                local_app_data_folder: None,
            },
            GameAdapterId::SaintsRow3Remastered => SaveLocations {
                documents_folders: &[&["My Games", "Saints Row The Third Remastered"]],
                steam_app_id: Some("978300"),
                local_app_data_folder: None,
            },
            GameAdapterId::GtaSa => SaveLocations {
                documents_folders: &[
                    &["GTA San Andreas User Files"],
                    &["Rockstar Games", "GTA IV"],
                ],
                steam_app_id: None,
                local_app_data_folder: None,
            },
        };
    }

    pub(crate) fn save_snapshot_kind(self) -> SaveSnapshotKind
    {
        return match self
        {
            GameAdapterId::SaintsRow2 => SaveSnapshotKind::SaintsRow2,
            GameAdapterId::SaintsRow3 | GameAdapterId::SaintsRow3Remastered =>
            {
                SaveSnapshotKind::SaintsRow3
            }
            GameAdapterId::GtaIv | GameAdapterId::GtaV => SaveSnapshotKind::RockstarProfile,
            GameAdapterId::GtaSa => SaveSnapshotKind::Generic,
        };
    }

    pub(crate) fn save_scan_kind(self) -> SaveScanKind
    {
        return match self
        {
            GameAdapterId::GtaIv => SaveScanKind::Star("sgta4"),
            GameAdapterId::GtaV => SaveScanKind::Star("sgta5"),
            GameAdapterId::SaintsRow2 => SaveScanKind::SaintsRow2,
            GameAdapterId::SaintsRow3 | GameAdapterId::SaintsRow3Remastered =>
            {
                SaveScanKind::SaintsRow3
            }
            GameAdapterId::GtaSa => SaveScanKind::Generic,
        };
    }

    /// A standalone Episodes install prefers `Rockstar Games\EFLC` when both
    /// save folders exist.
    pub(crate) fn is_save_folder_preferring_eflc(self, variant: Option<&str>) -> bool
    {
        let Some(variant) = variant else {
            return false;
        };
        let eflc_variant = variant.eq_ignore_ascii_case("eflc");
        return eflc_variant && self == GameAdapterId::GtaIv;
    }
}

#[cfg(test)]
mod strategy_boundary_tests
{
    /// Policy modules that run for every adapter must ask the strategy instead
    /// of matching game ids. Adapter-scoped modules (the per-game doctor
    /// collectors, UI wording and tests) are exempt because they are already
    /// inside one game's implementation.
    const STRATEGY_CONSUMERS: &[(&str, &str)] = &[
        ("workspace/compat.rs", "workspace/compat.rs"),
        ("workspace/preflight.rs", "workspace/preflight.rs"),
        ("workspace/adopt.rs", "workspace/adopt.rs"),
        ("workspace/bootstrap.rs", "workspace/bootstrap.rs"),
        ("workspace/load_order.rs", "workspace/load_order.rs"),
        ("parsing/detect.rs", "parsing/detect.rs"),
        ("planning/run_parts/part_01.rs", "planning/run_parts/part_01.rs"),
        ("cli_parts/part_04.rs", "cli_parts/part_04.rs"),
        ("ui/views_parts/part_02.rs", "ui/views_parts/part_02.rs"),
        ("ui/views_parts/part_11_health.rs", "ui/views_parts/part_11_health.rs"),
        ("ui/views_parts/part_13_game.rs", "ui/views_parts/part_13_game.rs"),
        ("ui/actions_parts/part_05.rs", "ui/actions_parts/part_05.rs"),
    ];

    /// How deep an `include!` chain the source scan follows.
    const MAX_INCLUDE_DEPTH: usize = 8;

#[test]
    fn policy_modules_ask_the_adapter_instead_of_matching_game_ids()
    {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        for (name, relative) in STRATEGY_CONSUMERS
        {
            let source = read_source_tree(&root, relative);
            let offending: Vec<&str> = source
                .lines()
                .filter(|line| line.contains("GameAdapterId::"))
                .collect();
            assert!(
                offending.is_empty(),
                "{name} matches game ids directly; ask the GameAdapterId strategy instead: {offending:?}"
            );
        }
    }

        /// Read a module's source and every file it pulls in with `include!`, so
    /// the scan follows a module after it is split into parts.
    fn read_source_tree(root: &std::path::Path, relative: &str) -> String
    {
        return read_source_file(&root.join(relative), 0);
    }

    fn read_source_file(path: &std::path::Path, depth: usize) -> String
    {
        if depth > MAX_INCLUDE_DEPTH
        {
            return String::new();
        }
        let Ok(text) = std::fs::read_to_string(path)
        else
        {
            return String::new();
        };
        let mut combined = String::new();
        for line in text.lines()
        {
            let trimmed = line.trim();
            if trimmed == "#[cfg(test)]"
            {
                break;
            }
            combined.push_str(line);
            combined.push('\n');
            let Some(rest) = trimmed.strip_prefix("include!(\"")
            else
            {
                continue;
            };
            let Some(child_name) = rest.strip_suffix("\");")
            else
            {
                continue;
            };
            let directory = path.parent().unwrap_or(std::path::Path::new("."));
            let included = read_source_file(&directory.join(child_name), depth + 1);
            combined.push_str(&included);
        }
        return combined;
    }
}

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

impl GameAdapterId
{
    /// Whether this adapter's runtime merges a shared game-resource file by
    /// record instead of letting one copy win. San Andreas is the only in-scope
    /// game with ModLoader's std.data mergers, and they apply only inside the
    /// `modloader/<folder>/` sandbox; a loose-placement adapter copies one
    /// winner per target, so a shared `.ide` or `handling.cfg` there is an
    /// override, not a merge.
    pub(crate) fn has_game_resource_file_merge(self, target: &str) -> bool
    {
        if !matches!(self, GameAdapterId::GtaSa)
        {
            return false;
        }
        let normalized = normalize_path(target).to_ascii_lowercase();
        let mut segments = normalized.split('/');
        if segments.next() != Some("modloader")
        {
            return false;
        }
        let Some(folder) = segments.next() else
        {
            return false;
        };
        if folder.is_empty() || folder.starts_with('.')
        {
            return false;
        }
        return crate::planning::is_mergeable_game_resource_file(&normalized);
    }

    /// Whether the game's loader reads this file by its name from anywhere in a
    /// mod folder, so a loose copy is mod content even outside `data/`: San
    /// Andreas' ModLoader std.data finds `handling.cfg`, `carcols.dat` and every
    /// `.ide` that way, as std.stream finds a loose `.dff`.
    pub(crate) fn is_loose_loader_data_file(self, path: &str) -> bool
    {
        if !matches!(self, GameAdapterId::GtaSa)
        {
            return false;
        }
        return crate::planning::is_mergeable_game_resource_file(path);
    }
}

#[cfg(test)]
mod merge_semantics_tests
{
    use super::*;

    #[test]
    fn only_the_modloader_adapter_merges_resource_files_in_its_sandbox()
    {
        assert!(
            GameAdapterId::GtaSa.has_game_resource_file_merge("modloader/ModA/data/handling.cfg")
        );
        assert!(GameAdapterId::GtaSa.has_game_resource_file_merge("modloader/ModA/data/maps/x.ide"));
        assert!(
            !GameAdapterId::GtaSa.has_game_resource_file_merge("data/handling.cfg"),
            "a copy outside the ModLoader sandbox is winner-take-all"
        );
        assert!(
            !GameAdapterId::GtaSa.has_game_resource_file_merge("modloader/ModA/data/timecyc.dat"),
            "override-only data is never merged"
        );
        assert!(
            !GameAdapterId::GtaIv.has_game_resource_file_merge("modloader/ModA/data/handling.cfg"),
            "a folder named modloader does not give another game merge semantics"
        );
        assert!(!GameAdapterId::GtaIv.has_game_resource_file_merge("common/data/vehicles.ide"));
        assert!(
            !GameAdapterId::GtaV
                .has_game_resource_file_merge("update/update.rpf/common/data/vehicles.ide")
        );
        assert!(!GameAdapterId::SaintsRow2.has_game_resource_file_merge("data/handling.cfg"));
    }
}
