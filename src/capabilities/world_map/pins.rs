//! What the user puts on the map: pins at places of their own, and notes on the
//! checklist's items. Both are kept in the manager's folder of the game.

use crate::prelude::*;

const PINS_FILE: &str = "pins.json";

/// A place the user marked.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct MapPin
{
    /// Tells the pins apart; a number is not used again while its pin exists.
    pub(crate) id: u32,
    pub(crate) name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub(crate) note: String,
    pub(crate) world: [f64; 2],
    #[serde(default)]
    pub(crate) is_done: bool,
}

/// The user's pins and notes for one game.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct OwnPins
{
    #[serde(default)]
    pins: Vec<MapPin>,
    /// Notes on checklist items, by `category/item`.
    #[serde(default)]
    notes: BTreeMap<String, String>,
}

impl OwnPins
{
    /// What is kept for one game; nothing when no pin was set yet.
    pub(crate) fn load(game_root: &Path) -> Result<Self, AppError>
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

    pub(crate) fn store(&self, game_root: &Path) -> Result<(), AppError>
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

    pub(crate) fn pins(&self) -> &[MapPin]
    {
        return &self.pins;
    }

    pub(crate) fn pin(&self, id: u32) -> Option<&MapPin>
    {
        return self.pins.iter().find(|pin| return pin.id == id);
    }

    /// Set a pin, and return its number.
    pub(crate) fn add(&mut self, world: [f64; 2]) -> u32
    {
        let id = self.pins.iter().map(|pin| return pin.id).max().unwrap_or(0).saturating_add(1);
        self.pins.push(MapPin { id, name: format!("Pin {id}"), world, ..MapPin::default() });
        return id;
    }

    /// Put `changed` in the place of the pin with its number.
    pub(crate) fn change(&mut self, changed: MapPin)
    {
        if let Some(pin) = self.pins.iter_mut().find(|pin| return pin.id == changed.id)
        {
            *pin = changed;
        }
    }

    pub(crate) fn remove(&mut self, id: u32)
    {
        self.pins.retain(|pin| return pin.id != id);
    }

    pub(crate) fn note(&self, category: &str, item: &str) -> Option<&str>
    {
        return self.notes.get(&note_key(category, item)).map(String::as_str);
    }

    /// Keep a note on an item; an empty one takes it away.
    pub(crate) fn set_note(&mut self, category: &str, item: &str, note: &str)
    {
        let key = note_key(category, item);
        if note.trim().is_empty()
        {
            self.notes.remove(&key);
            return;
        }
        self.notes.insert(key, note.to_string());
    }
}

fn note_key(category: &str, item: &str) -> String
{
    return format!("{category}/{item}");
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
        own.store(&root).expect("store them");
        let read = OwnPins::load(&root).expect("read them again");
        assert_eq!(read, own);
        assert_eq!(read.note("cds", "cd-01"), Some("needs the boat"));
        assert_eq!(read.note("cds", "cd-02"), None, "an empty note is none");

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
