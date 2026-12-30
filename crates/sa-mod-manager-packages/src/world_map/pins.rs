//! What the user puts on the map: pins at places of their own, and notes on the
//! checklist's items. Both are kept in the manager's folder of the game.

use crate::prelude::*;
use crate::progress::item_key;
use sa_mod_manager_foundation::state::{MAX_CONTROL_FILE_BYTES, read_capped};

const PINS_FILE: &str = "pins.json";

/// A place the user marked.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct MapPin
{
    /// Tells the pins apart; a number is not used again while its pin exists.
    pub id: u32,
    pub name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub note: String,
    pub world: [f64; 2],
    #[serde(default)]
    pub is_done: bool,
}

/// How a checklist item is drawn that the user hid.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Hiding
{
    /// It can be seen through, and still be clicked.
    Faded,
    /// Not at all.
    Invisible,
}

/// The user's pins and notes for one game, and what they hid.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct OwnPins
{
    #[serde(default)]
    pins: Vec<MapPin>,
    /// Notes on checklist items, by `category/item`.
    #[serde(default)]
    notes: BTreeMap<String, String>,
    /// Hidden checklist items, by `category/item`.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    hidden: BTreeMap<String, Hiding>,
}

impl OwnPins
{
    /// What is kept for one game; nothing when no pin was set yet.
    pub fn load(game_root: &Path) -> Result<Self, AppError>
    {
        let path = pins_path(game_root);
        if !path.exists()
        {
            return Ok(Self::default());
        }
        let text = read_capped(&path, MAX_CONTROL_FILE_BYTES)?;
        return serde_json::from_str(&text)
            .map_err(|err| return AppError::Tool(format!("read {}: {err}", path.display())));
    }

    pub fn store(&self, game_root: &Path) -> Result<(), AppError>
    {
        let path = pins_path(game_root);
        if let Some(parent) = path.parent()
        {
            fs::create_dir_all(parent)?;
        }
        let text = serde_json::to_string_pretty(self)
            .map_err(|err| return AppError::Tool(format!("write {}: {err}", path.display())))?;
        return write_bytes_atomic(&path, text.as_bytes());
    }

    pub fn pins(&self) -> &[MapPin]
    {
        return &self.pins;
    }

    pub fn pin(&self, id: u32) -> Option<&MapPin>
    {
        return self.pins.iter().find(|pin| return pin.id == id);
    }

    /// Set a pin, and return its number.
    pub fn add(&mut self, world: [f64; 2]) -> u32
    {
        let id = self.pins.iter().map(|pin| return pin.id).max().unwrap_or(0).saturating_add(1);
        self.pins.push(MapPin { id, name: format!("Pin {id}"), world, ..MapPin::default() });
        return id;
    }

    /// Put `changed` in the place of the pin with its number.
    pub fn change(&mut self, changed: MapPin)
    {
        if let Some(pin) = self.pins.iter_mut().find(|pin| return pin.id == changed.id)
        {
            *pin = changed;
        }
    }

    pub fn remove(&mut self, id: u32)
    {
        self.pins.retain(|pin| return pin.id != id);
    }

    pub fn note(&self, category: &str, item: &str) -> Option<&str>
    {
        // Building the key asks for a string; with no notes at all none is wanted, and with
        // a few of them looking through is cheaper than making one for every place.
        if self.notes.is_empty()
        {
            return None;
        }
        if self.notes.len() <= 16
        {
            return self.notes.iter().find_map(|(key, note)| {
                let (known_category, known_item) = key.split_once('/')?;
                return (known_category == category && known_item == item).then_some(note.as_str());
            });
        }
        return self.notes.get(&item_key(category, item)).map(String::as_str);
    }

    /// Keep a note on an item; an empty one takes it away.
    pub fn set_note(&mut self, category: &str, item: &str, note: &str)
    {
        let key = item_key(category, item);
        if note.trim().is_empty()
        {
            self.notes.remove(&key);
            return;
        }
        self.notes.insert(key, note.to_string());
    }

