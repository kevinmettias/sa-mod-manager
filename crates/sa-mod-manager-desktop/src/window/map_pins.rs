//! The user's own pins and notes while a game is open. The file is read again
//! before every change is written, so a second window's pins stay in it.

use super::{BTreeMap, Duration, Instant, Path, PathBuf};
use super::map_panel::MarkerKey;
use crate::capabilities::world_map::MapMarker;
use crate::capabilities::world_map::pins::{Hiding, MapPin, OwnPins};
use crate::prelude::log_warn;

/// How long typing rests before it is written.
const WRITE_AFTER: Duration = Duration::from_millis(600);

/// What was typed and is not in the file yet.
#[derive(Default)]
struct Typed
{
    pins: BTreeMap<u32, MapPin>,
    /// By category and item.
    notes: BTreeMap<(String, String), String>,
    /// When the last letter came in; `None` once a write was tried.
    since: Option<Instant>,
}

impl Typed
{
    fn is_empty(&self) -> bool
    {
        return self.pins.is_empty() && self.notes.is_empty();
    }

    fn put_into(&self, own: &mut OwnPins)
    {
        for pin in self.pins.values()
        {
            own.change(pin.clone());
        }
        for ((category, item), note) in &self.notes
        {
            own.set_note(category, item, note);
        }
    }
}

#[derive(Default)]
pub(crate) struct PinBoard
{
    /// What the file held when it was last read, with what was typed since.
    own: OwnPins,
    typed: Typed,
    /// The game folder they are kept in.
    home: Option<PathBuf>,
    /// Why the file that is there cannot be read. It is not written over.
    problem: Option<String>,
    /// Grows when a number can stand for another pin than before.
    edition: u32,
    /// Grows whenever the pins or notes change, for what was worked out from them before.
    revision: u64,
    /// The pin whose card is open.
    pub(crate) selected: Option<u32>,
}

impl PinBoard
{
    /// Read the pins of a game that was not open before.
    pub(super) fn follow(&mut self, game_root: &Path)
    {
        if self.home.as_deref() == Some(game_root)
        {
            return;
        }
        if let Err(reason) = self.flush()
        {
            log_warn!("{reason}");
        }
        let edition = self.edition.saturating_add(1);
        let revision = self.revision.saturating_add(1);
        *self = Self { home: Some(game_root.to_path_buf()), edition, revision, ..Self::default() };
        self.read_again();
    }

    /// Take up what is in the file now, for example from another window.
    pub(crate) fn read_again(&mut self)
    {
        let Some(game_root) = &self.home else
        {
            return;
        };
        self.revision = self.revision.saturating_add(1);
        match OwnPins::load(game_root)
        {
            Ok(mut own) =>
            {
                self.typed.put_into(&mut own);
                self.own = own;
                self.problem = None;
            }
            Err(err) => self.problem = Some(err.to_string()),
        }
    }

    /// Grows whenever the pins or notes change, so what was worked out from them can be kept.
    pub(crate) fn revision(&self) -> u64
    {
        return self.revision;
    }

    pub(crate) fn pins(&self) -> &[MapPin]
    {
        return self.own.pins();
    }

    /// Why the pins cannot be read or kept.
    pub(crate) fn problem(&self) -> Option<&str>
    {
        return self.problem.as_deref();
    }

    /// A part of the id of every text field for a pin or a note, so that undo
    /// in one never brings back the text of another.
    pub(crate) fn edition(&self) -> u32
    {
        return self.edition;
    }

    pub(crate) fn selected_pin(&self) -> Option<&MapPin>
    {
        return self.own.pin(self.selected?);
    }

    pub(crate) fn note(&self, category: &str, item: &str) -> Option<&str>
    {
        return self.own.note(category, item);
    }

    /// How the user hid a marker, if they did.
    pub(crate) fn hiding(&self, marker: &MapMarker) -> Option<Hiding>
    {
        return self.own.hiding(&marker.category, &marker.item_id);
    }

