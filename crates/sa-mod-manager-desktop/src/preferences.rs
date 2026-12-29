// check-test-coverage: allow-untested The tests in this file exercise these units and are named for the behavior they guarantee, not for each function they touch.
use crate::prelude::*;

/// Fixture values: the window size under judgment is what this names.
#[cfg(test)]
const SAMPLE_LARGE_HEIGHT: f32 = 999_999.0;

use super::window::{BesideGameLook, GameView};
use super::state::UiTab;

const UI_STATE_FILE: &str = "ui-state.json";
const DEFAULT_KEEP_VERSIONS: usize = 3;
const DEFAULT_WIDTH: f32 = 1180.0;
const DEFAULT_HEIGHT: f32 = 760.0;
/// Guard against a corrupt or hostile state file resizing the window to something
/// unusable; clamp restored dimensions into a sane range.
const MIN_WINDOW_SIDE: f32 = 480.0;
const MAX_WINDOW_SIDE: f32 = 8192.0;
const WINDOW_SIZE_DIMENSIONS: usize = 2;

/// UI-only session state persisted between runs: last game folder, profile,
/// open tab, dark-mode choice, and window size. Kept separate from the settings
/// config so it can be rewritten freely without touching user-authored rules.
#[derive(Clone, Serialize, Deserialize)]
pub(super) struct UiPreferences
{
    #[serde(default)]
    pub(super) game_root: String,
    #[serde(default)]
    pub(super) profile: String,
    #[serde(default)]
    pub(super) tab: String,
    #[serde(default = "is_default_dark_mode")]
    pub(super) dark_mode: bool,
    /// Hints say only what a thing is called and how it stands.
    #[serde(default)]
    pub(super) short_hints: bool,
    #[serde(default = "default_width")]
    pub(super) width: f32,
    #[serde(default = "default_height")]
    pub(super) height: f32,
    /// Whether the window filled the screen when it was closed. It opens so
    /// again, and so the first time; `width` and `height` are its size when it
    /// does not.
    #[serde(default = "is_default_maximized")]
    pub(super) maximized: bool,
    /// The small window beside a running game.
    #[serde(default)]
    pub(super) beside_game: BesideGameLook,
    /// How the map and the checklist of each game were left, by its folder.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty", deserialize_with = "readable_views")]
    pub(super) views: BTreeMap<String, GameView>,
    /// Where the Import page looks for downloads, when that is not where Windows saves them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) downloads_folder: Option<PathBuf>,
    /// How many earlier versions of a mod stay when the older ones are cleared away.
    #[serde(default = "default_keep_versions")]
    pub(super) keep_versions: usize,
}

/// A view that another version wrote differently is left out; the rest of the
/// preferences do not depend on it.
fn readable_views<'d, D>(deserializer: D) -> Result<BTreeMap<String, GameView>, D::Error>
where
    D: serde::Deserializer<'d>,
{
    let written = BTreeMap::<String, serde_json::Value>::deserialize(deserializer)?;
    let read = written.into_iter().filter_map(|(game, view)| {
        return serde_json::from_value(view).ok().map(|view| return (game, view));
    });
    return Ok(read.collect());
}

fn is_default_dark_mode() -> bool
{
    return true;
}

fn is_default_maximized() -> bool
{
    return true;
}

fn default_keep_versions() -> usize
{
    return DEFAULT_KEEP_VERSIONS;
}

fn default_width() -> f32
{
    return DEFAULT_WIDTH;
}

fn default_height() -> f32
{
    return DEFAULT_HEIGHT;
}

impl Default for UiPreferences
{
    fn default() -> Self
    {
        return Self {
            game_root: String::new(),
            profile: String::new(),
            tab: String::new(),
            dark_mode: is_default_dark_mode(),
            short_hints: false,
            width: DEFAULT_WIDTH,
            height: DEFAULT_HEIGHT,
            maximized: is_default_maximized(),
            beside_game: BesideGameLook::default(),
            views: BTreeMap::new(),
            downloads_folder: None,
            keep_versions: DEFAULT_KEEP_VERSIONS,
        };
    }
}

impl UiPreferences
{
    /// Best-effort load; any missing/unreadable/corrupt file yields defaults so a
    /// broken preferences file can never block the UI from opening.
    pub(super) fn load() -> Self
    {
        return Self::load_written().unwrap_or_default();
    }

    /// What the file has, or `None` without one that can be read.
    pub(super) fn load_written() -> Option<Self>
    {
        let text = read_capped(&ui_state_path()?, MAX_CONTROL_FILE_BYTES).ok()?;
        return serde_json::from_str(&text).ok();
    }

    /// Best-effort save; a write failure is intentionally ignored, since losing a
    /// UI preference is never worth surfacing an error over the actual work.
    pub(super) fn save(&self)
    {
        let Some(path) = ui_state_path() else {
            return;
        };
        if let Some(parent) = path.parent()
        {
            if let Err(err) = fs::create_dir_all(parent)
            {
                log_warn!("could not create UI state directory {}: {err}", parent.display());
                return;
            }
        }
        if let Ok(text) = serde_json::to_string_pretty(self)
        {
            if let Err(err) = write_text_atomic(&path, &format!("{text}\n"))
            {
                log_warn!("could not save UI preferences {}: {err}", path.display());
            }
        }
    }