    /// How an item is hidden, if it is.
    pub fn hiding(&self, category: &str, item: &str) -> Option<Hiding>
    {
        // Building the key asks for a string; with nothing hidden none is wanted, and with
        // a few hidden items looking through is cheaper than making one for every place.
        if self.hidden.is_empty()
        {
            return None;
        }
        if self.hidden.len() <= 16
        {
            return self.hidden.iter().find_map(|(key, hiding)| {
                let (known_category, known_item) = key.split_once('/')?;
                return (known_category == category && known_item == item).then_some(*hiding);
            });
        }
        return self.hidden.get(&item_key(category, item)).copied();
    }

    /// Hide an item, or show it again.
    pub fn set_hiding(&mut self, category: &str, item: &str, hiding: Option<Hiding>)
    {
        let key = item_key(category, item);
        match hiding
        {
            Some(hiding) => drop(self.hidden.insert(key, hiding)),
            None => drop(self.hidden.remove(&key)),
        }
    }

    /// Whether anything is hidden at all, without reading the keys.
    #[must_use]
    pub fn has_hidden(&self) -> bool
    {
        return !self.hidden.is_empty();
    }

    /// Every hidden item: its category, its id, and how it is hidden.
    pub fn hidden(&self) -> impl Iterator<Item = (&str, &str, Hiding)>
    {
        return self.hidden.iter().filter_map(|(key, hiding)| {
            let (category, item) = key.split_once('/')?;
            return Some((category, item, *hiding));
        });
    }
}

fn pins_path(game_root: &Path) -> PathBuf
{
    return state_directory(game_root).join("map").join(PINS_FILE);
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn pins_and_notes_come_back_and_a_damaged_file_is_reported()
    {
        let root = std::env::temp_dir().join(format!("sa-mod-manager-map-pins-{}", std::process::id()));
        fs::create_dir_all(&root).expect("create the game folder");
        assert_eq!(OwnPins::load(&root).expect("no file yet"), OwnPins::default());

        let mut own = OwnPins::default();
        let first = own.add([10.0, -20.5]);
        let second = own.add([1.0, 2.0]);
        let mut changed = own.pin(second).expect("the second pin").clone();
        changed.name = "Good car".to_string();
        changed.is_done = true;
        own.change(changed);
        own.set_note("cds", "cd-01", "needs the boat");
        own.set_note("cds", "cd-02", "  ");
        own.set_hiding("cds", "cd-03", Some(Hiding::Faded));
        own.set_hiding("cds", "cd-04", Some(Hiding::Invisible));
        own.store(&root).expect("store them");
        let read = OwnPins::load(&root).expect("read them again");
        assert_eq!(read, own);
        assert_eq!(read.note("cds", "cd-01"), Some("needs the boat"));
        assert_eq!(read.note("cds", "cd-02"), None, "an empty note is none");
        assert_eq!(read.hiding("cds", "cd-03"), Some(Hiding::Faded));
        assert_eq!(read.hidden().collect::<Vec<_>>(), [("cds", "cd-03", Hiding::Faded), ("cds", "cd-04", Hiding::Invisible)]);
        own.set_hiding("cds", "cd-03", None);
        assert_eq!(own.hiding("cds", "cd-03"), None);

        own.remove(first);
        assert_eq!(own.add([0.0, 0.0]), 3, "a number in use is not given twice");
        own.set_note("cds", "cd-01", "");
        assert_eq!(own.note("cds", "cd-01"), None);

        fs::write(pins_path(&root), "{").expect("damage the file");
        let error = OwnPins::load(&root).expect_err("a damaged file is no empty list");
        assert!(error.to_string().contains(PINS_FILE), "{error}");
        fs::remove_dir_all(&root).expect("remove the game folder");
    }
}