    /// Whether the user hid anything at all.
    pub(crate) fn has_hidden(&self) -> bool
    {
        return self.own.has_hidden();
    }

    /// Everything the user hid.
    pub(crate) fn hidden(&self) -> impl Iterator<Item = (MarkerKey, Hiding)>
    {
        return self.own.hidden().map(|(category, item, hiding)| {
            return (MarkerKey { category: category.to_string(), item: item.to_string() }, hiding);
        });
    }

    /// Hide these items, or show them again.
    pub(crate) fn set_hiding(&mut self, keys: &[MarkerKey], hiding: Option<Hiding>) -> Result<(), String>
    {
        return self.write(|own| {
            for key in keys
            {
                own.set_hiding(&key.category, &key.item, hiding);
            }
        });
    }

    /// Set a pin and open its card.
    pub(crate) fn add(&mut self, world: [f64; 2]) -> Result<(), String>
    {
        let mut id = None;
        self.write(|own| id = Some(own.add(world)))?;
        self.selected = id;
        self.edition = self.edition.saturating_add(1);
        return Ok(());
    }

    /// Show a pin and its card without keeping it, for a picture of the map.
    pub(super) fn show_unkept(&mut self, game_root: &Path, world: [f64; 2])
    {
        self.follow(game_root);
        self.selected = Some(self.own.add(world));
    }

    /// Hide an item without keeping that, for a picture of the map.
    pub(super) fn hide_unkept(&mut self, game_root: &Path, category: &str, item: &str, hiding: Hiding)
    {
        self.follow(game_root);
        self.own.set_hiding(category, item, Some(hiding));
        self.revision = self.revision.saturating_add(1);
    }

    pub(crate) fn remove(&mut self, id: u32) -> Result<(), String>
    {
        self.typed.pins.remove(&id);
        self.write(|own| own.remove(id))?;
        self.selected = self.selected.filter(|selected| return *selected != id);
        return Ok(());
    }

    /// Take in what is being typed. It is written once the typing rests.
    pub(crate) fn change(&mut self, pin: MapPin)
    {
        self.own.change(pin.clone());
        self.typed.pins.insert(pin.id, pin);
        self.typed.since = Some(Instant::now());
        self.revision = self.revision.saturating_add(1);
    }

    pub(crate) fn set_note(&mut self, category: &str, item: &str, note: &str)
    {
        self.own.set_note(category, item, note);
        self.revision = self.revision.saturating_add(1);
        self.typed.notes.insert((category.to_string(), item.to_string()), note.to_string());
        self.typed.since = Some(Instant::now());
    }

    /// Write what was typed when the typing has rested.
    pub(crate) fn write_rested(&mut self) -> Result<(), String>
    {
        let has_rested = self.typed.since.is_some_and(|since| return since.elapsed() >= WRITE_AFTER);
        return if has_rested { self.flush() } else { Ok(()) };
    }

    /// Write what was typed now: the window or the game is about to close.
    pub(crate) fn flush(&mut self) -> Result<(), String>
    {
        self.typed.since = None;
        return if self.typed.is_empty() { Ok(()) } else { self.write(|_| {}) };
    }

    /// Make one change to the pins as the file has them now. When that fails
    /// nothing has changed, and what was typed goes along with the next write.
    fn write(&mut self, change: impl FnOnce(&mut OwnPins)) -> Result<(), String>
    {
        let unkept = |reason: String| return format!("Your pins and notes cannot be kept: {reason}");
        let Some(game_root) = self.home.clone().filter(|home| return home.is_dir()) else
        {
            return Err(unkept("no game folder is open".to_string()));
        };
        self.read_again();
        if let Some(reason) = &self.problem
        {
            return Err(unkept(reason.clone()));
        }
        let mut own = self.own.clone();
        change(&mut own);
        own.store(&game_root).map_err(|err| return unkept(err.to_string()))?;
        self.own = own;
        self.typed = Typed::default();
        return Ok(());
    }
}

