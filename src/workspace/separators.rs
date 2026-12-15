// check-test-coverage: allow-untested The tests in this file exercise these units and are named for the behavior they guarantee, not for each function they touch.
use crate::prelude::*;

/// Fixture values: the separator under judgment is what this names.
#[cfg(test)]
const SAMPLE_POSITION: usize = 4;

/// A labeled divider row in a profile's load-order list (MO2's separators). It is
/// purely organizational: `position` is a *display slot* — the separator renders
/// immediately above the mod currently at that slot — so it is decoupled from the
/// mods' own load order and survives mod reordering without touching it. Stored
/// per profile under `.sa-mod-manager/separators/<profile>.json`.
#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub(crate) struct Separator
{
    pub(crate) id: String,
    pub(crate) name: String,
    pub(crate) position: usize,
}

#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
struct SeparatorsFile
{
    version: u32,
    separators: Vec<Separator>,
}

/// Read a profile's separators (sorted by position), or an empty list when none
/// are saved / the file is unreadable — separators are optional cosmetics.
pub(crate) fn read_separators(state_root: &Path, profile: &str) -> Vec<Separator>
{
    let path = separators_path(state_root, profile);
    let Ok(text) = read_capped(&path, MAX_CONTROL_FILE_BYTES) else {
        return Vec::new();
    };
    let mut separators = serde_json::from_str::<SeparatorsFile>(&text)
        .map(|file| file.separators)
        .unwrap_or_default();
    separators.sort_by_key(|separator| separator.position);
    return separators;
}

/// Persist a profile's separators, changed from what `read_separators` gave.
/// A file that cannot be read is refused rather than overwritten: it read as
/// no separators, so writing would drop every one it holds.
pub(crate) fn write_separators(
    state_root: &Path,
    profile: &str,
    separators: &[Separator],
) -> Result<(), AppError>
{
    let path = separators_path(state_root, profile);
    crate::reporting::ensure_store_replaceable::<SeparatorsFile>(
        &path,
        MAX_CONTROL_FILE_BYTES,
        "separators",
    )?;
    return replace_separators(state_root, profile, separators);
}

/// Set a profile's separators outright, whatever the file held: an imported
/// mod order or profile bundle brings its own.
pub(crate) fn replace_separators(
    state_root: &Path,
    profile: &str,
    separators: &[Separator],
) -> Result<(), AppError>
{
    if let Some(game_root) = state_root.parent()
    {
        before_game_state_write(
            game_root,
            &format!("separators:{profile}"),
            StateWriteKind::Routine,
        )?;
    }
    let path = separators_path(state_root, profile);
    if let Some(parent) = path.parent()
    {
        fs::create_dir_all(parent)
            .with_context(|| format!("create separators directory {}", parent.display()))?;
    }
    let file = SeparatorsFile {
        version: 1,
        separators: separators.to_vec(),
    };
    let mut text = serde_json::to_string_pretty(&file)
        .map_err(|err| AppError::Usage(format!("serialize separators: {err}")))?;
    text.push('\n');
    write_text_atomic(&path, &text).with_context(|| format!("write separators {}", path.display()))?;
    return Ok(());
}

/// The display slots `removed` entries hold in the list a profile shows: every
/// mod, disabled ones included, in load order (then id).
pub(crate) fn shown_slots(
    mods: &[ProfileModEntry],
    removed: impl Fn(&ProfileModEntry) -> bool,
) -> Vec<usize>
{
    let mut shown: Vec<&ProfileModEntry> = mods.iter().collect();
    shown.sort_by(|left, right| {
        left.load_order
            .cmp(&right.load_order)
            .then_with(|| left.id.cmp(&right.id))
    });
    return shown
        .iter()
        .enumerate()
        .filter(|(_, entry)| removed(entry))
        .map(|(slot, _)| slot)
        .collect();
}

/// Keep each of a profile's separators above the same mod after the mods at
/// `removed_slots` left its list: every removed slot above a separator moves
/// it up one. A separator whose own mod left now sits above the next one.
pub(crate) fn shift_separators_after_removal(
    state_root: &Path,
    profile: &str,
    removed_slots: &[usize],
) -> Result<(), AppError>
{
    if removed_slots.is_empty()
    {
        return Ok(());
    }
    let separators = read_separators(state_root, profile);
    if separators.is_empty()
    {
        return Ok(());
    }
    let shifted: Vec<Separator> = separators
        .into_iter()
        .map(|mut separator| {
            let above = removed_slots
                .iter()
                .filter(|slot| **slot < separator.position)
                .count();
            separator.position = separator.position.saturating_sub(above);
            return separator;
        })
        .collect();
    return write_separators(state_root, profile, &shifted);
}

pub(crate) fn separators_path(state_root: &Path, profile: &str) -> PathBuf
{
    return state_root
        .join("separators")
        .join(format!("{}.json", safe_name(profile)));
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn separators_round_trip_sorted_by_position()
    {
        let root = state_root("round_trip");
        let separators = vec![
            Separator {
                id: "b".to_string(),
                name: "Vehicles".to_string(),
                position: SAMPLE_POSITION,
            },
            Separator {
                id: "a".to_string(),
                name: "Graphics".to_string(),
                position: 0,
            },
        ];
        write_separators(&root, "default", &separators)
            .expect("the test fixture is created before this assertion reads it");
        let read = read_separators(&root, "default");

        // Read back sorted by position.
        let names: Vec<&str> = read.iter().map(|sep| sep.name.as_str()).collect();
        assert_eq!(names, vec!["Graphics", "Vehicles"]);
        assert_eq!(read.first().map(|sep| sep.position), Some(0));
        fs::remove_dir_all(&root)
            .expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn saving_separators_never_replaces_a_file_it_could_not_read()
    {
        // An unreadable separators file reads as none, so adding one
        // separator in the UI wrote just that one over every other.
        let root = state_root("unreadable");
        let path = separators_path(&root, "default");
        fs::create_dir_all(path.parent().expect("separators directory"))
            .expect("the test fixture is created before this assertion reads it");
        let damaged = "{\"version\":1,\"separators\":[{\"id\":\"a\",\"name\":\"Keep\",\"position\":0},]}";
        fs::write(&path, damaged).expect("the test fixture is created before this assertion reads it");

        let mut separators = read_separators(&root, "default");
        separators.push(Separator {
            id: "b".to_string(),
            name: "New".to_string(),
            position: 1,
        });
        let saved = write_separators(&root, "default", &separators);

        assert!(saved.is_err(), "the save is refused, not written over the file");
        assert_eq!(
            fs::read_to_string(&path).expect("the test fixture is created before this assertion reads it"),
            damaged
        );
        fs::remove_dir_all(&root)
            .expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn missing_file_reads_as_empty()
    {
        let root = state_root("missing");
        assert!(read_separators(&root, "default").is_empty());
        fs::remove_dir_all(&root)
            .expect("the test fixture is created before this assertion reads it");
    }

    fn state_root(name: &str) -> PathBuf
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-sep-{name}-{}-{}",
            std::process::id(),
            unix_now()
        ));
        if root.exists()
        {
            fs::remove_dir_all(&root)
                .expect("the test fixture is created before this assertion reads it");
        }
        fs::create_dir_all(&root)
            .expect("the test fixture is created before this assertion reads it");
        return root;
    }
}
