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
        let name = path.rsplit('/').next().unwrap_or(path).to_ascii_lowercase();
        return crate::planning::is_mergeable_game_resource_file(path)
            || OVERRIDE_ONLY_LOADER_DATA.contains(&name.as_str());
    }
}

/// San Andreas data files `ModLoader` reads by name from a mod folder without
/// merging them: the highest-priority copy wins. A weather mod is often its
/// `timecyc.dat` alone.
const OVERRIDE_ONLY_LOADER_DATA: [&str; 2] = ["timecyc.dat", "popcycle.dat"];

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
