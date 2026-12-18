//! Save strategy: where an adapter keeps saves, how they are scanned and snapshotted, and the player data kept inside the game tree.

use crate::game::GameAdapterId;

/// Where a game keeps its saves, as data the save module turns into
/// filesystem candidates: Documents-relative folders in preference order, an
/// optional Steam cloud app id, and an optional LOCALAPPDATA-relative folder
/// that outranks Documents (SR2 keeps saves beside its local game data).
pub(crate) struct SaveLocations
{
    pub(crate) documents_folders: &'static [&'static [&'static str]],
    /// Documents-relative folders that belong to one variant, searched first
    /// for that variant and never for another: GTA V Enhanced keeps its
    /// profiles in `Rockstar Games\GTAV Enhanced`, apart from the legacy
    /// edition's `GTA V`. Without it an Enhanced install read, snapshotted and
    /// vaulted the legacy edition's months-old saves.
    pub(crate) variant_documents_folders: &'static [(&'static str, &'static [&'static str])],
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

impl SaveScanKind
{
    /// Whether a file name is one of this game's save slots. Every save path
    /// in the manager (scanning, snapshots, package classification, copy
    /// protection, session capture) asks this one predicate so they cannot
    /// disagree about what a save is.
    pub(crate) fn matches_file_name(self, name: &str) -> bool
    {
        let lower = name.to_ascii_lowercase();
        return match self
        {
            SaveScanKind::Star(prefix) => is_rstar_save_name(&lower, prefix),
            SaveScanKind::SaintsRow2 => lower.ends_with(".bbsave"),
            SaveScanKind::SaintsRow3 => lower.ends_with(".sr3s_pc") || lower.ends_with(".sr3s"),
            SaveScanKind::Generic => lower.starts_with("gtasasf") && lower.ends_with(".b"),
        };
    }

    /// The save slot a file name denotes, when the naming carries one.
    pub(crate) fn slot_for(self, name: &str) -> Option<u32>
    {
        let lower = name.to_ascii_lowercase();
        return match self
        {
            SaveScanKind::Star(prefix) => lower
                .strip_prefix(prefix)
                .filter(|digits| !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit()))
                .and_then(|digits| digits.parse::<u32>().ok()),
            SaveScanKind::SaintsRow2 | SaveScanKind::SaintsRow3 => None,
            SaveScanKind::Generic => lower
                .strip_prefix("gtasasf")
                .and_then(|digits| digits.strip_suffix(".b"))
                .and_then(|digits| digits.parse::<u32>().ok()),
        };
    }
}