    /// Leave what another window chose since: a choice that is still as this window found
    /// it, `as_it_was`, is taken from the file. Where the window is and what it shows are
    /// its own.
    pub(super) fn leave_choices_of_others(&mut self, as_it_was: &Self, on_disk: &Self)
    {
        fn left<Choice: PartialEq + Clone>(own: &mut Choice, before: &Choice, on_disk: &Choice)
        {
            if own == before
            {
                own.clone_from(on_disk);
            }
        }
        left(&mut self.dark_mode, &as_it_was.dark_mode, &on_disk.dark_mode);
        left(&mut self.short_hints, &as_it_was.short_hints, &on_disk.short_hints);
        left(&mut self.beside_game, &as_it_was.beside_game, &on_disk.beside_game);
        left(&mut self.downloads_folder, &as_it_was.downloads_folder, &on_disk.downloads_folder);
        left(&mut self.keep_versions, &as_it_was.keep_versions, &on_disk.keep_versions);
    }

    /// The restored window size, clamped so a bad file cannot open an unusable
    /// window.
    pub(super) fn window_size(&self) -> [f32; WINDOW_SIZE_DIMENSIONS]
    {
        // literal: allow UI tuning threshold is local to this control
        return [
            self.width.clamp(MIN_WINDOW_SIDE, MAX_WINDOW_SIDE),
            self.height.clamp(MIN_WINDOW_SIDE, MAX_WINDOW_SIDE),
        ];
    }

    /// The saved tab, or Home when nothing valid was persisted.
    pub(super) fn tab(&self) -> UiTab
    {
        return UiTab::from_key(&self.tab).unwrap_or(UiTab::Home);
    }

    /// A cheap signature used to detect changes worth writing to disk.
    pub(super) fn signature(&self) -> String
    {
        return format!(
            "{}|{}|{}|{}|{}|{}x{}|{}|{:?}|{:?}|{:?}|{}",
            self.game_root,
            self.profile,
            self.tab,
            self.dark_mode,
            self.short_hints,
            self.width.round(),
            self.height.round(),
            self.maximized,
            self.beside_game,
            self.views,
            self.downloads_folder,
            self.keep_versions
        );
    }
}

/// A sibling of the settings config file, so both live in the same per-user
/// directory and honor the same `SA_MOD_MANAGER_CONFIG` override location.
fn ui_state_path() -> Option<PathBuf>
{
    return crate::settings::config_file_path().map(|path| path.with_file_name(UI_STATE_FILE));
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn defaults_and_corrupt_input_round_trip_to_safe_values()
    {
        // Missing fields fall back to defaults rather than failing to parse.
        let partial: UiPreferences = serde_json::from_str("{\"tab\":\"run\"}")
            .expect("the test fixture is created before this assertion reads it");
        assert_eq!(partial.tab, "run");
        assert!(partial.dark_mode);
        assert_eq!(partial.window_size(), [DEFAULT_WIDTH, DEFAULT_HEIGHT]);
        assert!(matches!(partial.tab(), UiTab::Run));
        assert!(partial.beside_game.is_above, "a small window beside a game has to be seen");
        assert!(partial.maximized, "a window opens maximized until it was left smaller");

        // One unreadable view costs that view and nothing else.
        let later: UiPreferences =
            serde_json::from_str(r#"{"tab":"run","views":{"a":{"looked_at":"here"},"b":{"only_missing":true}}}"#)
                .expect("a later version's file reads");
        assert_eq!(later.tab, "run");
        assert_eq!(later.views.keys().collect::<Vec<_>>(), ["b"]);

        // Out-of-range or malformed sizes are clamped into a usable window.
        let hostile = UiPreferences {
            width: 1.0,
            height: SAMPLE_LARGE_HEIGHT,
            ..UiPreferences::default()
        };
        assert_eq!(hostile.window_size(), [MIN_WINDOW_SIDE, MAX_WINDOW_SIDE]);

        // Unknown tab keys degrade to Home instead of panicking.
        let unknown = UiPreferences {
            tab: "does-not-exist".to_string(),
            ..UiPreferences::default()
        };
        assert!(matches!(unknown.tab(), UiTab::Home));
    }

    #[test]
    fn what_another_window_chose_is_not_taken_back()
    {
        let opened = UiPreferences::default();
        let of_the_other = UiPreferences { dark_mode: false, keep_versions: 9, tab: "map".to_string(), ..opened.clone() };
        let mut own = UiPreferences { keep_versions: 5, short_hints: true, tab: "mods".to_string(), ..opened.clone() };
        own.leave_choices_of_others(&opened, &of_the_other);
        assert!(!own.dark_mode, "the other window has the light theme now");
        assert!(own.short_hints && own.keep_versions == 5, "what was chosen here last counts");
        assert_eq!(own.tab, "mods", "each window opens where it was left");
    }

    #[test]
    fn signature_tracks_meaningful_changes()
    {
        let base = UiPreferences::default();
        let changed = UiPreferences {
            profile: "vanilla-plus".to_string(),
            ..Default::default()
        };
        assert_ne!(base.signature(), changed.signature());
    }
}