#[cfg(test)]
mod tests
{
    use super::PinBoard;
    use crate::prelude::{PathBuf, fs};

    /// A folder with one game folder of each name in it.
    fn games(test: &str, names: &[&str]) -> (PathBuf, Vec<PathBuf>)
    {
        let root = std::env::temp_dir().join(format!("sa-mod-manager-{test}-{}", std::process::id()));
        let games: Vec<PathBuf> = names.iter().map(|name| return root.join(name)).collect();
        for game in &games
        {
            fs::create_dir_all(game.join(".sa-mod-manager").join("map")).expect("create a game folder");
        }
        return (root, games);
    }

    fn board_of(game: &std::path::Path) -> PinBoard
    {
        let mut board = PinBoard::default();
        board.follow(game);
        return board;
    }

    #[test]
    fn pins_are_kept_for_each_game_and_a_damaged_file_is_not_written_over()
    {
        let (root, games) = games("pin-board", &["one", "other"]);
        let [one, other] = games.as_slice() else { panic!("two games") };
        let mut board = board_of(one);
        board.add([1.0, 2.0]).expect("set a pin");
        assert_eq!(board.selected_pin().map(|pin| return pin.world), Some([1.0, 2.0]));

        let file = other.join(".sa-mod-manager").join("map").join("pins.json");
        fs::write(&file, "{").expect("write a damaged file");
        board.follow(other);
        assert!(board.pins().is_empty(), "the pins of another game are not shown");
        assert!(board.problem().is_some(), "the window says so before anything is set");
        assert!(board.add([3.0, 4.0]).is_err());
        assert!(board.pins().is_empty(), "a pin that cannot be kept is not shown");
        assert_eq!(fs::read_to_string(&file).expect("read it"), "{", "it is left as it was");
        fs::write(&file, "{}").expect("repair it");
        board.add([3.0, 4.0]).expect("the repaired file takes pins");
        assert!(board.problem().is_none());

        board.follow(one);
        assert_eq!(board.pins().len(), 1);
        fs::remove_dir_all(&root).expect("remove the folders");
    }

    #[test]
    fn two_windows_on_one_game_keep_each_others_pins()
    {
        let (root, games) = games("pin-windows", &["game"]);
        let game = games.first().expect("one game");
        let (mut first, mut second) = (board_of(game), board_of(game));
        second.add([1.0, 1.0]).expect("the second window sets a pin");
        first.add([2.0, 2.0]).expect("the first one too");
        first.set_note("tags", "tag-1", "behind the wall");
        assert_eq!(first.write_rested(), Ok(()), "typing has not rested yet");
        assert_eq!(board_of(game).note("tags", "tag-1"), None);
        second.set_note("tags", "tag-2", "on the roof");
        first.flush().expect("write the first note");
        second.flush().expect("write the second note");
        let kept = board_of(game);
        let worlds: Vec<[f64; 2]> = kept.pins().iter().map(|pin| return pin.world).collect();
        assert_eq!(worlds, [[1.0, 1.0], [2.0, 2.0]]);
        assert_eq!(kept.note("tags", "tag-1"), Some("behind the wall"));
        assert_eq!(kept.note("tags", "tag-2"), Some("on the roof"));
        fs::remove_dir_all(&root).expect("remove the folder");
    }

    #[test]
    fn what_was_typed_is_written_when_another_game_opens()
    {
        let (root, games) = games("pin-typing", &["one", "other"]);
        let [one, other] = games.as_slice() else { panic!("two games") };
        let mut board = board_of(one);
        board.add([1.0, 2.0]).expect("set a pin");
        let mut pin = board.selected_pin().expect("its card is open").clone();
        pin.name = "Good car".to_string();
        let edition = board.edition();
        board.change(pin);
        board.follow(other);
        assert_ne!(board.edition(), edition, "pin 1 of this game is another pin");
        assert_eq!(board_of(one).pins().first().map(|pin| return pin.name.as_str()), Some("Good car"));
        fs::remove_dir_all(&root).expect("remove the folders");
    }
}