/// Whether a Rockstar save name carries this prefix followed only by digits
/// (`sgta400`, `sgta50015`).
pub(crate) fn is_rstar_save_name(lower: &str, prefix: &str) -> bool
{
    return lower.starts_with(prefix)
        && lower.len() > prefix.len()
        && lower[prefix.len()..].chars().all(|character| character.is_ascii_digit());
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

/// The save strategy a variant's `StrategySelection.saves` id names. Save
/// locations, scanning, snapshots and in-tree user data all resolve through
/// this enum, so the strategy reported for a variant is the one that runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SavesStrategy
{
    GtaSa,
    GtaIv,
    GtaV,
    SaintsRow2,
    SaintsRow3,
    SaintsRow3Remastered,
}

impl SavesStrategy
{
    pub(crate) const ALL: [SavesStrategy; 6] = [
        SavesStrategy::GtaSa,
        SavesStrategy::GtaIv,
        SavesStrategy::GtaV,
        SavesStrategy::SaintsRow2,
        SavesStrategy::SaintsRow3,
        SavesStrategy::SaintsRow3Remastered,
    ];

    pub(crate) fn for_adapter(adapter: GameAdapterId) -> Self
    {
        return match adapter
        {
            GameAdapterId::GtaSa => SavesStrategy::GtaSa,
            GameAdapterId::GtaIv => SavesStrategy::GtaIv,
            GameAdapterId::GtaV => SavesStrategy::GtaV,
            GameAdapterId::SaintsRow2 => SavesStrategy::SaintsRow2,
            GameAdapterId::SaintsRow3 => SavesStrategy::SaintsRow3,
            GameAdapterId::SaintsRow3Remastered => SavesStrategy::SaintsRow3Remastered,
        };
    }

    pub(crate) fn id(self) -> &'static str
    {
        return match self
        {
            SavesStrategy::GtaSa => "gta-sa",
            SavesStrategy::GtaIv => "gta-iv",
            SavesStrategy::GtaV => "gta-v",
            SavesStrategy::SaintsRow2 => "saints-row-2",
            SavesStrategy::SaintsRow3 => "saints-row-3",
            SavesStrategy::SaintsRow3Remastered => "saints-row-3-remastered",
        };
    }

    pub(crate) fn from_id(id: &str) -> Option<Self>
    {
        return Self::ALL.into_iter().find(|strategy| strategy.id() == id);
    }

    pub(crate) fn save_locations(self) -> SaveLocations
    {
        return match self
        {
            SavesStrategy::GtaIv => SaveLocations {
                documents_folders: &[
                    &["Rockstar Games", "GTA IV"],
                    // Episodes from Liberty City keeps its own profile folder.
                    &["Rockstar Games", "EFLC"],
                ],
                variant_documents_folders: &[],
                steam_app_id: None,
                local_app_data_folder: None,
            },
            SavesStrategy::GtaV => SaveLocations {
                documents_folders: &[&["Rockstar Games", "GTA V"]],
                variant_documents_folders: &[("gtav-enhanced", &["Rockstar Games", "GTAV Enhanced"])],
                steam_app_id: None,
                local_app_data_folder: None,
            },
            SavesStrategy::SaintsRow2 => SaveLocations {
                documents_folders: &[&["My Games", "Saints Row 2"]],
                variant_documents_folders: &[],
                steam_app_id: None,
                // SR2 keeps saves and settings beside its local game data.
                local_app_data_folder: Some(&["THQ", "Saints Row 2"]),
            },
            SavesStrategy::SaintsRow3 => SaveLocations {
                documents_folders: &[&["My Games", "Saints Row The Third"]],
                variant_documents_folders: &[],
                // SR3 stores saves in Steam cloud; keep a Documents fallback.
                steam_app_id: Some("55230"),
                local_app_data_folder: None,
            },
            SavesStrategy::SaintsRow3Remastered => SaveLocations {
                documents_folders: &[&["My Games", "Saints Row The Third Remastered"]],
                variant_documents_folders: &[],
                steam_app_id: Some("978300"),
                local_app_data_folder: None,
            },
            SavesStrategy::GtaSa => SaveLocations {
                documents_folders: &[
                    &["GTA San Andreas User Files"],
                    &["Rockstar Games", "GTA IV"],
                ],
                variant_documents_folders: &[],
                steam_app_id: None,
                local_app_data_folder: None,
            },
        };
    }

    pub(crate) fn save_snapshot_kind(self) -> SaveSnapshotKind
    {
        return match self
        {
            SavesStrategy::SaintsRow2 => SaveSnapshotKind::SaintsRow2,
            SavesStrategy::SaintsRow3 | SavesStrategy::SaintsRow3Remastered =>
            {
                SaveSnapshotKind::SaintsRow3
            }
            SavesStrategy::GtaIv | SavesStrategy::GtaV => SaveSnapshotKind::RockstarProfile,
            SavesStrategy::GtaSa => SaveSnapshotKind::Generic,
        };
    }

    pub(crate) fn save_scan_kind(self) -> SaveScanKind
    {
        return match self
        {
            SavesStrategy::GtaIv => SaveScanKind::Star("sgta4"),
            SavesStrategy::GtaV => SaveScanKind::Star("sgta5"),
            SavesStrategy::SaintsRow2 => SaveScanKind::SaintsRow2,
            SavesStrategy::SaintsRow3 | SavesStrategy::SaintsRow3Remastered =>
            {
                SaveScanKind::SaintsRow3
            }
            SavesStrategy::GtaSa => SaveScanKind::Generic,
        };
    }

    /// A standalone Episodes install prefers `Rockstar Games\EFLC` when both
    /// save folders exist.
    pub(crate) fn is_save_folder_preferring_eflc(self, variant: Option<&str>) -> bool
    {
        let Some(variant) = variant else
        {
            return false;
        };
        let eflc_variant = variant.eq_ignore_ascii_case("eflc");
        return eflc_variant && self == SavesStrategy::GtaIv;
    }

    /// Folders inside the game tree, relative to its root, where the game or
    /// its script runtime writes the player's data during play. A game save
    /// lives outside the game tree; these do not. An environment is a copy of
    /// the game tree, so a rebuild carries them into the new copy instead of
    /// discarding them with the old one.
    pub(crate) fn game_tree_user_data_folders(self) -> &'static [&'static str]
    {
        return match self
        {
            SavesStrategy::GtaSa => &SA_GAME_TREE_USER_DATA,
            SavesStrategy::GtaIv
            | SavesStrategy::GtaV
            | SavesStrategy::SaintsRow2
            | SavesStrategy::SaintsRow3
            | SavesStrategy::SaintsRow3Remastered => &[],
        };
    }
}

/// Where San Andreas keeps the player's data inside the game tree: CLEO's
/// per-save-slot script state.
pub(super) const SA_GAME_TREE_USER_DATA: [&str; 1] = ["CLEO/cleo_saves"];

impl GameAdapterId
{
    /// The save strategy this adapter's selected `StrategySelection.saves`
    /// names. Execution routes through it, so the strategy reported for a
    /// variant is the one that runs.
    pub(crate) fn saves_strategy(self) -> SavesStrategy
    {
        let selected = self.strategy_selection().saves;
        return SavesStrategy::from_id(&selected).unwrap_or_else(|| {
            crate::logging::log_warn!(
                "adapter {} selects unknown saves strategy `{selected}`; using its default",
                self.as_str()
            );
            return SavesStrategy::for_adapter(self);
        });
    }

    pub(crate) fn save_locations(self) -> SaveLocations
    {
        return self.saves_strategy().save_locations();
    }

    pub(crate) fn save_snapshot_kind(self) -> SaveSnapshotKind
    {
        return self.saves_strategy().save_snapshot_kind();
    }

    pub(crate) fn save_scan_kind(self) -> SaveScanKind
    {
        return self.saves_strategy().save_scan_kind();
    }

    pub(crate) fn is_save_folder_preferring_eflc(self, variant: Option<&str>) -> bool
    {
        return self.saves_strategy().is_save_folder_preferring_eflc(variant);
    }

    pub(crate) fn game_tree_user_data_folders(self) -> &'static [&'static str]
    {
        return self.saves_strategy().game_tree_user_data_folders();
    }
}
